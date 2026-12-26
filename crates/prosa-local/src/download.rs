//! Baixa um modelo: retoma de onde parou, confere a soma e só então dá o nome final ao arquivo.
use crate::{model::Model, Error, Result};
use prosa_i18n::t;
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, RecvTimeoutError},
    },
    thread,
    time::{Duration, Instant},
};

/// De quanto em quanto tempo a espera confere se foi cancelada.
const POLL: Duration = Duration::from_millis(100);
/// Sem receber nada por este tempo, o download falha e pode ser retomado depois.
const STALLED: Duration = Duration::from_secs(30);

/// Baixa `model` para `dir` e devolve o caminho. Se ele já estiver lá, volta na hora.
///
/// `progress` recebe bytes prontos e o total, algumas vezes por segundo. Bloqueia: use uma thread.
/// Ao cancelar ou cair a conexão, o que já chegou fica em `.part` para a próxima vez.
pub fn download(
    model: &Model,
    dir: &Path,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(u64, u64),
) -> Result<PathBuf> {
    download_from(model.url, model, dir, cancel, progress)
}

/// Confere a soma de um modelo já instalado. Se não bate, apaga o arquivo e devolve
/// [`Error::Checksum`]: use quando ele não abriu, ou quando o programa caiu ao abri-lo.
pub fn verify(model: &Model, dir: &Path) -> Result<()> {
    let path = dir.join(model.file);
    let mut hash = Sha256::new();
    let mut file = File::open(&path).map_err(|_| Error::MissingModel)?;
    resume(&mut file, model.size, &mut hash, &AtomicBool::new(false))?;
    if hex(hash) == model.sha256 {
        return Ok(());
    }
    drop(file);
    fs::remove_file(&path).map_err(storage)?;
    Err(Error::Checksum)
}

fn hex(hash: Sha256) -> String {
    let bytes = hash.finalize();
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn storage(e: std::io::Error) -> Error {
    Error::Storage(e.to_string())
}

fn download_from(
    url: &str,
    model: &Model,
    dir: &Path,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(u64, u64),
) -> Result<PathBuf> {
    let path = dir.join(model.file);
    if model.installed(dir) {
        return Ok(path);
    }
    fs::create_dir_all(dir).map_err(storage)?;
    let part = dir.join(format!("{}.part", model.file));
    let mut file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(&part)
        .map_err(storage)?;
    // Dois downloads do mesmo modelo escreveriam um por cima do outro. A trava do anterior pode durar
    // mais um instante: um programa que o Prosa esteja abrindo a herda até começar.
    let asked = Instant::now();
    while file.try_lock().is_err() {
        if asked.elapsed() > Duration::from_secs(1) {
            return Err(Error::Storage(
                t!("este modelo já está sendo baixado").into(),
            ));
        }
        thread::sleep(Duration::from_millis(5));
    }

    let mut hash = Sha256::new();
    let mut done = resume(&mut file, model.size, &mut hash, cancel)?;
    progress(done, model.size);
    if done < model.size {
        let blocks = receive(request(url, model, &mut file, &mut done, &mut hash)?);
        let mut told = done;
        let mut heard = Instant::now();
        loop {
            if cancel.load(Ordering::Relaxed) {
                file.sync_all().map_err(storage)?;
                return Err(Error::Cancelled);
            }
            let block = match blocks.recv_timeout(POLL) {
                Ok(block) => block.map_err(|e| Error::Network(e.to_string()))?,
                Err(RecvTimeoutError::Timeout) if heard.elapsed() < STALLED => continue,
                Err(RecvTimeoutError::Timeout) => {
                    return Err(Error::Network(t!("o servidor parou de responder").into()))
                }
                Err(RecvTimeoutError::Disconnected) => break,
            };
            heard = Instant::now();
            file.write_all(&block).map_err(storage)?;
            hash.update(&block);
            done += block.len() as u64;
            if done > model.size {
                break;
            }
            if done - told >= model.size / 200 {
                told = done;
                progress(done, model.size);
            }
        }
    }
    if done < model.size {
        return Err(Error::Network(t!("a conexão caiu no meio").into()));
    }
    file.sync_all().map_err(storage)?;
    let sum = hex(hash);
    drop(file);
    if done != model.size || sum != model.sha256 {
        // Retomar um arquivo errado daria errado para sempre.
        fs::remove_file(&part).map_err(storage)?;
        return Err(Error::Checksum);
    }
    fs::rename(&part, &path).map_err(storage)?;
    progress(done, model.size);
    Ok(path)
}

/// Lê a resposta em outra thread: numa conexão parada, a leitura não volta e não veria o cancelamento.
fn receive(mut body: impl Read + Send + 'static) -> Receiver<std::io::Result<Vec<u8>>> {
    let (blocks, received) = mpsc::sync_channel(4);
    thread::spawn(move || loop {
        let mut block = vec![0u8; 256 << 10];
        let read = body.read(&mut block);
        let last = !matches!(read, Ok(n) if n > 0);
        let block = match read {
            Ok(0) => return,
            Ok(n) => {
                block.truncate(n);
                Ok(block)
            }
            Err(e) => Err(e),
        };
        if blocks.send(block).is_err() || last {
            return;
        }
    });
    received
}

/// Lê o que já foi baixado para continuar a soma. Devolve quantos bytes há.
fn resume(file: &mut File, size: u64, hash: &mut Sha256, cancel: &AtomicBool) -> Result<u64> {
    if file.metadata().map_err(storage)?.len() > size {
        file.set_len(0).map_err(storage)?;
    }
    let mut buffer = vec![0u8; 1 << 20];
    let mut done = 0;
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err(Error::Cancelled);
        }
        let n = file.read(&mut buffer).map_err(storage)?;
        if n == 0 {
            return Ok(done);
        }
        hash.update(&buffer[..n]);
        done += n as u64;
    }
}

/// Pede o que falta. Se o servidor não aceitar continuar, recomeça do zero.
fn request(
    url: &str,
    model: &Model,
    file: &mut File,
    done: &mut u64,
    hash: &mut Sha256,
) -> Result<impl Read + Send + 'static> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_connect(Some(Duration::from_secs(15)))
        .timeout_recv_response(Some(Duration::from_secs(30)))
        .http_status_as_error(false)
        .build()
        .into();
    let mut call = agent.get(url);
    if *done > 0 {
        call = call.header("Range", format!("bytes={done}-"));
    }
    let reply = call.call().map_err(|e| Error::Network(e.to_string()))?;
    // Uma rede que pede login responde 200 com uma página no lugar do arquivo.
    let expected = |bytes: u64| reply.body().content_length() == Some(bytes);
    let stranger =
        || Error::Network(t!("a resposta não é o modelo; veja se a rede pede login").into());
    match reply.status().as_u16() {
        206 if *done > 0 => {
            if !expected(model.size - *done) {
                return Err(stranger());
            }
        }
        200 => {
            // O que já chegou só é jogado fora por uma resposta que o substitui inteiro.
            if !expected(model.size) {
                return Err(stranger());
            }
            file.set_len(0).map_err(storage)?;
            file.seek(SeekFrom::Start(0)).map_err(storage)?;
            hash.reset();
            *done = 0;
        }
        status => {
            return Err(Error::Network(t!(
                "o servidor respondeu {codigo}",
                codigo = status
            )))
        }
    }
    Ok(reply.into_body().into_reader())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io::{BufRead, BufReader},
        net::TcpListener,
    };

    const BODY: &[u8] = b"modelo de mentira para o teste";

    fn model() -> Model {
        Model {
            file: "teste.bin",
            size: BODY.len() as u64,
            sha256: "0d5d5b2b2f0c5a8b1bb0cd2d4dcb02c0d8f4f4a1b8f1e6f1a4ee9b0a6a7c1f22",
            ..crate::model::MODELS[0]
        }
    }

    fn sum(bytes: &[u8]) -> &'static str {
        hex(Sha256::new_with_prefix(bytes)).leak()
    }

    /// Servidor de um pedido só. Devolve o cabeçalho `Range` recebido.
    fn serve(ranges: bool, cut: usize) -> (String, thread::JoinHandle<Option<String>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/m.bin", listener.local_addr().unwrap());
        let handle = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut range = None;
            for line in BufReader::new(stream.try_clone().unwrap()).lines() {
                let line = line.unwrap().to_lowercase();
                if line.is_empty() {
                    break;
                }
                if let Some(v) = line.strip_prefix("range: bytes=") {
                    range = Some(v.to_owned());
                }
            }
            let from = match &range {
                Some(r) if ranges => r.trim_end_matches('-').parse().unwrap(),
                _ => 0,
            };
            let status = if from > 0 {
                "206 Partial Content"
            } else {
                "200 OK"
            };
            let body = &BODY[from..];
            write!(
                stream,
                "HTTP/1.1 {status}\r\nContent-Length: {}\r\n\r\n",
                body.len()
            )
            .unwrap();
            stream.write_all(&body[..body.len().min(cut)]).unwrap();
            range
        });
        (url, handle)
    }

    fn run(url: &str, model: &Model, dir: &Path) -> Result<PathBuf> {
        let mut last = 0;
        download_from(
            url,
            model,
            dir,
            &AtomicBool::new(false),
            &mut |done, total| {
                assert!(done >= last && done <= total);
                last = done;
            },
        )
    }

    #[test]
    fn resumes_checks_the_sum_and_renames() {
        let dir = tempfile::tempdir().unwrap();
        let model = Model {
            sha256: sum(BODY),
            ..model()
        };
        // A conexão cai depois de dez bytes.
        let (url, _) = serve(true, 10);
        assert!(matches!(
            run(&url, &model, dir.path()),
            Err(Error::Network(_))
        ));
        assert!(!model.installed(dir.path()));
        // A segunda tentativa pede só o que falta.
        let (url, server) = serve(true, usize::MAX);
        let path = run(&url, &model, dir.path()).unwrap();
        assert_eq!(server.join().unwrap().as_deref(), Some("10-"));
        assert_eq!(fs::read(&path).unwrap(), BODY);
        assert!(!dir.path().join("teste.bin.part").exists());
        // Com o arquivo pronto não há pedido nenhum.
        assert_eq!(
            run("http://127.0.0.1:9/", &model, dir.path()).unwrap(),
            path
        );
    }

    #[test]
    fn a_server_without_ranges_starts_over() {
        let dir = tempfile::tempdir().unwrap();
        let model = Model {
            sha256: sum(BODY),
            ..model()
        };
        fs::write(dir.path().join("teste.bin.part"), b"lixo").unwrap();
        let (url, _) = serve(false, usize::MAX);
        assert_eq!(
            fs::read(run(&url, &model, dir.path()).unwrap()).unwrap(),
            BODY
        );
    }

    #[test]
    fn a_login_page_does_not_erase_what_was_downloaded() {
        let dir = tempfile::tempdir().unwrap();
        let model = Model {
            sha256: sum(BODY),
            ..model()
        };
        let part = dir.path().join("teste.bin.part");
        fs::write(&part, &BODY[..10]).unwrap();
        for status in ["200 OK", "206 Partial Content"] {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let url = format!("http://{}/m.bin", listener.local_addr().unwrap());
            let server = thread::spawn(move || {
                let (mut stream, _) = listener.accept().unwrap();
                let mut lines = BufReader::new(stream.try_clone().unwrap()).lines();
                while lines.next().is_some_and(|l| !l.unwrap().is_empty()) {}
                let page = "<html>entre na rede</html>";
                let head = format!("HTTP/1.1 {status}\r\nContent-Length: {}", page.len());
                write!(stream, "{head}\r\n\r\n{page}").unwrap();
            });
            let got = run(&url, &model, dir.path());
            assert!(matches!(got, Err(Error::Network(_))), "{got:?}");
            server.join().unwrap();
            assert_eq!(fs::read(&part).unwrap(), &BODY[..10]);
        }
        let (url, server) = serve(true, usize::MAX);
        let got = run(&url, &model, dir.path());
        assert!(got.is_ok(), "{got:?}");
        assert_eq!(server.join().unwrap().as_deref(), Some("10-"));
    }

    #[test]
    fn a_wrong_file_never_gets_the_final_name() {
        let dir = tempfile::tempdir().unwrap();
        let (url, _) = serve(true, usize::MAX);
        assert_eq!(run(&url, &model(), dir.path()), Err(Error::Checksum));
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
    }

    #[test]
    fn a_damaged_model_is_found_and_removed() {
        let dir = tempfile::tempdir().unwrap();
        let model = Model {
            sha256: sum(BODY),
            ..model()
        };
        let path = dir.path().join("teste.bin");
        assert_eq!(verify(&model, dir.path()), Err(Error::MissingModel));
        fs::write(&path, BODY).unwrap();
        assert_eq!(verify(&model, dir.path()), Ok(()));
        fs::write(&path, [&BODY[1..], b"!"].concat()).unwrap();
        assert!(model.installed(dir.path()), "o tamanho sozinho não basta");
        assert_eq!(verify(&model, dir.path()), Err(Error::Checksum));
        assert!(!path.exists());
    }

    #[test]
    fn cancel_does_not_wait_for_a_silent_server() {
        let dir = tempfile::tempdir().unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/m.bin", listener.local_addr().unwrap());
        let server = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let head = format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n", BODY.len());
            stream.write_all(head.as_bytes()).unwrap();
            stream.write_all(&BODY[..10]).unwrap();
            stream
        });
        let cancel = AtomicBool::new(false);
        let started = Instant::now();
        let got = thread::scope(|s| {
            s.spawn(|| {
                thread::sleep(Duration::from_millis(500));
                cancel.store(true, Ordering::Relaxed);
            });
            download_from(&url, &model(), dir.path(), &cancel, &mut |_, _| {})
        });
        assert_eq!(got, Err(Error::Cancelled));
        assert!(started.elapsed() < Duration::from_secs(3));
        assert_eq!(
            fs::read(dir.path().join("teste.bin.part")).unwrap(),
            &BODY[..10]
        );
        drop(server.join().unwrap());
    }

    #[test]
    fn cancel_keeps_the_part() {
        let dir = tempfile::tempdir().unwrap();
        let part = dir.path().join("teste.bin.part");
        fs::write(&part, &BODY[..5]).unwrap();
        let got = download_from(
            "http://127.0.0.1:9/",
            &model(),
            dir.path(),
            &AtomicBool::new(true),
            &mut |_, _| {},
        );
        assert_eq!(got, Err(Error::Cancelled));
        assert_eq!(fs::read(&part).unwrap(), &BODY[..5]);
    }

    /// Cancela no meio e continua, com o menor modelo e o endereço de verdade.
    #[test]
    #[ignore = "precisa de internet"]
    fn the_official_address_resumes_and_matches() {
        let dir = tempfile::tempdir().unwrap();
        let model = crate::model::by_id("base-q8_0").unwrap();
        let cancel = AtomicBool::new(false);
        let mut stop_at_a_third = |done, total| {
            cancel.store(done > total / 3, Ordering::Relaxed);
        };
        let first = download(model, dir.path(), &cancel, &mut stop_at_a_third);
        assert_eq!(first, Err(Error::Cancelled));
        let mut from = None;
        let done = download(
            model,
            dir.path(),
            &AtomicBool::new(false),
            &mut |done, _| {
                from.get_or_insert(done);
            },
        );
        assert!(from.unwrap() > model.size / 4);
        assert!(done.is_ok() && model.installed(dir.path()));
    }
}
