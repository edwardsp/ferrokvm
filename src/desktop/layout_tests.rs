#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use eframe::egui;

    use crate::{desktop::Desktop, frame::Frame, state::AppState};

    #[tokio::test]
    async fn full_ui_resizes_with_bounded_status_and_substantial_video() {
        let ctx = egui::Context::default();
        let (state, _backend) = AppState::new("mock");
        state.frames.send_replace(Some(Arc::new(Frame {
            width: 16,
            height: 9,
            rgb: vec![180; 16 * 9 * 3],
            jpeg: Vec::new(),
            sequence: 1,
        })));
        let mut desktop = Desktop::new(state, tokio::runtime::Handle::current(), ctx.clone());
        for dpi in [1.0, 1.5, 2.0] {
            for size in [
                [1600.0, 960.0],
                [2560.0, 1440.0],
                [560.0, 360.0],
                [1920.0, 1080.0],
            ] {
                let screen = egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    (egui::vec2(size[0], size[1]) / dpi).max(egui::vec2(560.0, 360.0)),
                );
                for pass in 0..3 {
                    desktop.error = (pass == 2).then(|| "Long transport diagnostic ".repeat(200));
                    let mut raw = egui::RawInput {
                        screen_rect: Some(screen),
                        ..Default::default()
                    };
                    raw.viewports
                        .get_mut(&egui::ViewportId::ROOT)
                        .unwrap()
                        .native_pixels_per_point = Some(dpi);
                    let output = ctx.run(raw, |ctx| desktop.draw(ctx));
                    let video = desktop.input.rect.expect("video must be allocated");
                    assert!(
                        video.is_positive(),
                        "{size:?} dpi {dpi} pass {pass}: {video:?}"
                    );
                    if screen.height() >= 600.0 {
                        assert!(
                            video.height() >= screen.height() * 0.5,
                            "{size:?} dpi {dpi} pass {pass}: video {video:?}"
                        );
                    }
                    let status_top = output
                        .shapes
                        .iter()
                        .filter_map(|shape| match &shape.shape {
                            egui::Shape::Text(text)
                                if text.galley.text() == "Normal input - no locking" =>
                            {
                                Some(text.pos.y)
                            }
                            _ => None,
                        })
                        .next()
                        .expect("status must render");
                    assert!(
                        screen.bottom() - status_top <= 160.0,
                        "{size:?} dpi {dpi} pass {pass}: status height {}",
                        screen.bottom() - status_top
                    );
                }
            }
        }
    }
}
