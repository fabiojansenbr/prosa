//! Uma única fila limitada para o Whisper. A captura não espera pelas inferências.
use super::*;
use prosa_core::{config::SttConfig, stt, Error};
use prosa_local::window::{Excerpt, Window};

pub(super) struct Block {
    pub at: u64,
    pub pcm: Vec<f32>,
}

pub(super) fn work(
    app: &Arc<App>,
    cfg: &SttConfig,
    token: &Arc<AtomicBool>,
    rx: mpsc::Receiver<Block>,
) -> Result<(), String> {
    let mut window = Window::default();
    let mut last = 0;
    let preview = std::cell::Cell::new(true);
    let read = |excerpt: Excerpt, now: u64| -> Result<(), String> {
        if token.load(Ordering::Acquire) {
            return Ok(());
        }
        let start = Instant::now();
        let request = stt::Request {
            wav: &audio::encode_wav(&excerpt.pcm),
            languages: &cfg.languages,
            hints: &[],
        };
        let result = stt::transcribe(cfg, None, &request, token);
        preview.set(start.elapsed() < Duration::from_millis(1400));
        let mut s = lock(&app.assistant);
        if !s.current(token) || token.load(Ordering::Acquire) {
            return Ok(());
        }
        s.view.partial.clear();
        let text = match result {
            Ok(t) if !t.is_empty() => t,
            Ok(_) | Err(Error::NoSpeech) => return Ok(()),
            Err(e) => return Err(e.to_string()),
        };
        if excerpt.provisional {
            s.view.partial = text;
            return Ok(());
        }
        let at = now.saturating_sub(excerpt.ago_ms);
        s.content.lines.push(notes::Line {
            at,
            text,
            kind: "system",
        });
        s.view.revision += 1;
        drop(s);
        notes::update(app, false);
        Ok(())
    };
    while let Ok(block) = rx.recv() {
        if token.load(Ordering::Acquire) {
            return Ok(());
        }
        last = block.at;
        for excerpt in window.push(&block.pcm, preview.get()) {
            read(excerpt, last)?
        }
    }
    if let Some(excerpt) = window.finish() {
        read(excerpt, last)?
    }
    Ok(())
}
