use eframe::egui;

use super::{interaction::View, theme};
use crate::frame::Frame;

#[derive(Default)]
pub struct Viewer {
    texture: Option<egui::TextureHandle>,
    sequence: Option<u64>,
    size: [u32; 2],
}

impl Viewer {
    pub fn dimensions(&self) -> Option<String> {
        self.sequence
            .map(|sequence| format!("{} x {} | frame {sequence}", self.size[0], self.size[1]))
    }

    #[cfg(test)]
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        frame: Option<&Frame>,
    ) -> Result<Option<egui::Rect>, String> {
        self.show_view(ui, frame, View::Full)
    }

    pub fn compact_size(&self) -> egui::Vec2 {
        let aspect = self
            .texture
            .as_ref()
            .map(|texture| texture.aspect_ratio())
            .unwrap_or(16.0 / 9.0);
        egui::vec2(640.0, (640.0 / aspect).max(theme::MINIMAL_MIN[1]))
    }

    pub fn show_view(
        &mut self,
        ui: &mut egui::Ui,
        frame: Option<&Frame>,
        view: View,
    ) -> Result<Option<egui::Rect>, String> {
        let Some(frame) = frame else {
            self.sequence = None;
            if view == View::Minimal {
                return Ok(None);
            }
            ui.centered_and_justified(|ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space((ui.available_height() / 2.0 - theme::CONTROL_HEIGHT).max(0.0));
                    ui.label(
                        egui::RichText::new("Waiting for video")
                            .size(theme::HEADING)
                            .color(theme::TEXT),
                    );
                    ui.add_space(theme::UNIT);
                    ui.label(
                        egui::RichText::new("The console appears here when a frame is available.")
                            .small()
                            .color(theme::MUTED),
                    );
                });
            });
            return Ok(None);
        };
        if self.sequence != Some(frame.sequence) {
            let width = usize::try_from(frame.width).map_err(|error| error.to_string())?;
            let height = usize::try_from(frame.height).map_err(|error| error.to_string())?;
            let expected = width
                .checked_mul(height)
                .and_then(|pixels| pixels.checked_mul(3));
            if width == 0 || height == 0 || expected != Some(frame.rgb.len()) {
                return Err("Video frame has invalid RGB dimensions".into());
            }
            let image = egui::ColorImage::from_rgb([width, height], &frame.rgb);
            match &mut self.texture {
                Some(texture) => texture.set(image, egui::TextureOptions::LINEAR),
                None => {
                    self.texture = Some(ui.ctx().load_texture(
                        "video",
                        image,
                        egui::TextureOptions::LINEAR,
                    ))
                }
            }
            self.sequence = Some(frame.sequence);
            self.size = [frame.width, frame.height];
        }
        let Some(texture) = &self.texture else {
            return Ok(None);
        };
        let available = ui.available_size();
        let source = texture.size_vec2();
        let scale = (available.x / source.x).min(available.y / source.y);
        let size = match view {
            View::Full => source * scale,
            View::Minimal => available,
        };
        let canvas = ui.allocate_rect(ui.available_rect_before_wrap(), egui::Sense::hover());
        let rect = egui::Rect::from_center_size(canvas.rect.center(), size);
        if view == View::Full {
            ui.painter().rect_stroke(
                rect.expand(1.0),
                theme::RADIUS,
                egui::Stroke::new(1.0, theme::BORDER),
                egui::StrokeKind::Outside,
            );
        }
        ui.put(
            rect,
            egui::Image::new(texture)
                .maintain_aspect_ratio(view == View::Full)
                .fit_to_exact_size(size)
                .sense(egui::Sense::hover()),
        );
        Ok(Some(rect))
    }
}
