use eframe::egui;

use super::{interaction::Mode, keyboard, theme, tray, Desktop};

impl Desktop {
    pub(super) fn toolbar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("controls").frame(theme::panel()).show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("ferrokvm").size(theme::HEADING).strong());
                theme::badge(ui, if self.state.backend == "mock" { "MOCK" } else { "HARDWARE" },
                    if self.state.backend == "mock" { theme::ACCENT } else { theme::WARNING });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Quit").clicked() { self.window.quit(&self.state); }
                    if ui.button("Minimal view").on_hover_text("Video only, edge to edge. Ctrl+Alt+M restores full controls or switches back to minimal.").clicked() {
                        self.toggle_view(ctx);
                    }
                    let available = matches!(self.tray_status(), tray::Status::Ready);
                    if ui.add_enabled(available, egui::Button::new("Hide to tray"))
                        .on_disabled_hover_text("A working system tray is required to hide the window.").clicked() {
                        self.input.release(ctx);
                        self.window.show(false);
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
                    .on_hover_text("Optional: request cursor confinement to this window and keep video keyboard focus. OS shortcuts and app switching remain OS-owned; confinement support depends on the window system. Ctrl+Alt+Escape releases. Focus loss, hide, minimize, and view changes also release. Discrete pulses only; no held keys or dragging.").clicked() {
                    self.input.toggle_keep(ctx);
                }
                let mut awake = *self.state.jiggler.borrow();
                let label = if awake { "Keep awake: on" } else { "Keep awake: off" };
                if ui.add(egui::Button::new(label).selected(awake).corner_radius(theme::RADIUS))
                    .on_hover_text("Periodically sends a balanced mouse movement, even while the window is hidden.").clicked() {
                    awake = !awake;
                    self.state.jiggler.send_replace(awake);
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
                let layout = if show_dimensions {
                    egui::Layout::left_to_right(egui::Align::Center).with_main_wrap(true)
                } else {
                    egui::Layout::top_down(egui::Align::Min)
                };
                ui.with_layout(layout, |ui| {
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
                    if show_dimensions {
                        ui.separator();
                    }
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
                });
                match self.tray_status() {
                    tray::Status::Failed(error) => {
                        notice(ui, "System tray unavailable", &error);
                    }
                    tray::Status::Starting => {
                        ui.label(
                            egui::RichText::new("Connecting system tray...")
                                .small()
                                .color(theme::MUTED),
                        );
                    }
                    tray::Status::Ready => {}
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
                            });
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(error).small().color(theme::TEXT),
                                )
                                .wrap(),
                            );
                        });
                    if dismiss {
                        self.error = None;
                    }
                }
            });
    }
}

fn notice(ui: &mut egui::Ui, title: &str, detail: &str) {
    ui.horizontal_wrapped(|ui| {
        ui.label(egui::RichText::new(title).small().color(theme::WARNING))
            .on_hover_text(detail);
        ui.label(
            egui::RichText::new("Closing the window quits the app.")
                .small()
                .color(theme::MUTED),
        );
    });
}
