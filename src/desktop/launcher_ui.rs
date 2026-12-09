use eframe::egui;

use super::{launcher::Launcher, theme};
use crate::config::Backend;

impl Launcher {
    pub(super) fn draw(&mut self, ctx: &egui::Context) {
        ctx.send_viewport_cmd(egui::ViewportCommand::Title("ferrokvm - Connect".into()));
        self.connection_footer(ctx);
        egui::CentralPanel::default().frame(theme::panel().fill(theme::CANVAS)).show(ctx, |ui| {
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                theme::setup_content(ui, |ui| {
                ui.add_space(if ctx.screen_rect().height() > theme::WINDOW[1] { theme::SETUP_TOP } else { theme::GAP });
                ui.label(egui::RichText::new("ferrokvm").monospace().color(theme::ACCENT));
                ui.label(egui::RichText::new("Your console starts here").size(theme::SETUP_TITLE).strong());
                ui.colored_label(theme::MUTED, "Connect NanoKVM-USB control and video. Nothing opens until you choose.");
                ui.add_space(theme::SECTION_GAP);
                ui.add_enabled_ui(!self.busy && !self.refreshing, |ui| {
                    self.selectors(ui, ctx);
                    ui.add_space(theme::GAP);
                    ui.collapsing("Advanced", |ui| {
                        ui.horizontal(|ui| {
                            ui.label("Remote control port");
                            ui.add(egui::DragValue::new(&mut self.config.port).range(0..=u16::MAX));
                        });
                        ui.colored_label(theme::MUTED, "Opened only when you turn on Remote control after connecting. Use 0 for any free port.");
                    });
                });
                });
            });
        });
    }

    fn connection_footer(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::bottom("connection_footer")
            .frame(theme::panel())
            .show(ctx, |ui| {
                theme::setup_content(ui, |ui| {
                    let readiness = self.readiness();
                    let summary = {
                        #[cfg(feature = "hardware")]
                        {
                            self.modes.selected_mode(self.video).map(|mode| {
                                format!(
                                    "{} x {}  /  {} fps  /  {}",
                                    mode.width,
                                    mode.height,
                                    mode.fps,
                                    super::mode_ui::format_label(mode.format)
                                )
                            })
                        }
                        #[cfg(not(feature = "hardware"))]
                        {
                            None::<String>
                        }
                    };
                    let wide = ui.available_width() >= theme::SETUP_COLUMNS;
                    ui.with_layout(
                        if wide {
                            egui::Layout::right_to_left(egui::Align::Center)
                        } else {
                            egui::Layout::left_to_right(egui::Align::Center)
                        },
                        |ui| {
                            if ui
                        .add_enabled(
                            readiness.is_ok(),
                            egui::Button::new(
                                egui::RichText::new("Connect").strong().color(theme::CANVAS),
                            )
                            .fill(theme::ACCENT)
                            .min_size(egui::vec2(theme::CAPTURE_WIDTH, theme::CONTROL_HEIGHT)),
                        )
                        .on_hover_text(
                            "Open the selected devices, start capture and allow remote input.",
                        )
                        .clicked()
                    {
                        if let Ok(config) = &readiness {
                            self.start(config.clone(), ctx);
                        }
                    }
                            if ui
                                .add_enabled(
                                    !self.busy && !self.refreshing,
                                    egui::Button::new("Demo (mock)"),
                                )
                                .clicked()
                            {
                                let mut config = self.config.clone();
                                config.backend = Backend::Mock;
                                config.allow_hardware = false;
                                config.serial_port = None;
                                config.camera = None;
                                config.list_devices = false;
                                self.start(config, ctx);
                            }
                            if self.busy || self.refreshing {
                                ui.spinner();
                            }
                            if wide {
                                if let Some(summary) = &summary {
                                    ui.with_layout(
                                        egui::Layout::left_to_right(egui::Align::Center),
                                        |ui| {
                                            ui.label(
                                                egui::RichText::new(summary)
                                                    .monospace()
                                                    .color(theme::TEXT),
                                            );
                                        },
                                    );
                                }
                            }
                        },
                    );
                    if !wide {
                        if let Some(summary) = &summary {
                            ui.label(egui::RichText::new(summary).monospace().color(theme::TEXT));
                        }
                    }
                    match readiness {
                        Ok(_) => {
                            ui.colored_label(
                            theme::ACCENT,
                            "Ready. Connect opens the selected devices and enables remote input.",
                        );
                        }
                        Err(blocker) => {
                            ui.colored_label(theme::MUTED, blocker.reason());
                        }
                    }
                    let error = self.error.as_deref();
                    #[cfg(feature = "hardware")]
                    let error = error.or(self.modes.error.as_deref());
                    if let Some(error) = error {
                        egui::ScrollArea::vertical()
                            .id_salt("connection_error")
                            .max_height(theme::CONTROL_HEIGHT * 2.0)
                            .show(ui, |ui| {
                                ui.colored_label(theme::ERROR, error);
                            });
                    }
                });
            });
    }

    #[cfg(not(feature = "hardware"))]
    fn selectors(&mut self, ui: &mut egui::Ui, _: &egui::Context) {
        ui.colored_label(theme::WARNING, "Hardware support is unavailable. Rebuild with --features hardware, or use Demo (mock).");
    }
}
