use eframe::egui;

use super::launcher::{Launcher, Message};

impl Launcher {
    pub(super) fn accept_devices(&mut self, devices: crate::hardware::ConnectionDevices) {
        self.serial = match devices.serial.as_slice() {
            [device] => Some(device.path.clone()),
            _ => None,
        };
        self.select_video(match devices.video.as_slice() {
            [device] => Some(device.index),
            _ => None,
        });
        self.devices = devices;
    }

    pub(super) fn select_video(&mut self, video: Option<u32>) {
        if self.video != video {
            self.video = video;
            self.modes.invalidate(video);
        }
    }

    pub(super) fn invalidate_devices(&mut self) {
        self.serial = None;
        self.video = None;
        self.modes.invalidate(None);
    }

    pub(super) fn load_modes(&mut self, ctx: &egui::Context) {
        let Some(camera) = self.video else {
            return;
        };
        if self.modes.loading() || self.refreshing || self.busy {
            return;
        }
        let query = self.modes.begin(camera);
        let sender = self.sender.clone();
        let ctx = ctx.clone();
        let task = self.runtime.spawn(async move {
            let result =
                tokio::task::spawn_blocking(move || crate::hardware::list_video_modes(camera))
                    .await
                    .map_err(|error| format!("Mode inspection failed: {error}"))
                    .and_then(|result| result.map_err(|error| format!("{error:#}")));
            let _sent = sender.send(Message::Modes(query, result)).await;
            ctx.request_repaint();
        });
        self.track(task);
    }
}
