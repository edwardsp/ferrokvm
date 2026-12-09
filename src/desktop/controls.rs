use std::{sync::Arc, time::Duration};

use eframe::egui;
use num_traits::ToPrimitive;
use tokio::sync::watch;

use super::queue::Queue;
use crate::{
    input::{KeyboardRequest, PointerReport},
    state::AppState,
};

#[derive(Debug)]
pub enum Command {
    Pointer(PointerReport),
    Motion(PointerReport),
    Keyboard(KeyboardRequest),
    Reset(PointerReport),
}

pub struct Controls {
    pub queue: Arc<Queue>,
    pub errors: watch::Receiver<Option<String>>,
    task: tokio::task::JoinHandle<()>,
}

impl Controls {
    pub fn new(state: AppState, runtime: &tokio::runtime::Handle) -> Self {
        let queue = Arc::new(Queue::default());
        let pending = Arc::clone(&queue);
        let (errors, error_receiver) = watch::channel(None);
        let task = runtime.spawn(async move {
            loop {
                tokio::select! {
                    () = state.shutdown.cancelled() => break,
                    () = pending.wake.notified() => {}
                }
                while let Some(command) = pending.pop() {
                    let reset = matches!(command, Command::Reset(_));
                    let result = match command {
                        Command::Pointer(report) | Command::Motion(report) => {
                            state.pointer_report(report).await
                        }
                        Command::Keyboard(request) => state.keyboard(request).await,
                        Command::Reset(report) => {
                            let pointer = state.pointer_report(report).await;
                            let keys = state
                                .dispatch(vec![crate::protocol::release_keyboard()], Duration::ZERO)
                                .await;
                            pointer.and(keys)
                        }
                    };
                    match result {
                        Ok(()) if reset => pending.resume(),
                        Ok(()) => {}
                        Err(error) => {
                            errors.send_replace(Some(error.to_string()));
                            if reset {
                                state.shutdown.cancel();
                                return;
                            }
                            pending.reset();
                        }
                    }
                }
            }
        });
        Self {
            queue,
            errors: error_receiver,
            task,
        }
    }

    pub fn send(&self, command: Command) -> Result<(), String> {
        self.queue.push(command)
    }
}

impl Drop for Controls {
    fn drop(&mut self) {
        self.task.abort();
    }
}

pub fn pointer(rect: egui::Rect, position: egui::Pos2) -> Option<PointerReport> {
    if !rect.contains(position) || rect.width() <= 0.0 || rect.height() <= 0.0 {
        return None;
    }
    Some(PointerReport {
        x: (((position.x - rect.left()) / rect.width()).clamp(0.0, 1.0) * 4095.0)
            .round()
            .to_u16()?,
        y: (((position.y - rect.top()) / rect.height()).clamp(0.0, 1.0) * 4095.0)
            .round()
            .to_u16()?,
        buttons: 0,
        wheel: 0,
    })
}
