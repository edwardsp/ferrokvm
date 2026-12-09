use eframe::egui::{self, Event};

use super::{launcher_tests::launcher, launcher_ui_tests::text_center, theme};

#[tokio::test]
async fn footer_remains_visible_while_long_content_scrolls_at_both_window_sizes() {
    for size in [theme::MIN_WINDOW, theme::WINDOW] {
        let mut launcher = launcher();
        launcher.error = Some("Local API bind failed: address already in use. Choose another port in Advanced or use 0.".into());
        #[cfg(feature = "hardware")]
        {
            launcher.serial = Some("fixture".into());
            launcher.select_video(Some(7));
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
        }
        let ctx = egui::Context::default();
        theme::apply(&ctx);
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, size.into());
        let mut time = 0.0;
        let mut render = |events| {
            time += 1.0 / 60.0;
            ctx.run(
                egui::RawInput {
                    screen_rect: Some(screen),
                    time: Some(time),
                    events,
                    ..Default::default()
                },
                |ctx| launcher.draw(ctx),
            )
        };
        render(Vec::new());
        let output = render(Vec::new());
        let connect = text_center(&output, "Connect");
        assert!(screen.contains(connect));
        assert!(screen.contains(text_center(&output, "Demo (mock)")));
        assert!(output.shapes.iter().any(|shape| matches!(&shape.shape,
            egui::Shape::Text(text) if text.galley.text().contains("address already in use"))));
        let output = render(vec![
            Event::PointerMoved(egui::pos2(size[0] / 2.0, theme::CONTROL_HEIGHT * 3.0)),
            Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: egui::vec2(0.0, -theme::WINDOW[1]),
                modifiers: egui::Modifiers::NONE,
            },
        ]);
        assert_eq!(text_center(&output, "Connect"), connect);
        #[cfg(feature = "hardware")]
        if size == theme::MIN_WINDOW {
            for _ in 0..30 {
                render(Vec::new());
            }
            let output = render(Vec::new());
            assert!(screen.contains(text_center(&output, "Encoding")));
        }
    }
}

#[cfg(feature = "hardware")]
#[tokio::test]
async fn footer_renders_actionable_reason_for_missing_devices_and_modes() {
    use super::launcher_readiness::ConnectionBlocker;
    for blocker in [
        ConnectionBlocker::Serial,
        ConnectionBlocker::Video,
        ConnectionBlocker::InspectModes,
        ConnectionBlocker::EmptyModes,
        ConnectionBlocker::InspectionFailed,
    ] {
        let mut launcher = launcher();
        if blocker != ConnectionBlocker::Serial {
            launcher.serial = Some("fixture".into());
        }
        if !matches!(
            blocker,
            ConnectionBlocker::Serial | ConnectionBlocker::Video
        ) {
            launcher.select_video(Some(7));
        }
        match blocker {
            ConnectionBlocker::EmptyModes => {
                let query = launcher.modes.begin(7);
                launcher
                    .modes
                    .complete(query, Ok(crate::hardware::VideoModes::default()));
            }
            ConnectionBlocker::InspectionFailed => {
                let query = launcher.modes.begin(7);
                launcher
                    .modes
                    .complete(query, Err("Camera access denied".into()));
            }
            _ => {}
        }
        let ctx = egui::Context::default();
        theme::apply(&ctx);
        super::launcher_ui_tests::render(&mut launcher, &ctx, Vec::new());
        let output = super::launcher_ui_tests::render(&mut launcher, &ctx, Vec::new());
        assert!(text_center(&output, blocker.reason()).y < theme::WINDOW[1]);
        if blocker == ConnectionBlocker::InspectionFailed {
            text_center(&output, "Camera access denied");
        }
        assert!(launcher.readiness().is_err());
    }
}
