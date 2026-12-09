use std::{collections::VecDeque, sync::Mutex};

use tokio::sync::Notify;

use super::controls::Command;
use crate::input::PointerReport;

pub(super) const CAPACITY: usize = 64;

#[derive(Default)]
pub struct Queue {
    inner: Mutex<Pending>,
    pub wake: Notify,
}

#[derive(Default)]
struct Pending {
    commands: VecDeque<Command>,
    position: Option<PointerReport>,
    resetting: bool,
    remote_held: bool,
}

impl Pending {
    fn reset(&mut self) {
        self.commands.clear();
        let mut report = self.position.unwrap_or(PointerReport {
            x: 0,
            y: 0,
            buttons: 0,
            wheel: 0,
        });
        report.buttons = 0;
        report.wheel = 0;
        self.commands.push_back(Command::Reset(report));
        self.resetting = true;
    }
}

impl Queue {
    pub fn push(&self, command: Command) -> Result<(), String> {
        let mut pending = self.inner.lock().map_err(|error| error.to_string())?;
        if pending.resetting {
            return Err("Input safety reset pending".into());
        }
        match &command {
            Command::Pointer(report) | Command::Motion(report) | Command::Reset(report) => {
                pending.position = Some(*report)
            }
            Command::Keyboard(_) => {}
        }
        if let (Some(Command::Motion(previous)), Command::Motion(report)) =
            (pending.commands.back_mut(), &command)
        {
            if previous.buttons == report.buttons && previous.wheel == 0 && report.wheel == 0 {
                *previous = *report;
                return Ok(());
            }
        }
        if pending.commands.len() == CAPACITY {
            pending.reset();
            self.wake.notify_one();
            return Err("Input queue full; releasing remote input".into());
        }
        pending.commands.push_back(command);
        self.wake.notify_one();
        Ok(())
    }

    pub fn pop(&self) -> Option<Command> {
        let mut pending = self
            .inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let command = pending.commands.pop_front()?;
        match &command {
            Command::Pointer(report) | Command::Motion(report) | Command::Reset(report) => {
                pending.remote_held = report.buttons != 0
            }
            Command::Keyboard(_) => {}
        }
        Some(command)
    }

    pub fn release_if_needed(&self) {
        let mut pending = self
            .inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let held = pending.remote_held || pending.commands.iter().any(|command| matches!(command, Command::Pointer(report) | Command::Motion(report) if report.buttons != 0));
        if held && !pending.resetting {
            pending.reset();
            self.wake.notify_one();
        }
    }

    pub fn reset(&self) {
        self.inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .reset();
        self.wake.notify_one();
    }

    pub fn resume(&self) {
        self.inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .resetting = false;
    }
}
