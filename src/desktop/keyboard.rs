use eframe::egui::{Event, Key, ModifierNames, Modifiers};

use crate::input::{KeyboardRequest, Modifier};

pub fn requests(events: &[Event]) -> Vec<KeyboardRequest> {
    let has_text = events.iter().any(|event| {
        matches!(
            event,
            Event::Text(_) | Event::Ime(eframe::egui::ImeEvent::Commit(_))
        )
    });
    let clipboard = events
        .iter()
        .any(|event| matches!(event, Event::Copy | Event::Cut | Event::Paste(_)));
    let mut requests = Vec::new();
    for event in events {
        let request = match event {
            Event::Text(text)
            | Event::Paste(text)
            | Event::Ime(eframe::egui::ImeEvent::Commit(text))
                if !text.is_empty() =>
            {
                Some(KeyboardRequest {
                    text: text.clone(),
                    ..Default::default()
                })
            }
            Event::Copy => Some(shortcut(0x06)),
            Event::Cut => Some(shortcut(0x1b)),
            Event::Key {
                key,
                pressed: true,
                modifiers,
                ..
            } => {
                let shortcut = modifiers.ctrl || modifiers.alt || modifiers.mac_cmd;
                let duplicate = clipboard && matches!(key, Key::C | Key::X | Key::V);
                let text_input = !shortcut || (modifiers.ctrl && modifiers.alt);
                if duplicate || (has_text && text_input && is_printable(*key)) {
                    None
                } else if !is_printable(*key) || shortcut {
                    usage(*key).map(|key| KeyboardRequest {
                        text: String::new(),
                        modifiers: modifiers_for(*modifiers),
                        keys: vec![key],
                    })
                } else {
                    None
                }
            }
            _ => None,
        };
        if let Some(request) = request {
            requests.push(request);
        }
    }
    requests
}

fn shortcut(key: u8) -> KeyboardRequest {
    KeyboardRequest {
        text: String::new(),
        modifiers: vec![if cfg!(target_os = "macos") {
            Modifier::Meta
        } else {
            Modifier::Ctrl
        }],
        keys: vec![key],
    }
}

fn modifiers_for(modifiers: Modifiers) -> Vec<Modifier> {
    let mut result = Vec::with_capacity(4);
    for (enabled, modifier) in [
        (modifiers.ctrl, Modifier::Ctrl),
        (modifiers.shift, Modifier::Shift),
        (modifiers.alt, Modifier::Alt),
        (modifiers.mac_cmd, Modifier::Meta),
    ] {
        if enabled {
            result.push(modifier);
        }
    }
    result
}

fn is_printable(key: Key) -> bool {
    matches!(
        key,
        Key::Space
            | Key::Colon
            | Key::Comma
            | Key::Backslash
            | Key::Slash
            | Key::Pipe
            | Key::Questionmark
            | Key::Exclamationmark
            | Key::OpenBracket
            | Key::CloseBracket
            | Key::OpenCurlyBracket
            | Key::CloseCurlyBracket
            | Key::Backtick
            | Key::Minus
            | Key::Period
            | Key::Plus
            | Key::Equals
            | Key::Semicolon
            | Key::Quote
    ) || key.name().len() == 1
}

fn usage(key: Key) -> Option<u8> {
    let special = match key {
        Key::Enter => 0x28,
        Key::Escape => 0x29,
        Key::Backspace => 0x2a,
        Key::Tab => 0x2b,
        Key::Space => 0x2c,
        Key::Insert => 0x49,
        Key::Home => 0x4a,
        Key::PageUp => 0x4b,
        Key::Delete => 0x4c,
        Key::End => 0x4d,
        Key::PageDown => 0x4e,
        Key::ArrowRight => 0x4f,
        Key::ArrowLeft => 0x50,
        Key::ArrowDown => 0x51,
        Key::ArrowUp => 0x52,
        Key::Minus => 0x2d,
        Key::Equals | Key::Plus => 0x2e,
        Key::OpenBracket | Key::OpenCurlyBracket => 0x2f,
        Key::CloseBracket | Key::CloseCurlyBracket => 0x30,
        Key::Backslash | Key::Pipe => 0x31,
        Key::Semicolon | Key::Colon => 0x33,
        Key::Quote => 0x34,
        Key::Backtick => 0x35,
        Key::Comma => 0x36,
        Key::Period => 0x37,
        Key::Slash | Key::Questionmark => 0x38,
        _ => {
            let name = key.name();
            if let Some(number) = name
                .strip_prefix('F')
                .and_then(|value| value.parse::<u8>().ok())
            {
                return match number {
                    1..=12 => Some(0x39 + number),
                    13..=24 => Some(0x68 + number - 13),
                    _ => None,
                };
            }
            let byte = *name.as_bytes().first()?;
            return match byte {
                b'A'..=b'Z' => Some(0x04 + byte - b'A'),
                b'1'..=b'9' => Some(0x1e + byte - b'1'),
                b'0' => Some(0x27),
                _ => None,
            };
        }
    };
    Some(special)
}

pub fn release_label() -> String {
    ModifierNames::NAMES.format(&Modifiers::CTRL.plus(Modifiers::ALT), false)
        + "+Escape releases; Ctrl+Alt+L toggles retention"
}
