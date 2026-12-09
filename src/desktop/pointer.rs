use eframe::egui::{self, Event};

use super::controls::{self, Command};
use crate::input::PointerReport;

#[derive(Default)]
pub(super) struct Pointer {
    pub buttons: u8,
    last: Option<PointerReport>,
}

impl Pointer {
    pub fn release(&mut self) -> Option<Command> {
        if self.buttons == 0 {
            return None;
        }
        self.buttons = 0;
        self.last.map(|mut report| {
            report.buttons = 0;
            report.wheel = 0;
            self.last = Some(report);
            Command::Pointer(report)
        })
    }

    pub fn event(
        &mut self,
        event: &Event,
        rect: egui::Rect,
        hover: Option<egui::Pos2>,
    ) -> Option<Command> {
        let held = self.buttons != 0;
        let (position, motion, wheel) = match event {
            Event::PointerMoved(position) => (*position, true, 0),
            Event::PointerButton {
                pos,
                button,
                pressed,
                ..
            } => {
                let mask = match button {
                    egui::PointerButton::Primary => 1,
                    egui::PointerButton::Secondary => 2,
                    egui::PointerButton::Middle => 4,
                    egui::PointerButton::Extra1 | egui::PointerButton::Extra2 => return None,
                };
                if *pressed && !rect.contains(*pos) {
                    return None;
                }
                if !*pressed && self.buttons & mask == 0 {
                    return None;
                }
                if *pressed {
                    self.buttons |= mask;
                } else {
                    self.buttons &= !mask;
                }
                (*pos, false, 0)
            }
            Event::MouseWheel { delta, .. } if delta.y.abs() > f32::EPSILON => {
                (hover?, false, if delta.y > 0.0 { 1 } else { -1 })
            }
            Event::PointerGone | Event::WindowFocused(false) => return self.release(),
            _ => return None,
        };
        let position = if held { rect.clamp(position) } else { position };
        let mut report = controls::pointer(rect, position)?;
        report.buttons = self.buttons;
        report.wheel = wheel;
        self.last = Some(report);
        Some(if motion {
            Command::Motion(report)
        } else {
            Command::Pointer(report)
        })
    }
}
