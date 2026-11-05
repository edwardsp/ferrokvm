use std::time::Duration;

use eframe::egui;

use super::{tray, Desktop};

impl Desktop {
    pub(super) fn lifecycle(&mut self, ctx: &egui::Context) {
        if self.tray.is_none() {
            self.tray = Some(tray::Tray::new(
                self.state.clone(),
                &self.runtime,
                self.window.clone(),
            ));
        }
        let status = self.tray_status();
        let available = matches!(status, tray::Status::Ready);
        if self.headless_pending && !self.first_update {
            match &status {
                tray::Status::Ready => {
                    self.window.show(false);
                    self.headless_pending = false;
                }
                tray::Status::Failed(_) => {
                    self.window.show(true);
                    self.headless_pending = false;
                }
                tray::Status::Starting => {}
            }
        }
        self.first_update = false;
        if let Some(tray) = &self.tray {
            tray.refresh();
        }
        if self.state.shutdown.is_cancelled() {
            self.input.release(ctx);
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        let (close, minimized, focused) = ctx.input(|input| {
            (
                input.viewport().close_requested(),
                input.viewport().minimized.unwrap_or(false),
                input.focused,
            )
        });
        if close && available {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.window.show(false);
        } else if close {
            self.state.shutdown.cancel();
        }
        if minimized && available && self.window.visible() {
            self.window.show(false);
        }
        if !focused || !self.window.visible() || minimized {
            self.input.release(ctx);
        }
        if ctx.input(|input| {
            input.events.iter().any(|event| {
                matches!(
                    event,
                    egui::Event::WindowFocused(false)
                        | egui::Event::Key {
                            key: egui::Key::Escape,
                            pressed: true,
                            modifiers: egui::Modifiers {
                                ctrl: true,
                                alt: true,
                                ..
                            },
                            ..
                        }
                )
            })
        }) {
            self.input.release(ctx);
        }
        ctx.request_repaint_after(Duration::from_millis(250));
    }

    pub(super) fn tray_status(&self) -> tray::Status {
        self.tray
            .as_ref()
            .map(tray::Tray::status)
            .unwrap_or(tray::Status::Starting)
    }
}
