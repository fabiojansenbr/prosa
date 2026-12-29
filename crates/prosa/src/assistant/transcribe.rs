//! Uma única fila limitada para o Whisper. A captura não espera pelas inferências.
use super::*;
use prosa_core::{config::SttConfig, stt, Error};
use prosa_local::window::{Excerpt, Window};

pub(super) enum Block {
    Audio { mic: bool, at: u64, pcm: Vec<f32> },
    MicOff,
}

/// Quem lê uma pista: a janela que corta trechos para o Whisper ou uma sessão do tinyasr.
pub(super) trait Reader {
    type Piece;
    /// `fast` e `preview` são a resposta de `captions` para este bloco.
    fn read(&mut self, pcm: &[f32], fast: bool, preview: bool) -> Vec<Self::Piece>;
    /// Fecha a pista e devolve o que faltava.
    fn close(&mut self) -> Vec<Self::Piece>;
}

impl Reader for Window {
    type Piece = Excerpt;

    fn read(&mut self, pcm: &[f32], fast: bool, preview: bool) -> Vec<Excerpt> {
        if fast {
            self.captions(pcm, preview)
        } else {
            self.push(pcm, preview)
        }
    }

    fn close(&mut self) -> Vec<Excerpt> {
        self.finish().into_iter().collect()
    }
}

/// O que uma pista ouviu, já em texto.
struct Heard {
    text: prosa_core::Result<String>,
    provisional: bool,
    at: u64,
    mic: bool,
    voice: Option<speaker::Features>,
    /// Vazio quando não há o que atualizar.
    device: String,
}

pub(super) fn work(
    app: &Arc<App>,
    cfg: &SttConfig,
    instant: Option<&str>,
    token: &Arc<AtomicBool>,
    rx: mpsc::Receiver<Block>,
) -> Result<(), String> {
    let (terms, voices, meeting) = {
        let s = lock(&app.assistant);
        (s.speech.hints(), s.view.record.voices, s.view.meeting)
    };
    let preview = std::cell::Cell::new(true);
    let captions = |at| {
        let status = lock(&app.assistant);
        // Não gaste tempo com prévias atrasadas enquanto há áudio por processar.
        let partial = preview.get()
            && status.view.phase == Phase::Listening
            && status.view.elapsed.saturating_sub(at) < 500;
        (status.fast_captions(), partial)
    };
    if let Some(lang) = instant {
        let models = instant::open(local::dir(), lang)?;
        // Só a pista do sistema guarda áudio: o microfone não entra no agrupamento de vozes.
        let tracks = [
            instant::Track::new(&models, lang, voices)?,
            instant::Track::new(&models, lang, false)?,
        ];
        let read = |caption: instant::Caption, now: u64, mic: bool| {
            let heard = Heard {
                voice: speaker::features(&caption.pcm),
                text: Ok(caption.text),
                provisional: caption.provisional,
                at: now.saturating_sub(caption.ago_ms),
                mic,
                device: String::new(),
            };
            publish(app, token, heard)
        };
        return run(rx.into_iter(), tracks, meeting, token, captions, read);
    }
    let read = |excerpt: Excerpt, now: u64, mic: bool| -> Result<(), String> {
        if token.load(Ordering::Acquire) {
            return Ok(());
        }
        let start = Instant::now();
        let text = recognize(cfg, &terms, &excerpt.pcm, token);
        let device = active_device(cfg);
        let voice = if voices && !mic && !excerpt.provisional && text.is_ok() {
            speaker::features(&excerpt.pcm)
        } else {
            None
        };
        preview.set(start.elapsed() < Duration::from_millis(1400));
        let heard = Heard {
            text,
            provisional: excerpt.provisional,
            at: now.saturating_sub(excerpt.ago_ms),
            mic,
            voice,
            device,
        };
        publish(app, token, heard)
    };
    drain(rx.into_iter(), meeting, token, captions, read)
}

/// Publica uma prévia ou uma linha. O Whisper e o tinyasr passam por aqui.
fn publish(app: &Arc<App>, token: &Arc<AtomicBool>, heard: Heard) -> Result<(), String> {
    let mut s = lock(&app.assistant);
    if !s.current(token)
        || token.load(Ordering::Acquire)
        || (heard.provisional && s.view.phase != Phase::Listening)
    {
        return Ok(());
    }
    if !heard.device.is_empty() && heard.device != s.content.device {
        s.content.device = heard.device;
        s.view.revision += 1;
    }
    s.clear_draft();
    let text = match heard.text {
        Ok(t) if !t.is_empty() => t,
        Ok(_) | Err(Error::NoSpeech) => return Ok(()),
        Err(e) => return Err(e.to_string()),
    };
    let (at, mic) = (heard.at, heard.mic);
    if heard.provisional {
        s.preview_caption(app, text, at);
        return Ok(());
    }
    let kind = if mic { "mic" } else { "system" };
    // O eco é tratado no áudio. Duas pessoas podem responder "sim" juntas.
    let question = if !mic && s.view.automatic && s.view.phase == Phase::Listening {
        question::detect(&text, at, &mut s.last_question)
    } else {
        None
    };
    if let Some(id) = heard.voice.and_then(|f| s.voices.assign(f)) {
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
}

fn drain(
    blocks: impl Iterator<Item = Block>,
    meeting: bool,
    token: &AtomicBool,
    captions: impl Fn(u64) -> (bool, bool),
    read: impl FnMut(Excerpt, u64, bool) -> Result<(), String>,
) -> Result<(), String> {
    let windows = [(); 2].map(|_| {
        if meeting {
            Window::for_meeting()
        } else {
            Window::default()
        }
    });
    run(blocks, windows, meeting, token, captions, read)
}

/// O laço das duas pistas, sistema e microfone, nesta ordem em `readers`.
fn run<R: Reader>(
    mut blocks: impl Iterator<Item = Block>,
    readers: [R; 2],
    meeting: bool,
    token: &AtomicBool,
    captions: impl Fn(u64) -> (bool, bool),
    mut read: impl FnMut(R::Piece, u64, bool) -> Result<(), String>,
) -> Result<(), String> {
    // Uma pista fechada sai da lista: nada mais é lido nem fechado nela.
    let mut readers = readers.map(Some);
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
            let pieces = readers[track].as_mut().map(|r| r.read(pcm, fast, partial));
            for piece in pieces.into_iter().flatten() {
                read(piece, at, mic)?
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
                // Concluir apenas este canal. Retomar abre outra fila e outra pista.
                std::mem::take(&mut echo).finish(&mut feed)?;
                muted = true;
                if let Some(mut reader) = readers[1].take() {
                    for piece in reader.close() {
                        read(piece, last[1], true)?;
                    }
                }
            }
            None => {
                echo.finish(&mut feed)?;
                break;
            }
        }
    }
    for (track, reader) in readers.iter_mut().enumerate() {
        for piece in reader.as_mut().map(|r| r.close()).into_iter().flatten() {
            read(piece, last[track], track == 1)?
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
    /// Legendas instantâneas: o texto ao vivo vem do tinyasr.
    instant: bool,
}
impl Speech {
    /// O idioma das legendas instantâneas, se a opção está marcada: o de "Idioma falado" ou
    /// [`instant::AUTO`]. `apply` não olha para a opção, e a releitura continua com o Whisper.
    pub(super) fn instant_language(
        &self,
        dir: &std::path::Path,
    ) -> Result<Option<&'static str>, String> {
        if !self.instant {
            return Ok(None);
        }
        instant::ready(dir, &self.language).map(Some)
    }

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

    /// Pista falsa: cada chamada devolve o próprio nome.
    struct Fake(&'static str);
    impl Reader for Fake {
        type Piece = String;
        fn read(&mut self, pcm: &[f32], _fast: bool, _preview: bool) -> Vec<String> {
            vec![format!("{} +{}", self.0, pcm.len())]
        }
        fn close(&mut self) -> Vec<String> {
            vec![format!("{} fim", self.0)]
        }
    }

    #[test]
    fn muting_closes_only_the_microphone_reader_and_the_end_closes_both() {
        // Pegaria: MicOff fechando também a pista do sistema, a pista do microfone fechada de novo
        // no fim da fila, bloco atrasado do microfone lido depois do fechamento e o fim da fila sem
        // fechar a pista do sistema.
        let audio = |mic, at| Block::Audio {
            mic,
            at,
            pcm: vec![0.1; 800],
        };
        for meeting in [false, true] {
            let blocks = [
                audio(true, 50),
                audio(false, 50),
                Block::MicOff,
                audio(true, 100),
                audio(false, 100),
            ];
            let mut heard = vec![];
            run(
                blocks.into_iter(),
                [Fake("sistema"), Fake("microfone")],
                meeting,
                &AtomicBool::new(false),
                |_| (false, true),
                |piece, at, mic| {
                    heard.push((piece, at, mic));
                    Ok(())
                },
            )
            .unwrap();
            let closed: Vec<_> = heard.iter().filter(|h| h.0.ends_with("fim")).collect();
            assert_eq!(
                closed,
                [
                    &("microfone fim".to_string(), 50, true),
                    &("sistema fim".to_string(), 100, false)
                ]
            );
            let mic_end = heard.iter().position(|h| h.0 == "microfone fim").unwrap();
            assert!(heard[mic_end + 1..].iter().all(|h| !h.2), "{heard:?}");
            if !meeting {
                let lines: Vec<_> = heard.iter().map(|h| h.0.as_str()).collect();
                assert_eq!(
                    lines,
                    [
                        "microfone +800",
                        "sistema +800",
                        "microfone fim",
                        "sistema +800",
                        "sistema fim"
                    ]
                );
            }
        }
    }

    #[test]
    fn the_end_of_the_queue_closes_a_microphone_reader_that_was_never_muted() {
        // Pegaria: o laço final pulando a pista do microfone quando não houve MicOff, ou
        // fechando uma pista com o horário da outra.
        let audio = |mic, at| Block::Audio {
            mic,
            at,
            pcm: vec![0.1; 800],
        };
        for meeting in [false, true] {
            let blocks = [
                audio(false, 50),
                audio(true, 50),
                audio(true, 100),
                audio(false, 150),
            ];
            let mut heard = vec![];
            run(
                blocks.into_iter(),
                [Fake("sistema"), Fake("microfone")],
                meeting,
                &AtomicBool::new(false),
                |_| (false, true),
                |piece, at, mic| {
                    heard.push((piece, at, mic));
                    Ok(())
                },
            )
            .unwrap();
            let closed: Vec<_> = heard.iter().filter(|h| h.0.ends_with("fim")).collect();
            assert_eq!(
                closed,
                [
                    &("sistema fim".to_string(), 150, false),
                    &("microfone fim".to_string(), 100, true)
                ],
                "reunião: {meeting}"
            );
        }
    }

    #[test]
    fn instant_captions_are_checked_only_when_asked() {
        // Pegaria: exigir o modelo ou recusar o idioma de quem não marcou a opção.
        let tmp = tempfile::tempdir().unwrap();
        let read = |json: &str| serde_json::from_str::<Speech>(json).unwrap();
        let old = read(r#"{"model":"","device":"auto","language":"fr","terms":"Prosa"}"#);
        assert!(!old.instant);
        assert_eq!(old.hints(), ["Prosa"]);
        assert_eq!(old.instant_language(tmp.path()), Ok(None));
        let off = read(r#"{"language":"fr","instant":false}"#);
        assert_eq!(off.instant_language(tmp.path()), Ok(None));
        let on = read(r#"{"language":"","instant":true}"#);
        assert_eq!(
            on.instant_language(tmp.path()),
            Err("Baixe o modelo das legendas instantâneas nas opções avançadas.".into())
        );
        // Com os três arquivos: vazio é Automático, a região cai e idioma fora do pacote é recusado.
        for file in &instant::FILES {
            let created = std::fs::File::create(tmp.path().join(file.file)).unwrap();
            created.set_len(file.size).unwrap();
        }
        let started = |language: &str| {
            let speech = read(&format!(r#"{{"language":"{language}","instant":true}}"#));
            let lang = speech.instant_language(tmp.path())?;
            Ok::<_, String>(lang.map(instant::description))
        };
        assert_eq!(started(""), Ok(Some("tinyasr · auto".into())));
        assert_eq!(started("pt-BR"), Ok(Some("tinyasr · pt".into())));
        assert_eq!(
            started("fr"),
            Err("As legendas instantâneas funcionam em português, inglês, espanhol e italiano. Escolha um deles em Idioma falado.".into())
        );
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
