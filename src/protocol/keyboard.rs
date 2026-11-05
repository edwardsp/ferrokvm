use super::{release_keyboard, Packet};
use crate::{error::ControlError, input::KeyboardRequest};

pub(super) fn encode(request: &KeyboardRequest) -> Result<Vec<Packet>, ControlError> {
    if request.text.len() > 1024 || request.keys.len() > 6 {
        return Err(ControlError::Invalid(
            "limit is 1024 text bytes or six HID keys".into(),
        ));
    }
    if !request.text.is_empty() && !request.keys.is_empty() {
        return Err(ControlError::Invalid(
            "send either text or keys, not both".into(),
        ));
    }
    if request.keys.iter().any(|key| !(4..=0x73).contains(key)) {
        return Err(ControlError::Invalid(
            "keys must be keyboard HID usages 4..115; use modifiers separately".into(),
        ));
    }
    let modifiers = request
        .modifiers
        .iter()
        .fold(0, |bits, modifier| bits | modifier.mask());
    let mut packets = Vec::new();
    if request.text.is_empty() {
        let mut report = [0; 8];
        report[0] = modifiers;
        for (slot, key) in report.iter_mut().skip(2).zip(&request.keys) {
            *slot = *key;
        }
        packets.push(Packet::new(0x02, &report));
        packets.push(release_keyboard());
    } else {
        for character in request.text.chars() {
            let (key, shift) = ascii_key(character).ok_or_else(|| ControlError::Invalid(
                "text supports the US keyboard ASCII layout only; use HID keys for other layouts".into()))?;
            packets.push(Packet::new(
                0x02,
                &[modifiers | if shift { 2 } else { 0 }, 0, key, 0, 0, 0, 0, 0],
            ));
            packets.push(release_keyboard());
        }
    }
    Ok(packets)
}

fn ascii_key(character: char) -> Option<(u8, bool)> {
    let byte = u8::try_from(character).ok()?;
    match byte {
        b'a'..=b'z' => Some((byte - b'a' + 4, false)),
        b'A'..=b'Z' => Some((byte - b'A' + 4, true)),
        b'1'..=b'9' => Some((byte - b'1' + 0x1e, false)),
        b'0' => Some((0x27, false)),
        b'\n' | b'\r' => Some((0x28, false)),
        b'\t' => Some((0x2b, false)),
        b' ' => Some((0x2c, false)),
        _ => {
            let plain = b"-=[]\\;'`,./";
            let shifted = b"_+{}|:\"~<>?";
            let usages = [
                0x2d, 0x2e, 0x2f, 0x30, 0x31, 0x33, 0x34, 0x35, 0x36, 0x37, 0x38,
            ];
            if let Some(index) = plain.iter().position(|value| *value == byte) {
                return usages.get(index).map(|key| (*key, false));
            }
            if let Some(index) = shifted.iter().position(|value| *value == byte) {
                return usages.get(index).map(|key| (*key, true));
            }
            b"!@#$%^&*()"
                .iter()
                .position(|value| *value == byte)
                .and_then(|index| u8::try_from(index).ok())
                .map(|index| (0x1e + index, true))
        }
    }
}
