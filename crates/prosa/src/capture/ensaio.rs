//! Ensaio local opcional. Um único fluxo alimenta os dois recortes.
//! Não inicializa o app, histórico, atalhos, colagem, provedores ou gravação em disco.
use super::*;
use crate::{pipeline::TAIL, sounds, voice::Profiles};
use prosa_core::{config::Config, session::Mode, store::count_words};
use prosa_local::{model::MODELS, DeviceChoice, Dictation, Engine, Options};
use std::{
    borrow::Cow,
    io::{self, IsTerminal, Write},
    path::PathBuf,
};
type Check<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn ask(prompt: &str) -> io::Result<String> {
    print!("{prompt} ");
    io::stdout().flush()?;
    let mut value = String::new();
    if io::stdin().read_line(&mut value)? == 0 {
        return Err(io::ErrorKind::UnexpectedEof.into());
    }
    Ok(value.trim().to_lowercase())
}

fn model() -> Check<PathBuf> {
    if let Some(path) = env::args_os().nth(2) {
        return Ok(PathBuf::from(path));
    }
    let dir = crate::paths::data_dir().join("modelos");
    MODELS
        .iter()
        .find(|m| m.installed(&dir))
        .map(|m| dir.join(m.file))
        .ok_or_else(|| {
            "Não encontrei um modelo instalado. Informe o caminho de um arquivo Whisper local."
                .into()
        })
}

fn start_pair(input: &str) -> Check<(Capture, Capture)> {
    let reference = Arc::new(Shared::default());
    let shared = Arc::new(Shared {
        reference: Some(Arc::clone(&reference)),
        ..Shared::default()
    });
    let id = input.to_owned();
    let heard = Arc::clone(&shared);
    let started = Instant::now();
    let source = Source::Microphone(connect(&shared, OPENING, move || open(&id, &heard))?);
    let active = Capture {
        source,
        shared,
        started,
    };
    while !active.opened() {
        if let Some(e) = active.refused() {
            return Err(e.into());
        }
        if active.broken() {
            return Err("A entrada foi desconectada.".into());
        }
        thread::sleep(Duration::from_millis(10));
    }
    if !active.confirm_input() {
        return Err("A entrada escolhida não está disponível. Descartei a captura.".into());
    }
    // O controle recebe cópias em memória. Apenas active é dono do dispositivo.
    Ok((
        active,
        Capture {
            source: Source::File(Arc::default()),
            shared: reference,
            started,
        },
    ))
}

fn stop_pair(active: &Capture, control: &Capture, stopped: Instant, tail: Duration) {
    control.shared.samples().until = Some(stopped + TAIL);
    active.end_at(stopped, tail);
}

// Inclui o maior valor positivo em PCM de 16 bits. Medir antes de misturar
// os canais, pois dois picos opostos podem virar silêncio.
pub(super) fn near_limit(raw: &[f32]) -> u32 {
    raw.iter()
        .filter(|v| !v.is_finite() || v.abs() >= 32767.0 / 32768.0)
        .count() as u32
}

fn finish_pair(active: Capture, control: Capture) -> Check<(Take, Take, u32)> {
    active.settle();
    control.settle();
    // Diferentemente do atalho, a comparação pode esperar pelo encerramento
    // do fluxo. Assim já contamos todos os picos e erros antes de avaliar.
    if let Source::Microphone(slot) = &active.source {
        let stream = lock(slot).stream.take();
        drop(stream);
    }
    let status = Arc::clone(&active.shared);
    let a = active.finish();
    let b = control.finish();
    if status.broken.load(Ordering::Relaxed) {
        return Err("A entrada mudou ou houve uma interrupção no áudio. Repita a medição.".into());
    }
    if [&a, &b]
        .iter()
        .any(|take| take.refused.is_some() || !take.lost.is_zero())
    {
        return Err("Faltaram amostras. Repita a medição.".into());
    }
    if !a.samples.starts_with(&b.samples) && !b.samples.starts_with(&a.samples) {
        return Err("Os dois recortes não pertencem à mesma gravação.".into());
    }
    Ok((a, b, status.near_limit.load(Ordering::Relaxed)))
}

fn read(engine: &Engine, pcm: &[f32]) -> Check<String> {
    let d = Dictation {
        languages: vec!["pt".into()],
        ..Default::default()
    };
    match engine.transcribe(pcm, &d, &AtomicBool::new(false)) {
        Err(prosa_local::Error::NoSpeech) => Ok(String::new()),
        other => Ok(other?),
    }
}

// finish_pair já conferiu que o corte menor é prefixo do maior.
fn cut_result(adapted: usize, fixed: usize) -> &'static str {
    match adapted.cmp(&fixed) {
        std::cmp::Ordering::Less => {
            "Recorte adaptado menor. Ouça os dois finais para verificar se a sílaba ficou inteira."
        }
        std::cmp::Ordering::Equal => {
            "Recorte adaptado igual. Redução inconclusiva. As amostras são idênticas e a transcrição é compartilhada."
        }
        std::cmp::Ordering::Greater => {
            "Recorte adaptado maior. Redução inconclusiva. A margem adicional pode proteger o fim da fala."
        }
    }
}

// Mesmo reforço do ditado. As escutas F/A e o perfil usam os originais.
fn transmission(samples: &[f32], gain: f32) -> (Cow<'_, [f32]>, usize, usize) {
    let pcm = super::LiveGain::new(gain).apply(samples);
    let mut clipped = 0;
    let mut avoided = 0;
    for (&raw, &sent) in samples.iter().zip(pcm.iter()) {
        if raw.abs() < 1.0 {
            if sent.abs() >= 1.0 {
                clipped += 1;
            } else if raw.abs() * gain >= 1.0 {
                avoided += 1;
            }
        }
    }
    (pcm, clipped, avoided)
}

fn attempt(engine: &Engine, profiles: &Profiles, cfg: &Config) -> Check<()> {
    let tuning = profiles
        .begin(cfg, Mode::Dictate)
        .ok_or("Perfil desativado.")?;
    println!(
        "Perfil da entrada • ganho inicial {:.2}× • margem antes de verificar silêncio {} ms",
        tuning.gain,
        tuning.tail.as_millis()
    );
    println!("Diga “A última palavra é café”. Pressione Enter no fim de café.");
    println!("Na repetição, faça uma pausa depois de “palavra” e aguarde meio segundo antes de encerrar.");
    if ask("Digite G e pressione Enter para gravar, ou só Enter para voltar.")? != "g" {
        return Ok(());
    }
    let (active, control) = start_pair(&cfg.microphone)?;
    println!("● GRAVANDO    Enter encerra. Limite de 12 segundos.");
    let (send, receive) = mpsc::channel();
    thread::spawn(move || {
        let _ = send.send(ask("").map(|answer| (Instant::now(), answer)));
    });
    // No prazo esgotado, sair do processo. Uma leitura atrasada nunca começa outro ensaio.
    let (stopped, answer) = receive
        .recv_timeout(Duration::from_secs(12))
        .map_err(|_| "Tempo esgotado. Descartei o áudio.")??;
    if !answer.is_empty() {
        println!("Captura descartada.");
        return Ok(());
    }
    stop_pair(&active, &control, stopped, tuning.tail);
    let (adapted, fixed, clipped) = finish_pair(active, control)?;
    println!("Microfone fechado. Processando no computador.");
    let delta = (adapted.samples.len() as f64 - fixed.samples.len() as f64) * 1000.0
        / f64::from(TARGET_RATE);
    println!(
        "Duração do áudio • fixa {:.1} ms • adaptada {:.1} ms • diferença {delta:+.1} ms",
        fixed.samples.len() as f64 * 1000.0 / f64::from(TARGET_RATE),
        adapted.samples.len() as f64 * 1000.0 / f64::from(TARGET_RATE)
    );
    println!("{}", cut_result(adapted.samples.len(), fixed.samples.len()));
    let (pcm, gain) = audio::speech_with_gain(&adapted.samples, cfg.whisper_boost)
        .unwrap_or_else(|| (Vec::new(), 1.0));
    let text = if pcm.is_empty() {
        String::new()
    } else {
        read(engine, &pcm)?
    };
    let original = if fixed.samples == adapted.samples {
        text.clone()
    } else if let Some(pcm) = audio::speech(&fixed.samples, cfg.whisper_boost) {
        read(engine, &pcm)?
    } else {
        String::new()
    };
    let (sent, added, avoided) = transmission(&adapted.samples, tuning.gain);
    println!(
        "Simulação do ganho ao vivo • {:.2}× • nível RMS {:.5} → {:.5} • amostras saturadas pelo ganho {added} • saturações evitadas {avoided}",
        tuning.gain,
        audio::rms(&adapted.samples),
        audio::rms(&sent)
    );
    if !text.is_empty() && !crate::pipeline::live_suits(tuning.gain, gain, &adapted.samples) {
        println!("O ditado usaria a gravação original para a leitura final.");
    }
    println!("Fixa (150 ms)   {original}\nAdaptada        {text}");
    if text.is_empty() || original.is_empty() {
        println!(
            "Pelo menos um corte ficou sem transcrição. Compare as gravações. Perfil mantido."
        );
    }
    println!(
        "Amostras próximas do limite nos canais de entrada {clipped} • ganho do áudio {:.2}×",
        gain
    );
    println!("Confira o som final. Uma transcrição correta sozinha não comprova que o áudio terminou inteiro.");
    let (mut heard_fixed, mut heard_adapted) = (false, false);
    loop {
        match ask(
            "F ouve a fixa • A ouve a adaptada • S confirma as duas completas • Enter descarta\nT ouve a adaptada com ganho ao vivo",
        )?
        .as_str()
        {
            key @ ("f" | "a" | "t") => {
                let (samples, heard) = match key {
                    "f" => (fixed.samples.as_slice(), Some(&mut heard_fixed)),
                    "a" => (adapted.samples.as_slice(), Some(&mut heard_adapted)),
                    _ => (sent.as_ref(), None),
                };
                let ok = sounds::listen(samples);
                if let Some(flag) = heard {
                    *flag = ok;
                }
                if !ok {
                    println!("Não consegui reproduzir o áudio. Confira a saída de som.");
                }
            }
            "s" if !(heard_fixed && heard_adapted) => {
                println!("Ouça as duas versões antes de confirmar.");
            }
            "s" if !text.is_empty() && !original.is_empty() && clipped == 0 => {
                profiles.observe(tuning, cfg, &pcm, gain, count_words(&text));
                let next = profiles.begin(cfg, Mode::Dictate).unwrap();
                println!(
                    "Próximo ditado nesta entrada • ganho {:.2}× • margem {} ms",
                    next.gain,
                    next.tail.as_millis()
                );
                return Ok(());
            }
            "s" => {
                println!("Saturação ou texto vazio. Perfil mantido.");
                return Ok(());
            }
            "" => return Ok(()),
            _ => continue,
        }
    }
}

pub fn run() -> Check<()> {
    if !io::stdin().is_terminal() || !io::stdout().is_terminal() || env::var_os(TEST_WAV).is_some()
    {
        return Err("Use um terminal interativo sem PROSA_TEST_WAV.".into());
    }
    let mut inputs = microphones()?;
    if inputs.is_empty() {
        return Err("Conecte um microfone e tente novamente.".into());
    }
    let path = model()?;
    println!(
        "Prosa • Ensaio local de microfones\nWhisper na CPU • {}",
        path.file_name().unwrap_or_default().to_string_lossy()
    );
    println!("Sem histórico ou envio. O microfone só abre depois de G e Enter. Ctrl+C sai.");
    let engine = Engine::load(
        &path,
        Options {
            device: DeviceChoice::Cpu,
            ..Default::default()
        },
    )?;
    let profiles = Profiles::default();
    let mut cfg = Config {
        voice_profile: true,
        whisper_boost: true,
        ..Default::default()
    };
    loop {
        for (i, mic) in inputs.iter().enumerate() {
            println!("{} • {}", i + 1, mic.name);
        }
        println!(
            "Reforço {} • B alterna • R redefine perfis • L atualiza entradas",
            if cfg.whisper_boost {
                "ligado"
            } else {
                "desligado"
            }
        );
        match ask("Número do microfone ou Enter para sair")?.as_str() {
            "" => return Ok(()),
            "r" => {
                profiles.clear();
                println!("Perfis apagados.");
            }
            "l" => inputs = microphones()?,
            "b" => cfg.whisper_boost = !cfg.whisper_boost,
            n => {
                let Some(mic) = n
                    .parse::<usize>()
                    .ok()
                    .and_then(|n| n.checked_sub(1))
                    .and_then(|i| inputs.get(i))
                else {
                    println!("Escolha uma entrada da lista.");
                    continue;
                };
                cfg.microphone.clone_from(&mic.id);
                attempt(&engine, &profiles, &cfg)?;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(started: Instant) -> Capture {
        Capture {
            source: Source::File(Arc::default()),
            shared: Arc::default(),
            started,
        }
    }

    #[test]
    fn only_a_shorter_cut_demonstrates_a_reduction() {
        let shorter = cut_result(15999, 16000);
        assert!(shorter.contains("menor"));
        assert!(!shorter.contains("inconclusiva"));
        let same = cut_result(16000, 16000);
        assert!(same.contains("igual") && same.contains("compartilhada"));
        let longer = cut_result(16001, 16000);
        assert!(longer.contains("maior"));
        for result in [same, longer] {
            assert!(result.contains("Redução inconclusiva"));
        }
    }

    #[test]
    fn live_gain_limits_only_the_amplified_copy() {
        let raw = [-0.4, -0.25, -0.125, 0.0, 0.125, 0.25, 0.4];
        let (sent, added, avoided) = transmission(&raw, 4.0);
        assert_eq!(
            &*sent,
            &[-0.95, -0.59375, -0.296875, 0.0, 0.296875, 0.59375, 0.95]
        );
        // A 4×, duas amostras atingem o limite exato e duas passam dele.
        assert_eq!((added, avoided), (0, 4));
        assert_eq!(near_limit(&raw), 0);
        let (neutral, added, avoided) = transmission(&raw, 1.0);
        assert_eq!(&*neutral, &raw);
        assert_eq!((added, avoided), (0, 0));
    }

    #[test]
    fn one_stream_two_cuts_and_a_fixed_reference() {
        for (quiet, delay_ms, tail_ms, end_ms) in [
            (false, 0, 150, 1150),
            (true, 0, 150, 1050),
            (true, 80, 150, 1150),
            (false, 0, 220, 1220),
        ] {
            let start = Instant::now();
            let (a, b) = (input(start), input(start));
            let mut ra = Resampler::new(48_000);
            let mut rb = Resampler::new(48_000);
            for i in 1..=65 {
                let elapsed = i * 20;
                let delay = if elapsed > 1000 { delay_ms } else { 0 };
                let at = start + Duration::from_millis(elapsed + delay);
                let block = if quiet && elapsed > 700 {
                    [0.0; 960]
                } else {
                    [0.15; 960]
                };
                a.shared.push(&mut ra, &block, at, Duration::ZERO);
                b.shared.push(&mut rb, &block, at, Duration::ZERO);
                if elapsed == 1000 {
                    stop_pair(&a, &b, at, Duration::from_millis(tail_ms));
                }
            }
            let (test, reference, clipped) = finish_pair(a, b).unwrap();
            assert_eq!(clipped, 0);
            assert_eq!(reference.samples.len(), 1150 * 16);
            assert_eq!(test.samples.len(), end_ms * 16);
        }
    }

    #[test]
    fn opposite_peaks_and_short_interruptions_do_not_go_unnoticed() {
        let raw = [-1.0, 32767.0 / 32768.0, 0.12, -0.12];
        assert_eq!(near_limit(&raw), 2);
        assert_eq!(near_limit(&audio::to_mono(&raw, 2)), 0);
        let start = Instant::now();
        let (a, b) = (input(start), input(start));
        for c in [&a, &b] {
            c.shared.push(
                &mut Resampler::new(TARGET_RATE),
                &[0.1; 320],
                start,
                Duration::ZERO,
            );
            c.shared.samples().close();
        }
        a.shared.broken.store(true, Ordering::Relaxed);
        assert!(finish_pair(a, b).is_err());
    }

    #[test]
    fn unrelated_or_incomplete_inputs_never_count_as_a_comparison() {
        let start = Instant::now();
        for lost in [false, true] {
            let (a, b) = (input(start), input(start));
            for c in [&a, &b] {
                c.shared.push(
                    &mut Resampler::new(TARGET_RATE),
                    &[0.1; 320],
                    start,
                    Duration::ZERO,
                );
                c.shared.samples().close();
            }
            if lost {
                b.shared.samples().clock.lost = Duration::from_millis(15);
            } else {
                a.shared.samples().pcm[0] = 0.2;
            }
            assert!(finish_pair(a, b).is_err());
        }
    }
}
