use eframe::egui::{self, Event};

use super::{launcher::Launcher, launcher_tests::launcher, theme};

pub(super) fn render(
    launcher: &mut Launcher,
    ctx: &egui::Context,
    events: Vec<Event>,
) -> egui::FullOutput {
    ctx.run(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                theme::WINDOW.into(),
            )),
            events,
            ..Default::default()
        },
        |ctx| launcher.draw(ctx),
    )
}

pub(super) fn text_center(output: &egui::FullOutput, label: &str) -> egui::Pos2 {
    fn find(shape: &egui::Shape, label: &str) -> Option<egui::Pos2> {
        match shape {
            egui::Shape::Text(text) if text.galley.text() == label => {
                Some(text.pos + text.galley.size() / 2.0)
            }
            egui::Shape::Vec(shapes) => shapes.iter().find_map(|shape| find(shape, label)),
            _ => None,
        }
    }
    output
        .shapes
        .iter()
        .find_map(|shape| find(&shape.shape, label))
        .unwrap_or_else(|| panic!("widget must be rendered: {label}"))
}

pub(super) fn click(launcher: &mut Launcher, ctx: &egui::Context, position: egui::Pos2) {
    for pressed in [true, false] {
        render(
            launcher,
            ctx,
            vec![
                Event::PointerMoved(position),
                Event::PointerButton {
                    pos: position,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
    }
}

#[tokio::test]
async fn demo_button_starts_mock_with_no_hardware_or_modes_selected() {
    let mut launcher = launcher();
    let ctx = egui::Context::default();
    theme::apply(&ctx);
    render(&mut launcher, &ctx, Vec::new());
    let output = render(&mut launcher, &ctx, Vec::new());
    click(&mut launcher, &ctx, text_center(&output, "Connect"));
    assert!(!launcher.busy);
    click(&mut launcher, &ctx, text_center(&output, "Demo (mock)"));
    assert!(launcher.busy);
    tokio::time::timeout(std::time::Duration::from_secs(5), async {
        while launcher.desktop.is_none() {
            launcher.poll(&ctx);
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
}

#[cfg(feature = "hardware")]
#[tokio::test]
async fn dropdown_clicks_preserve_valid_encoding_when_selecting_30_from_60() {
    use crate::{
        config::PixelFormat,
        hardware::{VideoMode, VideoModes},
    };
    let mut launcher = launcher();
    launcher.serial = Some("test-serial".into());
    launcher.select_video(Some(7));
    let query = launcher.modes.begin(7);
    launcher.modes.complete(
        query,
        Ok(VideoModes {
            modes: [30, 60]
                .map(|fps| VideoMode {
                    width: 1920,
                    height: 1080,
                    fps,
                    format: PixelFormat::Mjpeg,
                })
                .to_vec(),
            notes: Vec::new(),
        }),
    );
    let ctx = egui::Context::default();
    theme::apply(&ctx);
    render(&mut launcher, &ctx, Vec::new());
    let output = render(&mut launcher, &ctx, Vec::new());
    click(&mut launcher, &ctx, text_center(&output, "60 FPS"));
    let output = render(&mut launcher, &ctx, Vec::new());
    click(&mut launcher, &ctx, text_center(&output, "30 FPS"));
    assert_eq!(launcher.modes.fps, Some(30));
    assert_eq!(launcher.modes.format, Some(PixelFormat::Mjpeg));
    assert_eq!(launcher.connection_config().unwrap().fps, Some(30));
    let output = render(&mut launcher, &ctx, Vec::new());
    assert!(text_center(&output, "Connect").y < theme::WINDOW[1]);
}

#[cfg(feature = "hardware")]
#[tokio::test]
async fn resolution_dropdown_selects_sole_valid_dependents() {
    use crate::{
        config::PixelFormat,
        hardware::{VideoMode, VideoModes},
    };
    let mut launcher = launcher();
    launcher.serial = Some("test-serial".into());
    launcher.select_video(Some(7));
    let query = launcher.modes.begin(7);
    launcher.modes.complete(
        query,
        Ok(VideoModes {
            modes: vec![
                VideoMode {
                    width: 1920,
                    height: 1080,
                    fps: 60,
                    format: PixelFormat::Mjpeg,
                },
                VideoMode {
                    width: 640,
                    height: 480,
                    fps: 25,
                    format: PixelFormat::Gray,
                },
            ],
            notes: Vec::new(),
        }),
    );
    let ctx = egui::Context::default();
    theme::apply(&ctx);
    render(&mut launcher, &ctx, Vec::new());
    let output = render(&mut launcher, &ctx, Vec::new());
    click(&mut launcher, &ctx, text_center(&output, "1920 x 1080"));
    let output = render(&mut launcher, &ctx, Vec::new());
    click(&mut launcher, &ctx, text_center(&output, "640 x 480"));
    let config = launcher.readiness().unwrap();
    assert_eq!(
        (config.width, config.height, config.fps, config.video_format),
        (640, 480, Some(25), PixelFormat::Gray)
    );
    let output = render(&mut launcher, &ctx, Vec::new());
    text_center(&output, "25 FPS");
    text_center(&output, "Gray");
}
