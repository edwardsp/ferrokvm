use std::time::Duration;

use eframe::egui;

use super::Desktop;

impl Desktop {
    pub(super) fn lifecycle(&mut self, ctx: &egui::Context) {
        if self.state.shutdown.is_cancelled() {
            self.input.release(ctx);
            if self.close_on_shutdown {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            return;
        }
        let (close, minimized, focused) = ctx.input(|input| {
            (
                input.viewport().close_requested(),
                input.viewport().minimized.unwrap_or(false),
                input.focused,
            )
        });
        if close {
            self.input.release(ctx);
            self.window.quit(&self.state);
            return;
        }
        self.state.display.send_if_modified(|shown| {
            let visible = self.mapped && !minimized;
            let changed = *shown != visible;
            *shown = visible;
            changed
        });
        if !focused || minimized {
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
}
