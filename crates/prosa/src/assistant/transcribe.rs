//! Uma única fila limitada para o Whisper. A captura não espera pelas inferências.
use super::*;
use prosa_core::{config::SttConfig, stt, Error};
use prosa_local::window::{Excerpt, Window};

pub(super) struct Block {
    pub mic: bool,
    pub at: u64,
    pub pcm: Vec<f32>,
}

pub(super) fn work(
    app: &Arc<App>,
    cfg: &SttConfig,
    token: &Arc<AtomicBool>,
    rx: mpsc::Receiver<Block>,
) -> Result<(), String> {
    // A reunião pode estar em outro idioma mesmo sem tradução ao vivo.
    let mut detect = cfg.clone();
    detect.languages.clear();
    let voices = lock(&app.assistant).view.record.voices;
    let mut windows = [Window::default(), Window::default()];
    let mut last = [0; 2];
    let preview = std::cell::Cell::new(true);
    let read = |excerpt: Excerpt, now: u64, mic: bool| -> Result<(), String> {
        if token.load(Ordering::Acquire) {
            return Ok(());
        }
        let start = Instant::now();
        let cfg = &detect;
        let request = stt::Request {
            wav: &audio::encode_wav(&excerpt.pcm),
            languages: &cfg.languages,
            hints: &[],
        };
        let result = stt::transcribe(cfg, None, &request, token);
        let fingerprint = if voices && !mic && !excerpt.provisional && result.is_ok() {
            speaker::features(&excerpt.pcm)
        } else {
            None
        };
        preview.set(start.elapsed() < Duration::from_millis(1400));
        let mut s = lock(&app.assistant);
        if !s.current(token) || token.load(Ordering::Acquire) {
            return Ok(());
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
        if s.content.lines.iter().rev().take(4).any(|l| {
            l.kind != kind && l.at.abs_diff(at) < 1600 && l.text.eq_ignore_ascii_case(&text)
        }) {
            return Ok(());
        }
        let question = (!mic
            && s.view.automatic
            && s.view.phase == Phase::Listening
            && answer::question(&text, at, &mut s.last_question))
        .then(|| text.clone());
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
        translate::enqueue(app, &mut s);
        drop(s);
        if let Some(q) = question {
            let _ = answer::suggest(app, q);
        }
        Ok(())
    };
    let mut tape = lock(&app.assistant)
        .view
        .record
        .audio
        .then(library::Tape::default);
    while let Ok(block) = rx.recv() {
        if token.load(Ordering::Acquire) {
            return Ok(());
        }
        if let Some(tape) = &mut tape {
            tape.push(app, block.mic, block.at, &block.pcm);
        }
        let track = usize::from(block.mic);
        last[track] = block.at;
        let fast = lock(&app.assistant).fast_captions();
        let excerpts = if fast {
            windows[track].captions(&block.pcm, preview.get())
        } else {
            windows[track].push(&block.pcm, preview.get())
        };
        for excerpt in excerpts {
            read(excerpt, block.at, block.mic)?
        }
    }
    if let Some(tape) = &mut tape {
        tape.write(app, false);
        tape.write(app, true);
    }
    for (track, window) in windows.iter().enumerate() {
        if let Some(excerpt) = window.finish() {
            read(excerpt, last[track], track == 1)?
        }
    }
    Ok(())
}
