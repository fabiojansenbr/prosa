//! Modelos do Whisper que o Prosa oferece, todos do repositório oficial do whisper.cpp.
use crate::device::{Backend, Device};
use prosa_i18n::nt;
use std::{
    fs::File,
    io::{BufReader, Read},
    path::Path,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Model {
    /// Identificador para os ajustes.
    pub id: &'static str,
    /// Nome para mostrar.
    pub name: &'static str,
    /// Uma frase sobre quando escolher.
    pub note: &'static str,
    pub file: &'static str,
    /// Bytes do download, iguais aos do disco.
    pub size: u64,
    /// Maior uso de memória medido no Mac, em bytes: na placa para os dois primeiros, no processador
    /// para os outros.
    pub memory: u64,
    /// O teto numa placa com Vulkan, em bytes: o driver da NVIDIA guarda para si bem mais do que o
    /// motor pede. O do primeiro foi medido no app; o dos outros é estimado, como conta o INTEGRACAO.md.
    pub card: u64,
    pub licence: &'static str,
    pub url: &'static str,
    pub sha256: &'static str,
}

/// Revisão fixa do repositório: o arquivo de amanhã é o mesmo que foi conferido.
macro_rules! url {
    ($file:literal) => {
        concat!(
            "https://huggingface.co/ggerganov/whisper.cpp/resolve/",
            "5359861c739e955e79d9a303bcbc70fb988958b1/",
            $file
        )
    };
}

/// Do mais preciso ao mais leve.
pub const MODELS: [Model; 5] = [
    Model {
        id: "large-v3-turbo-q8_0",
        name: nt!("Preciso"),
        note: nt!("O melhor texto. Pede placa de vídeo."),
        file: "ggml-large-v3-turbo-q8_0.bin",
        size: 874_188_075,
        memory: 1_210_000_000,
        card: 2_100_000_000,
        licence: "MIT",
        url: url!("ggml-large-v3-turbo-q8_0.bin"),
        sha256: "317eb69c11673c9de1e1f0d459b253999804ec71ac4c23c17ecf5fbe24e259a1",
    },
    Model {
        id: "large-v3-turbo-q5_0",
        name: nt!("Preciso compacto"),
        note: nt!("O mesmo texto, um pouco mais lento e com menos memória."),
        file: "ggml-large-v3-turbo-q5_0.bin",
        size: 574_041_195,
        memory: 840_000_000,
        card: 1_700_000_000,
        licence: "MIT",
        url: url!("ggml-large-v3-turbo-q5_0.bin"),
        sha256: "394221709cd5ad1f40c46e6031ca61bce88931e6e088c188294c6d5a55ffa7e2",
    },
    Model {
        id: "small-q8_0",
        name: nt!("Equilibrado"),
        note: nt!("Para computador sem placa de vídeo."),
        file: "ggml-small-q8_0.bin",
        size: 264_464_607,
        memory: 840_000_000,
        card: 2_000_000_000,
        licence: "MIT",
        url: url!("ggml-small-q8_0.bin"),
        sha256: "49c8fb02b65e6049d5fa6c04f81f53b867b5ec9540406812c643f177317f779f",
    },
    Model {
        id: "small-q5_1",
        name: nt!("Equilibrado compacto"),
        note: nt!("Como o Equilibrado, com menos memória."),
        file: "ggml-small-q5_1.bin",
        size: 190_085_487,
        memory: 730_000_000,
        card: 1_400_000_000,
        licence: "MIT",
        url: url!("ggml-small-q5_1.bin"),
        sha256: "ae85e4a935d7a567bd102fe55afc16bb595bdb618e11b2fc7591bc08120411bb",
    },
    Model {
        id: "base-q8_0",
        name: nt!("Leve"),
        note: nt!("Para computador antigo. Erra bem mais."),
        file: "ggml-base-q8_0.bin",
        size: 81_768_585,
        memory: 420_000_000,
        card: 1_400_000_000,
        licence: "MIT",
        url: url!("ggml-base-q8_0.bin"),
        sha256: "c577b9a86e7e048a0b7eada054f4dd79a56bbfa911fbdacf900ac5b567cbb7d9",
    },
];

pub fn by_id(id: &str) -> Option<&'static Model> {
    MODELS.iter().find(|m| m.id == id)
}

impl Model {
    /// Memória que o modelo ocupa em `device`, em bytes.
    pub fn memory_on(&self, device: &Device) -> u64 {
        match device.backend {
            Backend::Vulkan | Backend::Cuda => self.card,
            Backend::Metal | Backend::Cpu => self.memory,
        }
    }

    /// O arquivo já está em `dir`? Só recebe este nome depois de conferido.
    pub fn installed(&self, dir: &Path) -> bool {
        let file = dir.join(self.file);
        file.metadata()
            .is_ok_and(|m| m.is_file() && m.len() == self.size)
    }
}

/// Modelo a sugerir para o melhor aparelho encontrado, sem ainda ter medido nada.
///
/// Placa dedicada e Apple Silicon dão conta do modelo mais preciso. Processador e vídeo integrado
/// ficam com o `small`: o preciso levaria segundos. Depois de baixar, [`crate::Engine::warm_up`] diz
/// a velocidade de verdade, e [`Model::lighter`] é a saída se ela for ruim.
pub fn recommended(device: &Device) -> &'static Model {
    let slow = device.integrated && device.backend != Backend::Metal;
    if device.backend == Backend::Cpu || slow {
        return &MODELS[2];
    }
    // Num Mac a memória é a mesma dos outros programas: com 8 GB, fica o compacto.
    let small_mac = device.backend == Backend::Metal && device.memory_total < 12 << 30;
    let from = usize::from(small_mac);
    let fit = MODELS[from..3].iter().find(|m| device.fits(m.size));
    fit.unwrap_or(&MODELS[2])
}

impl Model {
    /// O próximo modelo mais leve, para quando este ficou lento neste computador.
    pub fn lighter(&self) -> Option<&'static Model> {
        let next = match self.id {
            "large-v3-turbo-q8_0" | "large-v3-turbo-q5_0" => "small-q8_0",
            "small-q8_0" | "small-q5_1" => "base-q8_0",
            _ => return None,
        };
        by_id(next)
    }
}

/// O arquivo tem o começo de um modelo do Whisper e o tamanho que esse começo promete? O whisper.cpp
/// confia nesses números, e um deles errado derruba o programa inteiro.
pub(crate) fn plausible(path: &Path) -> bool {
    let Ok(file) = File::open(path) else {
        return false;
    };
    let len = file.metadata().map_or(0, |m| m.len());
    describes_whisper(&mut BufReader::new(file), len).unwrap_or(false)
}

fn describes_whisper(file: &mut impl Read, len: u64) -> std::io::Result<bool> {
    let mut number = [0; 4];
    let mut next = |file: &mut dyn Read| {
        file.read_exact(&mut number)?;
        Ok::<u64, std::io::Error>(u32::from_le_bytes(number).into())
    };
    let mut head = [0; 14];
    for n in &mut head {
        *n = next(file)?;
    }
    let [magic, vocab, audio_ctx, state, heads, layers, text_ctx, text_state, text_heads, text_layers, mels, kind, filters, bins] =
        head;
    let known = magic == 0x6767_6d6c
        && (51_864..=51_866).contains(&vocab)
        && (audio_ctx, text_ctx) == (1_500, 448)
        && [384, 512, 768, 1_024, 1_280].contains(&state)
        && (text_state, text_heads) == (state, heads)
        && heads == state / 64
        && [4, 6, 12, 24, 32].contains(&layers)
        && (1..=32).contains(&text_layers)
        && [80, 128].contains(&mels)
        && matches!(kind % 1_000, 0..=3 | 7..=14)
        && (filters, bins) == (mels, 201);
    if !known {
        return Ok(false);
    }
    // Nem o formato mais apertado gasta menos de 2,5 bits por peso.
    let weights = state * state * (12 * layers + 16 * text_layers) + vocab * state;
    if len < weights * 5 / 16 {
        return Ok(false);
    }
    let skip = |file: &mut dyn Read, bytes: u64| {
        std::io::copy(&mut file.take(bytes), &mut std::io::sink())
    };
    skip(file, filters * bins * 4)?;
    let words = next(file)?;
    for _ in 0..words.min(vocab) {
        let size = next(file)?;
        if size > 256 {
            return Ok(false);
        }
        skip(file, size)?;
    }
    Ok(words <= vocab)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// O começo de um `base`, com um vocabulário de uma palavra só.
    fn header() -> Vec<u8> {
        let numbers = [
            0x6767_6d6c,
            51_865,
            1_500,
            512,
            8,
            6,
            448,
            512,
            8,
            6,
            80,
            2_007,
            80,
            201,
        ];
        let mut out: Vec<u8> = numbers.into_iter().flat_map(u32::to_le_bytes).collect();
        out.resize(out.len() + 80 * 201 * 4, 0);
        out.extend([1u32, 2].into_iter().flat_map(u32::to_le_bytes));
        out.extend(b"oi");
        out
    }

    #[test]
    fn only_a_whisper_file_reaches_the_engine() {
        const SIZE: u64 = 81_768_585;
        let check = |bytes: &[u8], len| describes_whisper(&mut &bytes[..], len).unwrap_or(false);
        assert!(check(&header(), SIZE));
        assert!(!check(&header(), 3_000_000), "faltam os pesos");
        assert!(!check(b"", SIZE));
        assert!(!check(&header()[..30], SIZE));
        // Nenhum número do cabeçalho pode ser qualquer coisa.
        for field in 0..14 {
            for wrong in [0, 5, 0x7fff_ffff, u32::MAX] {
                // Existe modelo com cinco níveis de texto e com pesos do tipo zero.
                if [(9, 5), (11, 0)].contains(&(field, wrong)) {
                    continue;
                }
                let mut bytes = header();
                bytes[field * 4..][..4].copy_from_slice(&wrong.to_le_bytes());
                assert!(!check(&bytes, SIZE), "campo {field} com {wrong}");
            }
        }
        let mut bytes = header();
        let word = bytes.len() - 6;
        bytes[word..][..4].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(!check(&bytes, SIZE), "palavra enorme");
    }

    fn device(backend: Backend, integrated: bool, gb: u64) -> Device {
        Device {
            id: String::new(),
            name: String::new(),
            backend,
            integrated,
            memory_free: gb << 30,
            memory_total: gb << 30,
            index: Some(0),
        }
    }

    #[test]
    fn the_suggestion_follows_the_device() {
        let suggest = |b, integrated, gb| recommended(&device(b, integrated, gb)).id;
        assert_eq!(suggest(Backend::Vulkan, false, 8), "large-v3-turbo-q8_0");
        assert_eq!(suggest(Backend::Cuda, false, 24), "large-v3-turbo-q8_0");
        assert_eq!(suggest(Backend::Vulkan, false, 1), "large-v3-turbo-q5_0");
        assert_eq!(
            suggest(Backend::Vulkan, false, 0),
            "large-v3-turbo-q8_0",
            "memória desconhecida"
        );
        assert_eq!(suggest(Backend::Vulkan, true, 32), "small-q8_0");
        assert_eq!(suggest(Backend::Metal, true, 16), "large-v3-turbo-q8_0");
        assert_eq!(suggest(Backend::Metal, true, 8), "large-v3-turbo-q5_0");
        assert_eq!(suggest(Backend::Cpu, false, 0), "small-q8_0");
    }

    #[test]
    fn the_memory_shown_follows_the_device() {
        let on = |b, integrated| MODELS[0].memory_on(&device(b, integrated, 8));
        assert_eq!(on(Backend::Vulkan, false), MODELS[0].card);
        assert_eq!(on(Backend::Metal, true), MODELS[0].memory);
        assert_eq!(on(Backend::Cpu, false), MODELS[0].memory);
    }

    #[test]
    fn the_catalogue_is_consistent() {
        for (i, m) in MODELS.iter().enumerate() {
            assert!(
                m.url.ends_with(m.file) && m.sha256.len() == 64 && m.memory.min(m.card) > m.size,
                "{}",
                m.id
            );
            assert!(MODELS[i + 1..].iter().all(|o| o.id != m.id));
            assert_eq!(by_id(m.id), Some(m));
        }
        let mut model = &MODELS[0];
        while let Some(next) = model.lighter() {
            assert!(next.size < model.size);
            model = next;
        }
        assert_eq!(model.id, "base-q8_0");
    }
}
