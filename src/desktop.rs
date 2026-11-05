use std::time::Duration;

use eframe::egui;

use crate::state::AppState;

mod chrome;
mod controls;
mod interaction;
mod keyboard;
mod lifecycle;
mod theme;
mod tray;
mod viewer;
mod window;

#[cfg(test)]
mod interaction_tests;
#[cfg(test)]
mod release_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod ui_tests;

pub fn run(state: AppState, runtime: tokio::runtime::Handle, headless: bool) -> anyhow::Result<()> {
    let shutdown = state.shutdown.clone();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("ferrokvm")
            .with_inner_size(theme::WINDOW)
            .with_min_inner_size(theme::MIN_WINDOW)
            .with_visible(!headless),
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };
    let result = eframe::run_native(
        "ferrokvm",
        options,
        Box::new(move |creation| {
            Ok(Box::new(Desktop::new(
                state,
                runtime,
                creation.egui_ctx.clone(),
                headless,
            )))
        }),
    );
    shutdown.cancel();
    result.map_err(|error| anyhow::anyhow!("Desktop could not run: {error}. Use --server-only on systems without a graphical session."))
}

struct Desktop {
    state: AppState,
    runtime: tokio::runtime::Handle,
    window: window::Window,
    tray: Option<tray::Tray>,
    controls: controls::Controls,
    viewer: viewer::Viewer,
    input: interaction::Input,
    view: interaction::View,
    full_size: egui::Vec2,
    headless_pending: bool,
    first_update: bool,
    error: Option<String>,
    wake_task: tokio::task::JoinHandle<()>,
}

impl Desktop {
    fn new(
        state: AppState,
        runtime: tokio::runtime::Handle,
        ctx: egui::Context,
        headless: bool,
    ) -> Self {
        theme::apply(&ctx);
        let window = window::Window::new(ctx.clone());
        let controls = controls::Controls::new(state.clone(), &runtime);
        let mut frames = state.frames.subscribe();
        let shutdown = state.shutdown.clone();
        let wake_task = runtime.spawn(async move {
            let mut heartbeat = tokio::time::interval(Duration::from_millis(250));
            loop {
                tokio::select! {
                    () = shutdown.cancelled() => {
                        ctx.send_viewport_cmd(egui::ViewportCommand::CursorGrab(egui::CursorGrab::None));
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        ctx.request_repaint();
                        break;
                    }
                    changed = frames.changed() => {
                        if changed.is_err() { break; }
                        ctx.request_repaint();
                    }
                    _ = heartbeat.tick() => ctx.request_repaint(),
                }
            }
        });
        Self {
            state,
            runtime,
            window,
            tray: None,
            controls,
            viewer: viewer::Viewer::default(),
            input: interaction::Input::default(),
            view: interaction::View::Full,
            full_size: theme::WINDOW.into(),
            headless_pending: headless,
            first_update: true,
            error: None,
            wake_task,
        }
    }

    fn send(&mut self, command: controls::Command) {
        if let Err(error) = self.controls.send(command) {
            self.error = Some(error);
            self.input.release(&self.window.ctx);
        }
    }

    fn draw(&mut self, ctx: &egui::Context) {
        if self.view == interaction::View::Full {
            self.toolbar(ctx);
        }
        let frame = self.state.frames.borrow().clone();
        let mut image_rect = None;
        egui::CentralPanel::default()
            .frame(
                egui::Frame::NONE
                    .fill(theme::CANVAS)
                    .inner_margin(match self.view {
                        interaction::View::Full => theme::INSET,
                        interaction::View::Minimal => 0,
                    }),
            )
            .show(ctx, |ui| {
                match self.viewer.show_view(ui, frame.as_deref(), self.view) {
                    Ok(rect) => image_rect = rect,
                    Err(error) => self.error = Some(error),
                }
            });
        for command in self.input.forward(ctx, image_rect, self.window.visible()) {
            self.send(command);
        }
    }
}

impl eframe::App for Desktop {
    fn raw_input_hook(&mut self, ctx: &egui::Context, input: &mut egui::RawInput) {
        if self.input.prepare(ctx, input) {
            self.toggle_view(ctx);
        }
    }

    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        self.lifecycle(ctx);
        if self.controls.errors.has_changed().unwrap_or(false) {
            self.error = self.controls.errors.borrow_and_update().clone();
            self.input.release(ctx);
        }
        self.draw(ctx);
    }
}

impl Drop for Desktop {
    fn drop(&mut self) {
        self.input.release(&self.window.ctx);
        self.state.shutdown.cancel();
        self.wake_task.abort();
    }
}
