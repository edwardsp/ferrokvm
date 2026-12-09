//! Whether the window is actually on screen.
//!
//! Tiling window managers such as i3 unmap windows on hidden workspaces
//! without marking them minimised, and egui does not forward winit's X11
//! visibility events, so the X server is asked directly.

use std::time::{Duration, Instant};

use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use x11rb::{
    connection::Connection,
    protocol::xproto::{ConnectionExt, MapState},
    rust_connection::RustConnection,
};

const RECHECK: Duration = Duration::from_millis(250);

pub struct Visibility {
    probe: Probe,
    checked: Option<Instant>,
    mapped: bool,
}

enum Probe {
    Pending,
    X11 {
        connection: Box<RustConnection>,
        window: u32,
    },
    Unavailable,
}

impl Default for Visibility {
    fn default() -> Self {
        Self {
            probe: Probe::Pending,
            checked: None,
            mapped: true,
        }
    }
}

impl Visibility {
    pub fn mapped(&mut self, frame: &eframe::Frame) -> bool {
        if self
            .checked
            .is_some_and(|checked| checked.elapsed() < RECHECK)
        {
            return self.mapped;
        }
        self.checked = Some(Instant::now());
        if matches!(self.probe, Probe::Pending) {
            self.probe = connect(frame);
        }
        if let Probe::X11 { connection, window } = &self.probe {
            match map_state(connection, *window) {
                Ok(state) => self.mapped = state == MapState::VIEWABLE,
                Err(error) => {
                    tracing::warn!(%error, "X11 visibility check failed; assuming visible");
                    self.probe = Probe::Unavailable;
                    self.mapped = true;
                }
            }
        }
        self.mapped
    }
}

fn connect(frame: &eframe::Frame) -> Probe {
    let window = match frame.window_handle().map(|handle| handle.as_raw()) {
        Ok(RawWindowHandle::Xlib(handle)) => u32::try_from(handle.window).ok(),
        Ok(RawWindowHandle::Xcb(handle)) => Some(handle.window.get()),
        _ => None,
    };
    let Some(window) = window else {
        return Probe::Unavailable;
    };
    match RustConnection::connect(None) {
        Ok((connection, _screen)) => Probe::X11 {
            connection: Box::new(connection),
            window,
        },
        Err(error) => {
            tracing::warn!(%error, "cannot connect to X11 for visibility checks");
            Probe::Unavailable
        }
    }
}

fn map_state(connection: &RustConnection, window: u32) -> anyhow::Result<MapState> {
    let state = connection.get_window_attributes(window)?.reply()?.map_state;
    connection.flush()?;
    Ok(state)
}
