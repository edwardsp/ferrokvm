use serde::Deserialize;

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MouseMode {
    Relative,
    Absolute,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MouseButton {
    Left,
    Right,
    Middle,
}

impl MouseButton {
    pub const fn mask(self) -> u8 {
        match self {
            Self::Left => 1,
            Self::Right => 2,
            Self::Middle => 4,
        }
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MouseRequest {
    pub x: i32,
    pub y: i32,
    pub mode: MouseMode,
    #[serde(default)]
    pub click: Option<MouseButton>,
    #[serde(default)]
    pub wheel: i8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PointerReport {
    pub x: u16,
    pub y: u16,
    pub buttons: u8,
    pub wheel: i8,
}

#[derive(Clone, Copy, Debug, Deserialize)]
pub enum Modifier {
    #[serde(alias = "ctrl", alias = "Control")]
    Ctrl,
    #[serde(alias = "shift")]
    Shift,
    #[serde(alias = "alt")]
    Alt,
    #[serde(alias = "meta", alias = "Super", alias = "Win")]
    Meta,
}

impl Modifier {
    pub const fn mask(self) -> u8 {
        match self {
            Self::Ctrl => 1,
            Self::Shift => 2,
            Self::Alt => 4,
            Self::Meta => 8,
        }
    }
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KeyboardRequest {
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub modifiers: Vec<Modifier>,
    #[serde(default)]
    pub keys: Vec<u8>,
}
