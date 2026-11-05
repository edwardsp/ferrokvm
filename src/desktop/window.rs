use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};

use eframe::egui::{Context, ViewportCommand};

#[derive(Clone)]
pub struct Window {
    pub ctx: Context,
    visible: Arc<AtomicBool>,
}

impl Window {
    pub fn new(ctx: Context) -> Self {
        Self {
            ctx,
            visible: Arc::new(AtomicBool::new(true)),
        }
    }

    pub fn visible(&self) -> bool {
        self.visible.load(Ordering::SeqCst)
    }

    pub fn show(&self, visible: bool) {
        if !visible {
            self.ctx
                .send_viewport_cmd(ViewportCommand::CursorGrab(eframe::egui::CursorGrab::None));
        }
        self.visible.store(visible, Ordering::SeqCst);
        if visible {
            self.ctx
                .send_viewport_cmd(ViewportCommand::Minimized(false));
        }
        self.ctx
            .send_viewport_cmd(ViewportCommand::Visible(visible));
        if visible {
            self.ctx.send_viewport_cmd(ViewportCommand::Focus);
        }
        self.ctx.request_repaint();
    }

    pub fn toggle(&self) {
        self.show(!self.visible());
    }

    pub fn quit(&self, state: &crate::state::AppState) {
        self.ctx
            .send_viewport_cmd(ViewportCommand::CursorGrab(eframe::egui::CursorGrab::None));
        state.shutdown.cancel();
        self.ctx.send_viewport_cmd(ViewportCommand::Close);
        self.ctx.request_repaint();
    }
}
