use super::launcher::Launcher;
use crate::config::Config;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ConnectionBlocker {
    Connecting,
    Refreshing,
    #[cfg(not(feature = "hardware"))]
    HardwareUnavailable,
    #[cfg(feature = "hardware")]
    Serial,
    #[cfg(feature = "hardware")]
    Video,
    #[cfg(feature = "hardware")]
    InspectModes,
    #[cfg(feature = "hardware")]
    LoadingModes,
    #[cfg(feature = "hardware")]
    InspectionFailed,
    #[cfg(feature = "hardware")]
    EmptyModes,
    #[cfg(feature = "hardware")]
    Resolution,
    #[cfg(feature = "hardware")]
    UnsupportedMode,
}

impl ConnectionBlocker {
    pub fn reason(self) -> &'static str {
        match self {
            Self::Connecting => "Connecting to selected devices...",
            Self::Refreshing => "Refreshing devices...",
            #[cfg(not(feature = "hardware"))]
            Self::HardwareUnavailable => {
                "Hardware support unavailable. Rebuild with --features hardware or use Demo."
            }
            #[cfg(feature = "hardware")]
            Self::Serial => "Select USB control. If none are listed, refresh devices.",
            #[cfg(feature = "hardware")]
            Self::Video => "Select video capture. If none are listed, refresh devices.",
            #[cfg(feature = "hardware")]
            Self::InspectModes => "Click Load video modes to inspect the selected camera.",
            #[cfg(feature = "hardware")]
            Self::LoadingModes => "Loading video modes. Wait for inspection to finish.",
            #[cfg(feature = "hardware")]
            Self::InspectionFailed => {
                "Mode inspection failed. Stop other capture clients and retry Load video modes."
            }
            #[cfg(feature = "hardware")]
            Self::EmptyModes => {
                "No available modes. Check inspection notes or select another camera."
            }
            #[cfg(feature = "hardware")]
            Self::Resolution => {
                "Select a resolution. A lower resolution is never chosen automatically."
            }
            #[cfg(feature = "hardware")]
            Self::UnsupportedMode => {
                "Select an advertised frame rate and encoding for this resolution."
            }
        }
    }
}

impl Launcher {
    pub(super) fn readiness(&self) -> Result<Config, ConnectionBlocker> {
        if self.busy {
            return Err(ConnectionBlocker::Connecting);
        }
        if self.refreshing {
            return Err(ConnectionBlocker::Refreshing);
        }
        #[cfg(not(feature = "hardware"))]
        {
            Err(ConnectionBlocker::HardwareUnavailable)
        }
        #[cfg(feature = "hardware")]
        {
            let serial = self.serial.as_ref().ok_or(ConnectionBlocker::Serial)?;
            let camera = self.video.ok_or(ConnectionBlocker::Video)?;
            if self.modes.loading() {
                return Err(ConnectionBlocker::LoadingModes);
            }
            if self.modes.error.is_some() {
                return Err(ConnectionBlocker::InspectionFailed);
            }
            if !self.modes.loaded {
                return Err(ConnectionBlocker::InspectModes);
            }
            if self.modes.modes.is_empty() {
                return Err(ConnectionBlocker::EmptyModes);
            }
            if self.modes.resolution.is_none() {
                return Err(ConnectionBlocker::Resolution);
            }
            let mode = self
                .modes
                .selected_mode(Some(camera))
                .ok_or(ConnectionBlocker::UnsupportedMode)?;
            let mut config = self.config.clone();
            config.serial_port = Some(serial.clone());
            config.camera = Some(camera);
            config.backend = crate::config::Backend::Hardware;
            config.allow_hardware = true;
            config.list_devices = false;
            config.width = mode.width;
            config.height = mode.height;
            config.fps = Some(mode.fps);
            config.video_format = mode.format;
            Ok(config)
        }
    }

    #[cfg(all(test, feature = "hardware"))]
    pub(super) fn connection_config(&self) -> Option<Config> {
        self.readiness().ok()
    }
}
