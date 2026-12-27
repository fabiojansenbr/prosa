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
    // Ao traduzir, um idioma fixo do ditado não deve forçar a fala estrangeira
    // para o idioma do usuário. A preferência original não é alterada.
    let mut detect = cfg.clone();
    detect.languages.clear();
    let mut windows = [Window::default(), Window::default()];
    let mut last = [0; 2];
    let preview = std::cell::Cell::new(true);
    let read = |excerpt: Excerpt, now: u64, mic: bool| -> Result<(), String> {
        if token.load(Ordering::Acquire) {
            return Ok(());
        }
        let start = Instant::now();
        let cfg = if lock(&app.assistant).view.target.is_empty() {
            cfg
        } else {
            &detect
        };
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
        s.content.lines.push(notes::Line { at, text, kind });
        s.view.revision += 1;
        translate::enqueue(app, &mut s);
        drop(s);
        if let Some(q) = question {
            let _ = answer::suggest(app, q);
        }
        notes::update(app, false);
        Ok(())
    };
    while let Ok(block) = rx.recv() {
        if token.load(Ordering::Acquire) {
            return Ok(());
        }
        let track = usize::from(block.mic);
        last[track] = block.at;
        for excerpt in windows[track].push(&block.pcm, preview.get()) {
            read(excerpt, block.at, block.mic)?
        }
    }
    for (track, window) in windows.iter().enumerate() {
        if let Some(excerpt) = window.finish() {
            read(excerpt, last[track], track == 1)?
        }
    }
    Ok(())
}
