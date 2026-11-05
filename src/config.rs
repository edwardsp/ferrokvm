use clap::{Parser, ValueEnum};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, ValueEnum)]
pub enum Backend {
    #[default]
    Mock,
    Hardware,
}

#[derive(Debug, Parser)]
#[command(
    version,
    about = "NanoKVM-USB controller. Mock mode is the safe default; hardware requires explicit opt-in."
)]
pub struct Config {
    #[arg(long, value_enum, default_value = "mock")]
    pub backend: Backend,
    #[arg(long, env = "FERROKVM_PORT", default_value_t = 8080)]
    pub port: u16,
    #[arg(long, help = "Start hidden with tray and API running")]
    pub headless: bool,
    #[arg(
        long,
        conflicts_with = "headless",
        help = "API only; do not start a desktop window or tray"
    )]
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
    #[arg(long, default_value_t = 30, value_parser = clap::value_parser!(u64).range(1..=86400))]
    pub jiggler_interval: u64,
}

impl Config {
    pub fn validate(&self) -> anyhow::Result<()> {
        if self.list_devices {
            return Ok(());
        }
        match self.backend {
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
    fn default_is_mock_and_hardware_locked() {
        let config = Config::parse_from(["ferrokvm", "--server-only"]);
        assert_eq!(config.backend, Backend::Mock);
        assert!(!config.allow_hardware);
        assert!(config.validate().is_ok());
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
}
