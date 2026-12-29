//! Calibração sob demanda. A mesma carga do aquecimento (5 s de áudio
//! sintético e 20 tokens) mede apenas a volta com o modelo já carregado.
use super::*;
use serde::Serialize;
use std::sync::atomic::AtomicUsize;

/// Uma medição válida. Nunca usar o nome de uma placa para um resultado da CPU.
#[derive(Debug, Serialize)]
pub struct Measurement {
    pub model: String,
    pub device: String,
    pub name: String,
    pub threads: usize,
    pub ms: f64,
}

static RUN: Mutex<()> = Mutex::new(());
static GENERATION: AtomicUsize = AtomicUsize::new(0);

/// Pode ser chamado inclusive durante a carga nativa de um modelo.
pub fn cancel() {
    GENERATION.fetch_add(1, Ordering::AcqRel);
}

fn busy() -> Error {
    Error::Storage(t!("aguarde o fim da transcrição ou da abertura do modelo").into())
}

fn check(generation: usize) -> Result<()> {
    if CLOSING.load(Ordering::Acquire) || GENERATION.load(Ordering::Acquire) != generation {
        return Err(Error::Cancelled);
    }
    if *lock(&USERS) != 0 {
        return Err(busy());
    }
    Ok(())
}

/// Exclusão mútua com a abertura, a remoção e o encerramento de um modelo.
/// A trava dura só uma combinação. Quem começa um ditado cancela as próximas.
fn exclusive<T>(generation: usize, job: impl FnOnce() -> Result<T>) -> Result<T> {
    check(generation)?;
    let mut open = OPEN.try_lock().map_err(|_| busy())?;
    check(generation)?;
    if open
        .as_ref()
        .is_some_and(|o| Arc::strong_count(&o.engine) > 1)
    {
        return Err(busy());
    }
    // Nunca manter dois modelos residentes. O app repõe a preferência
    // atual ao final do ensaio, mesmo se ele for interrompido.
    if open.take().is_some() {
        publish(State::default());
    }
    let result = job();
    check(generation)?;
    result
}

fn files(cfg: &SttConfig, directory: &Path) -> Result<Vec<(&'static str, PathBuf)>> {
    if cfg.kind != SttKind::Local {
        return Err(Error::NotConfigured(
            t!("Escolha e instale um modelo local do Whisper em Modelos.").into(),
        ));
    }
    let own = cfg.local_model_path.trim();
    if !own.is_empty() {
        let path = PathBuf::from(own);
        if !path.is_file() {
            return Err(prosa_local::Error::MissingModel.into());
        }
        return Ok(vec![("", path)]);
    }
    let installed: Vec<_> = MODELS
        .iter()
        .filter(|m| m.installed(directory))
        .map(|m| (m.id, directory.join(m.file)))
        .collect();
    if installed.is_empty() {
        return Err(prosa_local::Error::MissingModel.into());
    }
    Ok(installed)
}

fn counts(manual: usize, automatic: usize) -> Vec<usize> {
    let mut threads = vec![0];
    let manual = manual.min(16);
    if manual != 0 {
        threads.push(manual);
    }
    if manual == 0 || manual == automatic {
        threads.push(if automatic <= 1 { 2 } else { automatic / 2 });
    }
    threads
}

struct Reading {
    actual: String,
    name: String,
    fallback: bool,
    elapsed: Duration,
}

fn measure(generation: usize, path: &Path, device: &str, threads: usize) -> Result<Reading> {
    exclusive(generation, || {
        let _guard = guard::protect(device != "cpu")?;
        let options = Options {
            device: DeviceChoice::parse(device),
            threads,
            ..Options::default()
        };
        let engine = Engine::load(path, options)?;
        check(generation)?;
        let elapsed = engine.warm_up()?.five_seconds;
        let actual = engine.device();
        Ok(Reading {
            actual: actual.id,
            name: actual.name,
            fallback: engine.is_fallback(),
            elapsed,
        })
    })
}

fn compare(
    models: &[(&str, PathBuf)],
    devices: &[&str],
    counts: &[usize],
    mut probe: impl FnMut(&Path, &str, usize) -> Result<Reading>,
) -> Result<Vec<Measurement>> {
    let mut rows = Vec::new();
    let mut failure = None;
    for &(model, ref path) in models {
        for &device in devices {
            for &threads in counts {
                match probe(path, device, threads) {
                    // Uma placa pode faltar, trocar por outra ou cair na CPU
                    // mesmo depois de abrir. Cada aparelho tem seu próprio ensaio.
                    Ok(r) if r.fallback || r.actual != device => break,
                    Ok(r) => rows.push(Measurement {
                        model: model.to_owned(),
                        device: r.actual,
                        name: if device == "cpu" {
                            t!("Processador").into()
                        } else {
                            r.name
                        },
                        threads,
                        ms: r.elapsed.as_secs_f64() * 1000.0,
                    }),
                    Err(e @ (Error::Cancelled | Error::Storage(_))) => return Err(e),
                    Err(e) => {
                        failure = Some(e);
                        break;
                    }
                }
            }
        }
    }
    if rows.is_empty() {
        return Err(failure.unwrap_or(Error::Internal));
    }
    rows.sort_by(|a, b| a.ms.total_cmp(&b.ms));
    Ok(rows)
}

/// Chamado fora da thread da interface. Não grava escolhas nem faz download.
pub fn run(cfg: &SttConfig) -> Result<Vec<Measurement>> {
    run_on(cfg, true)
}

fn run_on(cfg: &SttConfig, gpu: bool) -> Result<Vec<Measurement>> {
    let generation = GENERATION.load(Ordering::Acquire);
    let _running = RUN.try_lock().map_err(|_| busy())?;
    let models = files(cfg, dir())?;
    let mut ids = vec!["cpu"];
    if gpu && !fell_back() {
        exclusive(generation, || {
            if detect().is_ok() {
                ids.extend(
                    devices()
                        .iter()
                        .map(|d| d.id.as_str())
                        .filter(|id| *id != "cpu"),
                );
            }
            Ok(())
        })?;
    }
    let threads = counts(cfg.local_threads, prosa_local::default_threads());
    let rows = compare(&models, &ids, &threads, |path, device, threads| {
        measure(generation, path, device, threads)
    })?;
    check(generation)?;
    Ok(rows)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn somente_arquivos_locais_instalados_ou_a_escolha_propria() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path();
        let mut cfg = SttConfig {
            kind: SttKind::Local,
            ..SttConfig::default()
        };
        assert!(matches!(files(&cfg, dir), Err(Error::NotConfigured(_))));
        let model = MODELS.last().unwrap();
        let path = dir.join(model.file);
        fs::write(&path, [0]).unwrap();
        assert!(files(&cfg, dir).is_err());
        fs::File::create(&path)
            .unwrap()
            .set_len(model.size)
            .unwrap();
        assert_eq!(files(&cfg, dir).unwrap(), [(model.id, path)]);
        let own = dir.join("modelo.bin");
        cfg.local_model_path = own.to_string_lossy().into_owned();
        assert!(files(&cfg, dir).is_err());
        fs::write(&own, [1]).unwrap();
        assert_eq!(files(&cfg, dir).unwrap(), [("", own)]);
        cfg.kind = SttKind::Groq;
        assert!(matches!(files(&cfg, dir), Err(Error::NotConfigured(_))));
    }

    #[test]
    fn compara_contagens_distintas_sem_perder_a_escolha_manual() {
        assert_eq!(counts(0, 4), [0, 2]);
        assert_eq!(counts(0, 1), [0, 2]);
        assert_eq!(counts(4, 4), [0, 4, 2]);
        assert_eq!(counts(3, 4), [0, 3]);
        assert_eq!(counts(40, 8), [0, 16]);
    }

    #[test]
    fn ordena_medicoes_validas_sem_atribuir_a_placa_o_tempo_da_cpu() {
        let models = [("grande", PathBuf::from("a")), ("leve", PathBuf::from("b"))];
        let rows = compare(
            &models,
            &["cpu", "gpu", "falhou", "ausente"],
            &[0, 3],
            |path, device, threads| {
                let ms = if path == Path::new("a") { 100 } else { 50 };
                let ms =
                    ms + if device == "cpu" { 10 } else { 0 } + if threads == 0 { 5 } else { 0 };
                Ok(Reading {
                    actual: if device == "ausente" { "cpu" } else { device }.into(),
                    name: device.into(),
                    fallback: device == "falhou",
                    elapsed: Duration::from_millis(ms),
                })
            },
        )
        .unwrap();
        assert_eq!(rows.len(), 8);
        assert!(rows.windows(2).all(|p| p[0].ms < p[1].ms));
        assert!(rows.iter().all(|r| r.device != "falhou"));
        let best = &rows[0];
        assert_eq!(
            (
                best.model.as_str(),
                best.device.as_str(),
                best.threads,
                best.ms
            ),
            ("leve", "gpu", 3, 50.0)
        );
    }

    #[test]
    fn cancelar_descarta_ate_as_medicoes_que_ja_estavam_prontas() {
        let mut calls = 0;
        let result = compare(
            &[("modelo", PathBuf::new())],
            &["cpu", "gpu"],
            &[0, 2],
            |_, _, _| {
                calls += 1;
                if calls == 1 {
                    return Ok(Reading {
                        actual: "cpu".into(),
                        name: "CPU".into(),
                        fallback: false,
                        elapsed: Duration::from_millis(1),
                    });
                }
                Err(Error::Cancelled)
            },
        );
        assert!(matches!(result, Err(Error::Cancelled)));
        assert_eq!(calls, 2);
        let before = GENERATION.load(Ordering::Acquire);
        cancel();
        assert!(matches!(check(before), Err(Error::Cancelled)));
    }

    #[test]
    #[ignore = "requer PROSA_TEST_MODEL e um processo isolado com acesso aos dispositivos"]
    fn calibration_real_devices() {
        let temp = tempfile::tempdir().unwrap();
        set_dir(temp.path().join("modelos"), || {});
        let cfg = SttConfig {
            kind: SttKind::Local,
            local_model_path: std::env::var("PROSA_TEST_MODEL").unwrap(),
            ..SttConfig::default()
        };
        let rows = run(&cfg).unwrap();
        eprintln!("Dispositivos: {:?}. Medições: {rows:?}", devices());
        assert_eq!(rows.iter().filter(|m| m.device == "cpu").count(), 2);
        assert!(rows.windows(2).all(|p| p[0].ms <= p[1].ms));
        assert!(rows.iter().all(
            |m| m.ms > 0.0 && (m.device == "cpu" || devices().iter().any(|d| d.id == m.device))
        ));
        assert!(!temp.path().join("prosa-placa").exists());
    }

    #[test]
    #[ignore = "requer PROSA_TEST_MODEL e um processo só para este teste"]
    fn calibration_real_cpu() {
        let mut cfg = SttConfig {
            kind: SttKind::Local,
            local_model_path: std::env::var("PROSA_TEST_MODEL").unwrap(),
            local_device: "cpu".into(),
            ..SttConfig::default()
        };
        let reservation = reserve(&mut cfg).unwrap();
        assert!(run_on(&cfg, false).is_err());
        drop(reservation);
        let rows = run_on(&cfg, false).unwrap();
        eprintln!("{rows:?}");
        assert_eq!(rows.len(), 2);
        assert!(rows[0].ms <= rows[1].ms);
        assert!(rows
            .iter()
            .all(|m| m.device == "cpu" && m.model.is_empty() && m.ms > 0.0));
        assert!(rows.iter().any(|m| m.threads == 0));
        assert!(rows.iter().any(|m| m.threads > 0));
        assert!(lock(&OPEN).is_none());
    }
}
