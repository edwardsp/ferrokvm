use eframe::egui;

use super::{
    launcher::{Launcher, Message},
    launcher_tests::launcher,
};
use crate::{
    config::PixelFormat,
    hardware::{VideoMode, VideoModes},
};

fn modes() -> Vec<VideoMode> {
    vec![
        VideoMode {
            width: 1280,
            height: 720,
            fps: 120,
            format: PixelFormat::Mjpeg,
        },
        VideoMode {
            width: 1920,
            height: 1080,
            fps: 30,
            format: PixelFormat::Mjpeg,
        },
        VideoMode {
            width: 1920,
            height: 1080,
            fps: 60,
            format: PixelFormat::Mjpeg,
        },
        VideoMode {
            width: 1920,
            height: 1080,
            fps: 30,
            format: PixelFormat::Yuyv,
        },
        VideoMode {
            width: 640,
            height: 480,
            fps: 25,
            format: PixelFormat::Gray,
        },
    ]
}

fn ready() -> Launcher {
    let mut launcher = launcher();
    launcher.serial = Some("test-serial".into());
    launcher.select_video(Some(7));
    let query = launcher.modes.begin(7);
    launcher.modes.complete(
        query,
        Ok(VideoModes {
            modes: modes(),
            notes: Vec::new(),
        }),
    );
    launcher
}

#[tokio::test]
async fn default_prefers_highest_1080p_mjpeg_not_faster_lower_resolution() {
    let launcher = ready();
    let config = launcher.connection_config().unwrap();
    assert_eq!(
        (config.width, config.height, config.fps, config.video_format),
        (1920, 1080, Some(60), PixelFormat::Mjpeg)
    );
}

#[tokio::test]
async fn missing_1080p_mjpeg_requires_explicit_choice_even_with_other_1080p_formats() {
    let mut launcher = launcher();
    launcher.select_video(Some(7));
    let query = launcher.modes.begin(7);
    launcher.modes.complete(
        query,
        Ok(VideoModes {
            modes: modes()
                .into_iter()
                .filter(|mode| mode.height != 1080 || mode.format != PixelFormat::Mjpeg)
                .collect(),
            notes: Vec::new(),
        }),
    );
    assert!(launcher.modes.resolution.is_none());
    assert!(launcher.modes.selected_mode(Some(7)).is_none());
}

#[tokio::test]
async fn explicit_30_fps_is_not_upgraded_to_60() {
    let mut launcher = ready();
    launcher.modes.select_fps(Some(30));
    let config = launcher.connection_config().unwrap();
    assert_eq!(config.fps, Some(30));
    assert_eq!(config.video_format, PixelFormat::Mjpeg);
}

#[tokio::test]
async fn exact_nondefault_resolution_fps_encoding_reaches_connection_config() {
    let mut launcher = ready();
    launcher.modes.select_resolution(Some((640, 480)));
    launcher.modes.select_fps(Some(25));
    launcher.modes.format = Some(PixelFormat::Gray);
    let config = launcher.connection_config().unwrap();
    assert_eq!(
        (config.width, config.height, config.fps, config.video_format),
        (640, 480, Some(25), PixelFormat::Gray)
    );
}

#[tokio::test]
async fn resolution_changes_choose_valid_dependents_without_an_extra_confirmation() {
    let mut launcher = ready();
    launcher.modes.select_resolution(Some((1280, 720)));
    assert_eq!(launcher.modes.fps, Some(120));
    assert_eq!(launcher.modes.format, Some(PixelFormat::Mjpeg));
    assert_eq!(
        launcher.modes.rates().into_iter().collect::<Vec<_>>(),
        vec![120]
    );
    assert_eq!(launcher.connection_config().unwrap().width, 1280);
    launcher.modes.select_resolution(Some((1920, 1080)));
    launcher.modes.select_fps(Some(60));
    assert_eq!(
        launcher.modes.formats().into_iter().collect::<Vec<_>>(),
        vec![PixelFormat::Mjpeg]
    );
    assert_eq!(launcher.modes.format, Some(PixelFormat::Mjpeg));
    assert!(launcher.modes.selected_mode(Some(7)).is_some());
}

#[tokio::test]
async fn unsupported_combination_cannot_connect() {
    let mut launcher = ready();
    launcher.modes.format = Some(PixelFormat::Yuyv);
    assert!(launcher.connection_config().is_none());
}

#[tokio::test]
async fn camera_change_invalidates_loaded_selection_without_querying() {
    let mut launcher = ready();
    launcher.select_video(Some(8));
    assert!(launcher.modes.modes.is_empty());
    assert!(launcher.connection_config().is_none());
    assert!(!launcher.modes.loading());
}

#[tokio::test]
async fn stale_response_is_ignored_when_camera_changes() {
    let mut launcher = ready();
    let stale = launcher.modes.begin(7);
    launcher.select_video(Some(8));
    let current = launcher.modes.begin(8);
    launcher
        .sender
        .try_send(Message::Modes(
            stale,
            Ok(VideoModes {
                modes: modes(),
                notes: Vec::new(),
            }),
        ))
        .unwrap();
    launcher.poll(&egui::Context::default());
    assert!(launcher.modes.loading());
    assert!(launcher.modes.modes.is_empty());
    launcher.modes.complete(
        current,
        Ok(VideoModes {
            modes: modes(),
            notes: Vec::new(),
        }),
    );
    assert_eq!(launcher.connection_config().unwrap().camera, Some(8));
}

#[tokio::test]
async fn refresh_rejects_stale_response_for_same_camera_in_new_generation() {
    let mut launcher = ready();
    let stale = launcher.modes.begin(7);
    launcher.invalidate_devices();
    assert!(launcher.modes.modes.is_empty());
    assert!(launcher.connection_config().is_none());
    launcher.select_video(Some(7));
    let current = launcher.modes.begin(7);
    launcher
        .sender
        .try_send(Message::Modes(stale, Err("stale failure".into())))
        .unwrap();
    launcher
        .sender
        .try_send(Message::Modes(
            stale,
            Ok(VideoModes {
                modes: modes(),
                notes: Vec::new(),
            }),
        ))
        .unwrap();
    launcher.poll(&egui::Context::default());
    assert!(launcher.modes.loading());
    assert!(launcher.modes.error.is_none());
    assert!(launcher.modes.modes.is_empty());
    launcher.modes.complete(
        current,
        Ok(VideoModes {
            modes: modes(),
            notes: Vec::new(),
        }),
    );
    assert!(launcher.modes.selected_mode(Some(7)).is_some());
}

#[tokio::test]
async fn pending_inspection_disables_connection() {
    let mut launcher = ready();
    launcher.modes.begin(7);
    assert!(launcher.connection_config().is_none());
}

#[tokio::test]
async fn empty_and_failed_results_remain_disconnected() {
    let mut launcher = ready();
    let query = launcher.modes.begin(7);
    launcher.modes.complete(
        query,
        Ok(VideoModes {
            modes: Vec::new(),
            notes: vec!["Discrete modes unavailable".into()],
        }),
    );
    assert!(launcher.connection_config().is_none());
    assert_eq!(launcher.modes.notes.len(), 1);
    let query = launcher.modes.begin(7);
    launcher
        .modes
        .complete(query, Err("inspection denied".into()));
    assert!(launcher.connection_config().is_none());
    assert!(launcher.modes.error.is_some());
    assert!(!launcher.modes.loading());
}
