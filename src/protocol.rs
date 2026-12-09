use crate::{
    error::ControlError,
    input::{KeyboardRequest, MouseMode, MouseRequest, PointerReport},
};

mod keyboard;
#[cfg(test)]
mod tests;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Packet(Vec<u8>);

impl Packet {
    fn new(command: u8, data: &[u8]) -> Self {
        let length = match command {
            0x02 => 8,
            0x04 => 7,
            0x05 => 5,
            _ => 0,
        };
        let mut bytes = vec![0x57, 0xab, 0, command, length];
        bytes.extend_from_slice(data);
        bytes.push(bytes.iter().fold(0_u8, |sum, byte| sum.wrapping_add(*byte)));
        Self(bytes)
    }

    pub fn bytes(&self) -> &[u8] {
        &self.0
    }

    pub(crate) fn mouse_buttons(&self) -> Option<u8> {
        match self.0.get(3) {
            Some(0x04 | 0x05) => self.0.get(6).copied(),
            _ => None,
        }
    }
}

pub fn pointer_report(report: PointerReport) -> Result<Packet, ControlError> {
    if report.x > 4095 || report.y > 4095 || report.buttons > 7 || report.wheel == i8::MIN {
        return Err(ControlError::Invalid(
            "invalid absolute pointer report".into(),
        ));
    }
    let [xl, xh] = report.x.to_le_bytes();
    let [yl, yh] = report.y.to_le_bytes();
    Ok(Packet::new(
        0x04,
        &[
            2,
            report.buttons,
            xl,
            xh,
            yl,
            yh,
            report.wheel.to_le_bytes()[0],
        ],
    ))
}

pub fn release_keyboard() -> Packet {
    Packet::new(0x02, &[0; 8])
}

pub fn release_mouse() -> Packet {
    Packet::new(0x05, &[1, 0, 0, 0, 0])
}

pub fn mouse(request: &MouseRequest) -> Result<Vec<Packet>, ControlError> {
    if request.wheel == i8::MIN {
        return Err(ControlError::Invalid("wheel must be -127..127".into()));
    }
    let buttons = request.click.map_or(0, |button| button.mask());
    let mut packets = Vec::new();
    match request.mode {
        MouseMode::Relative => {
            if request.x.abs_diff(0) > 32767 || request.y.abs_diff(0) > 32767 {
                return Err(ControlError::Invalid(
                    "relative coordinates must be -32767..32767".into(),
                ));
            }
            let (mut x, mut y) = (request.x, request.y);
            loop {
                let dx = i8::try_from(x.clamp(-127, 127))
                    .map_err(|e| ControlError::Invalid(e.to_string()))?;
                let dy = i8::try_from(y.clamp(-127, 127))
                    .map_err(|e| ControlError::Invalid(e.to_string()))?;
                packets.push(Packet::new(
                    0x05,
                    &[1, 0, dx.to_le_bytes()[0], dy.to_le_bytes()[0], 0],
                ));
                x -= i32::from(dx);
                y -= i32::from(dy);
                if x == 0 && y == 0 {
                    break;
                }
            }
            if buttons != 0 || request.wheel != 0 {
                packets.push(Packet::new(
                    0x05,
                    &[1, buttons, 0, 0, request.wheel.to_le_bytes()[0]],
                ));
            }
            if buttons != 0 {
                packets.push(release_mouse());
            }
        }
        MouseMode::Absolute => {
            if !(0..=4095).contains(&request.x) || !(0..=4095).contains(&request.y) {
                return Err(ControlError::Invalid(
                    "absolute coordinates must be 0..4095".into(),
                ));
            }
            let x = u16::try_from(request.x)
                .map_err(|e| ControlError::Invalid(e.to_string()))?
                .to_le_bytes();
            let y = u16::try_from(request.y)
                .map_err(|e| ControlError::Invalid(e.to_string()))?
                .to_le_bytes();
            packets.push(Packet::new(
                0x04,
                &[
                    2,
                    buttons,
                    x[0],
                    x[1],
                    y[0],
                    y[1],
                    request.wheel.to_le_bytes()[0],
                ],
            ));
            if buttons != 0 {
                packets.push(Packet::new(0x04, &[2, 0, x[0], x[1], y[0], y[1], 0]));
            }
        }
    }
    Ok(packets)
}

pub fn keyboard(request: &KeyboardRequest) -> Result<Vec<Packet>, ControlError> {
    keyboard::encode(request)
}
