//! Em que parte do computador o Whisper roda.
use crate::ffi;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Backend {
    Cpu,
    Metal,
    Vulkan,
    Cuda,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Device {
    /// Identificador estável, para guardar nos ajustes: `cpu` ou `vulkan:Nome da placa`.
    pub id: String,
    /// Nome para mostrar.
    pub name: String,
    pub backend: Backend,
    /// Placa que divide a memória com o processador. No Apple Silicon isso não a deixa lenta.
    pub integrated: bool,
    /// Bytes livres e totais para modelos; zero quando não se sabe.
    pub memory_free: u64,
    pub memory_total: u64,
    /// Posição no whisper.cpp; `None` é o processador.
    pub(crate) index: Option<usize>,
}

impl Device {
    /// Cabe um modelo cujo arquivo tem `size` bytes? Numa placa dedicada, faltar memória não dá
    /// erro sempre: alguns drivers passam a usar a do computador, e tudo fica lento.
    pub(crate) fn fits(&self, size: u64) -> bool {
        let unknown = self.memory_total == 0;
        unknown
            || self.integrated
            || self.backend == Backend::Metal
            || self.memory_free >= size + (300 << 20)
    }
}

/// Escolha guardada nos ajustes.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum DeviceChoice {
    /// A melhor placa que funcionar; sem nenhuma, o processador.
    #[default]
    Auto,
    Cpu,
    /// O `id` de um [`Device`]. Se ele sumir, vale como `Auto`.
    Id(String),
}

impl DeviceChoice {
    /// Lê o texto dos ajustes: vazio é automático.
    pub fn parse(text: &str) -> Self {
        match text.trim() {
            "" | "auto" => Self::Auto,
            "cpu" => Self::Cpu,
            id => Self::Id(id.to_owned()),
        }
    }
}

fn cpu() -> Device {
    Device {
        id: "cpu".into(),
        name: "Processador".into(),
        backend: Backend::Cpu,
        integrated: false,
        memory_free: 0,
        memory_total: 0,
        index: None,
    }
}

/// O que dá para usar, do melhor para o pior. O processador é sempre o último.
///
/// A primeira chamada carrega o driver de vídeo e pode levar alguns décimos de segundo.
pub fn devices() -> Vec<Device> {
    let gpus = ffi::gpus().into_iter().enumerate().filter_map(|(i, g)| {
        let backend = match g.backend.as_str() {
            "MTL" | "Metal" => Backend::Metal,
            "Vulkan" => Backend::Vulkan,
            "CUDA" => Backend::Cuda,
            _ => return None,
        };
        let kind = format!("{backend:?}").to_lowercase();
        Some(Device {
            id: format!("{kind}:{}", g.name),
            name: g.name,
            backend,
            integrated: g.integrated,
            memory_free: g.free,
            memory_total: g.total,
            index: Some(i),
        })
    });
    rank(gpus.collect())
}

fn rank(mut gpus: Vec<Device>) -> Vec<Device> {
    gpus.retain(|d| !is_software(&d.name));
    // Placa dedicada antes da integrada; na mesma placa, CUDA antes do Vulkan; depois, memória.
    gpus.sort_by_key(|d| {
        (
            d.integrated,
            d.backend != Backend::Cuda,
            std::cmp::Reverse(d.memory_total),
        )
    });
    // Duas placas iguais teriam o mesmo identificador.
    for i in 1..gpus.len() {
        let same = gpus[..i]
            .iter()
            .filter(|d| d.name == gpus[i].name && d.backend == gpus[i].backend);
        let same = same.count();
        if same > 0 {
            gpus[i].id = format!("{} #{}", gpus[i].id, same + 1);
        }
    }
    gpus.push(cpu());
    gpus
}

/// Vulkan emulado no processador, mais lento que o processador direto. O ggml já ignora os que se
/// declaram assim; os nomes cobrem os que não se declaram.
fn is_software(name: &str) -> bool {
    let name = name.to_lowercase();
    [
        "llvmpipe",
        "lavapipe",
        "swiftshader",
        "basic render",
        "softpipe",
    ]
    .iter()
    .any(|s| name.contains(s))
}

/// Ordem em que [`crate::Engine`] tenta abrir o modelo. Termina sempre no processador.
pub(crate) fn candidates(choice: &DeviceChoice, all: Vec<Device>) -> Vec<Device> {
    match choice {
        DeviceChoice::Auto => all,
        DeviceChoice::Cpu => vec![cpu()],
        DeviceChoice::Id(id) => {
            let (mut chosen, rest): (Vec<_>, Vec<_>) = all.into_iter().partition(|d| d.id == *id);
            chosen.extend(rest);
            chosen
        }
    }
}

/// O código do ggml é compilado para estas instruções; sem elas o programa cairia.
pub(crate) fn cpu_supported() -> bool {
    #[cfg(target_arch = "x86_64")]
    {
        std::is_x86_feature_detected!("avx2")
            && std::is_x86_feature_detected!("fma")
            && std::is_x86_feature_detected!("f16c")
            && std::is_x86_feature_detected!("bmi2")
    }
    #[cfg(all(target_arch = "aarch64", target_os = "linux"))]
    {
        std::arch::is_aarch64_feature_detected!("dotprod")
            && std::arch::is_aarch64_feature_detected!("fp16")
    }
    #[cfg(not(any(
        target_arch = "x86_64",
        all(target_arch = "aarch64", target_os = "linux")
    )))]
    {
        true
    }
}

/// Threads para o Whisper: os núcleos de verdade, até oito. Mais que isso só disputa memória.
pub(crate) fn default_threads() -> usize {
    let logical = std::thread::available_parallelism().map_or(4, |n| n.get());
    // Sem saber, supõe duas threads por núcleo, o comum nos PCs.
    let real = cores().unwrap_or(logical / 2);
    real.clamp(2, 8).min(logical)
}

/// No Apple Silicon, só os núcleos rápidos: os econômicos atrasam os outros.
#[cfg(target_os = "macos")]
fn cores() -> Option<usize> {
    let out = std::process::Command::new("/usr/sbin/sysctl")
        .args(["-n", "hw.perflevel0.physicalcpu"])
        .output()
        .ok()?;
    String::from_utf8(out.stdout).ok()?.trim().parse().ok()
}

/// Threads do mesmo núcleo têm a mesma lista de vizinhas.
#[cfg(target_os = "linux")]
fn cores() -> Option<usize> {
    let mut seen = std::collections::HashSet::new();
    for entry in std::fs::read_dir("/sys/devices/system/cpu").ok()?.flatten() {
        let list = entry.path().join("topology/thread_siblings_list");
        seen.extend(std::fs::read_to_string(list));
    }
    (!seen.is_empty()).then_some(seen.len())
}

#[cfg(windows)]
fn cores() -> Option<usize> {
    ffi::windows_cores()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gpu(name: &str, backend: Backend, integrated: bool, gb: u64) -> Device {
        Device {
            id: format!("{backend:?}:{name}").to_lowercase(),
            name: name.into(),
            backend,
            integrated,
            memory_free: gb << 30,
            memory_total: gb << 30,
            index: Some(0),
        }
    }

    #[test]
    fn a_dedicated_card_wins_and_the_processor_is_last() {
        let all = rank(vec![
            gpu("Intel Iris Xe", Backend::Vulkan, true, 32),
            gpu("llvmpipe (LLVM 19)", Backend::Vulkan, false, 64),
            gpu("NVIDIA RTX 4060", Backend::Vulkan, false, 8),
            gpu("NVIDIA RTX 4060", Backend::Cuda, false, 8),
            gpu("NVIDIA RTX 4060", Backend::Vulkan, false, 8),
        ]);
        let ids: Vec<_> = all.iter().map(|d| d.id.as_str()).collect();
        assert_eq!(
            ids,
            [
                "cuda:nvidia rtx 4060",
                "vulkan:nvidia rtx 4060",
                "vulkan:nvidia rtx 4060 #2",
                "vulkan:intel iris xe",
                "cpu"
            ]
        );
    }

    #[test]
    fn the_choice_comes_first_and_the_processor_is_always_a_way_out() {
        let all = || {
            rank(vec![
                gpu("A", Backend::Vulkan, false, 8),
                gpu("B", Backend::Vulkan, true, 8),
            ])
        };
        let ids = |c: &str| -> Vec<String> {
            let c = candidates(&DeviceChoice::parse(c), all());
            c.into_iter().map(|d| d.id).collect()
        };
        assert_eq!(ids(""), ["vulkan:a", "vulkan:b", "cpu"]);
        assert_eq!(ids("vulkan:b"), ["vulkan:b", "vulkan:a", "cpu"]);
        assert_eq!(ids("vulkan:sumiu"), ["vulkan:a", "vulkan:b", "cpu"]);
        assert_eq!(ids("cpu"), ["cpu"]);
    }

    #[test]
    fn threads_fit_this_machine() {
        assert!(cpu_supported());
        let logical = std::thread::available_parallelism().unwrap().get();
        assert!((1..=logical).contains(&default_threads()));
        // Num contêiner com limite, a máquina tem mais núcleos do que ele pode usar.
        assert!(cores().unwrap() >= 1);
    }
}
