use clap::{Parser, ValueEnum};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, ValueEnum)]
pub enum Backend {
    #[default]
    Select,
    Mock,
    Hardware,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, ValueEnum)]
pub enum PixelFormat {
    #[default]
    Mjpeg,
    Yuyv,
    Nv12,
    Rgb,
    Bgr,
    Gray,
}

pub const DEFAULT_REMOTE_PORT: u16 = 28080;

#[derive(Clone, Debug, Parser)]
#[command(
    version,
    about = "NanoKVM-USB controller. Choose devices in the startup window, or select an explicit backend."
)]
pub struct Config {
    #[arg(long, value_enum, default_value = "select")]
    pub backend: Backend,
    #[arg(
        long,
        env = "FERROKVM_PORT",
        default_value_t = DEFAULT_REMOTE_PORT,
        help = "Loopback remote-control API port; opened at startup with --server-only, otherwise by the Remote control button (0 = any free port)"
    )]
    pub port: u16,
    #[arg(long, help = "API only; do not start a desktop window")]
    pub server_only: bool,
    #[arg(
        long,
        help = "Explicitly permit device enumeration, opening, capture and input"
    )]
    pub allow_hardware: bool,
    #[arg(
        long,
        requires = "allow_hardware",
        help = "List USB, serial and video candidates, then exit (accesses hardware)"
    )]
    pub list_devices: bool,
    #[arg(
        long,
        help = "Serial device path; required for hardware, never auto-selected"
    )]
    pub serial_port: Option<String>,
    #[arg(
        long,
        help = "Video camera index from --list-devices; required for hardware"
    )]
    pub camera: Option<u32>,
    #[arg(long, default_value_t = 1920, value_parser = clap::value_parser!(u32).range(1..=16384))]
    pub width: u32,
    #[arg(long, default_value_t = 1080, value_parser = clap::value_parser!(u32).range(1..=16384))]
    pub height: u32,
    #[arg(long, value_parser = clap::value_parser!(u32).range(1..=1000), help = "Exact capture FPS; omit for highest supported at the requested size")]
    pub fps: Option<u32>,
    #[arg(long, value_enum, default_value = "mjpeg")]
    pub video_format: PixelFormat,
    #[arg(long, default_value_t = 30, value_parser = clap::value_parser!(u64).range(1..=86400))]
    pub jiggler_interval: u64,
}

impl Config {
    pub fn validate(&self) -> anyhow::Result<()> {
        if self.list_devices {
            return Ok(());
        }
        match self.backend {
            Backend::Select => {
                anyhow::ensure!(
                    !self.server_only,
                    "--server-only requires --backend mock or --backend hardware"
                );
                anyhow::ensure!(
                    cfg!(feature = "desktop"),
                    "device selection requires the desktop feature"
                );
            }
            Backend::Mock => {
                anyhow::ensure!(
                    !self.allow_hardware && self.serial_port.is_none() && self.camera.is_none(),
                    "hardware options require --backend hardware"
                );
            }
            Backend::Hardware => {
                anyhow::ensure!(
                    self.allow_hardware,
                    "hardware is locked: pass --allow-hardware only when the device is free"
                );
                anyhow::ensure!(
                    self.serial_port.is_some() && self.camera.is_some(),
                    "hardware requires explicit --serial-port and --camera selections"
                );
                anyhow::ensure!(
                    cfg!(feature = "hardware"),
                    "rebuild with --features hardware"
                );
            }
        }
        anyhow::ensure!(
            self.server_only || cfg!(feature = "desktop"),
            "this build requires --server-only (or rebuild with desktop feature)"
        );
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn explicit_mock_is_hardware_locked() {
        let config = Config::parse_from(["ferrokvm", "--backend", "mock", "--server-only"]);
        assert_eq!(config.backend, Backend::Mock);
        assert!(!config.allow_hardware);
        assert!(config.validate().is_ok());
    }

    #[test]
    fn startup_defaults_to_device_selection_without_hardware_permission() {
        let config = Config::parse_from(["ferrokvm"]);
        assert_eq!(config.backend, Backend::Select);
        assert!(!config.allow_hardware);
    }

    #[test]
    fn server_only_requires_explicit_backend() {
        let config = Config::parse_from(["ferrokvm", "--server-only"]);
        assert!(config.validate().is_err());
    }
    #[test]
    fn hardware_requires_explicit_permission() {
        let config = Config::parse_from(["ferrokvm", "--backend", "hardware", "--server-only"]);
        assert!(config.validate().is_err());
    }
    #[test]
    fn discovery_requires_permission() {
        assert!(Config::try_parse_from(["ferrokvm", "--list-devices"]).is_err());
    }
    #[test]
    fn zero_interval_is_rejected() {
        assert!(Config::try_parse_from(["ferrokvm", "--jiggler-interval", "0"]).is_err());
    }

    #[test]
    fn removed_tray_launch_mode_is_rejected() {
        assert!(Config::try_parse_from(["ferrokvm", "--headless"]).is_err());
    }

    #[test]
    fn capture_options_parse_exact_user_choices() {
        let config = Config::parse_from([
            "ferrokvm",
            "--width",
            "1280",
            "--height",
            "720",
            "--fps",
            "60",
            "--video-format",
            "yuyv",
        ]);
        assert_eq!(
            (config.width, config.height, config.fps, config.video_format),
            (1280, 720, Some(60), PixelFormat::Yuyv)
        );
        for flag in ["--width", "--height", "--fps"] {
            assert!(Config::try_parse_from(["ferrokvm", flag, "0"]).is_err());
        }
    }
}
