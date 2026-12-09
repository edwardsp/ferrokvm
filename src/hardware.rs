use crate::{
    config::{Backend, Config},
    error::ControlError,
    protocol::Packet,
    worker::Transport,
};
use anyhow::Context;
use nusb::MaybeFuture;
use std::{io::Write, time::Duration};

mod capture;
mod devices;
mod modes;
pub use capture::capture;
pub use devices::{list_connection_devices, ConnectionDevices, SerialDevice, VideoDevice};
pub use modes::{list_video_modes, VideoMode, VideoModes};

pub struct SerialTransport {
    port: Box<dyn serialport::SerialPort>,
}

impl SerialTransport {
    pub fn open(config: &Config) -> anyhow::Result<Self> {
        anyhow::ensure!(
            config.backend == Backend::Hardware && config.allow_hardware,
            "hardware permission required"
        );
        let path = config
            .serial_port
            .as_deref()
            .context("serial port is required")?;
        let port = serialport::new(path, 57_600)
            .data_bits(serialport::DataBits::Eight)
            .parity(serialport::Parity::None)
            .stop_bits(serialport::StopBits::One)
            .flow_control(serialport::FlowControl::None)
            .timeout(Duration::from_millis(500))
            .open()
            .with_context(|| format!("opening selected serial port {path}"))?;
        Ok(Self { port })
    }
}

impl Transport for SerialTransport {
    fn send(&mut self, packet: &Packet) -> Result<(), ControlError> {
        self.port
            .write_all(packet.bytes())
            .map_err(|error| ControlError::Device(error.to_string()))?;
        self.port
            .flush()
            .map_err(|error| ControlError::Device(error.to_string()))
    }
}

pub fn discover(config: &Config) -> anyhow::Result<()> {
    anyhow::ensure!(
        config.allow_hardware && config.list_devices,
        "explicit discovery permission required"
    );
    for device in nusb::list_devices().wait()? {
        let candidate = matches!(
            (device.vendor_id(), device.product_id()),
            (0x1a86, 0x7523) | (0x345f, 0x2131)
        );
        println!(
            "USB {:04x}:{:04x} {}{}",
            device.vendor_id(),
            device.product_id(),
            device.product_string().unwrap_or("unnamed"),
            if candidate {
                " (reported NanoKVM candidate; verify identity)"
            } else {
                ""
            }
        );
    }
    for port in serialport::available_ports()? {
        println!("Serial: {} ({:?})", port.port_name, port.port_type);
    }
    capture::authorize_camera()?;
    for camera in nokhwa::query(nokhwa::utils::ApiBackend::Auto)? {
        println!("Camera: {} ({})", camera.index(), camera.human_name());
    }
    Ok(())
}
