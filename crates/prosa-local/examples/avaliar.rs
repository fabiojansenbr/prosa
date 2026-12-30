//! Avalia WAVs inteiros em português (CPU por padrão), um ditado independente por arquivo.
//!
//!     cargo run --release -p prosa-local --example avaliar -- MODELO.bin [--backend cpu|metal|vulkan|cuda] [--repetir] [--palavras 'Sara,Sarah'] AUDIO.wav ...
//!
//! Uma linha JSON por arquivo, na ordem recebida. O tempo em ms inclui apenas a
//! transcrição com o motor aquecido. Silêncio dá texto vazio. Erros encerram o lote.
use prosa_local::{devices, Backend, DeviceChoice, Dictation, Engine, Error, Options};
use std::{env, fs, sync::atomic::AtomicBool, time::Instant};

const USAGE: &str = "uso: avaliar MODELO.bin [--backend cpu|metal|vulkan|cuda] [--repetir] [--palavras 'Sara,Sarah'] AUDIO.wav ...";

fn number(bytes: &[u8], at: usize) -> Option<usize> {
    Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?) as usize)
}

/// Aceita metadados do ffmpeg sem interpretar cabeçalhos ou padding como áudio.
fn pcm(wav: &[u8]) -> Option<Vec<f32>> {
    if wav.get(..4)? != b"RIFF" || wav.get(8..12)? != b"WAVE" || number(wav, 4)? != wav.len() - 8 {
        return None;
    }
    let mut chunks = &wav[12..];
    let mut format = false;
    let mut data = None;
    while !chunks.is_empty() {
        let size = number(chunks, 4)?;
        let body = chunks.get(8..8usize.checked_add(size)?)?;
        match &chunks[..4] {
            b"fmt " => {
                let field =
                    |at: usize| Some(u16::from_le_bytes(body.get(at..at + 2)?.try_into().ok()?));
                if format
                    || field(0)? != 1
                    || field(2)? != 1
                    || number(body, 4)? != 16_000
                    || number(body, 8)? != 32_000
                    || field(12)? != 2
                    || field(14)? != 16
                {
                    return None;
                }
                format = true;
            }
            b"data" => {
                if !format || data.is_some() || size == 0 || !size.is_multiple_of(2) {
                    return None;
                }
                data = Some(body);
            }
            _ => {}
        }
        chunks = chunks.get(8 + size + size % 2..)?;
    }
    Some(
        data?
            .as_chunks::<2>()
            .0
            .iter()
            .map(|&v| f32::from(i16::from_le_bytes(v)) / 32_768.0)
            .collect(),
    )
}

fn text(result: prosa_local::Result<String>) -> prosa_local::Result<String> {
    match result {
        Err(Error::NoSpeech) => Ok(String::new()),
        other => other,
    }
}

/// Não aceitar um resultado em CPU como evidência de uma placa de vídeo.
fn backend(name: &str) -> Result<Backend, &'static str> {
    match name {
        "cpu" => Ok(Backend::Cpu),
        "metal" => Ok(Backend::Metal),
        "vulkan" => Ok(Backend::Vulkan),
        "cuda" => Ok(Backend::Cuda),
        _ => Err(USAGE),
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = env::args().skip(1).peekable();
    let model = args.next().ok_or(USAGE)?;
    let expected = if args.next_if(|s| s == "--backend").is_some() {
        backend(&args.next().ok_or(USAGE)?)?
    } else {
        Backend::Cpu
    };
    let replay = args.next_if(|s| s == "--repetir").is_some();
    let mut words = vec![];
    if args.next_if(|s| s == "--palavras").is_some() {
        let hints = args.next().ok_or(USAGE)?;
        words = hints
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(String::from)
            .collect();
    }
    let files: Vec<_> = args.collect();
    if files.is_empty() || files.iter().any(|s| s.starts_with("--")) {
        return Err(USAGE.into());
    }
    let options = Options {
        device: if expected == Backend::Cpu {
            DeviceChoice::Cpu
        } else {
            let chosen = devices()
                .into_iter()
                .find(|d| d.backend == expected)
                .ok_or_else(|| format!("Dispositivo {expected:?} indisponível"))?;
            DeviceChoice::Id(chosen.id)
        },
        ..Options::default()
    };
    let engine = Engine::load(model.as_ref(), options)?;
    engine.warm_up()?;
    let device = engine.device();
    if device.backend != expected || engine.is_fallback() {
        return Err(format!("Esperado {expected:?}, obtido {}", device.id).into());
    }
    eprintln!("Dispositivo em uso {}", device.id);
    let dictation = Dictation {
        languages: vec!["pt".into()],
        words,
    };
    for path in files {
        let wav = fs::read(&path).map_err(|e| format!("{path}: {e}"))?;
        let audio = pcm(&wav)
            .ok_or_else(|| format!("{path}: esperado WAV PCM mono de 16 kHz e 16 bits"))?;
        let start = Instant::now();
        let stop = AtomicBool::new(false);
        let result = if replay {
            engine.retranscribe(&audio, &dictation, &stop)
        } else {
            engine.transcribe(&audio, &dictation, &stop)
        };
        let ms = start.elapsed().as_secs_f64() * 1e3;
        let transcript = text(result).map_err(|e| format!("{path}: {e}"))?;
        if engine.is_fallback() || engine.device().id != device.id {
            return Err(format!("{path}: o dispositivo mudou durante a avaliação").into());
        }
        println!(
            "{}",
            serde_json::json!({"arquivo": path, "texto": transcript, "ms": ms})
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_explicit_backends_are_accepted() {
        for (name, device) in [
            ("cpu", Backend::Cpu),
            ("metal", Backend::Metal),
            ("vulkan", Backend::Vulkan),
            ("cuda", Backend::Cuda),
        ] {
            assert_eq!(backend(name), Ok(device));
        }
        for name in ["", "auto", "--palavras", "GPU"] {
            assert!(backend(name).is_err());
        }
    }

    fn wav() -> Vec<u8> {
        let mut wav = include_bytes!("../tests/audio/fala1.wav")[..36].to_vec();
        wav.extend_from_slice(b"JUNK\x01\0\0\0A\0data\x04\0\0\0\0\x80\0\x40");
        let size = (wav.len() - 8) as u32;
        wav[4..8].copy_from_slice(&size.to_le_bytes());
        wav
    }

    #[test]
    fn reads_only_samples_even_with_odd_metadata() {
        assert_eq!(pcm(&wav()).unwrap(), [-1.0, 0.5]);
    }

    #[test]
    fn rejects_truncation_and_wrong_format() {
        let wav = wav();
        for len in 0..wav.len() {
            assert!(pcm(&wav[..len]).is_none());
        }
        for offset in [0, 4, 8, 12, 16, 20, 22, 24, 28, 32, 34, 40, 46, 50] {
            let mut bad = wav.clone();
            bad[offset] ^= 1;
            assert!(pcm(&bad).is_none(), "offset {offset}");
        }
    }

    #[test]
    fn only_no_speech_becomes_empty_text() {
        assert_eq!(text(Err(Error::NoSpeech)), Ok(String::new()));
        assert_eq!(text(Ok("fala".into())), Ok("fala".into()));
        assert_eq!(text(Err(Error::Cancelled)), Err(Error::Cancelled));
        assert_eq!(text(Err(Error::Internal)), Err(Error::Internal));
    }
}
