use anyhow::Context;
use nokhwa::utils::{ApiBackend, CameraIndex};

#[derive(Clone, Debug)]
pub struct SerialDevice {
    pub path: String,
    pub label: String,
}

#[derive(Clone, Debug)]
pub struct VideoDevice {
    pub index: u32,
    pub label: String,
}

#[derive(Clone, Debug, Default)]
pub struct ConnectionDevices {
    pub serial: Vec<SerialDevice>,
    pub video: Vec<VideoDevice>,
}

pub fn list_connection_devices() -> anyhow::Result<ConnectionDevices> {
    let mut serial = Vec::new();
    for port in serialport::available_ports().context("listing serial control devices")? {
        if let serialport::SerialPortType::UsbPort(info) = port.port_type {
            serial.push(SerialDevice {
                label: format!(
                    "{} - {} ({:04x}:{:04x})",
                    port.port_name,
                    info.product.as_deref().unwrap_or("USB serial"),
                    info.vid,
                    info.pid
                ),
                path: port.port_name,
            });
        }
    }
    super::capture::authorize_camera()?;
    let mut video = Vec::new();
    for camera in nokhwa::query(ApiBackend::Auto).context("listing video capture devices")? {
        let index = match camera.index() {
            CameraIndex::Index(index) => *index,
            CameraIndex::String(_) => continue,
        };
        #[cfg(target_os = "linux")]
        {
            let name =
                std::fs::read_to_string(format!("/sys/class/video4linux/video{index}/index"))?;
            if name.trim() != "0" {
                continue;
            }
        }
        video.push(VideoDevice {
            index,
            label: format!("{} (camera {index})", camera.human_name()),
        });
    }
    serial.sort_by(|a, b| a.path.cmp(&b.path));
    video.sort_by_key(|device| device.index);
    Ok(ConnectionDevices { serial, video })
}
