use super::*;
use crate::input::{Modifier, MouseButton};

#[test]
fn pointer_reports_preserve_button_hold_until_explicit_release() {
    let packets: Vec<_> = [(100, 1), (200, 1), (300, 0)]
        .into_iter()
        .map(|(x, buttons)| {
            pointer_report(crate::input::PointerReport {
                x,
                y: 200,
                buttons,
                wheel: 0,
            })
            .unwrap()
        })
        .collect();
    assert_eq!(packets.len(), 3);
    assert_eq!(
        packets
            .iter()
            .map(Packet::mouse_buttons)
            .collect::<Vec<_>>(),
        [Some(1), Some(1), Some(0)]
    );
    assert_eq!(&packets[1].bytes()[5..12], &[2, 1, 200, 0, 200, 0, 0]);
}

#[test]
fn keyboard_encodes_shift_and_release() {
    let request = KeyboardRequest {
        text: "A".into(),
        ..Default::default()
    };
    let packets = keyboard(&request).unwrap();
    assert_eq!(
        packets[0].bytes(),
        &[0x57, 0xab, 0, 2, 8, 2, 0, 4, 0, 0, 0, 0, 0, 0x12]
    );
    assert_eq!(packets[1], release_keyboard());
}

#[test]
fn keyboard_rejects_entire_non_ascii_request() {
    let request = KeyboardRequest {
        text: "abc\u{1f600}".into(),
        ..Default::default()
    };
    assert!(keyboard(&request).is_err());
}

#[test]
fn keyboard_encodes_control_alt_delete_chord() {
    let request = KeyboardRequest {
        keys: vec![0x4c],
        modifiers: vec![Modifier::Ctrl, Modifier::Alt],
        ..Default::default()
    };
    let packets = keyboard(&request).unwrap();
    assert_eq!(&packets[0].bytes()[5..13], &[5, 0, 0x4c, 0, 0, 0, 0, 0]);
}

#[test]
fn relative_motion_splits_without_losing_distance() {
    let request = MouseRequest {
        x: 300,
        y: -200,
        mode: MouseMode::Relative,
        click: Some(MouseButton::Left),
        wheel: 1,
    };
    let packets = mouse(&request).unwrap();
    let total = packets.iter().fold((0_i32, 0_i32), |(x, y), packet| {
        (
            x + i32::from(i8::from_le_bytes([packet.bytes()[7]])),
            y + i32::from(i8::from_le_bytes([packet.bytes()[8]])),
        )
    });
    assert_eq!(total, (300, -200));
    assert_eq!(packets.last(), Some(&release_mouse()));
    assert_eq!(
        packets
            .iter()
            .filter(|packet| packet.bytes()[6] == 1)
            .count(),
        1
    );
}

#[test]
fn absolute_click_releases_at_same_position() {
    let request = MouseRequest {
        x: 4095,
        y: 256,
        mode: MouseMode::Absolute,
        click: Some(MouseButton::Right),
        wheel: 0,
    };
    let packets = mouse(&request).unwrap();
    assert_eq!(&packets[0].bytes()[5..12], &[2, 2, 255, 15, 0, 1, 0]);
    assert_eq!(&packets[1].bytes()[5..12], &[2, 0, 255, 15, 0, 1, 0]);
}

#[test]
fn invalid_coordinates_do_not_encode() {
    for (mode, x) in [
        (MouseMode::Absolute, -1),
        (MouseMode::Absolute, 4096),
        (MouseMode::Relative, i32::MIN),
    ] {
        assert!(mouse(&MouseRequest {
            x,
            y: 0,
            mode,
            click: None,
            wheel: 0
        })
        .is_err());
    }
}

#[test]
fn packet_checksum_wraps_sum() {
    let packet = Packet::new(2, &[255; 8]);
    let bytes = packet.bytes();
    assert_eq!(
        bytes[13],
        bytes[..13]
            .iter()
            .fold(0_u8, |sum, byte| sum.wrapping_add(*byte))
    );
}
