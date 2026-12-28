//! Implementações de `prosa_core::platform::Platform` por sistema operacional.
#[cfg(any(windows, target_os = "linux"))]
pub mod assistant;
pub mod keys;
#[cfg(target_os = "linux")]
pub mod linux;
#[cfg(target_os = "macos")]
pub mod macos;
pub mod omarchy_theme;
#[cfg(windows)]
pub mod windows;
