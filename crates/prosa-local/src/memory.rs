//! Ociosidade do modelo. Só a thread do motor consulta a memória, entre ditados.
use crate::Options;
use std::time::{Duration, Instant};

pub const CHECK: Duration = Duration::from_secs(30);
const RECENT: Duration = Duration::from_secs(120);

pub struct Usage {
    used: Instant,
    last_dictation: Option<Instant>,
    frequent: bool,
}

impl Usage {
    pub fn new(now: Instant) -> Self {
        Self {
            used: now,
            last_dictation: None,
            frequent: false,
        }
    }

    pub fn finished(&mut self, now: Instant, dictated: bool) {
        self.used = now;
        if dictated {
            self.frequent = self
                .last_dictation
                .is_some_and(|last| now.duration_since(last) <= RECENT);
            self.last_dictation = Some(now);
        }
    }

    pub fn deadline(
        &self,
        options: &Options,
        pressure: impl FnOnce() -> Option<bool>,
    ) -> Option<Instant> {
        let limit = options.idle_unload.filter(|t| !t.is_zero())?;
        let idle = if options.adaptive_idle {
            match pressure() {
                Some(true) => CHECK,
                Some(false) if !self.frequent => (limit / 2).max(Duration::from_secs(60)),
                _ => limit,
            }
        } else {
            limit
        };
        self.used.checked_add(idle.min(limit))
    }
}

#[cfg(any(target_os = "linux", windows, test))]
fn low(available: u64, total: u64) -> Option<bool> {
    (total > 0 && available <= total).then_some(available <= total / 10)
}

#[cfg(target_os = "linux")]
pub fn pressure() -> Option<bool> {
    let info = std::fs::read_to_string("/proc/meminfo").ok()?;
    let kb = |field: &str| {
        let value = info.lines().find_map(|line| line.strip_prefix(field))?;
        value.trim().strip_suffix("kB")?.trim().parse().ok()
    };
    low(kb("MemAvailable:")?, kb("MemTotal:")?)
}

#[cfg(windows)]
pub fn pressure() -> Option<bool> {
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    let mut status = MEMORYSTATUSEX {
        dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    // SAFETY: o tamanho informado é o da estrutura fornecida.
    if unsafe { GlobalMemoryStatusEx(&mut status) } == 0 {
        return None;
    }
    low(status.ullAvailPhys, status.ullTotalPhys)
}

#[cfg(target_os = "macos")]
pub fn pressure() -> Option<bool> {
    // Usar o nível do sistema, que leva em conta compressão e memória recuperável.
    let mut level: libc::c_int = 0;
    let mut size = std::mem::size_of_val(&level);
    // SAFETY: o nome é terminado por NUL e o buffer de leitura tem o tamanho indicado.
    let result = unsafe {
        libc::sysctlbyname(
            c"kern.memorystatus_vm_pressure_level".as_ptr(),
            (&raw mut level).cast(),
            &mut size,
            std::ptr::null_mut(),
            0,
        )
    };
    if result != 0 || size != std::mem::size_of_val(&level) {
        return None;
    }
    match level {
        1 => Some(false),
        2 | 4 => Some(true),
        _ => None,
    }
}

#[cfg(not(any(target_os = "linux", windows, target_os = "macos")))]
pub fn pressure() -> Option<bool> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_timeout_or_no_adaptation_does_not_query_memory() {
        let start = Instant::now();
        let usage = Usage::new(start);
        let mut options = Options {
            adaptive_idle: true,
            ..Default::default()
        };
        let unexpected = || panic!("não deveria consultar a memória");
        assert_eq!(usage.deadline(&options, unexpected), None);
        options.idle_unload = Some(Duration::ZERO);
        assert_eq!(usage.deadline(&options, unexpected), None);
        options.adaptive_idle = false;
        options.idle_unload = Some(Duration::from_secs(600));
        assert_eq!(
            usage.deadline(&options, unexpected),
            Some(start + Duration::from_secs(600))
        );
    }

    #[test]
    fn recent_use_and_pressure_respect_the_original_deadline() {
        let start = Instant::now();
        let mut usage = Usage::new(start);
        let options = Options {
            idle_unload: Some(Duration::from_secs(600)),
            adaptive_idle: true,
            ..Default::default()
        };
        let seconds = |n| start + Duration::from_secs(n);
        usage.finished(seconds(1), false); // aquecimento
        usage.finished(seconds(3), true);
        assert_eq!(usage.deadline(&options, || None), Some(seconds(603)));
        assert_eq!(usage.deadline(&options, || Some(false)), Some(seconds(303)));
        usage.finished(seconds(123), true);
        assert_eq!(usage.deadline(&options, || Some(false)), Some(seconds(723)));
        assert_eq!(usage.deadline(&options, || Some(true)), Some(seconds(153)));
        usage.finished(seconds(244), true);
        assert_eq!(usage.deadline(&options, || Some(false)), Some(seconds(544)));
        let short = Options {
            idle_unload: Some(Duration::from_secs(10)),
            ..options
        };
        assert_eq!(usage.deadline(&short, || Some(false)), Some(seconds(254)));
        assert_eq!(usage.deadline(&short, || Some(true)), Some(seconds(254)));
    }

    #[test]
    fn invalid_counters_are_not_pressure() {
        assert_eq!(low(0, 0), None);
        assert_eq!(low(101, 100), None);
        assert_eq!(low(10, 100), Some(true));
        assert_eq!(low(11, 100), Some(false));
    }
}
