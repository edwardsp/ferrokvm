use eframe::egui;

use super::{
    launcher::{Launcher, Message},
    launcher_readiness::ConnectionBlocker,
    launcher_tests::launcher,
};
use crate::{
    config::PixelFormat,
    hardware::{ConnectionDevices, SerialDevice, VideoDevice, VideoMode, VideoModes},
};

fn blocker(launcher: &Launcher) -> ConnectionBlocker {
    match launcher.readiness() {
        Ok(_) => panic!("expected a blocked connection"),
        Err(blocker) => blocker,
    }
}

#[tokio::test]
async fn readiness_tracks_each_missing_prerequisite() {
    let mut launcher = launcher();
    assert_eq!(blocker(&launcher), ConnectionBlocker::Serial);
    launcher.serial = Some("fixture".into());
    assert_eq!(blocker(&launcher), ConnectionBlocker::Video);
    launcher.select_video(Some(7));
    assert_eq!(blocker(&launcher), ConnectionBlocker::InspectModes);
    let query = launcher.modes.begin(7);
    assert_eq!(blocker(&launcher), ConnectionBlocker::LoadingModes);
    launcher.modes.complete(
        query,
        Ok(VideoModes {
            modes: Vec::new(),
            notes: Vec::new(),
        }),
    );
    assert_eq!(blocker(&launcher), ConnectionBlocker::EmptyModes);
    let query = launcher.modes.begin(7);
    launcher
        .modes
        .complete(query, Err("permission denied".into()));
    assert_eq!(blocker(&launcher), ConnectionBlocker::InspectionFailed);
    launcher.refreshing = true;
    assert_eq!(blocker(&launcher), ConnectionBlocker::Refreshing);
    launcher.busy = true;
    assert_eq!(blocker(&launcher), ConnectionBlocker::Connecting);
}

#[tokio::test]
async fn explicit_refresh_selects_sole_devices_without_inspecting_or_connecting() {
    let mut launcher = launcher();
    launcher.refreshing = true;
    launcher
        .sender
        .try_send(Message::Devices(Ok(ConnectionDevices {
            serial: vec![SerialDevice {
                path: "fixture".into(),
                label: "USB control".into(),
            }],
            video: vec![VideoDevice {
                index: 7,
                label: "Capture".into(),
            }],
        })))
        .unwrap();
    launcher.poll(&egui::Context::default());
    assert_eq!(launcher.serial.as_deref(), Some("fixture"));
    assert_eq!(launcher.video, Some(7));
    assert_eq!(blocker(&launcher), ConnectionBlocker::InspectModes);
    assert!(!launcher.modes.loading());
    assert!(!launcher.busy);
}

#[tokio::test]
async fn explicit_resolution_preserves_valid_choices_then_prefers_advertised_mjpeg() {
    let mut launcher = launcher();
    launcher.serial = Some("fixture".into());
    launcher.select_video(Some(7));
    let query = launcher.modes.begin(7);
    let modes = vec![
        VideoMode {
            width: 1920,
            height: 1080,
            fps: 30,
            format: PixelFormat::Yuyv,
        },
        VideoMode {
            width: 1280,
            height: 720,
            fps: 30,
            format: PixelFormat::Yuyv,
        },
        VideoMode {
            width: 1280,
            height: 720,
            fps: 60,
            format: PixelFormat::Mjpeg,
        },
        VideoMode {
            width: 1280,
            height: 720,
            fps: 120,
            format: PixelFormat::Yuyv,
        },
    ];
    launcher.modes.complete(
        query,
        Ok(VideoModes {
            modes,
            notes: Vec::new(),
        }),
    );
    launcher.modes.select_resolution(Some((1920, 1080)));
    assert_eq!(launcher.readiness().unwrap().fps, Some(30));
    launcher.modes.select_resolution(Some((1280, 720)));
    assert_eq!(launcher.modes.fps, Some(30));
    assert_eq!(launcher.modes.format, Some(PixelFormat::Yuyv));
    launcher.modes.select_resolution(None);
    launcher.modes.select_resolution(Some((1280, 720)));
    let config = launcher.readiness().unwrap();
    assert_eq!(
        (config.fps, config.video_format),
        (Some(60), PixelFormat::Mjpeg)
    );
    launcher.modes.select_resolution(Some((3840, 2160)));
    assert_eq!(launcher.modes.resolution, Some((3840, 2160)));
    assert!(launcher.readiness().is_err());
}

#[tokio::test]
async fn unsupported_rate_remains_rejected_instead_of_falling_back() {
    let mut launcher = launcher();
    launcher.serial = Some("fixture".into());
    launcher.select_video(Some(7));
    let query = launcher.modes.begin(7);
    launcher.modes.complete(
        query,
        Ok(VideoModes {
            modes: vec![VideoMode {
                width: 1920,
                height: 1080,
                fps: 60,
                format: PixelFormat::Mjpeg,
            }],
            notes: Vec::new(),
        }),
    );
    launcher.modes.select_fps(Some(120));
    assert_eq!(blocker(&launcher), ConnectionBlocker::UnsupportedMode);
    assert_eq!(launcher.modes.fps, Some(120));
    assert!(launcher.modes.format.is_none());
}
