//! Transcrição de fala: provedores de nuvem, servidor próprio e whisper.cpp local.
use crate::{
    config::{SttConfig, SttKind},
    llm::find_program,
    text::clean,
    Error, Result,
};
use base64::{engine::general_purpose::STANDARD as BASE64, Engine};
use serde_json::{json, Value};
use std::{
    borrow::Cow,
    ffi::{OsStr, OsString},
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, OnceLock,
    },
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use url::{Host, Url};

const LOCAL_SERVER: &str = "http://127.0.0.1:8080";
const POLL: Duration = Duration::from_millis(40);
/// Mais termos que isso encarece ou atrasa a chamada em alguns provedores.
const MAX_HINTS: usize = 100;
/// OpenAI, Groq e OpenRouter recusam envios acima de 25 MB (13 min de WAV).
const MAX_UPLOAD: usize = 24_000_000;
const WAV_HEADER: usize = 44;
const BYTES_PER_SEC: usize = 32_000;

/// Áudio em WAV PCM de 16 bits, mono, 16 kHz (`audio::encode_wav`).
#[derive(Debug, Clone, Copy)]
pub struct Request<'a> {
    pub wav: &'a [u8],
    /// Nomes e termos do dicionário, os mais importantes primeiro.
    pub hints: &'a [String],
    /// Idiomas esperados; vazio usa os da configuração e, sem eles, detecta.
    pub languages: &'a [String],
}

pub fn default_model(kind: SttKind) -> &'static str {
    match kind {
        SttKind::OpenAi => "gpt-transcribe",
        SttKind::Groq => "whisper-large-v3-turbo",
        SttKind::Mistral => "voxtral-mini-transcribe-3-1",
        SttKind::OpenRouter => "openai/gpt-transcribe",
        SttKind::Deepgram => "nova-3",
        SttKind::ElevenLabs => "scribe_v3",
        SttKind::Gemini => "gemini-transcribe-1",
        // Nome que os servidores no formato da OpenAI costumam aceitar.
        SttKind::Custom => "whisper-1",
        SttKind::Local => "large-v3-turbo",
    }
}

/// Bloqueia até a transcrição terminar. `cancel` é observado durante a espera.
pub fn transcribe(
    cfg: &SttConfig,
    key: Option<&str>,
    req: &Request,
    cancel: &AtomicBool,
) -> Result<String> {
    transcribe_at(cfg, key, req, cancel, None)
}

fn transcribe_at(
    cfg: &SttConfig,
    key: Option<&str>,
    req: &Request,
    cancel: &AtomicBool,
    base: Option<&str>,
) -> Result<String> {
    if req.wav.len() <= WAV_HEADER {
        return Err(Error::NoSpeech);
    }
    let hints = clean_hints(req.hints);
    let languages = clean_languages(if req.languages.is_empty() {
        &cfg.languages
    } else {
        req.languages
    });
    if cfg.kind == SttKind::Local {
        return local(cfg, req.wav, &hints, &languages, cancel);
    }

    let name = provider_name(cfg.kind);
    let key = key.map(str::trim).filter(|k| !k.is_empty());
    match key {
        None if cfg.kind != SttKind::Custom => {
            return Err(Error::NotConfigured(format!("chave de API ({name})")))
        }
        Some(k) if !k.bytes().all(|b| b.is_ascii_graphic()) => {
            return Err(Error::Auth(name.into()))
        }
        _ => {}
    }
    let base = match (base, cfg.kind) {
        (Some(b), _) => b.to_owned(),
        (None, SttKind::Custom) => custom_base(&cfg.base_url)?,
        (None, kind) => default_base(kind).to_owned(),
    };
    let model = match cfg.model.trim() {
        "" => default_model(cfg.kind),
        m => m,
    };
    let limit = match cfg.kind {
        SttKind::OpenAi | SttKind::Groq | SttKind::OpenRouter | SttKind::Custom => MAX_UPLOAD,
        _ => usize::MAX,
    };

    let single = if languages.len() == 1 {
        &languages[..]
    } else {
        &[]
    };
    let mut parts = Vec::new();
    for wav in split_wav(req.wav, limit) {
        let ask = |hints: &[String], languages: &[String]| {
            let call = build(cfg.kind, model, &base, key, &wav, hints, languages);
            let timeout = timeout_for(wav.len(), cfg.kind == SttKind::Custom);
            post(name, call, timeout, cancel)
        };
        let mut reply = ask(&hints, &languages)?;
        // Dica que o modelo não aceita não pode custar o ditado: repete sem ela.
        let extras = !hints.is_empty() || languages.len() > 1;
        if extras
            && matches!(reply.0, 400 | 422)
            && matches!(
                status_error(name, reply.0, &reply.1, key),
                Error::Provider { .. }
            )
        {
            reply = ask(&[], single)?;
        }
        let (status, body) = reply;
        if !(200..300).contains(&status) {
            return Err(status_error(name, status, &body, key));
        }
        match finish(&extract(cfg.kind, name, &body)?, &hints) {
            Err(Error::NoSpeech) => {}
            other => parts.push(other?),
        }
    }
    if parts.is_empty() {
        return Err(Error::NoSpeech);
    }
    Ok(parts.join(" "))
}

fn provider_name(kind: SttKind) -> &'static str {
    match kind {
        SttKind::OpenAi => "OpenAI",
        SttKind::Groq => "Groq",
        SttKind::Mistral => "Mistral",
        SttKind::OpenRouter => "OpenRouter",
        SttKind::Deepgram => "Deepgram",
        SttKind::ElevenLabs => "ElevenLabs",
        SttKind::Gemini => "Gemini",
        SttKind::Custom => "seu servidor",
        SttKind::Local => "whisper.cpp",
    }
}

fn default_base(kind: SttKind) -> &'static str {
    match kind {
        SttKind::OpenAi => "https://api.openai.com/v1",
        SttKind::Groq => "https://api.groq.com/openai/v1",
        SttKind::Mistral => "https://api.mistral.ai/v1",
        SttKind::OpenRouter => "https://openrouter.ai/api/v1",
        SttKind::Deepgram => "https://api.deepgram.com/v1",
        SttKind::ElevenLabs => "https://api.elevenlabs.io/v1",
        SttKind::Gemini => "https://generativelanguage.googleapis.com/v1beta",
        SttKind::Custom | SttKind::Local => "",
    }
}

fn custom_base(raw: &str) -> Result<String> {
    let raw = raw.trim().trim_end_matches('/');
    match Url::parse(raw) {
        Ok(u) if matches!(u.scheme(), "http" | "https") && u.has_host() => Ok(raw
            .strip_suffix("/audio/transcriptions")
            .unwrap_or(raw)
            .to_owned()),
        _ => Err(Error::NotConfigured(
            "URL do servidor de transcrição".into(),
        )),
    }
}

// ---------------------------------------------------------------- dicas e idiomas

/// Uma linha por termo, sem os caracteres que fazem a OpenAI e a ElevenLabs
/// recusarem o pedido inteiro.
fn clean_hints(hints: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for hint in hints {
        let plain = hint.replace(['<', '>', '{', '}', '[', ']', '\\'], " ");
        let plain = plain.split_whitespace().collect::<Vec<_>>().join(" ");
        if !plain.is_empty() && !out.contains(&plain) {
            out.push(plain);
            if out.len() == MAX_HINTS {
                break;
            }
        }
    }
    out
}

fn clean_languages(languages: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for l in languages {
        let l = l.trim().replace('_', "-");
        let valid = l.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
        if valid && !l.is_empty() && !l.eq_ignore_ascii_case("auto") && !out.contains(&l) {
            out.push(l);
        }
    }
    out
}

/// `pt-BR` e `pt-PT` viram um único `pt`.
fn base_languages(languages: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for l in languages {
        let base = l.split('-').next().unwrap_or(l).to_ascii_lowercase();
        if !out.contains(&base) {
            out.push(base);
        }
    }
    out
}

/// O Gemini só documenta códigos com região. Sem equivalente seguro para todos
/// os idiomas pedidos, é melhor deixar o modelo detectar.
fn gemini_languages(languages: &[String]) -> Vec<String> {
    languages
        .iter()
        .map(|l| {
            let code = match l.to_ascii_lowercase().as_str() {
                "pt" => "pt-BR",
                "en" => "en-US",
                "es" => "es-419",
                "fr" => "fr-FR",
                "de" => "de-DE",
                "it" => "it-IT",
                "nl" => "nl-NL",
                "pl" => "pl-PL",
                "ru" => "ru-RU",
                "uk" => "uk-UA",
                "tr" => "tr-TR",
                "ja" => "ja-JP",
                "ko" => "ko-KR",
                "hi" => "hi-IN",
                "zh" | "zh-cn" => "cmn-Hans-CN",
                other if other.contains('-') && !other.starts_with("zh") => l,
                _ => return None,
            };
            Some(code.to_owned())
        })
        .collect::<Option<_>>()
        .unwrap_or_default()
}

/// Primeiros termos que cabem em `tokens`, numa estimativa folgada: três letras
/// ASCII por token e um token por caractere dos demais alfabetos.
fn within_tokens(hints: &[String], tokens: usize) -> &[String] {
    let mut left = tokens * 3;
    let fits = hints.iter().take_while(|h| {
        let cost = 2 + h
            .chars()
            .map(|c| if c.is_ascii() { 1 } else { 3 })
            .sum::<usize>();
        let ok = cost <= left;
        left = left.saturating_sub(cost);
        ok
    });
    &hints[..fits.count()]
}

/// O Whisper não tem lista de termos: lê o texto como se viesse antes da fala.
fn whisper_prompt(hints: &[String]) -> Option<String> {
    let hints = within_tokens(hints, 200);
    (!hints.is_empty()).then(|| format!("{}.", hints.join(", ")))
}

// ---------------------------------------------------------------- pedidos

struct Call {
    url: String,
    headers: Vec<(&'static str, String)>,
    body: Vec<u8>,
}

struct Form {
    boundary: String,
    body: Vec<u8>,
}

impl Form {
    fn new() -> Self {
        Self {
            boundary: format!("prosa-{}", unique()),
            body: Vec::new(),
        }
    }

    fn text(&mut self, name: &str, value: &str) {
        let head = format!(
            "--{}\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n",
            self.boundary
        );
        for piece in [&head, value, "\r\n"] {
            self.body.extend_from_slice(piece.as_bytes());
        }
    }

    fn all(&mut self, name: &str, values: &[String]) {
        values.iter().for_each(|v| self.text(name, v));
    }

    fn into_call(mut self, url: String, wav: &[u8], auth: Option<(&'static str, String)>) -> Call {
        let head = format!(
            "--{}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"fala.wav\"\r\n\
             Content-Type: audio/wav\r\n\r\n",
            self.boundary
        );
        self.body.reserve(wav.len() + head.len() + 64);
        self.body.extend_from_slice(head.as_bytes());
        self.body.extend_from_slice(wav);
        self.body
            .extend_from_slice(format!("\r\n--{}--\r\n", self.boundary).as_bytes());
        let kind = format!("multipart/form-data; boundary={}", self.boundary);
        let mut headers = vec![("Content-Type", kind)];
        headers.extend(auth);
        Call {
            url,
            headers,
            body: self.body,
        }
    }
}

fn unique() -> String {
    use std::sync::atomic::AtomicU64;
    static COUNT: AtomicU64 = AtomicU64::new(0);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let n = COUNT.fetch_add(1, Ordering::Relaxed);
    format!("{:x}-{nanos:x}-{n:x}", std::process::id())
}

fn build(
    kind: SttKind,
    model: &str,
    base: &str,
    key: Option<&str>,
    wav: &[u8],
    hints: &[String],
    languages: &[String],
) -> Call {
    let bases = base_languages(languages);
    let secret = key.unwrap_or_default();
    let bearer = key.map(|k| ("Authorization", format!("Bearer {k}")));
    match kind {
        SttKind::Deepgram => deepgram(model, base, secret, wav, hints, languages),
        SttKind::Gemini => gemini(model, base, secret, wav, hints, languages),
        SttKind::ElevenLabs => {
            let mut form = Form::new();
            form.text("model_id", model);
            form.text("tag_audio_events", "false");
            form.text("timestamps_granularity", "none");
            let accepted = |h: &&String| h.chars().count() <= 50 && h.split(' ').count() <= 5;
            for hint in hints.iter().filter(accepted) {
                form.text("keyterms", hint);
            }
            let many = model.starts_with("scribe_v3");
            if let Some((first, rest)) = bases.split_first() {
                if rest.is_empty() || many {
                    form.text("language_code", first);
                    form.all("secondary_language_codes", rest);
                }
            }
            let auth = Some(("xi-api-key", secret.to_owned()));
            form.into_call(format!("{base}/speech-to-text"), wav, auth)
        }
        SttKind::Mistral => {
            let mut form = Form::new();
            form.text("model", model);
            form.all("context_bias", hints);
            let excluded = |l: &String| matches!(l.as_str(), "hi" | "ur" | "pa" | "mr" | "gu");
            match &bases[..] {
                [one] => form.text("language", one),
                many if (2..=5).contains(&many.len()) && !many.iter().any(excluded) => {
                    form.all("languages", many)
                }
                _ => {}
            }
            form.into_call(format!("{base}/audio/transcriptions"), wav, bearer)
        }
        SttKind::OpenAi
        | SttKind::Groq
        | SttKind::OpenRouter
        | SttKind::Custom
        | SttKind::Local => {
            let mut form = Form::new();
            form.text("model", model);
            form.text("response_format", "json");
            if kind != SttKind::OpenRouter && model.starts_with("gpt-transcribe") {
                form.all("keywords[]", hints);
                let codes: Vec<_> = languages.iter().map(|l| openai_language(l)).collect();
                let mut seen: Vec<String> = Vec::new();
                for code in codes {
                    if !seen.contains(&code) {
                        form.text("languages[]", &code);
                        seen.push(code);
                    }
                }
            } else {
                // No OpenRouter, só os modelos Whisper abertos ficam sem `keyterms`.
                if kind == SttKind::OpenRouter && !model.contains("whisper-large") {
                    form.all("keyterms[]", hints);
                } else if let Some(prompt) = whisper_prompt(hints) {
                    form.text("prompt", &prompt);
                }
                if let [one] = &bases[..] {
                    form.text("language", one);
                }
            }
            form.into_call(format!("{base}/audio/transcriptions"), wav, bearer)
        }
    }
}

/// Só o chinês aceita região na OpenAI; código desconhecido derruba o pedido.
fn openai_language(code: &str) -> String {
    let code = code.to_ascii_lowercase();
    match code.as_str() {
        "zh-cn" | "zh-tw" | "zh-hk" => code,
        _ => code.split('-').next().unwrap_or(&code).to_owned(),
    }
}

fn deepgram(
    model: &str,
    base: &str,
    key: &str,
    wav: &[u8],
    hints: &[String],
    languages: &[String],
) -> Call {
    let nova3 = model.starts_with("nova-3");
    let mut query = url::form_urlencoded::Serializer::new(String::new());
    query.append_pair("model", model);
    query.append_pair("smart_format", "true");
    match languages {
        [one] => {
            query.append_pair("language", one);
        }
        many if nova3 => {
            query.append_pair("language", "multi");
            for l in base_languages(many) {
                query.append_pair("language_hint", &l);
            }
        }
        _ => {
            query.append_pair("detect_language", "true");
        }
    }
    if nova3 {
        for hint in within_tokens(hints, 450) {
            query.append_pair("keyterm", &hint.replace([',', ';'], " "));
        }
    }
    Call {
        url: format!("{base}/listen?{}", query.finish()),
        headers: vec![
            ("Content-Type", "audio/wav".into()),
            ("Authorization", format!("Token {key}")),
        ],
        body: wav.to_vec(),
    }
}

fn gemini(
    model: &str,
    base: &str,
    key: &str,
    wav: &[u8],
    hints: &[String],
    languages: &[String],
) -> Call {
    let mut transcription = json!({ "language_codes": gemini_languages(languages) });
    if !hints.is_empty() {
        transcription["custom_vocabulary"] = json!(hints);
    }
    let body = json!({
        "model": model,
        // Sem isto a API guarda o áudio e a resposta.
        "store": false,
        "input": [{ "type": "audio", "data": BASE64.encode(wav), "mime_type": "audio/wav" }],
        "generation_config": { "transcription_config": transcription },
    });
    Call {
        url: format!("{base}/interactions"),
        headers: vec![
            ("Content-Type", "application/json".into()),
            ("x-goog-api-key", key.to_owned()),
        ],
        body: body.to_string().into_bytes(),
    }
}

// ---------------------------------------------------------------- rede

fn agent() -> &'static ureq::Agent {
    static AGENT: OnceLock<ureq::Agent> = OnceLock::new();
    AGENT.get_or_init(|| {
        ureq::Agent::config_builder()
            .http_status_as_error(false)
            // Um redirecionamento levaria a chave e o áudio para outro servidor.
            .max_redirects(0)
            .timeout_connect(Some(Duration::from_secs(10)))
            .build()
            .into()
    })
}

/// Cresce com o envio; servidor próprio pode transcrever em CPU, bem mais devagar.
fn timeout_for(bytes: usize, slow: bool) -> Duration {
    let (floor, rate) = if slow { (120, 8_000) } else { (45, 60_000) };
    Duration::from_secs(floor + (bytes / rate) as u64)
}

/// O endereço fica nesta máquina? Olha o servidor da URL, não o texto: em
/// `http://localhost:x@exemplo.com` ele é `exemplo.com`.
pub fn is_loopback(url: &str) -> bool {
    match Url::parse(url).ok().as_ref().and_then(Url::host) {
        Some(Host::Domain(d)) => d.eq_ignore_ascii_case("localhost"),
        Some(Host::Ipv4(ip)) => ip.is_loopback(),
        Some(Host::Ipv6(ip)) => ip.is_loopback(),
        None => false,
    }
}

fn check(cancel: &AtomicBool) -> Result<()> {
    if cancel.load(Ordering::Relaxed) {
        return Err(Error::Cancelled);
    }
    Ok(())
}

/// O envio roda em outra thread porque o `ureq` não pode ser interrompido: ao
/// cancelar, quem chamou volta na hora e a resposta é descartada.
fn post(name: &str, call: Call, timeout: Duration, cancel: &AtomicBool) -> Result<(u16, String)> {
    check(cancel)?;
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || tx.send(send(call, timeout)));
    loop {
        match rx.recv_timeout(POLL) {
            Ok(reply) => return reply.map_err(|e| network_error(name, &e)),
            Err(mpsc::RecvTimeoutError::Timeout) => check(cancel)?,
            Err(mpsc::RecvTimeoutError::Disconnected) => return Err(Error::Network(name.into())),
        }
    }
}

fn send(call: Call, timeout: Duration) -> std::result::Result<(u16, String), ureq::Error> {
    let mut config = agent()
        .post(&call.url)
        .config()
        .timeout_global(Some(timeout));
    // O proxy do sistema não pode receber o que deveria ficar nesta máquina.
    if is_loopback(&call.url) {
        config = config.proxy(None);
    }
    let mut request = config.build();
    for (name, value) in &call.headers {
        request = request.header(*name, value);
    }
    let mut response = request.send(&call.body[..])?;
    let body = response.body_mut().with_config().limit(16 << 20);
    let body = body.read_to_vec()?;
    Ok((
        response.status().as_u16(),
        String::from_utf8_lossy(&body).into_owned(),
    ))
}

fn network_error(name: &str, e: &ureq::Error) -> Error {
    match e {
        ureq::Error::Timeout(_) => Error::Network(format!("{name} (tempo esgotado)")),
        ureq::Error::BadUri(_) | ureq::Error::Http(_) => {
            Error::NotConfigured(format!("endereço válido para {name}"))
        }
        _ => Error::Network(name.into()),
    }
}

fn status_error(name: &str, status: u16, body: &str, key: Option<&str>) -> Error {
    let provider = |message: String| Error::Provider {
        provider: name.into(),
        message,
    };
    match status {
        // A ElevenLabs usa 401 também para créditos esgotados.
        401 | 403 if body.contains("quota_exceeded") => Error::RateLimited(name.into()),
        401 | 403 => Error::Auth(name.into()),
        // O Gemini responde 400 a chave inválida.
        400 if body.contains("API_KEY_INVALID") || body.contains("API key not valid") => {
            Error::Auth(name.into())
        }
        402 | 429 => Error::RateLimited(name.into()),
        408 | 504 => Error::Network(format!("{name} (tempo esgotado)")),
        413 => provider("o áudio é grande demais".into()),
        _ => {
            let json = serde_json::from_str(body).unwrap_or(Value::Null);
            let mut text = error_message(&json).unwrap_or_else(|| format!("HTTP {status}"));
            if let Some(key) = key {
                text = text.replace(key, "***");
            }
            provider(text)
        }
    }
}

fn error_message(json: &Value) -> Option<String> {
    let paths = [
        "/error/message",
        "/message",
        "/err_msg",
        "/detail/message",
        "/detail/0/msg",
        "/detail",
        "/error",
    ];
    let text = paths
        .iter()
        .find_map(|p| json.pointer(p)?.as_str())?
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    (!text.is_empty()).then(|| text.chars().take(300).collect())
}

fn extract(kind: SttKind, name: &str, body: &str) -> Result<String> {
    let json: Value = serde_json::from_str(body).unwrap_or(Value::Null);
    let text = match kind {
        SttKind::Deepgram => json
            .pointer("/results/channels/0/alternatives/0/transcript")
            .and_then(Value::as_str)
            .map(str::to_owned),
        SttKind::Gemini => gemini_text(&json),
        _ => json["text"].as_str().map(str::to_owned),
    };
    text.ok_or_else(|| Error::Provider {
        provider: name.into(),
        message: error_message(&json).unwrap_or_else(|| "resposta em formato inesperado".into()),
    })
}

fn gemini_text(json: &Value) -> Option<String> {
    let steps = json["steps"].as_array()?;
    let text: String = steps
        .iter()
        .filter(|s| s["type"] == "model_output")
        .filter_map(|s| s["content"].as_array())
        .flatten()
        .filter(|c| c["type"] == "text")
        .filter_map(|c| c["text"].as_str())
        .collect();
    (!text.is_empty() || json["status"] == "completed").then_some(text)
}

// ---------------------------------------------------------------- áudio longo

/// Divide áudios acima do limite do provedor no ponto mais silencioso dos
/// últimos 20 s de cada pedaço, para não partir uma palavra ao meio.
fn split_wav(wav: &[u8], max: usize) -> Vec<Cow<'_, [u8]>> {
    if wav.len() <= max || !wav.starts_with(b"RIFF") || wav.get(36..40) != Some(b"data") {
        return vec![Cow::Borrowed(wav)];
    }
    const WINDOW: usize = BYTES_PER_SEC / 5;
    let (header, mut pcm) = wav.split_at(WAV_HEADER);
    let room = (max - WAV_HEADER) / WINDOW * WINDOW;
    let mut out = Vec::new();
    while pcm.len() > room {
        let from = room.saturating_sub(20 * BYTES_PER_SEC);
        let quietest = pcm[from..room]
            .as_chunks::<WINDOW>()
            .0
            .iter()
            .enumerate()
            .min_by_key(|(_, w)| loudness(&w[..]))
            .map_or(room, |(i, _)| from + i * WINDOW + WINDOW / 2);
        let (head, tail) = pcm.split_at(quietest);
        out.push(Cow::Owned(with_header(header, head)));
        pcm = tail;
    }
    out.push(Cow::Owned(with_header(header, pcm)));
    out
}

fn loudness(pcm: &[u8]) -> u64 {
    pcm.as_chunks::<2>()
        .0
        .iter()
        .map(|s| u64::from(i16::from_le_bytes([s[0], s[1]]).unsigned_abs()))
        .sum()
}

fn with_header(header: &[u8], pcm: &[u8]) -> Vec<u8> {
    let mut wav = [header, pcm].concat();
    wav[4..8].copy_from_slice(&(36 + pcm.len() as u32).to_le_bytes());
    wav[40..44].copy_from_slice(&(pcm.len() as u32).to_le_bytes());
    wav
}

// ---------------------------------------------------------------- texto recebido

fn finish(text: &str, hints: &[String]) -> Result<String> {
    let text = clean(text);
    let text = text.trim();
    if is_prompt_echo(text, hints) || is_silence_artifact(text) {
        return Err(Error::NoSpeech);
    }
    Ok(text.to_owned())
}

/// Sem fala, o Whisper às vezes devolve o próprio prompt ou um pedaço dele. Só conta como eco a
/// sequência de dois ou mais termos na ordem e na grafia do dicionário, sem mais nada. Um termo
/// sozinho, ou um dicionário de até dois, pode ser fala de verdade.
fn is_prompt_echo(text: &str, hints: &[String]) -> bool {
    let sent = within_tokens(hints, 200);
    let echoes = |run: &[String]| {
        let run = run.join(", ");
        run.trim_end_matches('.') == text.trim_end_matches('.')
    };
    // Um ditado comum é descartado aqui sem comparar trecho por trecho.
    hints.len() > 2
        && sent.iter().any(|term| text.starts_with(&**term))
        && (2..=sent.len()).any(|terms| sent.windows(terms).any(echoes))
}

/// Só descarta o que ninguém ditaria: rótulos de som entre colchetes e créditos
/// de legenda. Frases plausíveis, como "Obrigado.", passam.
fn is_silence_artifact(text: &str) -> bool {
    if text.chars().all(|c| c.is_whitespace() || ".…♪".contains(c)) {
        return true;
    }
    const LABELS: [&str; 16] = [
        "blank_audio",
        "silence",
        "silêncio",
        "silencio",
        "music",
        "música",
        "musica",
        "music playing",
        "música de fundo",
        "no speech",
        "inaudible",
        "inaudível",
        "noise",
        "ruído",
        "applause",
        "aplausos",
    ];
    let lower = text.to_lowercase();
    let marks = ['[', ']', '(', ')', '*', '♪'];
    if lower.starts_with(marks) && lower.ends_with(marks) {
        return lower
            .split(marks)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .all(|s| LABELS.contains(&s));
    }
    let credit = [
        "legenda",
        "subt",
        "sous-titres",
        "sottotitoli",
        "untertitel",
    ];
    lower.contains("amara.org")
        && lower.split_whitespace().count() <= 9
        && credit.iter().any(|c| lower.starts_with(c))
}

// ---------------------------------------------------------------- whisper.cpp

fn local(
    cfg: &SttConfig,
    wav: &[u8],
    hints: &[String],
    languages: &[String],
    cancel: &AtomicBool,
) -> Result<String> {
    check(cancel)?;
    let prompt = whisper_prompt(hints);
    let language = match &base_languages(languages)[..] {
        [one] => one.clone(),
        _ => "auto".into(),
    };
    let model = cfg.local_model_path.trim();
    if let Some(base) = local_server(cfg, LOCAL_SERVER) {
        if let Some(text) = ask_server(base, wav, prompt.as_deref(), &language, cancel)? {
            return finish_local(&text, hints);
        }
    }

    if model.is_empty() {
        return Err(Error::NotConfigured(
            "arquivo do modelo do whisper.cpp, ou um whisper-server aberto".into(),
        ));
    }
    if !Path::new(model).is_file() {
        return Err(Error::NotConfigured(format!(
            "modelo do whisper.cpp (não encontrei {model})"
        )));
    }
    let cli = find_program("whisper-cli").ok_or_else(|| {
        Error::NotConfigured("whisper.cpp (não encontrei o programa whisper-cli)".into())
    })?;
    let text = run_cli(&cli, model, wav, prompt.as_deref(), &language, cancel)?;
    finish_local(&text, hints)
}

/// O endereço que a pessoa informou ou, sem ele nem arquivo de modelo, um whisper-server na
/// porta de costume. Com arquivo, ninguém que esteja nessa porta recebe o áudio.
fn local_server<'a>(cfg: &'a SttConfig, usual: &'a str) -> Option<&'a str> {
    // `base_url` pode ter sobrado de um servidor remoto: o modo local a ignora.
    let configured = cfg.base_url.trim().trim_end_matches('/');
    if is_loopback(configured) {
        return Some(configured);
    }
    (cfg.local_model_path.trim().is_empty() && is_whisper_server(usual)).then_some(usual)
}

/// Com ruído, o whisper.cpp inventa rótulos como `[Balão]`. Só vale aqui: na
/// nuvem, `[TODO]` pode ter sido ditado.
fn finish_local(text: &str, hints: &[String]) -> Result<String> {
    let labels_only = text
        .trim()
        .split_inclusive(']')
        .all(|s| s.trim().starts_with('[') && s.ends_with(']'));
    if labels_only {
        return Err(Error::NoSpeech);
    }
    finish(text, hints)
}

/// A porta 8080 é comum: só envia áudio a quem se apresenta como whisper.cpp.
fn is_whisper_server(base: &str) -> bool {
    let reply = agent()
        .get(base)
        .config()
        .proxy(None)
        .timeout_global(Some(Duration::from_millis(500)))
        .build()
        .call();
    reply.is_ok_and(|mut r| {
        r.body_mut()
            .with_config()
            .limit(256 << 10)
            .read_to_string()
            .is_ok_and(|page| page.contains("Whisper.cpp Server"))
    })
}

/// `None` quando não há um whisper-server pronto nesse endereço.
fn ask_server(
    base: &str,
    wav: &[u8],
    prompt: Option<&str>,
    language: &str,
    cancel: &AtomicBool,
) -> Result<Option<String>> {
    let name = provider_name(SttKind::Local);
    let mut form = Form::new();
    form.text("response_format", "json");
    form.text("language", language);
    if let Some(prompt) = prompt {
        form.text("prompt", prompt);
    }
    let call = form.into_call(format!("{base}/inference"), wav, None);
    match post(name, call, timeout_for(wav.len(), true), cancel) {
        Ok((200, body)) => {
            // Cada trecho vem numa linha e já traz o próprio espaço inicial.
            let text = extract(SttKind::Local, name, &body)?;
            Ok(Some(text.replace(['\r', '\n'], "")))
        }
        Ok((404 | 405 | 503, _)) => Ok(None),
        Ok((status, body)) => Err(status_error(name, status, &body, None)),
        Err(Error::Network(detail)) if detail == name => Ok(None),
        Err(e) => Err(e),
    }
}

/// Arquivo temporário legível só pelo usuário, apagado em qualquer saída.
struct TempFile(PathBuf);

impl TempFile {
    fn new(extension: &str, bytes: &[u8]) -> Result<Self> {
        let dir = std::env::var_os("XDG_RUNTIME_DIR")
            .map(PathBuf::from)
            .filter(|d| d.is_dir())
            .unwrap_or_else(std::env::temp_dir);
        let path = dir.join(format!("prosa-{}.{extension}", unique()));
        let mut options = fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        let fail = |e: std::io::Error| Error::Storage(e.to_string());
        let mut file = options.open(&path).map_err(fail)?;
        let temp = Self(path);
        file.write_all(bytes).map_err(fail)?;
        Ok(temp)
    }
}

impl Drop for TempFile {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

fn run_cli(
    cli: &Path,
    model: &str,
    wav: &[u8],
    prompt: Option<&str>,
    language: &str,
    cancel: &AtomicBool,
) -> Result<String> {
    let fail = |message: String| Error::Provider {
        provider: provider_name(SttKind::Local).into(),
        message,
    };
    let audio = TempFile::new("wav", wav)?;
    let threads = thread::available_parallelism().map_or(4, |n| n.get().min(8));
    let threads = threads.to_string();
    // Mantém as marcas de tempo: sem elas o whisper.cpp avança em blocos fixos de
    // 30 s e corta palavras. `strip_timestamps` as remove.
    let mut args = ["-np", "-t", &threads, "-l", language, "-m", model, "-f"]
        .map(OsStr::new)
        .to_vec();
    args.push(audio.0.as_os_str());
    if let Some(prompt) = prompt {
        args.extend(["--prompt", prompt].map(OsStr::new));
    }
    let mut command = Command::new(cli);
    // Os nomes do dicionário não vão na linha de comando, que as outras contas do computador
    // podem ler. O whisper-cli aceita os argumentos num arquivo, um por linha. No Windows ela
    // já é privada, e o arquivo mudaria a codificação dos caminhos.
    let _file = if cfg!(windows) {
        command.args(&args);
        None
    } else {
        let lines = args.join(OsStr::new("\n"));
        let file = TempFile::new("args", lines.as_encoded_bytes())?;
        let mut arg = OsString::from("@");
        arg.push(&file.0);
        command.arg(arg);
        Some(file)
    };
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut command, 0x0800_0000);

    let mut child = command.spawn().map_err(|e| fail(e.to_string()))?;
    let stdout = drain(child.stdout.take());
    let stderr = drain(child.stderr.take());
    let deadline = Instant::now() + timeout_for(wav.len(), true);
    let status = loop {
        let stop = match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if cancel.load(Ordering::Relaxed) => Error::Cancelled,
            Ok(None) if Instant::now() >= deadline => fail("tempo esgotado".into()),
            Ok(None) => {
                thread::sleep(POLL);
                continue;
            }
            Err(e) => fail(e.to_string()),
        };
        let _ = child.kill();
        let _ = child.wait();
        return Err(stop);
    };
    let (stdout, stderr) = (
        stdout.join().unwrap_or_default(),
        stderr.join().unwrap_or_default(),
    );
    if !status.success() {
        let last = stderr.lines().rev().find(|l| !l.trim().is_empty());
        let detail = last.map_or_else(|| status.to_string(), |l| l.trim().to_owned());
        return Err(fail(detail.chars().take(300).collect()));
    }
    Ok(strip_timestamps(&stdout))
}

/// Lê em paralelo para o processo não travar com o canal cheio.
fn drain(pipe: Option<impl Read + Send + 'static>) -> thread::JoinHandle<String> {
    thread::spawn(move || {
        let mut out = Vec::new();
        if let Some(mut pipe) = pipe {
            let _ = pipe.read_to_end(&mut out);
        }
        String::from_utf8_lossy(&out).into_owned()
    })
}

/// `[00:00:00.000 --> 00:00:02.000]   Olá` vira ` Olá`; os trechos são colados
/// porque cada um já começa com espaço quando o idioma usa espaços.
fn strip_timestamps(out: &str) -> String {
    out.lines()
        .map(|line| match line.split_once("]  ") {
            Some((time, text)) if time.starts_with('[') && time.contains(" --> ") => text,
            _ => line,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::encode_wav;
    use std::{
        io::{BufRead, BufReader},
        net::TcpListener,
    };

    struct Seen {
        head: String,
        body: Vec<u8>,
    }

    impl Seen {
        fn text(&self) -> String {
            String::from_utf8_lossy(&self.body).into_owned()
        }

        /// Valores de um campo do formulário, na ordem.
        fn field(&self, name: &str) -> Vec<String> {
            let text = self.text();
            let mark = format!("name=\"{name}\"\r\n\r\n");
            text.split(&mark)
                .skip(1)
                .map(|t| t.split("\r\n--").next().unwrap().to_owned())
                .collect()
        }
    }

    /// Responde uma vez para cada item e devolve os pedidos recebidos.
    fn serve(replies: Vec<(u16, &'static str)>) -> (String, thread::JoinHandle<Vec<Seen>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let handle = thread::spawn(move || {
            let mut seen = Vec::new();
            for (status, body) in replies {
                let (mut stream, _) = listener.accept().unwrap();
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut head = String::new();
                while !head.ends_with("\r\n\r\n") {
                    assert!(reader.read_line(&mut head).unwrap() > 0);
                }
                let len = head
                    .lines()
                    .find_map(|l| {
                        let (k, v) = l.split_once(':')?;
                        k.eq_ignore_ascii_case("content-length")
                            .then(|| v.trim().parse::<usize>().unwrap())
                    })
                    .unwrap_or(0);
                let mut received = vec![0; len];
                reader.read_exact(&mut received).unwrap();
                write!(
                    stream,
                    "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\n\
                     Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                )
                .unwrap();
                seen.push(Seen {
                    head,
                    body: received,
                });
            }
            seen
        });
        (base, handle)
    }

    fn strings(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| s.to_string()).collect()
    }

    fn config(kind: SttKind) -> SttConfig {
        SttConfig {
            kind,
            ..Default::default()
        }
    }

    fn call(cfg: &SttConfig, base: &str, hints: &[&str], languages: &[&str]) -> Result<String> {
        let wav = encode_wav(&[0.1; 1600]);
        let (hints, languages) = (strings(hints), strings(languages));
        let req = Request {
            wav: &wav,
            hints: &hints,
            languages: &languages,
        };
        let cancel = AtomicBool::new(false);
        transcribe_at(cfg, Some("chave-secreta"), &req, &cancel, Some(base))
    }

    fn one(
        kind: SttKind,
        reply: (u16, &'static str),
        hints: &[&str],
        languages: &[&str],
    ) -> (Result<String>, Seen) {
        let (base, server) = serve(vec![reply]);
        let out = call(&config(kind), &base, hints, languages);
        (out, server.join().unwrap().remove(0))
    }

    #[test]
    fn openai_sends_keywords_and_language_list() {
        let (out, seen) = one(
            SttKind::OpenAi,
            (200, r#"{"text":"  Olá, Omarchy. \n"}"#),
            &["Omarchy", "<b>\nHyprland", "Omarchy", " "],
            &["pt-BR", "pt-PT", "zh-TW"],
        );
        assert_eq!(out.unwrap(), "Olá, Omarchy.");
        assert!(seen.head.starts_with("POST /audio/transcriptions "));
        assert!(seen
            .head
            .to_lowercase()
            .contains("authorization: bearer chave-secreta"));
        assert_eq!(seen.field("model"), ["gpt-transcribe"]);
        assert_eq!(seen.field("keywords[]"), ["Omarchy", "b Hyprland"]);
        assert_eq!(seen.field("languages[]"), ["pt", "zh-tw"]);
        assert!(seen.field("language").is_empty());
        let wav = encode_wav(&[0.1; 1600]);
        assert!(seen.body.windows(wav.len()).any(|w| w == wav));
    }

    #[test]
    fn groq_uses_prompt_and_a_single_language() {
        let ok = (200, r#"{"text":"oi"}"#);
        let (_, seen) = one(SttKind::Groq, ok, &["Prosa", "Fábio"], &["pt-BR"]);
        assert_eq!(seen.field("prompt"), ["Prosa, Fábio."]);
        assert_eq!(seen.field("language"), ["pt"]);
        let (_, seen) = one(SttKind::Groq, ok, &[], &["pt", "en"]);
        assert!(seen.field("language").is_empty());
        assert!(seen.field("prompt").is_empty());
    }

    #[test]
    fn mistral_and_openrouter_fields() {
        let ok = (200, r#"{"text":"oi"}"#);
        let (_, seen) = one(SttKind::Mistral, ok, &["Alder Creek", "X"], &["pt", "en"]);
        assert_eq!(seen.field("context_bias"), ["Alder Creek", "X"]);
        assert_eq!(seen.field("languages"), ["pt", "en"]);
        let (_, seen) = one(SttKind::Mistral, ok, &[], &["pt", "hi"]);
        assert!(seen.field("languages").is_empty());
        let (_, seen) = one(SttKind::OpenRouter, ok, &["Prosa"], &["pt"]);
        assert_eq!(seen.field("keyterms[]"), ["Prosa"]);
        assert_eq!(seen.field("language"), ["pt"]);
    }

    #[test]
    fn deepgram_query_and_raw_body() {
        let reply = r#"{"results":{"channels":[{"alternatives":[{"transcript":"Olá."}]}]}}"#;
        let (out, seen) = one(
            SttKind::Deepgram,
            (200, reply),
            &["Alder Creek", "a,b"],
            &["pt-BR"],
        );
        assert_eq!(out.unwrap(), "Olá.");
        assert!(seen.head.starts_with(
            "POST /listen?model=nova-3&smart_format=true&language=pt-BR\
             &keyterm=Alder+Creek&keyterm=a+b "
        ));
        assert!(seen
            .head
            .to_lowercase()
            .contains("authorization: token chave-secreta"));
        assert_eq!(seen.body, encode_wav(&[0.1; 1600]));
        let (_, seen) = one(SttKind::Deepgram, (200, reply), &[], &[]);
        assert!(seen.head.contains("&language=multi "));
    }

    #[test]
    fn elevenlabs_fields() {
        let long = "x".repeat(51);
        let (out, seen) = one(
            SttKind::ElevenLabs,
            (200, r#"{"text":"oi","words":[]}"#),
            &["Prosa", &long, "um dois três quatro cinco seis"],
            &["pt-BR", "en"],
        );
        assert_eq!(out.unwrap(), "oi");
        assert!(seen.head.starts_with("POST /speech-to-text "));
        assert!(seen
            .head
            .to_lowercase()
            .contains("xi-api-key: chave-secreta"));
        assert_eq!(seen.field("model_id"), ["scribe_v3"]);
        assert_eq!(seen.field("keyterms"), ["Prosa"]);
        assert_eq!(seen.field("language_code"), ["pt"]);
        assert_eq!(seen.field("secondary_language_codes"), ["en"]);
    }

    #[test]
    fn gemini_body_and_reply() {
        let reply = r#"{"status":"completed","steps":[
            {"type":"thought","content":[{"type":"text","text":"x"}]},
            {"type":"model_output","content":[{"type":"text","text":"Olá "},{"type":"text","text":"mundo"}]}]}"#;
        let (out, seen) = one(SttKind::Gemini, (200, reply), &["Prosa"], &["pt", "en-GB"]);
        assert_eq!(out.unwrap(), "Olá mundo");
        assert!(seen.head.starts_with("POST /interactions "));
        let body: Value = serde_json::from_slice(&seen.body).unwrap();
        assert_eq!(body["store"], false);
        assert_eq!(body["model"], "gemini-transcribe-1");
        let t = &body["generation_config"]["transcription_config"];
        assert_eq!(t["language_codes"], json!(["pt-BR", "en-GB"]));
        assert_eq!(t["custom_vocabulary"], json!(["Prosa"]));
        let audio = BASE64.decode(body["input"][0]["data"].as_str().unwrap());
        assert_eq!(audio.unwrap(), encode_wav(&[0.1; 1600]));
        assert!(gemini_languages(&strings(&["pt", "sw"])).is_empty());
    }

    #[test]
    fn custom_server_works_without_key() {
        let (base, server) = serve(vec![(200, r#"{"text":"oi"}"#)]);
        let cfg = SttConfig {
            base_url: format!("{base}/v1/"),
            ..config(SttKind::Custom)
        };
        let wav = encode_wav(&[0.1; 1600]);
        let req = Request {
            wav: &wav,
            hints: &[],
            languages: &[],
        };
        let cancel = AtomicBool::new(false);
        assert_eq!(transcribe(&cfg, None, &req, &cancel).unwrap(), "oi");
        let seen = server.join().unwrap().remove(0);
        assert!(seen.head.starts_with("POST /v1/audio/transcriptions "));
        assert!(!seen.head.to_lowercase().contains("authorization"));

        for url in ["", "servidor", "file:///etc/passwd"] {
            let cfg = SttConfig {
                base_url: url.into(),
                ..config(SttKind::Custom)
            };
            let err = transcribe(&cfg, None, &req, &cancel).unwrap_err();
            assert!(matches!(err, Error::NotConfigured(_)), "{url}: {err}");
        }
        let err = transcribe(&config(SttKind::Groq), Some(" "), &req, &cancel).unwrap_err();
        assert!(matches!(err, Error::NotConfigured(_)));
    }

    #[test]
    fn statuses_become_explainable_errors() {
        let fail = |kind, reply| one(kind, reply, &[], &[]).0.unwrap_err();
        assert!(matches!(fail(SttKind::Groq, (401, "{}")), Error::Auth(p) if p == "Groq"));
        assert!(matches!(fail(SttKind::Groq, (403, "")), Error::Auth(_)));
        assert!(matches!(
            fail(SttKind::Groq, (429, "{}")),
            Error::RateLimited(_)
        ));
        assert!(matches!(
            fail(
                SttKind::ElevenLabs,
                (401, r#"{"detail":{"status":"quota_exceeded"}}"#)
            ),
            Error::RateLimited(_)
        ));
        assert!(matches!(
            fail(
                SttKind::Gemini,
                (400, r#"{"error":{"message":"API key not valid."}}"#)
            ),
            Error::Auth(_)
        ));
        let leaked = r#"{"error":{"message":"falhou com chave-secreta"}}"#;
        assert!(matches!(
            fail(SttKind::OpenAi, (500, leaked)),
            Error::Provider { message, .. } if message == "falhou com ***"
        ));
        assert!(matches!(
            fail(SttKind::OpenAi, (302, "")),
            Error::Provider { message, .. } if message == "HTTP 302"
        ));
        assert!(matches!(
            fail(SttKind::OpenAi, (200, "<html>")),
            Error::Provider { .. }
        ));
        assert!(matches!(
            fail(SttKind::OpenAi, (200, r#"{"text":" "}"#)),
            Error::NoSpeech
        ));
    }

    #[test]
    fn rejected_hints_do_not_lose_the_dictation() {
        let (base, server) = serve(vec![
            (400, r#"{"error":{"message":"keyterms not supported"}}"#),
            (200, r#"{"text":"oi"}"#),
        ]);
        let out = call(&config(SttKind::OpenRouter), &base, &["Prosa"], &["pt"]);
        assert_eq!(out.unwrap(), "oi");
        let seen = server.join().unwrap();
        assert_eq!(seen[0].field("keyterms[]"), ["Prosa"]);
        assert!(seen[1].field("keyterms[]").is_empty());
        assert_eq!(seen[1].field("language"), ["pt"]);
    }

    #[test]
    fn refused_connection_timeout_and_cancel() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let request = || Call {
            url: base.clone(),
            headers: vec![],
            body: vec![1],
        };
        let cancel = AtomicBool::new(false);
        let short = Duration::from_millis(200);
        let err = post("X", request(), short, &cancel).unwrap_err();
        assert!(matches!(err, Error::Network(d) if d == "X (tempo esgotado)"));

        let started = Instant::now();
        thread::scope(|s| {
            s.spawn(|| {
                thread::sleep(Duration::from_millis(100));
                cancel.store(true, Ordering::Relaxed);
            });
            let err = post("X", request(), Duration::from_secs(20), &cancel).unwrap_err();
            assert!(matches!(err, Error::Cancelled));
        });
        assert!(started.elapsed() < Duration::from_secs(5));

        cancel.store(false, Ordering::Relaxed);
        drop(listener);
        let err = call(&config(SttKind::Groq), &base, &[], &[]).unwrap_err();
        assert!(matches!(err, Error::Network(d) if d == "Groq"));
    }

    #[test]
    fn long_audio_is_split_at_the_quiet_spot() {
        let second = 16_000;
        let mut samples = vec![0.5; 50 * second];
        samples[22 * second..23 * second].fill(0.0);
        let wav = encode_wav(&samples);
        assert_eq!(split_wav(&wav, wav.len()).len(), 1);

        let parts = split_wav(&wav, 30 * BYTES_PER_SEC);
        assert_eq!(parts.len(), 2);
        let cut = (parts[0].len() - WAV_HEADER) / BYTES_PER_SEC;
        assert_eq!(cut, 22);
        let pcm: Vec<u8> = parts
            .iter()
            .flat_map(|p| &p[WAV_HEADER..])
            .copied()
            .collect();
        assert_eq!(pcm, wav[WAV_HEADER..]);
        for p in &parts {
            let size = u32::from_le_bytes(p[40..44].try_into().unwrap()) as usize;
            assert_eq!(size, p.len() - WAV_HEADER);
        }
    }

    #[test]
    fn long_audio_joins_the_parts() {
        let (base, server) = serve(vec![
            (200, r#"{"text":" primeira parte "}"#),
            (200, r#"{"text":"[BLANK_AUDIO]"}"#),
            (200, r#"{"text":"fim"}"#),
        ]);
        let wav = encode_wav(&vec![0.1; 16_000 * 60 * 26]);
        let req = Request {
            wav: &wav,
            hints: &[],
            languages: &[],
        };
        let cancel = AtomicBool::new(false);
        let cfg = config(SttKind::Groq);
        let out = transcribe_at(&cfg, Some("k"), &req, &cancel, Some(&base));
        assert_eq!(out.unwrap(), "primeira parte fim");
        assert!(server
            .join()
            .unwrap()
            .iter()
            .all(|s| s.body.len() < 25_000_000));
    }

    #[test]
    fn only_unmistakable_artifacts_count_as_silence() {
        for t in [
            "",
            "...",
            "♪♪",
            "[BLANK_AUDIO]",
            "(Música)",
            "[Music] [Music]",
            "Legendas pela comunidade Amara.org",
            "Subtitles by the Amara.org community",
        ] {
            assert!(matches!(finish(t, &[]), Err(Error::NoSpeech)), "{t}");
        }
        for t in [
            "Obrigado.",
            "Música",
            "?",
            "(ver anexo)",
            "[x] comprar pão",
            "Legendas do vídeo novo",
            "O site Amara.org tem legendas",
        ] {
            assert_eq!(finish(t, &[]).unwrap(), t);
        }
        for t in ["[Balão]", " [Ruja] [Som de chuva]"] {
            assert!(matches!(finish_local(t, &[]), Err(Error::NoSpeech)), "{t}");
        }
        for t in ["[Balão] Olá.", "Olá. [Balão]", "Oi"] {
            assert_eq!(finish_local(t, &[]).unwrap(), t);
        }
        let hints = strings(&["Prosa", "Omarchy", "Hyprland"]);
        assert!(finish("Prosa, Omarchy, Hyprland.", &hints).is_err());
        assert!(finish("Prosa.", &hints[..1]).is_ok());
    }

    #[test]
    fn a_piece_of_the_dictionary_is_an_echo_but_speech_with_its_words_is_not() {
        let hints = strings(&["Prosa", "Thaís Nakamura", "Svelte", "Omarchy", "Acme Inc."]);
        for echo in [
            "Thaís Nakamura, Svelte.",
            "Prosa, Thaís Nakamura, Svelte, Omarchy, Acme Inc.",
            "Svelte, Omarchy",
        ] {
            assert!(finish(echo, &hints).is_err(), "{echo}");
        }
        for said in [
            "Svelte.",
            "Svelte, Thaís Nakamura.",
            "Prosa, Svelte.",
            "Thaís Nakamura e Svelte.",
            "Thaís Nakamura, Svelte, tudo certo.",
            "Aplausos",
        ] {
            assert_eq!(finish(said, &hints).unwrap(), said);
        }
        assert!(finish("Prosa, Thaís Nakamura.", &hints[..2]).is_ok());
    }

    #[test]
    fn control_characters_never_come_out_of_a_transcription() {
        assert_eq!(
            finish("oi\u{1b}[201~\r\nls\u{3}", &[]).unwrap(),
            "oi[201~\nls"
        );
    }

    #[test]
    fn hint_budget_counts_other_alphabets() {
        let ascii = vec!["abcdefgh".to_owned(); 100];
        assert_eq!(within_tokens(&ascii, 200).len(), 60);
        let kana = vec!["かな".to_owned(); 100];
        assert_eq!(within_tokens(&kana, 200).len(), 75);
    }

    #[test]
    fn whisper_server_reply_is_joined() {
        let (base, server) = serve(vec![(200, r#"{"text":" Olá,\n mundo.\n"}"#)]);
        let cfg = SttConfig {
            base_url: base,
            ..config(SttKind::Local)
        };
        let out = call(&cfg, "", &["Prosa"], &["pt-BR"]);
        assert_eq!(out.unwrap(), "Olá, mundo.");
        let seen = server.join().unwrap().remove(0);
        assert!(seen.head.starts_with("POST /inference "));
        assert_eq!(seen.field("language"), ["pt"]);
        assert_eq!(seen.field("prompt"), ["Prosa."]);
        assert!(!seen.head.contains("chave-secreta"));
    }

    #[test]
    fn local_without_server_or_model_asks_for_setup() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        drop(listener);
        for path in ["", "/nao/existe.bin"] {
            let cfg = SttConfig {
                base_url: base.clone(),
                local_model_path: path.into(),
                ..config(SttKind::Local)
            };
            let err = call(&cfg, "", &[], &[]).unwrap_err();
            assert!(matches!(err, Error::NotConfigured(_)), "{err}");
        }
    }

    #[test]
    fn the_model_file_wins_over_whoever_is_on_the_usual_port() {
        let page = (200, "<h1>Whisper.cpp Server</h1>");
        let (usual, server) = serve(vec![page]);
        let cfg = |base: &str, model: &str| SttConfig {
            base_url: base.into(),
            local_model_path: model.into(),
            ..config(SttKind::Local)
        };
        assert_eq!(local_server(&cfg("", "/m.bin"), &usual), None);
        let remote = cfg("https://exemplo.com", "/m.bin");
        assert_eq!(local_server(&remote, &usual), None);
        // O servidor falso atende um pedido só: chegar aqui prova que nada foi perguntado antes.
        assert_eq!(local_server(&cfg("", " "), &usual), Some(&*usual));
        assert_eq!(server.join().unwrap().len(), 1);
        let own = cfg("http://localhost:9000/", "/m.bin");
        assert_eq!(local_server(&own, &usual), Some("http://localhost:9000"));
    }

    #[test]
    fn loopback_and_whisper_identity() {
        assert!(is_loopback("http://localhost:8080"));
        assert!(is_loopback("http://[::1]:8080/x"));
        for far in [
            "http://localhost.exemplo.com",
            "http://127.exemplo.com",
            "http://localhost:x@exemplo.com/v1",
            "http://127.0.0.1:9000@exemplo.com/v1",
            "http://192.168.0.2:8080",
        ] {
            assert!(!is_loopback(far), "{far}");
        }
        assert!(!is_loopback(""));
        let (base, _h) = serve(vec![(200, "<h1>Whisper.cpp Server</h1>")]);
        assert!(is_whisper_server(&base));
        let (base, _h) = serve(vec![(200, "<h1>Meu projeto</h1>")]);
        assert!(!is_whisper_server(&base));
    }

    #[cfg(unix)]
    #[test]
    fn whisper_cli_output_failure_cancel_and_cleanup() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("prosa-teste-{}", unique()));
        fs::create_dir(&dir).unwrap();
        let script = |name: &str, body: &str| {
            let path = dir.join(name);
            fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
            fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
            path
        };
        let log = dir.join("log");
        let record = format!(
            "echo \"$*\" > {0}; ls -l \"${{1#@}}\" >> {0}; cat \"${{1#@}}\" >> {0}; \
             echo >> {0}; ls -l \"$(sed -n 9p \"${{1#@}}\")\" >> {0}",
            log.display()
        );
        let wav = encode_wav(&[0.1; 160]);
        let cancel = AtomicBool::new(false);
        let run = |cli: &Path| run_cli(cli, "m.bin", &wav, Some("Prosa."), "pt", &cancel);

        let ok = script(
            "ok",
            &format!(
                "{record}\nprintf '\\n[00:00:00.000 --> 00:00:01.000]   Olá,\\n[00:00:01.000 --> 00:00:02.000]   mundo.\\n'"
            ),
        );
        assert_eq!(run(&ok).unwrap().trim(), "Olá, mundo.");
        let seen = fs::read_to_string(&log).unwrap();
        let lines: Vec<_> = seen.lines().collect();
        // Só o nome do arquivo aparece na lista de processos.
        let file = lines[0].strip_prefix('@').unwrap();
        assert!(!Path::new(file).exists() && !lines[0].contains("Prosa"));
        assert!(lines[1].starts_with("-rw-------"), "{seen}");
        assert_eq!(lines[5..9], ["-l", "pt", "-m", "m.bin"]);
        assert!(lines[9] == "-f" && !Path::new(lines[10]).exists());
        assert_eq!(lines[11..13], ["--prompt", "Prosa."]);
        assert!(lines[13].starts_with("-rw-------"), "{seen}");

        let bad = script("bad", "echo 'modelo corrompido' >&2; exit 3");
        assert!(matches!(
            run(&bad).unwrap_err(),
            Error::Provider { message, .. } if message == "modelo corrompido"
        ));

        let slow = script("slow", &format!("{record}\nexec sleep 30"));
        cancel.store(true, Ordering::Relaxed);
        let started = Instant::now();
        assert!(matches!(run(&slow).unwrap_err(), Error::Cancelled));
        assert!(started.elapsed() < Duration::from_secs(5));
        fs::remove_dir_all(&dir).unwrap();
    }
}
