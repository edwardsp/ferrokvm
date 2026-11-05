#[cfg(target_os = "linux")]
#[path = "tray_linux.rs"]
mod platform;
#[cfg(any(target_os = "windows", target_os = "macos"))]
#[path = "tray_native.rs"]
mod platform;

pub use platform::Tray;

#[derive(Clone, Debug)]
pub enum Status {
    Starting,
    Ready,
    Failed(String),
}
