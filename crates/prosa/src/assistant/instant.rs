//! Legendas instantâneas (experimental): o texto ao vivo do Assistente pelo tinyasr, no processador.
//! O Whisper continua exigido para iniciar a escuta e continua fazendo a releitura.
use super::transcribe::Reader;
use prosa_i18n::t;
use prosa_local::model::Model;
use serde::Serialize;
use std::{
    collections::VecDeque, fs::File, io::Read, path::Path, sync::atomic::AtomicBool, time::Instant,
};
use tinyasr::{lid, Event, Word};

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

/// O reconhecedor, o detector de voz e o detector de idioma. Ficam comprimidos no disco, como vêm do
/// repositório, e fora da lista de modelos do Whisper.
pub const FILES: [Model; 3] = [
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
    Model {
        id: "tinyasr-tinylid",
        name: "tinylid",
        note: "",
        file: "tinyasr-tinylid.bin.gz",
        size: 3_877_996,
        memory: 0,
        card: 0,
        licence: "Apache-2.0",
        url: url!("tinylid.bin.gz"),
        sha256: "40237963d6012b31ac8a62a3efe887f0a1a1a07ed6dd99bf0b3e48b739029876",
    },
];
pub const SIZE: u64 = FILES[0].size + FILES[1].size + FILES[2].size;
/// O `id` no evento `download` e o nome do motor na sessão.
pub const ID: &str = "tinyasr";
/// Só processador.
pub const DEVICE: &str = "cpu";
/// Os idiomas do pacote `en-es-it-pt`, e os candidatos do detector de idioma.
const LANGS: [&str; 4] = ["pt", "en", "es", "it"];
/// "Idioma falado" em Automático: cada pista reconhece o idioma nos primeiros segundos de fala.
pub const AUTO: &str = "auto";
const RATE: usize = tinyasr::SAMPLE_RATE as usize;
/// Áudio guardado para o agrupamento de vozes.
const KEEP: usize = 60 * RATE;
/// Áudio guardado enquanto a pista espera o idioma.
const HOLD: usize = 30 * RATE;
/// Fala que decide o idioma com a probabilidade [`SURE`], e a que decide com qualquer uma.
const SOME: usize = 2 * RATE;
const ENOUGH: usize = 5 * RATE;
const SURE: f32 = 0.90;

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

/// Baixa e confere os arquivos que faltam. `progress` recebe os bytes prontos e o total dos três.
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

/// O idioma da escuta: o de "Idioma falado" ou, com ele vazio, [`AUTO`].
pub fn language(spoken: &str) -> Result<&'static str, String> {
    if spoken.is_empty() {
        return Ok(AUTO);
    }
    let base = spoken.split(['-', '_']).next().unwrap_or_default();
    let found = LANGS.into_iter().find(|l| l.eq_ignore_ascii_case(base));
    found.ok_or_else(|| t!("As legendas instantâneas funcionam em português, inglês, espanhol e italiano. Escolha um deles em Idioma falado.").into())
}

/// Confere, antes de iniciar ou retomar, se o modelo está em `dir` e se cobre o idioma.
pub fn ready(dir: &Path, spoken: &str) -> Result<&'static str, String> {
    if !installed(dir) {
        return Err(t!("Baixe o modelo das legendas instantâneas nas opções avançadas.").into());
    }
    language(spoken)
}

pub fn description(lang: &str) -> String {
    format!("{ID} · {lang}")
}

fn unopened() -> String {
    t!("Não foi possível abrir o modelo das legendas instantâneas. Baixe-o de novo nas opções avançadas.").into()
}

/// O reconhecedor e, em Automático, o detector de idioma.
pub struct Models {
    asr: tinyasr::Models,
    lid: Option<lid::Model>,
}

/// Abre o modelo de `dir`, descomprimido só na memória; o `tinylid`, só se `lang` é [`AUTO`]. Se
/// não abrir, confere os arquivos usados: o que estiver danificado é apagado e a opção volta a
/// pedir o download.
pub fn open(dir: &Path, lang: &str) -> Result<Models, String> {
    let auto = lang == AUTO;
    let read = |file: &Model| {
        let mut bytes = Vec::new();
        flate2::read::GzDecoder::new(File::open(dir.join(file.file)).ok()?)
            .read_to_end(&mut bytes)
            .ok()?;
        Some(bytes)
    };
    let load = || {
        let (asr, vad) = (read(&FILES[0])?, read(&FILES[1])?);
        let lid = if auto {
            let mut lid = lid::Model::from_bytes(&read(&FILES[2])?).ok()?;
            lid.set_vad(&vad).ok()?;
            Some(lid)
        } else {
            None
        };
        let files = tinyasr::Files {
            asr: &asr,
            vad: &vad,
        };
        let asr = tinyasr::Models::load(files).ok()?;
        Some(Models { asr, lid })
    };
    load().ok_or_else(|| {
        for file in &FILES[..if auto { 3 } else { 2 }] {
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

/// Quem reconhece o idioma de um trecho: o `tinylid` ou, nos testes, um roteiro.
pub trait Detector {
    /// Amostras de fala em `pcm`.
    fn speech(&self, pcm: &[f32]) -> usize;
    /// O idioma mais provável entre [`LANGS`] e a probabilidade. `None` sem fala.
    fn language(&self, pcm: &[f32]) -> Option<(String, f32)>;
}

impl Detector for lid::Model {
    fn speech(&self, pcm: &[f32]) -> usize {
        let ranges = self.speech_ranges(pcm).unwrap_or_default();
        ranges.iter().map(|(start, end)| end - start).sum()
    }

    fn language(&self, pcm: &[f32]) -> Option<(String, f32)> {
        self.detect(pcm, &LANGS)
    }
}

/// A espera de uma pista em Automático: guarda o áudio até o detector decidir o idioma.
struct Wait<'m, D> {
    detector: &'m D,
    /// As últimas amostras, no máximo [`HOLD`].
    pcm: VecDeque<f32>,
    /// Amostras que chegaram desde a última consulta ao detector.
    fresh: usize,
}

impl<D: Detector> Wait<'_, D> {
    /// Guarda o bloco e, a cada segundo de áudio novo, tenta decidir o idioma.
    fn hear(&mut self, block: &[f32]) -> Option<String> {
        self.pcm.extend(block);
        let extra = self.pcm.len().saturating_sub(HOLD);
        self.pcm.drain(..extra);
        self.fresh += block.len();
        if self.fresh < RATE {
            return None;
        }
        self.fresh = 0;
        let pcm = self.pcm.make_contiguous();
        let speech = self.detector.speech(pcm);
        if speech < SOME {
            return None;
        }
        let (lang, sure) = self.detector.language(pcm)?;
        (sure >= SURE || speech >= ENOUGH).then_some(lang)
    }

    /// O idioma do que foi guardado, quando a pista fecha antes da decisão.
    fn settle(&mut self) -> Option<String> {
        let (lang, _) = self.detector.language(self.pcm.make_contiguous())?;
        Some(lang)
    }
}

/// O que a pista usa de uma sessão do tinyasr.
pub trait Stream {
    fn push(&mut self, pcm: &[f32]) -> Vec<Event>;
    fn finish(&mut self) -> Vec<Event>;
}

impl Stream for tinyasr::Session<'_> {
    fn push(&mut self, pcm: &[f32]) -> Vec<Event> {
        tinyasr::Session::push(self, pcm)
    }

    fn finish(&mut self) -> Vec<Event> {
        tinyasr::Session::finish(self)
    }
}

/// Abre uma sessão no idioma dado.
type Open<'m, S> = Box<dyn Fn(&str) -> Option<S> + 'm>;

/// Uma pista do Assistente lida pelo tinyasr: feixe 4, uma thread e o relógio real. Em Automático,
/// a sessão só abre quando o detector decide o idioma, uma vez por pista.
pub struct Track<'m, S = tinyasr::Session<'m>, D = lid::Model> {
    open: Open<'m, S>,
    /// Em Automático, até a decisão.
    wait: Option<Wait<'m, D>>,
    session: Option<S>,
    tape: Tape,
}

impl<'m> Track<'m> {
    /// `lang` é um idioma do modelo ou [`AUTO`]. `voices` guarda o áudio de cada fala para o
    /// agrupamento de vozes.
    pub fn new(models: &'m Models, lang: &str, voices: bool) -> Result<Self, String> {
        let start = Instant::now();
        let open = move |lang: &str| {
            let options = tinyasr::Options {
                clock: Some(Box::new(move || start.elapsed().as_secs_f64())),
                beam: 4,
                low_cpu: false,
                ..Default::default()
            };
            tinyasr::Session::new(&models.asr, lang, options).ok()
        };
        // Depois da decisão não há a quem devolver o erro: o pacote precisa cobrir os candidatos.
        let covered = models.asr.langs();
        if lang == AUTO && !LANGS.iter().all(|l| covered.contains(l)) {
            return Err(unopened());
        }
        Self::with(Box::new(open), models.lid.as_ref(), lang, voices)
    }
}

impl<'m, S: Stream, D: Detector> Track<'m, S, D> {
    fn with(
        open: Open<'m, S>,
        detector: Option<&'m D>,
        lang: &str,
        voices: bool,
    ) -> Result<Self, String> {
        let (wait, session) = if lang == AUTO {
            let wait = Wait {
                detector: detector.ok_or_else(unopened)?,
                pcm: VecDeque::new(),
                fresh: 0,
            };
            (Some(wait), None)
        } else {
            (None, Some(open(lang).ok_or_else(unopened)?))
        };
        Ok(Self {
            open,
            wait,
            session,
            tape: Tape::new(voices),
        })
    }

    /// Abre a sessão no idioma decidido e entrega a ela, de uma vez, o áudio guardado.
    fn start(&mut self, lang: &str) -> Vec<Caption> {
        let held = self.wait.take().map(|wait| Vec::from(wait.pcm));
        self.session = (self.open)(lang);
        self.push(&held.unwrap_or_default())
    }

    fn push(&mut self, pcm: &[f32]) -> Vec<Caption> {
        let Some(session) = &mut self.session else {
            return vec![];
        };
        self.tape.hear(pcm);
        self.tape.read(session.push(pcm))
    }
}

impl<S: Stream, D: Detector> Reader for Track<'_, S, D> {
    type Piece = Caption;

    // As prévias saem da mesma passagem que o texto definitivo: não há o que economizar.
    fn read(&mut self, pcm: &[f32], _fast: bool, _preview: bool) -> Vec<Caption> {
        let Some(wait) = &mut self.wait else {
            return self.push(pcm);
        };
        match wait.hear(pcm) {
            Some(lang) => self.start(&lang),
            None => vec![],
        }
    }

    fn close(&mut self) -> Vec<Caption> {
        // Fechada antes da decisão: decide com o que houver, ou não publica nada.
        let lang = self.wait.as_mut().and_then(Wait::settle);
        let mut out = lang.map_or(vec![], |lang| self.start(&lang));
        self.wait = None;
        if let Some(session) = &mut self.session {
            out.extend(self.tape.read(session.finish()));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        cell::{Cell, RefCell},
        fs::{self, File},
        rc::Rc,
    };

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

    /// Áudio sem fala para o detector falso. Cada amostra vale o próprio índice em milionésimos: o
    /// trecho entregue diz de onde saiu.
    fn quiet(from: usize, samples: usize) -> Vec<f32> {
        (from..from + samples).map(|i| i as f32 / 1e6).collect()
    }

    /// Fala para o detector falso: cada amostra vale a posição do idioma em `LANGS`, mais um.
    fn voice(lang: &str, samples: usize) -> Vec<f32> {
        let at = LANGS.iter().position(|l| *l == lang).unwrap();
        vec![(at + 1) as f32; samples]
    }

    /// Detector falso: fala é toda amostra de valor 1 ou mais, e o idioma é o da primeira delas.
    struct Ear {
        sure: f32,
        /// O tamanho do áudio em cada consulta.
        asked: RefCell<Vec<usize>>,
        guessed: Cell<usize>,
    }

    impl Ear {
        fn new(sure: f32) -> Self {
            Self {
                sure,
                asked: RefCell::default(),
                guessed: Cell::default(),
            }
        }
    }

    impl Detector for Ear {
        fn speech(&self, pcm: &[f32]) -> usize {
            self.asked.borrow_mut().push(pcm.len());
            pcm.iter().filter(|s| **s >= 1.).count()
        }

        fn language(&self, pcm: &[f32]) -> Option<(String, f32)> {
            self.guessed.set(self.guessed.get() + 1);
            let first = pcm.iter().find(|s| **s >= 1.)?;
            Some((LANGS[*first as usize - 1].into(), self.sure))
        }
    }

    /// O que as sessões falsas de uma pista receberam.
    #[derive(Default)]
    struct Log {
        opened: Vec<String>,
        /// O tamanho e a primeira amostra de cada entrega.
        pushed: Vec<(usize, f32)>,
        finished: usize,
    }

    /// Sessão falsa: uma prévia a cada entrega e uma linha ao fechar.
    struct Fake(Rc<RefCell<Log>>);

    impl Stream for Fake {
        fn push(&mut self, pcm: &[f32]) -> Vec<Event> {
            self.0.borrow_mut().pushed.push((pcm.len(), pcm[0]));
            vec![Event::Partial {
                open: vec![word("ouvindo", 0.0, 0.1, false)],
                tail: vec![],
            }]
        }

        fn finish(&mut self) -> Vec<Event> {
            self.0.borrow_mut().finished += 1;
            vec![Event::Commit(vec![word("fim", 0.0, 0.1, false)])]
        }
    }

    type Lane<'e> = Track<'e, Fake, Ear>;

    fn opener(log: &Rc<RefCell<Log>>) -> Open<'static, Fake> {
        let log = log.clone();
        Box::new(move |lang: &str| {
            log.borrow_mut().opened.push(lang.into());
            Some(Fake(log.clone()))
        })
    }

    /// Uma pista com sessões falsas em `lang`, e o que elas receberam.
    fn lane<'e>(ear: &'e Ear, lang: &str) -> (Lane<'e>, Rc<RefCell<Log>>) {
        let log = Rc::<RefCell<Log>>::default();
        let track = Track::with(opener(&log), Some(ear), lang, false);
        (track.unwrap(), log)
    }

    /// Entrega o áudio em blocos de 800 amostras e devolve quantas legendas saíram em cada um.
    fn feed(track: &mut Lane, pcm: &[f32]) -> Vec<usize> {
        let blocks = pcm.chunks(800);
        blocks.map(|b| track.read(b, false, true).len()).collect()
    }

    fn texts(captions: &[Caption]) -> Vec<&str> {
        captions.iter().map(|c| c.text.as_str()).collect()
    }

    /// Um arquivo do tamanho certo, sem conteúdo: é o que `installed` confere.
    fn fake(dir: &Path, file: &Model) {
        let created = File::create(dir.join(file.file)).unwrap();
        created.set_len(file.size).unwrap();
    }

    #[test]
    fn o_catalogo_aponta_para_a_revisao_fixa_e_soma_38_mb() {
        // Pegaria: arquivo trocado, soma truncada, URL do ramo principal, entrada na lista do Whisper.
        let [asr, vad, lid] = FILES;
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
        assert_eq!(
            (lid.id, lid.file, lid.size, lid.licence),
            (
                "tinyasr-tinylid",
                "tinyasr-tinylid.bin.gz",
                3_877_996,
                "Apache-2.0"
            )
        );
        assert_eq!(SIZE, 38_016_698);
        assert_eq!(
            (ID, DEVICE, description("pt").as_str()),
            ("tinyasr", "cpu", "tinyasr · pt")
        );
        assert_eq!(description(AUTO), "tinyasr · auto");
        let base = "https://huggingface.co/TelegramMessenger/TinyASR/resolve/0b8ad96c026b90e3d47e20fa2b3d7b0c87a68239/models/";
        assert_eq!(asr.url, format!("{base}en-es-it-pt.tzf.gz"));
        assert_eq!(vad.url, format!("{base}silero_vad.onnx.gz"));
        assert_eq!(lid.url, format!("{base}tinylid.bin.gz"));
        assert!(asr.sha256.starts_with("7f2dcfcf") && asr.sha256.ends_with("8b2e20"));
        assert!(vad.sha256.starts_with("4f4fd094") && vad.sha256.ends_with("7fbc13"));
        assert_eq!(
            lid.sha256,
            "40237963d6012b31ac8a62a3efe887f0a1a1a07ed6dd99bf0b3e48b739029876"
        );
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
    fn o_idioma_vem_do_falado_e_vazio_e_automatico() {
        // Pegaria: escolher um idioma em Automático sem ouvir, ignorar a região, aceitar outro idioma.
        assert_eq!(language(""), Ok("auto"));
        assert_eq!(language("pt-BR"), Ok("pt"));
        assert_eq!(language("es-419"), Ok("es"));
        assert_eq!(language("en-US"), Ok("en"));
        assert_eq!(language("it"), Ok("it"));
        for spoken in ["fr", "de-DE"] {
            assert_eq!(language(spoken), Err(UNCOVERED.into()));
        }
    }

    #[test]
    fn iniciar_exige_os_tres_arquivos_e_um_idioma_coberto() {
        let tmp = tempfile::tempdir().unwrap();
        assert_eq!(ready(tmp.path(), "pt"), Err(MISSING.into()));
        // Faltando qualquer um dos três, com idioma escolhido ou em Automático.
        for missing in FILES {
            let tmp = tempfile::tempdir().unwrap();
            for file in FILES.iter().filter(|f| f.id != missing.id) {
                fake(tmp.path(), file);
            }
            for spoken in ["pt", ""] {
                let result = ready(tmp.path(), spoken);
                assert_eq!(result, Err(MISSING.into()), "sem {}", missing.file);
            }
        }
        for file in &FILES {
            fake(tmp.path(), file);
        }
        assert_eq!(ready(tmp.path(), ""), Ok("auto"));
        assert_eq!(ready(tmp.path(), "pt-BR"), Ok("pt"));
        assert_eq!(ready(tmp.path(), "fr"), Err(UNCOVERED.into()));
    }

    #[test]
    fn o_estado_soma_os_tres_arquivos_e_o_que_ja_chegou() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        let state = |dir: &Path| serde_json::to_value(status(dir)).unwrap();
        let expect = |installed: bool, partial: u64| serde_json::json!({ "installed": installed, "size": 38_016_698u64, "partial": partial });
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
        // Quem baixou o modelo antes do `tinylid` tem só os dois primeiros: falta o terceiro.
        assert_eq!(state(dir), expect(false, 34_138_702));
        fs::write(dir.join(format!("{}.part", FILES[2].file)), [0; 3]).unwrap();
        assert_eq!(state(dir), expect(false, 34_138_705));
        fake(dir, &FILES[2]);
        assert_eq!(state(dir), expect(true, 0));
    }

    #[test]
    fn em_automatico_a_pista_espera_o_detector_decidir() {
        // Pegaria: abrir a sessão antes de ouvir, decidir com menos de 2 s de fala, consultar o
        // detector a cada bloco, entregar o áudio guardado aos pedaços e detectar de novo depois.
        let ear = Ear::new(0.90);
        let (mut track, log) = lane(&ear, AUTO);
        let audio = [quiet(0, 16_000), voice("en", 32_000)].concat();
        let (before, last) = audio.split_at(47_200);
        assert_eq!(feed(&mut track, before), [0; 59]);
        assert!(log.borrow().opened.is_empty() && log.borrow().pushed.is_empty());
        // Na segunda consulta havia 1 s de fala: o detector nem foi perguntado sobre o idioma.
        assert_eq!(*ear.asked.borrow(), [16_000, 32_000]);
        assert_eq!(ear.guessed.get(), 0);
        // Com 2 s de fala e 0,90 decide: a sessão abre no idioma ouvido e recebe tudo de uma vez.
        let out = track.read(last, false, true);
        assert_eq!(texts(&out), ["ouvindo"]);
        assert_eq!((out[0].provisional, out[0].ago_ms), (true, 3000));
        assert_eq!(*ear.asked.borrow(), [16_000, 32_000, 48_000]);
        assert_eq!(ear.guessed.get(), 1);
        assert_eq!(log.borrow().opened, ["en"]);
        assert_eq!(log.borrow().pushed, [(48_000, 0.)]);
        // Depois disso o áudio segue direto e a pista não detecta de novo, nem com outro idioma.
        assert_eq!(feed(&mut track, &voice("pt", 32_000)), [1; 40]);
        assert_eq!((ear.asked.borrow().len(), ear.guessed.get()), (3, 1));
        assert_eq!(log.borrow().opened, ["en"]);
        assert_eq!(log.borrow().pushed.len(), 41);
        assert_eq!(log.borrow().pushed[1], (800, 1.));
        assert_eq!(texts(&track.close()), ["fim"]);
        assert_eq!(log.borrow().finished, 1);
    }

    #[test]
    fn sem_certeza_a_pista_espera_cinco_segundos_de_fala() {
        // Pegaria: aceitar 0,89 com 2 s de fala, ou exigir certeza de quem já falou 5 s.
        for sure in [0.89, 0.10] {
            let ear = Ear::new(sure);
            let (mut track, log) = lane(&ear, AUTO);
            let audio = voice("it", 80_000);
            let (before, last) = audio.split_at(79_200);
            assert_eq!(feed(&mut track, before), [0; 99], "{sure}");
            assert!(log.borrow().opened.is_empty(), "{sure}");
            // Com 2, 3 e 4 s de fala o detector respondeu e a pista continuou esperando.
            assert_eq!((ear.asked.borrow().len(), ear.guessed.get()), (4, 3));
            assert_eq!(feed(&mut track, last), [1], "{sure}");
            assert_eq!((ear.asked.borrow().len(), ear.guessed.get()), (5, 4));
            assert_eq!(log.borrow().opened, ["it"]);
            assert_eq!(log.borrow().pushed, [(80_000, 4.)]);
        }
    }

    #[test]
    fn a_espera_guarda_so_os_ultimos_trinta_segundos() {
        // Pegaria: guardar tudo desde o começo, decidir ou publicar no silêncio, entregar o começo
        // em vez do fim do áudio.
        let ear = Ear::new(1.0);
        let (mut track, log) = lane(&ear, AUTO);
        for block in quiet(0, 640_000).chunks(800) {
            assert!(track.read(block, false, true).is_empty());
            assert!(track.wait.as_ref().unwrap().pcm.len() <= 480_000);
        }
        assert_eq!((ear.asked.borrow().len(), ear.guessed.get()), (40, 0));
        assert_eq!(ear.asked.borrow().last(), Some(&480_000));
        assert!(log.borrow().opened.is_empty());
        let out: usize = feed(&mut track, &voice("es", 32_000)).iter().sum();
        // A sessão recebe só os 30 s guardados: os 28 últimos de silêncio e os 2 de fala.
        assert_eq!(out, 1);
        assert_eq!(log.borrow().opened, ["es"]);
        assert_eq!(log.borrow().pushed, [(480_000, quiet(192_000, 1)[0])]);
        assert_eq!(track.tape.heard, 480_000);
    }

    #[test]
    fn fechar_antes_da_decisao_decide_com_o_que_houver() {
        // Pegaria: perder a fala curta de quem fechou cedo, ou abrir uma sessão para o silêncio.
        let ear = Ear::new(0.10);
        let (mut track, log) = lane(&ear, AUTO);
        let audio = [quiet(0, 8_000), voice("es", 8_000)].concat();
        assert_eq!(feed(&mut track, &audio), [0; 20]);
        assert_eq!((ear.asked.borrow().len(), ear.guessed.get()), (1, 0));
        assert_eq!(texts(&track.close()), ["ouvindo", "fim"]);
        assert_eq!(log.borrow().opened, ["es"]);
        assert_eq!(log.borrow().pushed, [(16_000, 0.)]);
        assert_eq!(log.borrow().finished, 1);

        let (mut track, log) = lane(&ear, AUTO);
        assert_eq!(feed(&mut track, &quiet(0, 24_000)), [0; 30]);
        assert!(track.close().is_empty());
        let log = log.borrow();
        assert!(log.opened.is_empty() && log.pushed.is_empty());
        assert_eq!(log.finished, 0);
    }

    #[test]
    fn com_idioma_explicito_a_pista_nao_espera_nem_consulta_o_detector() {
        // Pegaria: guardar o primeiro segundo de quem escolheu o idioma, ou exigir o `tinylid`.
        let ear = Ear::new(1.0);
        let (mut track, log) = lane(&ear, "es");
        assert_eq!(log.borrow().opened, ["es"]);
        assert_eq!(feed(&mut track, &voice("en", 48_000)), [1; 60]);
        assert_eq!(log.borrow().pushed.len(), 60);
        assert_eq!(log.borrow().pushed[0], (800, 2.));
        assert_eq!(log.borrow().opened, ["es"]);
        assert!(ear.asked.borrow().is_empty());
        assert_eq!(ear.guessed.get(), 0);
        // Sem detector a pista de idioma explícito abre; a de Automático, não.
        let log = Rc::default();
        assert!(Lane::with(opener(&log), None, "pt", false).is_ok());
        let auto = Lane::with(opener(&log), None, AUTO, false);
        assert_eq!(auto.err(), Some(UNOPENED.into()));
        // Sessão que não abre é erro na hora, não uma pista muda.
        let closed = Lane::with(Box::new(|_: &str| None), Some(&ear), "pt", false);
        assert_eq!(closed.err(), Some(UNOPENED.into()));
    }

    #[test]
    fn cada_pista_decide_o_proprio_idioma() {
        // Pegaria: uma decisão só para as duas pistas.
        let ear = Ear::new(0.95);
        let (mut system, heard) = lane(&ear, AUTO);
        let (mut mic, said) = lane(&ear, AUTO);
        let (english, portuguese) = (voice("en", 32_000), voice("pt", 32_000));
        for (theirs, mine) in english.chunks(800).zip(portuguese.chunks(800)) {
            let _ = system.read(theirs, false, true);
            let _ = mic.read(mine, false, true);
        }
        assert_eq!(heard.borrow().opened, ["en"]);
        assert_eq!(said.borrow().opened, ["pt"]);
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
        let damage = || {
            for file in FILES {
                fs::write(dir.join(file.file), b"danificado").unwrap();
            }
        };
        let left = || FILES.map(|file| dir.join(file.file).exists());
        damage();
        // Com idioma explícito o `tinylid` não é aberto nem conferido: fica como estava.
        assert_eq!(open(dir, "pt").err(), Some(UNOPENED.into()));
        assert_eq!(left(), [false, false, true]);
        // Em Automático os três são abertos, e o que estiver danificado some.
        damage();
        assert_eq!(open(dir, AUTO).err(), Some(UNOPENED.into()));
        assert_eq!(left(), [false, false, false]);
        // Sem arquivo nenhum a mensagem é a mesma.
        assert_eq!(open(dir, AUTO).err(), Some(UNOPENED.into()));
        assert_eq!(open(dir, "pt").err(), Some(UNOPENED.into()));
    }

    fn folder() -> std::path::PathBuf {
        std::env::var_os("PROSA_TINYASR_DIR")
            .expect("defina PROSA_TINYASR_DIR")
            .into()
    }

    /// Uma cópia do modelo de `PROSA_TINYASR_DIR` com o `tinylid` danificado.
    fn damaged_lid() -> tempfile::TempDir {
        let tmp = tempfile::tempdir().unwrap();
        for file in &FILES[..2] {
            fs::copy(folder().join(file.file), tmp.path().join(file.file)).unwrap();
        }
        fs::write(tmp.path().join(FILES[2].file), b"danificado").unwrap();
        tmp
    }

    /// As amostras de um WAV de 16 kHz, mono, 16 bits, com o cabeçalho de 44 bytes.
    fn samples(wav: &[u8]) -> Vec<f32> {
        let pairs = wav[44..].as_chunks::<2>().0.iter();
        pairs
            .map(|b| i16::from_le_bytes(*b) as f32 / 32768.)
            .collect()
    }

    /// Passa o áudio em blocos de 800 amostras por uma pista em Automático e a fecha. Devolve o
    /// idioma de cada sessão aberta e as legendas.
    fn detect(models: &Models, name: &str, pcm: &[f32]) -> (Vec<String>, Vec<Caption>) {
        let mut track = Track::new(models, AUTO, false).unwrap();
        let langs = Rc::new(RefCell::new(vec![]));
        let open = std::mem::replace(&mut track.open, Box::new(|_: &str| None));
        track.open = {
            let langs = langs.clone();
            Box::new(move |lang: &str| {
                langs.borrow_mut().push(lang.to_string());
                open(lang)
            })
        };
        let (mut heard, mut decided) = (vec![], None);
        for (i, block) in pcm.chunks(800).enumerate() {
            heard.extend(track.read(block, false, true));
            if decided.is_none() && !langs.borrow().is_empty() {
                decided = Some((i + 1) * 800);
            }
        }
        heard.extend(track.close());
        let langs = langs.take();
        match decided {
            Some(at) => println!("{name}: {langs:?} aos {:.1} s", at as f32 / RATE as f32),
            None => println!("{name}: {langs:?} ao fechar"),
        }
        for caption in heard.iter().filter(|c| !c.provisional) {
            println!("  linha há {} ms: {}", caption.ago_ms, caption.text);
        }
        (langs, heard)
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
        // O progresso é um só para os três arquivos: nunca volta e termina no total.
        assert!(steps.iter().all(|(_, total)| *total == SIZE));
        assert!(steps.is_sorted());
        assert!(steps.contains(&(FILES[0].size, SIZE)));
        assert!(steps.contains(&(FILES[0].size + FILES[1].size, SIZE)));
        assert_eq!(steps.last(), Some(&(SIZE, SIZE)));
        // Quem já tinha os dois primeiros baixa só o `tinylid`, e o progresso parte do que havia.
        fs::remove_file(dir.join(FILES[2].file)).unwrap();
        assert_eq!((installed(&dir), partial(&dir)), (false, 34_138_702));
        let mut rest = vec![];
        download(&dir, &AtomicBool::new(false), &mut |done, total| {
            rest.push((done, total))
        })
        .unwrap();
        assert!(installed(&dir));
        prosa_local::verify(&FILES[2], &dir).unwrap();
        assert!(rest.is_sorted());
        assert!(
            rest.first() >= Some(&(34_138_702, SIZE)),
            "{:?}",
            rest.first()
        );
        assert_eq!(rest.last(), Some(&(SIZE, SIZE)));
    }

    /// Precisa do modelo em `PROSA_TINYASR_DIR`; ver `baixa_o_modelo`. `PROSA_TINYASR_EN_WAV`, se
    /// definido, aponta um WAV de 16 kHz mono em inglês.
    #[test]
    #[ignore]
    fn detecta_o_idioma() {
        let models = open(&folder(), AUTO).unwrap();
        let wav = include_bytes!("../../../prosa-local/tests/audio/fala4.wav");
        let (langs, heard) = detect(&models, "fala4.wav", &samples(wav));
        assert_eq!(langs, ["pt"]);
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
        if let Some(path) = std::env::var_os("PROSA_TINYASR_EN_WAV") {
            let (langs, _) = detect(&models, "inglês", &samples(&fs::read(path).unwrap()));
            assert_eq!(langs, ["en"]);
        }
        // `tinylid` que não abre: a mensagem é a de não abrir, ele some e os outros dois ficam.
        let tmp = damaged_lid();
        assert_eq!(open(tmp.path(), AUTO).err(), Some(UNOPENED.into()));
        let left = FILES.map(|file| tmp.path().join(file.file).exists());
        assert_eq!(left, [true, true, false]);
    }

    /// Precisa do modelo em `PROSA_TINYASR_DIR`; ver `baixa_o_modelo`.
    #[test]
    #[ignore]
    fn ouve_uma_fala() {
        // Com idioma explícito o `tinylid` não é aberto: danificado, não atrapalha e fica onde está.
        let tmp = damaged_lid();
        let models = open(tmp.path(), "pt").unwrap();
        assert!(tmp.path().join(FILES[2].file).exists());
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
