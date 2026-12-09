use eframe::egui::{self, CursorGrab, Event, Key, ViewportCommand};

use super::{controls, keyboard, theme, Desktop};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Mode {
    #[default]
    Normal,
    Keep,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum View {
    Full,
    Minimal,
}

#[derive(Default)]
pub(super) struct Input {
    pub mode: Mode,
    pub focused: bool,
    pub rect: Option<egui::Rect>,
    pub(super) pointer: Option<egui::Pos2>,
    pub(super) events: Option<Vec<Event>>,
    pub(super) blocked: bool,
    pub(super) held: super::pointer::Pointer,
    pub(super) queue: Option<std::sync::Arc<super::queue::Queue>>,
}

impl Input {
    pub fn release(&mut self, ctx: &egui::Context) {
        self.end_drag();
        self.mode = Mode::Normal;
        self.focused = false;
        ctx.send_viewport_cmd(ViewportCommand::CursorGrab(CursorGrab::None));
    }

    pub fn toggle_keep(&mut self, ctx: &egui::Context) {
        self.end_drag();
        match self.mode {
            Mode::Normal => {
                self.mode = Mode::Keep;
                self.focused = true;
                ctx.send_viewport_cmd(ViewportCommand::CursorGrab(CursorGrab::Confined));
            }
            Mode::Keep => self.release(ctx),
        }
        self.blocked = true;
    }

    fn end_drag(&mut self) {
        self.held.release();
        if let Some(queue) = &self.queue {
            queue.release_if_needed();
        }
    }

    fn active(&self) -> bool {
        self.focused
            && match self.mode {
                Mode::Normal => self
                    .pointer
                    .is_some_and(|pos| self.rect.is_some_and(|rect| rect.contains(pos))),
                Mode::Keep => true,
            }
    }

    fn observe(&mut self, event: &Event) {
        match event {
            Event::PointerMoved(pos) => self.pointer = Some(*pos),
            Event::PointerGone => {
                self.pointer = None;
                self.focused = false;
            }
            Event::PointerButton {
                pos, pressed: true, ..
            } => {
                self.pointer = Some(*pos);
                self.focused = self.rect.is_some_and(|rect| rect.contains(*pos));
            }
            _ => {}
        }
    }

    pub fn prepare(&mut self, ctx: &egui::Context, input: &mut egui::RawInput) -> bool {
        let minimal_chord = input.events.iter().any(|event| local_key(event, Key::M));
        let keep_chord = input.events.iter().any(|event| local_key(event, Key::L));
        let keep_toggle = input.events.iter().any(|event| {
            local_key(event, Key::L) && matches!(event, Event::Key { repeat: false, .. })
        });
        let toggle = input.events.iter().any(|event| {
            local_key(event, Key::M) && matches!(event, Event::Key { repeat: false, .. })
        });
        let release = input
            .events
            .iter()
            .any(|event| local_key(event, Key::Escape));
        let lost = !input.focused
            || input
                .events
                .iter()
                .any(|event| matches!(event, Event::WindowFocused(false)));
        if lost || release {
            self.release(ctx);
        } else if keep_toggle {
            self.toggle_keep(ctx);
        }
        self.blocked = lost || release || minimal_chord || keep_chord;
        if release || minimal_chord || keep_chord {
            input.events.retain(|event| !is_keyboard(event));
        }
        self.events = Some(input.events.clone());
        let mut probe = Self {
            mode: self.mode,
            focused: self.focused,
            rect: self.rect,
            pointer: self.pointer,
            ..Self::default()
        };
        input.events.retain(|event| {
            probe.observe(event);
            !(probe.active() && is_keyboard(event))
        });
        toggle
    }

    pub fn forward(
        &mut self,
        ctx: &egui::Context,
        rect: Option<egui::Rect>,
    ) -> Vec<controls::Command> {
        self.rect = rect;
        let events = self
            .events
            .take()
            .unwrap_or_else(|| ctx.input(|input| input.events.clone()));
        let usable = rect.is_some()
            && ctx.input(|input| input.focused && !input.viewport().minimized.unwrap_or(false));
        if !usable {
            self.release(ctx);
        }
        if std::mem::take(&mut self.blocked) || !usable {
            return Vec::new();
        }
        if self.mode == Mode::Keep {
            ctx.send_viewport_cmd(ViewportCommand::CursorGrab(CursorGrab::Confined));
        }
        let mut commands = Vec::new();
        let mut index = 0;
        while index < events.len() {
            let event = &events[index];
            if is_keyboard(event) {
                let start = index;
                while index < events.len() && is_keyboard(&events[index]) {
                    index += 1;
                }
                if self.active() {
                    let keys: Vec<_> = events[start..index].iter().filter(|event| !matches!(event, Event::Key { key: Key::Tab, modifiers, .. } if modifiers.alt || modifiers.mac_cmd)).cloned().collect();
                    commands.extend(
                        keyboard::requests(&keys)
                            .into_iter()
                            .map(controls::Command::Keyboard),
                    );
                }
                continue;
            }
            index += 1;
            let dragging = self.held.buttons != 0;
            self.observe(event);
            if self.active() || dragging {
                if let Some(rect) = rect {
                    commands.extend(self.held.event(event, rect, self.pointer));
                }
            }
            if matches!(event, Event::PointerGone) {
                self.mode = Mode::Normal;
                self.focused = false;
                ctx.send_viewport_cmd(ViewportCommand::CursorGrab(CursorGrab::None));
            }
        }
        commands
    }
}

fn is_keyboard(event: &Event) -> bool {
    matches!(
        event,
        Event::Key { .. }
            | Event::Text(_)
            | Event::Copy
            | Event::Cut
            | Event::Paste(_)
            | Event::Ime(_)
    )
}

fn local_key(event: &Event, shortcut: Key) -> bool {
    matches!(event, Event::Key { key, pressed: true, modifiers, .. } if *key == shortcut && modifiers.ctrl && modifiers.alt)
}

impl Desktop {
    pub(super) fn toggle_view(&mut self, ctx: &egui::Context) {
        self.input.end_drag();
        self.input.focused = self.input.mode == Mode::Keep;
        self.view = match self.view {
            View::Full => {
                self.full_size = ctx.input(|input| {
                    input
                        .viewport()
                        .inner_rect
                        .map(|rect| rect.size())
                        .unwrap_or(self.full_size)
                });
                ctx.send_viewport_cmd(ViewportCommand::MinInnerSize(theme::MINIMAL_MIN.into()));
                ctx.send_viewport_cmd(ViewportCommand::InnerSize(self.viewer.compact_size()));
                View::Minimal
            }
            View::Minimal => {
                ctx.send_viewport_cmd(ViewportCommand::MinInnerSize(theme::MIN_WINDOW.into()));
                ctx.send_viewport_cmd(ViewportCommand::InnerSize(self.full_size));
                View::Full
            }
        };
        self.input.blocked = true;
        if self.input.mode == Mode::Keep {
            ctx.send_viewport_cmd(ViewportCommand::CursorGrab(CursorGrab::Confined));
        }
    }
}
