use eframe::egui;

use super::{
    launcher::{Launcher, Message},
    theme,
};

impl Launcher {
    pub(super) fn selectors(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        if ui.available_width() >= theme::SETUP_COLUMNS {
            ui.scope(|ui| {
                ui.spacing_mut().item_spacing.x = theme::SECTION_GAP;
                ui.columns(2, |columns| {
                    theme::setup_section(&mut columns[0], |ui| self.device_controls(ui, ctx));
                    theme::setup_section(&mut columns[1], |ui| self.mode_controls(ui, ctx));
                });
            });
        } else {
            theme::setup_section(ui, |ui| self.device_controls(ui, ctx));
            ui.add_space(theme::GAP);
            theme::setup_section(ui, |ui| self.mode_controls(ui, ctx));
        }
    }

    fn device_controls(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.heading("Devices");
        ui.colored_label(theme::MUTED, "Choose the control and capture connections.");
        ui.add_space(theme::UNIT);
        ui.horizontal(|ui| {
            if ui
                .button("Refresh devices")
                .on_hover_text("Enumerate devices only; no streaming or serial connection.")
                .clicked()
            {
                self.refreshing = true;
                self.error = None;
                self.invalidate_devices();
                let sender = self.sender.clone();
                let ctx = ctx.clone();
                let task = self.runtime.spawn_blocking(move || {
                    let result = crate::hardware::list_connection_devices()
                        .map_err(|error| format!("{error:#}"));
                    let _sent = sender.blocking_send(Message::Devices(result));
                    ctx.request_repaint();
                });
                self.track(task);
            }
        });
        ui.add_space(theme::GAP);
        ui.label("USB control");
        let label = self
            .devices
            .serial
            .iter()
            .find(|device| Some(&device.path) == self.serial.as_ref())
            .map(|device| device.label.as_str())
            .unwrap_or("Select a USB serial device");
        egui::ComboBox::from_id_salt("serial_device")
            .width(ui.available_width())
            .selected_text(label)
            .wrap_mode(egui::TextWrapMode::Truncate)
            .show_ui(ui, |ui| {
                for device in &self.devices.serial {
                    ui.selectable_value(&mut self.serial, Some(device.path.clone()), &device.label);
                }
            });
        ui.label("Video capture");
        let label = self
            .devices
            .video
            .iter()
            .find(|device| Some(device.index) == self.video)
            .map(|device| device.label.as_str())
            .unwrap_or("Select a video device");
        let mut video = self.video;
        egui::ComboBox::from_id_salt("video_device")
            .width(ui.available_width())
            .selected_text(label)
            .wrap_mode(egui::TextWrapMode::Truncate)
            .show_ui(ui, |ui| {
                for device in &self.devices.video {
                    ui.selectable_value(&mut video, Some(device.index), &device.label);
                }
            });
        self.select_video(video);
    }
}
