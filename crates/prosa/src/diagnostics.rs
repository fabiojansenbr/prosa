//! Diagnóstico da sessão. A janela só guarda números de ditados colados.
use crate::app::lock;
use prosa_core::local;
use prosa_local::Backend;
use serde::Serialize;
use std::{collections::VecDeque, sync::Mutex, time::Duration};

const LIMIT: usize = 100;

pub struct Sample {
    pub opening: Duration,
    pub transcription: Duration,
    pub review: Option<Duration>,
    pub paste: Duration,
    pub total: Duration,
    pub signal_db: f32,
}

struct Row {
    id: u64,
    sample: Sample,
    /// Ausente se o campo não pôde ser observado ou a observação ainda não terminou.
    corrected: Option<bool>,
}

#[derive(Default)]
struct Window {
    generation: u64,
    last_id: u64,
    rows: VecDeque<Row>,
}

#[derive(Default)]
pub struct Diagnostics(Mutex<Window>);

#[derive(Serialize)]
pub struct Snapshot {
    pub opening: Metric,
    pub transcription: Metric,
    pub review: Metric,
    pub paste: Metric,
    pub total: Metric,
    pub signal_db: Option<f32>,
    pub observed: usize,
    pub corrected: usize,
    pub ram_bytes: Option<u64>,
    pub device: Option<String>,
    pub vram_bytes: Option<u64>,
}

#[derive(Default, Serialize)]
pub struct Metric {
    pub count: usize,
    pub median_ms: Option<f64>,
    pub p95_ms: Option<f64>,
}

fn metric(values: impl Iterator<Item = Duration>) -> Metric {
    let mut times: Vec<_> = values.collect();
    let count = times.len();
    if count == 0 {
        return Metric::default();
    }
    times.sort_unstable();
    let ms = |i: usize| times[i].as_nanos() as f64 / 1e6;
    Metric {
        count,
        median_ms: Some((ms((count - 1) / 2) + ms(count / 2)) / 2.0),
        p95_ms: Some(ms((95 * count).div_ceil(100) - 1)),
    }
}

impl Diagnostics {
    pub fn generation(&self) -> u64 {
        lock(&self.0).generation
    }

    pub fn record(&self, generation: u64, sample: Sample) -> Option<u64> {
        let mut window = lock(&self.0);
        if generation != window.generation {
            return None;
        }
        window.last_id = window.last_id.checked_add(1)?;
        let id = window.last_id;
        if window.rows.len() == LIMIT {
            window.rows.pop_front();
        }
        window.rows.push_back(Row {
            id,
            sample,
            corrected: None,
        });
        Some(id)
    }

    pub fn observe(&self, id: u64, corrected: bool) -> bool {
        let mut window = lock(&self.0);
        let Some(row) = window
            .rows
            .iter_mut()
            .find(|r| r.id == id && r.corrected.is_none())
        else {
            return false;
        };
        row.corrected = Some(corrected);
        true
    }

    pub fn clear(&self) {
        let mut window = lock(&self.0);
        // Invalidar ditados em andamento e nunca reutilizar o ID de uma observação pendente.
        window.generation = window.generation.wrapping_add(1);
        window.rows.clear();
    }

    pub fn snapshot(&self) -> Snapshot {
        // Ler apenas a lista já detectada pelo motor, sem sondar o driver.
        let devices = local::devices().iter().map(|d| {
            let vram = dedicated(d.backend, d.integrated, d.memory_total);
            (d.id.as_str(), d.name.as_str(), vram)
        });
        let (device, vram_bytes) = active_device(local::state().device.as_deref(), devices);
        let ram_bytes = process_memory().filter(|&n| n > 0);
        let window = lock(&self.0);
        let rows = &window.rows;
        Snapshot {
            opening: metric(rows.iter().map(|r| r.sample.opening)),
            transcription: metric(rows.iter().map(|r| r.sample.transcription)),
            review: metric(rows.iter().filter_map(|r| r.sample.review)),
            paste: metric(rows.iter().map(|r| r.sample.paste)),
            total: metric(rows.iter().map(|r| r.sample.total)),
            signal_db: rows
                .back()
                .map(|r| r.sample.signal_db)
                .filter(|db| db.is_finite()),
            observed: rows.iter().filter(|r| r.corrected.is_some()).count(),
            corrected: rows.iter().filter(|r| r.corrected == Some(true)).count(),
            ram_bytes,
            device,
            vram_bytes,
        }
    }
}

fn active_device<'a>(
    id: Option<&str>,
    mut devices: impl Iterator<Item = (&'a str, &'a str, Option<u64>)>,
) -> (Option<String>, Option<u64>) {
    match id {
        Some("cpu") => (Some("CPU".into()), None),
        Some(id) => devices
            .find(|d| d.0 == id)
            .map_or((None, None), |(_, name, bytes)| (Some(name.into()), bytes)),
        None => (None, None),
    }
}

fn dedicated(backend: Backend, integrated: bool, total: u64) -> Option<u64> {
    // No Apple Silicon o Metal usa a memória unificada.
    (matches!(backend, Backend::Vulkan | Backend::Cuda) && !integrated && total > 0)
        .then_some(total)
}

#[cfg(target_os = "linux")]
fn process_memory() -> Option<u64> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    let rss = status
        .lines()
        .find_map(|line| line.strip_prefix("VmRSS:"))?;
    let kb: u64 = rss.trim().strip_suffix("kB")?.trim().parse().ok()?;
    kb.checked_mul(1024)
}

#[cfg(target_os = "macos")]
fn process_memory() -> Option<u64> {
    let mut info = std::mem::MaybeUninit::<libc::rusage_info_v4>::uninit();
    // SAFETY: o buffer corresponde a RUSAGE_INFO_V4 e só é lido se a chamada tiver êxito.
    unsafe {
        let result = libc::proc_pid_rusage(
            libc::getpid(),
            libc::RUSAGE_INFO_V4,
            info.as_mut_ptr().cast(),
        );
        (result == 0).then(|| info.assume_init().ri_phys_footprint)
    }
}

#[cfg(windows)]
fn process_memory() -> Option<u64> {
    use windows_sys::Win32::System::{
        ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS},
        Threading::GetCurrentProcess,
    };
    let size = std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
    let mut counters = PROCESS_MEMORY_COUNTERS {
        cb: size,
        ..Default::default()
    };
    // SAFETY: o pseudohandle é do próprio processo e o tamanho é o do buffer fornecido.
    let result = unsafe { GetProcessMemoryInfo(GetCurrentProcess(), &mut counters, size) };
    (result != 0).then_some(counters.WorkingSetSize as u64)
}

#[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
fn process_memory() -> Option<u64> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(ms: u64) -> Sample {
        Sample {
            opening: Duration::from_millis(ms),
            transcription: Duration::from_millis(2 * ms),
            review: ms.is_multiple_of(2).then(|| Duration::from_millis(3 * ms)),
            paste: Duration::from_micros(500),
            total: Duration::from_millis(6 * ms),
            signal_db: -(ms as f32),
        }
    }

    #[test]
    fn stages_keep_their_own_distribution_and_ignore_skipped_reviews() {
        let d = Diagnostics::default();
        let generation = d.generation();
        for ms in (1..=20).rev() {
            d.record(generation, sample(ms)).unwrap();
        }
        let s = d.snapshot();
        assert_eq!(s.opening.count, 20);
        assert_eq!(s.opening.median_ms, Some(10.5));
        assert_eq!(s.opening.p95_ms, Some(19.0));
        assert_eq!(s.transcription.median_ms, Some(21.0));
        assert_eq!(s.transcription.p95_ms, Some(38.0));
        assert_eq!(s.review.count, 10);
        assert_eq!(s.review.median_ms, Some(33.0));
        assert_eq!(s.review.p95_ms, Some(60.0));
        assert_eq!(s.paste.median_ms, Some(0.5));
        assert_eq!(s.total.p95_ms, Some(114.0));
        assert_eq!(s.signal_db, Some(-1.0));
        assert_eq!((s.observed, s.corrected), (0, 0));
    }

    #[test]
    fn evicts_observations_together_with_their_dictations() {
        let d = Diagnostics::default();
        let generation = d.generation();
        let first = d.record(generation, sample(1)).unwrap();
        assert!(d.observe(first, true));
        let second = d.record(generation, sample(2)).unwrap();
        for ms in 3..=100 {
            d.record(generation, sample(ms)).unwrap();
        }
        assert_eq!(d.snapshot().corrected, 1);
        let last = d.record(generation, sample(101)).unwrap();
        assert!(!d.observe(first, true));
        assert!(d.observe(second, false));
        assert!(!d.observe(second, true));
        assert!(d.observe(last, true));
        assert!(!d.observe(last, true));
        let s = d.snapshot();
        assert_eq!((s.observed, s.corrected), (2, 1));
        assert_eq!(s.opening.count, 100);
        assert_eq!(s.opening.median_ms, Some(51.5));
        assert_eq!(s.opening.p95_ms, Some(96.0));
    }

    #[test]
    fn clearing_rejects_pending_dictations_and_late_observations() {
        let d = Diagnostics::default();
        let old = d.generation();
        let id = d.record(old, sample(2)).unwrap();
        d.clear();
        assert_eq!(d.record(old, sample(4)), None);
        let s = d.snapshot();
        assert_eq!(s.signal_db, None);
        assert_eq!(s.total.count, 0);
        assert_eq!(s.total.median_ms, None);
        assert_eq!(s.total.p95_ms, None);
        let new = d
            .record(
                d.generation(),
                Sample {
                    signal_db: f32::NEG_INFINITY,
                    ..sample(3)
                },
            )
            .unwrap();
        assert!(!d.observe(id, true));
        assert!(d.observe(new, false));
        let s = d.snapshot();
        assert_eq!((s.observed, s.corrected), (1, 0));
        assert_eq!(s.opening.median_ms, Some(3.0));
        assert_eq!(s.review.count, 0);
        assert_eq!(s.signal_db, None);
    }

    #[test]
    fn only_the_effective_dedicated_card_reports_vram() {
        let devices = || [("vulkan:A", "A", Some(4096)), ("cuda:B", "B", Some(8192))].into_iter();
        assert_eq!(active_device(None, devices()), (None, None));
        assert_eq!(
            active_device(Some("cpu"), devices()),
            (Some("CPU".into()), None)
        );
        assert_eq!(
            active_device(Some("cuda:B"), devices()),
            (Some("B".into()), Some(8192))
        );
        assert_eq!(active_device(Some("cuda:C"), devices()), (None, None));
        assert_eq!(dedicated(Backend::Cuda, false, 8192), Some(8192));
        assert_eq!(dedicated(Backend::Vulkan, false, 4096), Some(4096));
        assert_eq!(dedicated(Backend::Vulkan, false, 0), None);
        assert_eq!(dedicated(Backend::Vulkan, true, 4096), None);
        assert_eq!(dedicated(Backend::Metal, false, 4096), None);
        assert_eq!(dedicated(Backend::Cpu, false, 4096), None);
    }

    #[test]
    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    fn reads_current_process_memory() {
        assert!(Diagnostics::default()
            .snapshot()
            .ram_bytes
            .is_some_and(|n| n > 0));
    }
}
