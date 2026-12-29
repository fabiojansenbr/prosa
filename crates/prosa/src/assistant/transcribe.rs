//! Uma única fila limitada para o Whisper. A captura não espera pelas inferências.
use super::*;
use prosa_core::{config::SttConfig, stt, Error};
use prosa_local::window::{Excerpt, Window};

pub(super) enum Block {
    Audio { mic: bool, at: u64, pcm: Vec<f32> },
    MicOff,
}

pub(super) fn work(
    app: &Arc<App>,
    cfg: &SttConfig,
    token: &Arc<AtomicBool>,
    rx: mpsc::Receiver<Block>,
) -> Result<(), String> {
    let (terms, voices, meeting) = {
        let s = lock(&app.assistant);
        (s.speech.hints(), s.view.record.voices, s.view.meeting)
    };
    let preview = std::cell::Cell::new(true);
    let read = |excerpt: Excerpt, now: u64, mic: bool| -> Result<(), String> {
        if token.load(Ordering::Acquire) {
            return Ok(());
        }
        let start = Instant::now();
        let result = recognize(cfg, &terms, &excerpt.pcm, token);
        let device = active_device(cfg);
        let fingerprint = if voices && !mic && !excerpt.provisional && result.is_ok() {
            speaker::features(&excerpt.pcm)
        } else {
            None
        };
        preview.set(start.elapsed() < Duration::from_millis(1400));
        let mut s = lock(&app.assistant);
        if !s.current(token)
            || token.load(Ordering::Acquire)
            || (excerpt.provisional && s.view.phase != Phase::Listening)
        {
            return Ok(());
        }
        if !device.is_empty() && device != s.content.device {
            s.content.device = device;
            s.view.revision += 1;
        }
        s.clear_draft();
        let text = match result {
            Ok(t) if !t.is_empty() => t,
            Ok(_) | Err(Error::NoSpeech) => return Ok(()),
            Err(e) => return Err(e.to_string()),
        };
        if excerpt.provisional {
            s.preview_caption(app, text, now.saturating_sub(excerpt.ago_ms));
            return Ok(());
        }
        let at = now.saturating_sub(excerpt.ago_ms);
        let kind = if mic { "mic" } else { "system" };
        // O eco é tratado no áudio. Duas pessoas podem responder "sim" juntas.
        let question = if !mic && s.view.automatic && s.view.phase == Phase::Listening {
            question::detect(&text, at, &mut s.last_question)
        } else {
            None
        };
        if let Some(id) = fingerprint.and_then(|f| s.voices.assign(f)) {
            let line = s.content.lines.len();
            s.content.speakers.insert(line, id);
        }
        s.content.lines.push(notes::Line {
            at,
            text,
            kind: kind.into(),
        });
        s.changed();
        if s.view.phase != Phase::Pausing {
            translate::enqueue(app, &mut s);
        }
        drop(s);
        if let Some(q) = question {
            let _ = answer::suggest(app, q);
        }
        Ok(())
    };
    let captions = |at| {
        let status = lock(&app.assistant);
        // Não gaste tempo com prévias atrasadas enquanto há áudio por processar.
        let partial = preview.get()
            && status.view.phase == Phase::Listening
            && status.view.elapsed.saturating_sub(at) < 500;
        (status.fast_captions(), partial)
    };
    drain(rx.into_iter(), meeting, token, captions, read)
}

fn drain(
    mut blocks: impl Iterator<Item = Block>,
    meeting: bool,
    token: &AtomicBool,
    captions: impl Fn(u64) -> (bool, bool),
    mut read: impl FnMut(Excerpt, u64, bool) -> Result<(), String>,
) -> Result<(), String> {
    let mut windows = [(); 2].map(|_| {
        if meeting {
            Window::for_meeting()
        } else {
            Window::default()
        }
    });
    let mut last = [0; 2];
    let mut echo = echo::Echo::default();
    let mut muted = false;
    loop {
        let block = blocks.next();
        if token.load(Ordering::Acquire) {
            return Ok(());
        }
        let mut feed = |mic: bool, at: u64, pcm: &[f32]| {
            let track = usize::from(mic);
            last[track] = at;
            let (fast, partial) = captions(at);
            let excerpts = if fast {
                windows[track].captions(pcm, partial)
            } else {
                windows[track].push(pcm, partial)
            };
            for excerpt in excerpts {
                read(excerpt, at, mic)?
            }
            Ok(())
        };
        match block {
            Some(Block::Audio { mic, at, pcm }) => {
                if mic && muted {
                    continue;
                }
                if meeting && !muted {
                    echo.push(mic, at, &pcm, &mut feed)?;
                } else {
                    feed(mic, at, &pcm)?;
                }
            }
            Some(Block::MicOff) => {
                // O último bloco aceito pode estar esperando a referência do sistema.
                // Concluir apenas este canal. Retomar abre outra fila e outra janela.
                std::mem::take(&mut echo).finish(&mut feed)?;
                muted = true;
                if let Some(excerpt) = std::mem::take(&mut windows[1]).finish() {
                    read(excerpt, last[1], true)?;
                }
            }
            None => {
                echo.finish(&mut feed)?;
                break;
            }
        }
    }
    for (track, window) in windows.iter().enumerate() {
        if let Some(excerpt) = window.finish() {
            read(excerpt, last[track], track == 1)?
        }
    }
    Ok(())
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Speech {
    model: String,
    device: String,
    language: String,
    terms: String,
}
impl Speech {
    pub(super) fn apply(&self, cfg: &mut SttConfig) -> Result<(), String> {
        if cfg.kind != SttKind::Local
            || (!self.language.is_empty() && !translate::valid(&self.language))
        {
            return Err(t!("Escolha e instale um modelo local do Whisper em Modelos.").into());
        }
        // Nunca deixe a busca automática do ditado substituir um modelo pedido explicitamente.
        if !self.model.is_empty() {
            let model = prosa_local::model::by_id(&self.model)
                .filter(|m| m.installed(local::dir()))
                .ok_or_else(|| t!("Escolha e instale um modelo local do Whisper em Modelos."))?;
            cfg.local_model_path.clear();
            cfg.model = model.id.into();
        }
        if !self.device.is_empty() {
            if self.device != "auto"
                && self.device != "cpu"
                && !local::devices().iter().any(|d| d.id == self.device)
            {
                return Err(t!(
                    "Dispositivo indisponível. Escolha Automático ou outro dispositivo."
                )
                .into());
            }
            cfg.local_device = self.device.clone();
        }
        cfg.languages.clear();
        if !self.language.is_empty() {
            cfg.languages.push(self.language.clone())
        }
        Ok(())
    }

    fn hints(&self) -> Vec<String> {
        self.terms
            .split([',', ';', '\n'])
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .take(32)
            .map(|s| s.chars().take(64).collect())
            .collect()
    }
}

pub(super) fn description(cfg: &SttConfig) -> String {
    let name = local::chosen(cfg).map_or("Whisper", |m| m.id);
    format!(
        "{} · {}",
        name,
        cfg.languages.first().map_or("auto", String::as_str)
    )
}

fn active_device(cfg: &SttConfig) -> String {
    local::refresh();
    let state = local::state();
    if local::serves(&state, cfg) {
        state.device.unwrap_or_default()
    } else {
        String::new()
    }
}

fn recognize(
    cfg: &SttConfig,
    terms: &[String],
    pcm: &[f32],
    token: &AtomicBool,
) -> prosa_core::Result<String> {
    let request = stt::Request {
        wav: &audio::encode_wav(pcm),
        languages: &cfg.languages,
        hints: terms,
    };
    stt::transcribe(cfg, None, &request, token)
}

pub(super) fn refine(app: &Arc<App>, s: &mut Session, speech: Speech) -> Result<(), String> {
    if !s.view.record.audio || s.content.writing || s.view.translating || s.content.card.pending {
        return Err(t!("Assistente indisponível.").into());
    }
    let (mut cfg, reservation) = app.speech_config();
    speech.apply(&mut cfg.stt)?;
    s.flush_record()?;
    let original = s.view.record.clone();
    let mut copy = notes::Content {
        recognition: description(&cfg.stt),
        notes: s.content.notes.clone(),
        lines: s
            .content
            .lines
            .iter()
            .filter(|l| l.kind == "pause")
            .cloned()
            .collect(),
        ..Default::default()
    };
    let terms = speech.hints();
    let token = Arc::new(AtomicBool::new(false));
    s.cancel = token.clone();
    s.view.phase = Phase::Refining;
    s.view.refined_ms = 0;
    s.view.error.clear();
    let app = app.clone();
    thread::spawn(move || {
        let result = review_audio(
            original.id,
            &mut copy,
            &token,
            |pcm| recognize(&cfg.stt, &terms, pcm, &token),
            |at| {
                let mut state = lock(&app.assistant);
                if state.current(&token) {
                    state.view.refined_ms = at
                }
            },
        );
        copy.device = active_device(&cfg.stt);
        drop(reservation);
        app.open_local();
        let mut s = lock(&app.assistant);
        if !s.current(&token) {
            return;
        }
        s.view.phase = Phase::Review;
        s.cancel = Arc::default();
        if token.load(Ordering::Acquire) {
            return;
        }
        match result.and_then(|()| library::save_copy(&original, &copy)) {
            Ok((meta, writer)) => {
                s.reset_translation();
                s.view.target.clear();
                s.view.translation_error.clear();
                s.view.record = meta;
                s.writer = Some(writer);
                s.content = copy;
                s.view.revision += 1;
            }
            Err(e) => s.view.error = e,
        }
    });
    Ok(())
}

fn review_audio(
    id: i64,
    copy: &mut notes::Content,
    token: &AtomicBool,
    mut read: impl FnMut(&[f32]) -> prosa_core::Result<String>,
    mut progress: impl FnMut(u64),
) -> Result<(), String> {
    let mut windows = [Window::for_review(), Window::for_review()];
    let mut last = [0u64; 2];
    let pauses: Vec<_> = copy.lines.iter().map(|l| l.at).collect();
    let mut commit = |part: Excerpt, end: u64, track: usize| -> Result<(), String> {
        if token.load(Ordering::Acquire) {
            return Err(String::new());
        }
        let text = match read(&part.pcm) {
            Ok(text) if !text.trim().is_empty() => text,
            Ok(_) | Err(Error::NoSpeech) => return Ok(()),
            Err(e) => return Err(e.to_string()),
        };
        copy.lines.push(notes::Line {
            at: end.saturating_sub(part.ago_ms),
            kind: if track == 1 { "mic" } else { "system" }.into(),
            text,
        });
        Ok(())
    };
    let mut feed = |mic: bool, at: u64, pcm: &[f32]| {
        let track = usize::from(mic);
        let previous = last[track];
        let window = &mut windows[track];
        if previous > 0
            && (at.saturating_sub(previous) > 2000
                || pauses.iter().any(|p| *p >= previous && *p < at))
        {
            if let Some(part) = window.finish() {
                commit(part, previous, track)?
            }
            *window = Window::for_review();
        }
        last[track] = at;
        // Os blocos no banco têm cerca de um segundo. Passe 20 ms por vez para
        // preservar a distância entre o início da fala e o relógio da captura.
        for (i, frame) in pcm.chunks(320).enumerate() {
            let remaining = pcm.len().saturating_sub((i + 1) * 320);
            for part in window.push(frame, false) {
                commit(part, at.saturating_sub((remaining / 16) as u64), track)?;
            }
        }
        Ok(())
    };
    let mut echo = echo::Echo::default();
    let mut previous_at = 0;
    library::each_block(id, |mic, at, pcm| {
        if token.load(Ordering::Acquire) {
            return Err(String::new());
        }
        if pauses.iter().any(|p| *p >= previous_at && *p < at) {
            echo.finish(&mut feed)?;
            echo = echo::Echo::default();
        }
        previous_at = at;
        echo.push(mic, at, pcm, &mut feed)?;
        progress(at);
        Ok(())
    })?;
    echo.finish(&mut feed)?;
    for (i, window) in windows.iter().enumerate() {
        if let Some(part) = window.finish() {
            commit(part, last[i], i)?
        }
    }
    if copy.lines.len() == pauses.len() {
        return Err(t!("Não foi possível reconhecer falas no áudio salvo.").into());
    }
    copy.lines.sort_by_key(|l| l.at);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn muting_commits_the_last_reply_while_system_audio_continues() {
        let mic_done = std::cell::Cell::new(false);
        let mut clips = vec![];
        // Desligar o microfone após 250 ms de fala, sem pausar a reunião.
        let blocks = (1..=5)
            .map(|i| Block::Audio {
                mic: true,
                at: i * 50,
                pcm: vec![0.125; 800],
            })
            .chain([Block::MicOff])
            .chain((6..=10).map(|i| {
                assert!(
                    mic_done.get(),
                    "a resposta ficou pendente até o fim da escuta"
                );
                Block::Audio {
                    mic: false,
                    at: i * 50,
                    pcm: vec![0.2; 800],
                }
            }));
        drain(
            blocks,
            true,
            &AtomicBool::new(false),
            |_| (false, false),
            |part, at, mic| {
                assert!(!part.provisional);
                if mic {
                    mic_done.set(true);
                }
                clips.push((mic, at, part.pcm.len()));
                Ok(())
            },
        )
        .unwrap();
        assert_eq!(clips, [(true, 250, 4000), (false, 500, 4000)]);
    }

    #[test]
    fn muting_does_not_split_the_output_or_accept_late_microphone_blocks() {
        let audio = |mic, at| Block::Audio {
            mic,
            at,
            pcm: vec![if mic { 0.125 } else { 0.2 }; 800],
        };
        let blocks = (1..=5)
            .flat_map(|i| [audio(false, i * 50), audio(true, i * 50)])
            .chain([Block::MicOff])
            .chain((6..=10).flat_map(|i| [audio(true, i * 50), audio(false, i * 50)]));
        let mut clips = vec![];
        drain(
            blocks,
            true,
            &AtomicBool::new(false),
            |_| (false, false),
            |part, at, mic| {
                clips.push((mic, at, part.pcm.len()));
                Ok(())
            },
        )
        .unwrap();
        assert_eq!(clips, [(true, 250, 4000), (false, 500, 8000)]);
    }

    #[test]
    fn late_output_before_mute_cleans_the_tail_without_splitting_the_call() {
        let speech = |wav: &[u8]| {
            wav[44..]
                .as_chunks::<2>()
                .0
                .iter()
                .map(|b| i16::from_le_bytes(*b) as f32 / 32768.)
                .collect::<Vec<_>>()
        };
        let reply =
            &speech(include_bytes!("../../../prosa-local/tests/audio/fala1.wav"))[20000..24000];
        let output =
            &speech(include_bytes!("../../../prosa-local/tests/audio/fala3.wav"))[20000..28000];
        let mut blocks = Vec::new();
        for (i, pcm) in reply.as_chunks::<800>().0.iter().enumerate() {
            let at = (i as u64 + 1) * 50;
            blocks.push(Block::Audio {
                mic: true,
                at,
                pcm: pcm.to_vec(),
            });
            blocks.push(Block::Audio {
                mic: false,
                at,
                pcm: output[i * 800..(i + 1) * 800].to_vec(),
            });
        }
        // Após a resposta de 250 ms, o último bloco contém apenas eco com
        // atraso de 5 ms. A referência da saída chega 50 ms depois do microfone.
        blocks.push(Block::Audio {
            mic: true,
            at: 300,
            pcm: output[3920..4720].iter().map(|x| 0.5 * x).collect(),
        });
        for (i, pcm) in output[4000..].as_chunks::<800>().0.iter().enumerate() {
            blocks.push(Block::Audio {
                mic: false,
                at: 350 + i as u64 * 50,
                pcm: pcm.to_vec(),
            });
            if i == 0 {
                blocks.push(Block::MicOff);
            }
        }
        let mut clips = vec![];
        drain(
            blocks.into_iter(),
            true,
            &AtomicBool::new(false),
            |_| (false, false),
            |part, at, mic| {
                clips.push((mic, at, part.pcm));
                Ok(())
            },
        )
        .unwrap();
        assert_eq!(clips.len(), 2);
        let (mic, at, pcm) = &clips[0];
        assert!(*mic && *at == 300 && pcm.len() == 4800);
        assert_eq!(&pcm[..4000], reply);
        assert!(pcm[4000..].iter().all(|v| v.abs() < 0.001));
        let (mic, at, pcm) = &clips[1];
        assert!(!mic && *at == 550);
        assert_eq!(pcm, output);
    }

    #[test]
    fn discard_wins_over_a_queued_microphone_close() {
        let token = AtomicBool::new(false);
        let blocks = (1..=5)
            .map(|i| Block::Audio {
                mic: true,
                at: i * 50,
                pcm: vec![0.125; 800],
            })
            .chain(std::iter::once_with(|| {
                token.store(true, Ordering::Release);
                Block::MicOff
            }));
        drain(
            blocks,
            true,
            &token,
            |_| (false, false),
            |_, _, _| panic!("o descarte não deve confirmar a fala"),
        )
        .unwrap();
    }

    #[test]
    fn pause_finishes_an_open_reply_but_discard_drops_it() {
        for discard in [false, true] {
            let mut s = Session::default();
            s.view.phase = Phase::Listening;
            s.view.elapsed = 250;
            let token = s.cancel.clone();
            let blocks = (1..=5)
                .map(|i| Block::Audio {
                    mic: true,
                    at: i * 50,
                    pcm: vec![0.125; 800],
                })
                .chain(std::iter::from_fn(|| {
                    // A janela já abriu e o último bloco ainda aguarda a saída.
                    if discard {
                        s.cancel();
                    } else {
                        s.pause();
                    }
                    None
                }));
            let mut clips = vec![];
            drain(
                blocks,
                true,
                &token,
                |_| (false, false),
                |part, at, mic| {
                    assert!(mic && !part.provisional);
                    clips.push((at, part.pcm.len()));
                    Ok(())
                },
            )
            .unwrap();
            if discard {
                assert!(clips.is_empty());
            } else {
                assert_eq!(clips, [(250, 4000)]);
            }
        }
    }

    #[test]
    fn language_and_hints_are_session_local() {
        let original = SttConfig {
            kind: SttKind::Local,
            languages: vec!["pt".into()],
            ..Default::default()
        };
        let mut cfg = original.clone();
        let mut speech = Speech {
            device: "auto".into(),
            language: "en-US".into(),
            terms: "  Prosa, , TLS; WebRTC\nJavaScript".into(),
            ..Default::default()
        };
        speech.apply(&mut cfg).unwrap();
        assert_eq!(cfg.languages, ["en-US"]);
        assert_eq!(cfg.local_device, "auto");
        assert_eq!(speech.hints(), ["Prosa", "TLS", "WebRTC", "JavaScript"]);
        speech.language.clear();
        speech.apply(&mut cfg).unwrap();
        assert!(cfg.languages.is_empty());
        assert_eq!(original.languages, ["pt"]);
        speech.model = "unknown".into();
        assert!(speech.apply(&mut cfg).is_err());
    }
}
