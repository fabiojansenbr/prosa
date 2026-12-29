//! Legendas instantâneas (experimental): o texto ao vivo do Assistente pelo tinyasr, no processador.
//! O Whisper continua exigido para iniciar a escuta e continua fazendo a releitura.
use super::transcribe::Reader;
use prosa_i18n::t;
use prosa_local::model::Model;
use serde::Serialize;
use std::{
    collections::VecDeque, fs::File, io::Read, path::Path, sync::atomic::AtomicBool, time::Instant,
};
use tinyasr::{Event, Word};

/// Revisão fixa do repositório: o arquivo de amanhã é o mesmo que foi conferido.
macro_rules! url {
    ($file:literal) => {
        concat!(
            "https://huggingface.co/TelegramMessenger/TinyASR/resolve/",
            "0b8ad96c026b90e3d47e20fa2b3d7b0c87a68239/models/",
            $file
        )
    };
}

/// O reconhecedor e o detector de voz. Ficam comprimidos no disco, como vêm do repositório, e fora
/// da lista de modelos do Whisper.
pub const FILES: [Model; 2] = [
    Model {
        id: "tinyasr-en-es-it-pt",
        name: "tinyasr",
        note: "",
        file: "tinyasr-en-es-it-pt.tzf.gz",
        size: 32_201_841,
        memory: 0,
        card: 0,
        licence: "Apache-2.0",
        url: url!("en-es-it-pt.tzf.gz"),
        sha256: "7f2dcfcf16abd076769291aff538afa48ae08697c1ec69b90c7b9896f28b2e20",
    },
    Model {
        id: "tinyasr-silero-vad",
        name: "Silero VAD",
        note: "",
        file: "tinyasr-silero_vad.onnx.gz",
        size: 1_936_861,
        memory: 0,
        card: 0,
        licence: "MIT",
        url: url!("silero_vad.onnx.gz"),
        sha256: "4f4fd094f7d05a852d037c5c190c91fd2c0b87047f4f788da63ad7322e7fbc13",
    },
];
pub const SIZE: u64 = FILES[0].size + FILES[1].size;
/// O `id` no evento `download` e o nome do motor na sessão.
pub const ID: &str = "tinyasr";
/// Só processador.
pub const DEVICE: &str = "cpu";
/// Os idiomas do pacote `en-es-it-pt`.
const LANGS: [&str; 4] = ["pt", "en", "es", "it"];
const RATE: usize = tinyasr::SAMPLE_RATE as usize;
/// Áudio guardado para o agrupamento de vozes.
const KEEP: usize = 60 * RATE;

pub fn installed(dir: &Path) -> bool {
    FILES.iter().all(|f| f.installed(dir))
}

/// Bytes de um download interrompido que já estão em `dir`.
pub fn partial(dir: &Path) -> u64 {
    if installed(dir) {
        return 0;
    }
    let saved = |f: &Model| {
        if f.installed(dir) {
            f.size
        } else {
            crate::commands::partial(f, dir)
        }
    };
    FILES.iter().map(saved).sum()
}

/// O que a interface mostra do modelo.
#[derive(Serialize)]
pub struct Status {
    installed: bool,
    size: u64,
    partial: u64,
}

pub fn status(dir: &Path) -> Status {
    Status {
        installed: installed(dir),
        size: SIZE,
        partial: partial(dir),
    }
}

/// Baixa e confere os dois arquivos. `progress` recebe os bytes prontos e o total dos dois.
pub fn download(
    dir: &Path,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(u64, u64),
) -> prosa_local::Result<()> {
    let mut before = 0;
    for file in &FILES {
        prosa_local::download(file, dir, cancel, &mut |done, _| {
            progress(before + done, SIZE)
        })?;
        before += file.size;
    }
    Ok(())
}

/// O idioma da sessão: o de "Idioma falado" ou, em Automático, o primeiro do ditado que o modelo cobre.
pub fn language(spoken: &str, dictation: &[String]) -> Result<&'static str, String> {
    let covered = |tag: &str| {
        let base = tag.split(['-', '_']).next()?.to_ascii_lowercase();
        LANGS.into_iter().find(|l| *l == base)
    };
    let found = if spoken.is_empty() {
        dictation.iter().find_map(|tag| covered(tag))
    } else {
        covered(spoken)
    };
    found.ok_or_else(|| t!("As legendas instantâneas funcionam em português, inglês, espanhol e italiano. Escolha um deles em Idioma falado.").into())
}

/// Confere, antes de iniciar ou retomar, se o modelo está em `dir` e se cobre o idioma.
pub fn ready(dir: &Path, spoken: &str, dictation: &[String]) -> Result<&'static str, String> {
    if !installed(dir) {
        return Err(t!("Baixe o modelo das legendas instantâneas nas opções avançadas.").into());
    }
    language(spoken, dictation)
}

pub fn description(lang: &str) -> String {
    format!("{ID} · {lang}")
}

fn unopened() -> String {
    t!("Não foi possível abrir o modelo das legendas instantâneas. Baixe-o de novo nas opções avançadas.").into()
}

/// Abre o modelo de `dir`, descomprimido só na memória. Se não abrir, confere os arquivos: o que
/// estiver danificado é apagado e a opção volta a pedir o download.
pub fn open(dir: &Path) -> Result<tinyasr::Models, String> {
    let read = |file: &Model| {
        let mut bytes = Vec::new();
        flate2::read::GzDecoder::new(File::open(dir.join(file.file)).ok()?)
            .read_to_end(&mut bytes)
            .ok()?;
        Some(bytes)
    };
    let models = read(&FILES[0]).zip(read(&FILES[1])).and_then(|(asr, vad)| {
        let files = tinyasr::Files {
            asr: &asr,
            vad: &vad,
        };
        tinyasr::Models::load(files).ok()
    });
    models.ok_or_else(|| {
        for file in &FILES {
            let _ = prosa_local::verify(file, dir);
        }
        unopened()
    })
}

/// O que a pista ouviu.
pub struct Caption {
    pub text: String,
    /// Prévia: a próxima a substitui.
    pub provisional: bool,
    /// Distância entre a primeira palavra e o último bloco recebido.
    pub ago_ms: u64,
    /// O áudio da fala, para o agrupamento de vozes. Vazio na prévia e com as vozes desligadas.
    pub pcm: Vec<f32>,
}

/// Converte os eventos de uma sessão em legendas. O relógio é o das amostras entregues, o mesmo
/// dos horários das palavras.
struct Tape {
    voices: bool,
    /// As últimas amostras, no máximo [`KEEP`].
    pcm: VecDeque<f32>,
    heard: usize,
}

impl Tape {
    fn new(voices: bool) -> Self {
        Self {
            voices,
            pcm: VecDeque::new(),
            heard: 0,
        }
    }

    fn hear(&mut self, block: &[f32]) {
        self.heard += block.len();
        if self.voices {
            self.pcm.extend(block);
            let extra = self.pcm.len().saturating_sub(KEEP);
            self.pcm.drain(..extra);
        }
    }

    fn read(&self, events: Vec<Event>) -> Vec<Caption> {
        let caption = |event| match event {
            Event::Commit(words) => self.caption(&words, false),
            Event::Partial { open, tail } => self.caption(&[open, tail].concat(), true),
            // `Replace` só vem com o `tinypar`, que o Prosa não carrega; `Eou` é diagnóstico.
            Event::Replace(_) | Event::Eou { .. } => None,
        };
        events.into_iter().filter_map(caption).collect()
    }

    fn caption(&self, words: &[Word], provisional: bool) -> Option<Caption> {
        let (first, last) = (words.first()?, words.last()?);
        let sample = |seconds: f32| (f64::from(seconds) * RATE as f64).round() as usize;
        let start = sample(first.start).min(self.heard);
        let mut text = String::new();
        for word in words {
            if !word.join && !text.is_empty() {
                text.push(' ');
            }
            text.push_str(&word.text);
        }
        let pcm = if provisional {
            vec![]
        } else {
            // Uma frase mais longa que o áudio guardado fica com o que restou dela.
            let kept = self.heard - self.pcm.len();
            let at = |sample: usize| sample.clamp(kept, self.heard) - kept;
            let range = at(start)..at(sample(last.end)).max(at(start));
            self.pcm.range(range).copied().collect()
        };
        Some(Caption {
            text,
            provisional,
            ago_ms: ((self.heard - start) * 1000 / RATE) as u64,
            pcm,
        })
    }
}

/// Uma pista do Assistente lida pelo tinyasr: feixe 4, uma thread e o relógio real.
pub struct Track<'m> {
    session: tinyasr::Session<'m>,
    tape: Tape,
}

impl<'m> Track<'m> {
    /// `voices` guarda o áudio de cada fala para o agrupamento de vozes.
    pub fn new(models: &'m tinyasr::Models, lang: &str, voices: bool) -> Result<Self, String> {
        let start = Instant::now();
        let options = tinyasr::Options {
            clock: Some(Box::new(move || start.elapsed().as_secs_f64())),
            beam: 4,
            low_cpu: false,
            ..Default::default()
        };
        Ok(Self {
            session: tinyasr::Session::new(models, lang, options).map_err(|_| unopened())?,
            tape: Tape::new(voices),
        })
    }
}

impl Reader for Track<'_> {
    type Piece = Caption;

    // As prévias saem da mesma passagem que o texto definitivo: não há o que economizar.
    fn read(&mut self, pcm: &[f32], _fast: bool, _preview: bool) -> Vec<Caption> {
        self.tape.hear(pcm);
        self.tape.read(self.session.push(pcm))
    }

    fn close(&mut self) -> Vec<Caption> {
        self.tape.read(self.session.finish())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::{self, File};

    const MISSING: &str = "Baixe o modelo das legendas instantâneas nas opções avançadas.";
    const UNCOVERED: &str = "As legendas instantâneas funcionam em português, inglês, espanhol e italiano. Escolha um deles em Idioma falado.";
    const UNOPENED: &str = "Não foi possível abrir o modelo das legendas instantâneas. Baixe-o de novo nas opções avançadas.";

    fn word(text: &str, start: f32, end: f32, join: bool) -> Word {
        Word {
            text: text.into(),
            start,
            end,
            join,
        }
    }

    /// Cada amostra vale o próprio índice: o trecho devolvido diz de onde saiu.
    fn ramp(samples: usize) -> Vec<f32> {
        (0..samples).map(|i| i as f32).collect()
    }

    fn list(tags: &[&str]) -> Vec<String> {
        tags.iter().map(|t| t.to_string()).collect()
    }

    /// Um arquivo do tamanho certo, sem conteúdo: é o que `installed` confere.
    fn fake(dir: &Path, file: &Model) {
        let created = File::create(dir.join(file.file)).unwrap();
        created.set_len(file.size).unwrap();
    }

    #[test]
    fn o_catalogo_aponta_para_a_revisao_fixa_e_soma_34_mb() {
        // Pegaria: arquivo trocado, soma truncada, URL do ramo principal, entrada na lista do Whisper.
        let [asr, vad] = FILES;
        assert_eq!(
            (asr.id, asr.file, asr.size, asr.licence),
            (
                "tinyasr-en-es-it-pt",
                "tinyasr-en-es-it-pt.tzf.gz",
                32_201_841,
                "Apache-2.0"
            )
        );
        assert_eq!(
            (vad.id, vad.file, vad.size, vad.licence),
            (
                "tinyasr-silero-vad",
                "tinyasr-silero_vad.onnx.gz",
                1_936_861,
                "MIT"
            )
        );
        assert_eq!(SIZE, 34_138_702);
        assert_eq!(
            (ID, DEVICE, description("pt").as_str()),
            ("tinyasr", "cpu", "tinyasr · pt")
        );
        let base = "https://huggingface.co/TelegramMessenger/TinyASR/resolve/0b8ad96c026b90e3d47e20fa2b3d7b0c87a68239/models/";
        assert_eq!(asr.url, format!("{base}en-es-it-pt.tzf.gz"));
        assert_eq!(vad.url, format!("{base}silero_vad.onnx.gz"));
        assert!(asr.sha256.starts_with("7f2dcfcf") && asr.sha256.ends_with("8b2e20"));
        assert!(vad.sha256.starts_with("4f4fd094") && vad.sha256.ends_with("7fbc13"));
        for file in FILES {
            assert_eq!(file.sha256.len(), 64);
            assert!(file.sha256.bytes().all(|b| b.is_ascii_hexdigit()));
            assert_eq!((file.memory, file.card), (0, 0));
            assert!(prosa_local::model::by_id(file.id).is_none());
        }
    }

    #[test]
    fn eventos_viram_legendas_no_relogio_das_amostras_entregues() {
        // Pegaria: horário pelo fim da palavra, espaço antes de `join`, áudio de outro trecho,
        // prévia com áudio e linha para `Replace`, `Eou` ou prévia vazia.
        let mut tape = Tape::new(true);
        for block in ramp(48_000).chunks(800) {
            tape.hear(block);
        }
        let out = tape.read(vec![
            Event::Commit(vec![
                word("Olá", 1.0, 1.4, false),
                word("mundo.", 1.5, 2.5, false),
            ]),
            Event::Partial {
                open: vec![word("Bom", 2.6, 2.8, false)],
                tail: vec![word("dia", 2.8, 2.9, true)],
            },
            Event::Partial {
                open: vec![],
                tail: vec![],
            },
            Event::Replace(vec![word("Outra", 0.0, 1.0, false)]),
            Event::Eou { at: 2.9, p: 0.9 },
        ]);
        assert_eq!(out.len(), 2);
        let (line, preview) = (&out[0], &out[1]);
        assert_eq!(
            (line.text.as_str(), line.provisional, line.ago_ms),
            ("Olá mundo.", false, 2000)
        );
        assert_eq!(line.pcm.len(), 24_000);
        assert_eq!((line.pcm[0], line.pcm[23_999]), (16_000., 39_999.));
        assert_eq!(
            (preview.text.as_str(), preview.provisional, preview.ago_ms),
            ("Bomdia", true, 400)
        );
        assert!(preview.pcm.is_empty());
    }

    #[test]
    fn sem_as_vozes_a_pista_nao_guarda_audio() {
        let mut tape = Tape::new(false);
        tape.hear(&ramp(48_000));
        assert!(tape.pcm.is_empty());
        let out = tape.read(vec![Event::Commit(vec![word("Olá", 1.0, 1.4, false)])]);
        assert_eq!((out[0].text.as_str(), out[0].ago_ms), ("Olá", 2000));
        assert!(out[0].pcm.is_empty());
    }

    #[test]
    fn o_audio_guardado_nunca_passa_de_um_minuto() {
        let mut tape = Tape::new(true);
        for block in ramp(61 * RATE).chunks(800) {
            tape.hear(block);
            assert!(tape.pcm.len() <= 60 * RATE);
        }
        // Frase de 61 s: a voz recebe os 60 s que restaram e o horário continua o da primeira palavra.
        let long = tape.read(vec![Event::Commit(vec![
            word("Longa", 0.0, 0.5, false),
            word("frase.", 60.5, 61.0, false),
        ])]);
        assert_eq!(long[0].ago_ms, 61_000);
        assert_eq!(long[0].pcm.len(), 60 * RATE);
        assert_eq!(long[0].pcm[0], RATE as f32);
        // Palavra que termina depois do que foi entregue: vai até a última amostra.
        let ahead = tape.read(vec![Event::Commit(vec![word("fim", 60.5, 61.5, false)])]);
        assert_eq!(ahead[0].pcm.len(), RATE / 2);
        // Palavra inteira antes do começo guardado: não sobrou áudio dela.
        let gone = tape.read(vec![Event::Commit(vec![word("Antes", 0.2, 0.6, false)])]);
        assert_eq!((gone[0].ago_ms, gone[0].pcm.len()), (60_800, 0));
    }

    #[test]
    fn o_idioma_vem_do_falado_ou_do_primeiro_do_ditado_que_o_modelo_cobre() {
        // Pegaria: usar o primeiro idioma do ditado sem conferir, ignorar a região, preferir o ditado.
        assert_eq!(language("", &list(&["fr", "pt-BR"])), Ok("pt"));
        assert_eq!(language("es-419", &[]), Ok("es"));
        assert_eq!(language("en-US", &list(&["pt-BR"])), Ok("en"));
        assert_eq!(language("it", &[]), Ok("it"));
        for (spoken, dictation) in [
            ("fr", list(&["pt-BR"])),
            ("", list(&["fr", "de"])),
            ("", vec![]),
        ] {
            assert_eq!(language(spoken, &dictation), Err(UNCOVERED.into()));
        }
    }

    #[test]
    fn iniciar_exige_os_dois_arquivos_e_um_idioma_coberto() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        assert_eq!(ready(dir, "pt", &[]), Err(MISSING.into()));
        fake(dir, &FILES[0]);
        // Só o reconhecedor não basta.
        assert_eq!(ready(dir, "pt", &[]), Err(MISSING.into()));
        fake(dir, &FILES[1]);
        assert_eq!(ready(dir, "pt", &[]), Ok("pt"));
        assert_eq!(ready(dir, "", &list(&["fr", "pt-BR"])), Ok("pt"));
        assert_eq!(ready(dir, "fr", &[]), Err(UNCOVERED.into()));
        assert_eq!(ready(dir, "", &list(&["fr"])), Err(UNCOVERED.into()));
    }

    #[test]
    fn o_estado_soma_os_dois_arquivos_e_o_que_ja_chegou() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        let state = |dir: &Path| serde_json::to_value(status(dir)).unwrap();
        let expect = |installed: bool, partial: u64| serde_json::json!({ "installed": installed, "size": 34_138_702u64, "partial": partial });
        assert_eq!(state(dir), expect(false, 0));
        // Download cancelado no primeiro arquivo: o `.part` fica e a opção continua pedindo o download.
        let part = dir.join(format!("{}.part", FILES[0].file));
        fs::write(&part, [0; 7]).unwrap();
        assert_eq!(state(dir), expect(false, 7));
        fs::remove_file(part).unwrap();
        fake(dir, &FILES[0]);
        fs::write(dir.join(format!("{}.part", FILES[1].file)), [0; 5]).unwrap();
        assert_eq!(state(dir), expect(false, 32_201_846));
        fake(dir, &FILES[1]);
        assert_eq!(state(dir), expect(true, 0));
    }

    #[test]
    fn cancelar_interrompe_antes_de_pedir_qualquer_arquivo() {
        let tmp = tempfile::tempdir().unwrap();
        let result = download(tmp.path(), &AtomicBool::new(true), &mut |_, _| {
            panic!("nada foi baixado")
        });
        assert!(matches!(result, Err(prosa_local::Error::Cancelled)));
        assert!(!installed(tmp.path()));
    }

    #[test]
    fn modelo_que_nao_abre_passa_pela_conferencia_e_some() {
        // Pegaria: devolver o erro do tinyasr em inglês ou deixar o arquivo danificado no lugar.
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        for file in FILES {
            fs::write(dir.join(file.file), b"danificado").unwrap();
        }
        assert_eq!(open(dir).err(), Some(UNOPENED.into()));
        for file in FILES {
            assert!(!dir.join(file.file).exists(), "{} ficou", file.file);
        }
        // Sem arquivo nenhum a mensagem é a mesma.
        assert_eq!(open(dir).err(), Some(UNOPENED.into()));
    }

    fn folder() -> std::path::PathBuf {
        std::env::var_os("PROSA_TINYASR_DIR")
            .expect("defina PROSA_TINYASR_DIR")
            .into()
    }

    /// Rede: baixa do Hugging Face para `PROSA_TINYASR_DIR`.
    #[test]
    #[ignore]
    fn baixa_o_modelo() {
        let dir = folder();
        let mut steps = vec![];
        download(&dir, &AtomicBool::new(false), &mut |done, total| {
            steps.push((done, total))
        })
        .unwrap();
        assert!(installed(&dir));
        assert_eq!(partial(&dir), 0);
        for file in FILES {
            prosa_local::verify(&file, &dir).unwrap();
        }
        // O progresso é um só para os dois arquivos: nunca volta e termina no total.
        assert!(steps.iter().all(|(_, total)| *total == SIZE));
        assert!(steps.is_sorted());
        assert!(steps.contains(&(FILES[0].size, SIZE)));
        assert_eq!(steps.last(), Some(&(SIZE, SIZE)));
    }

    /// Precisa do modelo em `PROSA_TINYASR_DIR`; ver `baixa_o_modelo`.
    #[test]
    #[ignore]
    fn ouve_uma_fala() {
        let models = open(&folder()).unwrap();
        let mut track = Track::new(&models, "pt", false).unwrap();
        let wav = include_bytes!("../../../prosa-local/tests/audio/fala4.wav");
        let pcm: Vec<f32> = wav[44..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|b| i16::from_le_bytes(*b) as f32 / 32768.)
            .collect();
        let mut heard = vec![];
        for block in pcm.chunks(800) {
            heard.extend(track.read(block, false, true));
        }
        heard.extend(track.close());
        for caption in &heard {
            let kind = if caption.provisional {
                "prévia"
            } else {
                "linha"
            };
            println!("{kind} há {} ms: {}", caption.ago_ms, caption.text);
        }
        let first = heard.iter().position(|c| !c.provisional).expect("linha");
        assert!(heard[..first].iter().any(|c| c.provisional));
        let text: String = heard
            .iter()
            .filter(|c| !c.provisional)
            .map(|c| c.text.to_lowercase() + " ")
            .collect();
        let plain: String = text
            .chars()
            .filter(|c| c.is_alphanumeric() || *c == ' ')
            .collect();
        assert!(
            plain.contains("tráfego é pesado no centro da cidade"),
            "{text}"
        );
    }
}
