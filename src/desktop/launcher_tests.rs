use std::sync::{Arc, Mutex};

use clap::Parser;
use eframe::egui;
use tokio_util::sync::CancellationToken;

use super::launcher::Launcher;
use crate::config::{Backend, Config};

pub(super) fn launcher() -> Launcher {
    Launcher::new(
        Config::parse_from(["ferrokvm", "--port", "0"]),
        tokio::runtime::Handle::current(),
        CancellationToken::new(),
        Arc::new(Mutex::new(Vec::new())),
    )
}

#[tokio::test]
#[cfg(feature = "hardware")]
async fn selection_requires_both_devices_and_explicitly_authorizes_chosen_connection() {
    let mut launcher = launcher();
    assert!(launcher.connection_config().is_none());
    launcher.serial = Some("test-serial".into());
    assert!(launcher.connection_config().is_none());
    launcher.video = Some(7);
    assert!(launcher.connection_config().is_none());
    let query = launcher.modes.begin(7);
    launcher.modes.complete(
        query,
        Ok(crate::hardware::VideoModes {
            modes: vec![crate::hardware::VideoMode {
                width: 1920,
                height: 1080,
                fps: 60,
                format: crate::config::PixelFormat::Mjpeg,
            }],
            notes: Vec::new(),
        }),
    );

    let config = launcher.connection_config().unwrap();

    assert_eq!(config.backend, Backend::Hardware);
    assert!(config.allow_hardware);
    assert_eq!(config.serial_port.as_deref(), Some("test-serial"));
    assert_eq!(config.camera, Some(7));
    assert_eq!(config.port, 0);
    assert_eq!(launcher.config.backend, Backend::Select);
    assert!(!launcher.config.allow_hardware);
}

#[tokio::test]
async fn disconnected_startup_renders_without_enumeration_or_service_start() {
    let mut launcher = launcher();
    let ctx = egui::Context::default();
    super::theme::apply(&ctx);

    let output = ctx.run(egui::RawInput::default(), |ctx| launcher.draw(ctx));

    assert!(!output.shapes.is_empty());
    assert!(!launcher.busy);
    assert!(!launcher.refreshing);
    assert!(launcher.desktop.is_none());
    assert!(launcher.serial.is_none());
    assert!(launcher.video.is_none());
    #[cfg(feature = "hardware")]
    {
        assert!(launcher.devices.serial.is_empty());
        assert!(launcher.devices.video.is_empty());
        assert!(launcher.modes.modes.is_empty());
        assert!(!launcher.modes.loading());
        assert!(!launcher.modes.loaded);
    }
}

#[tokio::test]
async fn mock_connection_transitions_in_place_and_shutdown_joins_service() {
    let mut launcher = launcher();
    let ctx = egui::Context::default();
    let mut config = launcher.config.clone();
    config.backend = Backend::Mock;
    launcher.start(config, &ctx);
    tokio::time::timeout(std::time::Duration::from_secs(5), async {
        loop {
            launcher.poll(&ctx);
            if launcher.desktop.is_some() {
                break;
            }
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    assert_eq!(launcher.desktop.as_ref().unwrap().state.backend, "mock");
    launcher.stop.cancel();
    tokio::time::timeout(std::time::Duration::from_secs(5), async {
        while launcher.busy {
            launcher.poll(&ctx);
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    assert!(launcher.desktop.is_none());
    assert!(launcher.error.is_some());
}

#[tokio::test]
async fn remote_control_toggle_attaches_to_running_session_and_reports_occupied_port() {
    let occupied = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let mut launcher = launcher();
    launcher.config.port = occupied.local_addr().unwrap().port();
    let mut config = launcher.config.clone();
    config.backend = Backend::Mock;
    let ctx = egui::Context::default();
    launcher.start(config, &ctx);
    tokio::time::timeout(std::time::Duration::from_secs(5), async {
        while launcher.desktop.is_none() {
            launcher.poll(&ctx);
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    let desktop = launcher.desktop.as_mut().unwrap();
    assert!(desktop.remote.is_none());

    desktop.toggle_remote();
    assert!(desktop.remote.is_none());
    assert!(desktop
        .error
        .as_deref()
        .unwrap()
        .contains("binding loopback API"));
    assert!(!desktop.state.shutdown.is_cancelled());

    desktop.remote_port = 0;
    desktop.toggle_remote();
    let address = desktop.remote.as_ref().unwrap().address;
    assert!(tokio::net::TcpStream::connect(address).await.is_ok());
    desktop.toggle_remote();
    assert!(desktop.remote.is_none());
    launcher.stop.cancel();
}
