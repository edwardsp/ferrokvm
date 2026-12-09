use eframe::egui;

use super::{launcher::Launcher, mode_selection::ModeSelection, theme};
use crate::config::PixelFormat;

impl Launcher {
    pub(super) fn mode_controls(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.heading("Video mode");
        ui.colored_label(theme::MUTED, "Use an advertised capture mode.");
        ui.add_space(theme::UNIT);
        if ui
            .add_enabled(
                self.video.is_some() && !self.modes.loading(),
                egui::Button::new("Load video modes"),
            )
            .clicked()
        {
            self.load_modes(ctx);
        }
        ui.colored_label(
            theme::MUTED,
            if self.video.is_some() {
                "Inspects the selected camera. Stop other capture clients first."
            } else {
                "Select video capture above before loading modes."
            },
        );
        #[cfg(not(target_os = "linux"))]
        ui.colored_label(
            theme::WARNING,
            "Mode inspection may negotiate an initial format on this platform.",
        );
        if self.modes.loading() {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label("Loading video modes...");
            });
        }
        if self.modes.loaded {
            if self.modes.modes.is_empty() {
                ui.colored_label(theme::WARNING, "No supported video modes were reported. See inspection notes or try another device.");
            } else {
                self.modes.draw(ui);
            }
        }
        if !self.modes.notes.is_empty() {
            ui.collapsing("Inspection notes", |ui| {
                for note in &self.modes.notes {
                    ui.colored_label(theme::MUTED, note);
                }
            });
        }
    }
}

impl ModeSelection {
    fn draw(&mut self, ui: &mut egui::Ui) {
        ui.label("Resolution");
        let mut resolution = self.resolution;
        egui::ComboBox::from_id_salt("mode_resolution")
            .width(ui.available_width())
            .selected_text(resolution.map_or_else(
                || "Select resolution".into(),
                |(width, height)| format!("{width} x {height}"),
            ))
            .show_ui(ui, |ui| {
                for (width, height) in self.resolutions() {
                    ui.selectable_value(
                        &mut resolution,
                        Some((width, height)),
                        format!("{width} x {height}"),
                    );
                }
            });
        if resolution != self.resolution {
            self.select_resolution(resolution);
        }
        ui.label("FPS");
        let mut fps = self.fps;
        ui.add_enabled_ui(self.resolution.is_some(), |ui| {
            egui::ComboBox::from_id_salt("mode_fps")
                .width(ui.available_width())
                .selected_text(fps.map_or_else(|| "Select FPS".into(), |fps| format!("{fps} FPS")))
                .show_ui(ui, |ui| {
                    for rate in self.rates() {
                        ui.selectable_value(&mut fps, Some(rate), format!("{rate} FPS"));
                    }
                });
        });
        if fps != self.fps {
            self.select_fps(fps);
        }
        ui.label("Encoding");
        ui.add_enabled_ui(self.fps.is_some(), |ui| {
            egui::ComboBox::from_id_salt("mode_format")
                .width(ui.available_width())
                .selected_text(self.format.map_or("Select encoding", format_label))
                .show_ui(ui, |ui| {
                    for format in self.formats() {
                        ui.selectable_value(&mut self.format, Some(format), format_label(format));
                    }
                });
        });
    }
}

pub(super) fn format_label(format: PixelFormat) -> &'static str {
    match format {
        PixelFormat::Mjpeg => "MJPEG",
        PixelFormat::Yuyv => "YUYV",
        PixelFormat::Nv12 => "NV12",
        PixelFormat::Rgb => "RGB",
        PixelFormat::Bgr => "BGR",
        PixelFormat::Gray => "Gray",
    }
}
