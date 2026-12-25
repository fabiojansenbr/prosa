//! Modelos do Whisper que o Prosa oferece, todos do repositório oficial do whisper.cpp.
use crate::device::{Backend, Device};
use std::path::Path;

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
    /// Maior uso de memória medido, em bytes: na placa para os dois primeiros, no processador para os
    /// outros.
    pub memory: u64,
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
        name: "Preciso",
        note: "O melhor texto. Pede placa de vídeo.",
        file: "ggml-large-v3-turbo-q8_0.bin",
        size: 874_188_075,
        memory: 1_210_000_000,
        licence: "MIT",
        url: url!("ggml-large-v3-turbo-q8_0.bin"),
        sha256: "317eb69c11673c9de1e1f0d459b253999804ec71ac4c23c17ecf5fbe24e259a1",
    },
    Model {
        id: "large-v3-turbo-q5_0",
        name: "Preciso compacto",
        note: "O mesmo texto, um pouco mais lento e com menos memória.",
        file: "ggml-large-v3-turbo-q5_0.bin",
        size: 574_041_195,
        memory: 840_000_000,
        licence: "MIT",
        url: url!("ggml-large-v3-turbo-q5_0.bin"),
        sha256: "394221709cd5ad1f40c46e6031ca61bce88931e6e088c188294c6d5a55ffa7e2",
    },
    Model {
        id: "small-q8_0",
        name: "Equilibrado",
        note: "Para computador sem placa de vídeo.",
        file: "ggml-small-q8_0.bin",
        size: 264_464_607,
        memory: 840_000_000,
        licence: "MIT",
        url: url!("ggml-small-q8_0.bin"),
        sha256: "49c8fb02b65e6049d5fa6c04f81f53b867b5ec9540406812c643f177317f779f",
    },
    Model {
        id: "small-q5_1",
        name: "Equilibrado compacto",
        note: "Como o Equilibrado, com menos memória.",
        file: "ggml-small-q5_1.bin",
        size: 190_085_487,
        memory: 730_000_000,
        licence: "MIT",
        url: url!("ggml-small-q5_1.bin"),
        sha256: "ae85e4a935d7a567bd102fe55afc16bb595bdb618e11b2fc7591bc08120411bb",
    },
    Model {
        id: "base-q8_0",
        name: "Leve",
        note: "Para computador antigo. Erra bem mais.",
        file: "ggml-base-q8_0.bin",
        size: 81_768_585,
        memory: 420_000_000,
        licence: "MIT",
        url: url!("ggml-base-q8_0.bin"),
        sha256: "c577b9a86e7e048a0b7eada054f4dd79a56bbfa911fbdacf900ac5b567cbb7d9",
    },
];

pub fn by_id(id: &str) -> Option<&'static Model> {
    MODELS.iter().find(|m| m.id == id)
}

impl Model {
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

#[cfg(test)]
mod tests {
    use super::*;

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
    fn the_catalogue_is_consistent() {
        for (i, m) in MODELS.iter().enumerate() {
            assert!(
                m.url.ends_with(m.file) && m.sha256.len() == 64 && m.memory > m.size,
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
