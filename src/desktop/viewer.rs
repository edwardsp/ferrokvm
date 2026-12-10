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
            self.sequence = Some(frame.sequence);
            match frame.rgba() {
                // A frame published while the window was hidden decodes here;
                // keep showing the previous image if that payload is damaged.
                Err(error) => tracing::debug!(%error, "skipping undecodable video frame"),
                Ok(rgba) => {
                    let width = usize::try_from(frame.width).map_err(|error| error.to_string())?;
                    let height =
                        usize::try_from(frame.height).map_err(|error| error.to_string())?;
                    // Opaque RGBA is already premultiplied, so this is a plain copy.
                    let image = egui::ColorImage {
                        size: [width, height],
                        pixels: bytemuck::cast_slice(rgba).to_vec(),
                    };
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
                    self.size = [frame.width, frame.height];
                }
            }
        }
        let Some(texture) = &self.texture else {
            return Ok(None);
        };
        let available = ui.available_size();
        let source = texture.size_vec2();
        let scale = (available.x / source.x).min(available.y / source.y);
        let size = source * scale;
        let canvas = ui.allocate_rect(ui.available_rect_before_wrap(), egui::Sense::hover());
        let rect = egui::Rect::from_center_size(canvas.rect.center(), size);
        if view == View::Full {
            ui.painter().rect_stroke(
                rect.expand(1.0),
                theme::RADIUS,
                egui::Stroke::new(1.0_f32, theme::BORDER),
                egui::StrokeKind::Outside,
            );
        }
        ui.put(
            rect,
            egui::Image::new(texture)
                .maintain_aspect_ratio(true)
                .fit_to_exact_size(size)
                .sense(egui::Sense::hover()),
        );
        Ok(Some(rect))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::desktop::controls;

    #[test]
    fn both_views_center_aspect_fit_for_landscape_portrait_and_matching_frames() {
        for view in [View::Full, View::Minimal] {
            for (dimensions, expected) in [
                (
                    [4, 2],
                    egui::Rect::from_min_max(egui::pos2(0.0, 100.0), egui::pos2(800.0, 500.0)),
                ),
                (
                    [2, 4],
                    egui::Rect::from_min_max(egui::pos2(250.0, 0.0), egui::pos2(550.0, 600.0)),
                ),
                (
                    [4, 3],
                    egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(800.0, 600.0)),
                ),
            ] {
                let ctx = egui::Context::default();
                ctx.tessellation_options_mut(|options| options.feathering = false);
                let [width, height] = dimensions;
                let frame = Frame::from_rgba(
                    width,
                    height,
                    [180, 180, 180, 255].repeat(usize::try_from(width * height).unwrap()),
                    1,
                )
                .unwrap();
                let mut viewer = Viewer::default();
                let mut rect = None;

                let output = ctx.run(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(800.0, 600.0),
                        )),
                        ..Default::default()
                    },
                    |ctx| {
                        egui::CentralPanel::default()
                            .frame(egui::Frame::NONE)
                            .show(ctx, |ui| {
                                rect = viewer.show_view(ui, Some(&frame), view).unwrap();
                            });
                    },
                );

                let rect = rect.unwrap();
                assert_eq!(rect, expected, "{view:?}: {dimensions:?}");
                let meshes = ctx.tessellate(output.shapes, output.pixels_per_point);
                assert!(meshes.iter().any(|shape| matches!(&shape.primitive, egui::epaint::Primitive::Mesh(mesh) if mesh.texture_id != egui::TextureId::default() && mesh.calc_bounds().intersect(shape.clip_rect) == expected)), "{view:?}: {dimensions:?}");
                for (position, coordinates) in [
                    (rect.left_top(), (0, 0)),
                    (rect.center(), (2048, 2048)),
                    (rect.right_bottom(), (4095, 4095)),
                ] {
                    let request = controls::pointer(rect, position).unwrap();
                    assert_eq!((request.x, request.y), coordinates);
                }
                for position in [
                    egui::pos2(0.0, 300.0),
                    egui::pos2(800.0, 300.0),
                    egui::pos2(400.0, 0.0),
                    egui::pos2(400.0, 600.0),
                ] {
                    if !expected.contains(position) {
                        assert!(controls::pointer(rect, position).is_none());
                    }
                }
            }
        }
    }
}
