use eframe::egui;

use super::{interaction::Mode, keyboard, theme, Desktop};

impl Desktop {
    pub(super) fn toolbar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("controls").frame(theme::panel()).show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("ferrokvm").size(theme::HEADING).strong());
                theme::badge(ui, if self.state.backend == "mock" { "MOCK" } else { "HARDWARE" },
                    if self.state.backend == "mock" { theme::ACCENT } else { theme::WARNING });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Quit").clicked() {
                        self.input.release(ctx);
                        self.window.quit(&self.state);
                    }
                    if ui.button("Minimal view").on_hover_text("Video only, centered and scaled to fit without changing proportions. Ctrl+Alt+M restores full controls or switches back to minimal.").clicked() {
                        self.toggle_view(ctx);
                    }
                });
            });
            ui.add_space(theme::UNIT);
            ui.label(egui::RichText::new(if self.state.backend == "mock" {
                "Test-pattern video. All input is simulated; no hardware is accessed."
            } else { "NanoKVM-USB console. Focused video input is sent to the connected machine." })
                .small().color(theme::MUTED));
            ui.add_space(theme::GAP);
            ui.horizontal_wrapped(|ui| {
                let keeping = self.input.mode == Mode::Keep;
                let capture_label = if keeping { "Release input" } else { "Keep keyboard/mouse" };
                if ui.add(egui::Button::new(egui::RichText::new(capture_label).strong()
                    .color(theme::ACCENT)).selected(keeping).corner_radius(theme::RADIUS).min_size(egui::vec2(theme::CAPTURE_WIDTH, theme::CONTROL_HEIGHT)))
                    .on_hover_text("Ctrl+Alt+L toggles retention in either view. Optional cursor confinement; OS shortcuts stay local. Ctrl+Alt+Escape, focus loss, minimize, and close release input. View changes retain your selection but end dragging. Mouse dragging is supported; keys use discrete pulses.").clicked() {
                    self.input.toggle_keep(ctx);
                }
                let mut awake = *self.state.jiggler.borrow();
                let label = if awake { "Keep awake: on" } else { "Keep awake: off" };
                if ui.add(egui::Button::new(label).selected(awake).corner_radius(theme::RADIUS))
                    .on_hover_text("Periodically sends a balanced mouse movement, even while the window is minimized.").clicked() {
                    awake = !awake;
                    self.state.jiggler.send_replace(awake);
                }
                let remote_on = self.remote.is_some();
                if ui.add(egui::Button::new(if remote_on { "Remote control: on" } else { "Remote control: off" })
                    .selected(remote_on).corner_radius(theme::RADIUS))
                    .on_hover_text("Opens a loopback-only API port attached to this session so an agent can capture frames and send input to the connected machine. Your local mouse and keyboard are never moved.").clicked() {
                    self.toggle_remote();
                }
                match &self.remote {
                    Some(remote) => {
                        ui.label(egui::RichText::new(format!("http://{}/api/v1", remote.address)).monospace().small().color(theme::ACCENT));
                    }
                    None => {
                        ui.label(egui::RichText::new("Port").small().color(theme::MUTED));
                        ui.add(egui::DragValue::new(&mut self.remote_port).range(0..=u16::MAX))
                            .on_hover_text("0 picks any free port.");
                    }
                }
                ui.label(egui::RichText::new(if keeping { "Retention requested" } else { "Click video to type; move out freely" })
                    .small().color(if keeping { theme::ACCENT } else { theme::MUTED }));
            });
        });
        self.statusbar(ctx);
    }

    fn statusbar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::bottom("status")
            .frame(theme::panel())
            .show(ctx, |ui| {
                let show_dimensions = ui.available_width() >= theme::COMPACT_WIDTH;
                let status_line = |ui: &mut egui::Ui| {
                    ui.colored_label(
                        if self.input.focused {
                            theme::ACCENT
                        } else {
                            theme::MUTED
                        },
                        if self.input.mode == Mode::Keep {
                            "Keeping input (OS shortcuts stay local)"
                        } else {
                            "Normal input - no locking"
                        },
                    );
                    ui.label(
                        egui::RichText::new("Ctrl+Alt+M: minimal / full view")
                            .small()
                            .color(theme::MUTED),
                    );
                    ui.label(
                        egui::RichText::new(keyboard::release_label())
                            .small()
                            .color(theme::MUTED),
                    );
                    if show_dimensions {
                        if let Some(dimensions) = self.viewer.dimensions() {
                            ui.label(
                                egui::RichText::new(dimensions)
                                    .monospace()
                                    .color(theme::MUTED),
                            );
                        }
                    }
                };
                if show_dimensions {
                    ui.horizontal_wrapped(status_line);
                } else {
                    ui.vertical(status_line);
                }
                if let Some(error) = &self.error {
                    let mut dismiss = false;
                    egui::Frame::NONE
                        .fill(theme::NOTICE)
                        .corner_radius(theme::RADIUS)
                        .inner_margin(theme::GAP)
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.colored_label(theme::ERROR, "Console error");
                                dismiss = ui.small_button("Dismiss").clicked();
                                ui.add(
                                    egui::Label::new(
                                        egui::RichText::new(error).small().color(theme::TEXT),
                                    )
                                    .truncate(),
                                )
                                .on_hover_text(error);
                            });
                        });
                    if dismiss {
                        self.error = None;
                    }
                }
            });
    }
}
