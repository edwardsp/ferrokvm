use tray_icon::{
    menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem},
    Icon, TrayIcon, TrayIconBuilder,
};

use super::{
    super::{theme, window::Window},
    Status,
};
use crate::state::AppState;

pub struct Tray {
    _icon: Option<TrayIcon>,
    keep_awake: Option<CheckMenuItem>,
    state: AppState,
    status: Status,
}

impl Tray {
    pub fn new(state: AppState, _: &tokio::runtime::Handle, window: Window) -> Self {
        match Self::build(state.clone(), window.clone()) {
            Ok(tray) => tray,
            Err(error) => {
                window.show(true);
                Self {
                    _icon: None,
                    keep_awake: None,
                    state,
                    status: Status::Failed(format!(
                        "Tray unavailable: {error}. Window remains accessible."
                    )),
                }
            }
        }
    }

    fn build(state: AppState, window: Window) -> anyhow::Result<Self> {
        let menu = Menu::new();
        let toggle = MenuItem::new("Show / Hide Window", true, None);
        let keep_awake = CheckMenuItem::new("Keep awake", true, *state.jiggler.borrow(), None);
        let quit = MenuItem::new("Quit", true, None);
        menu.append_items(&[
            &toggle,
            &keep_awake,
            &PredefinedMenuItem::separator(),
            &quit,
        ])?;
        let toggle_id = toggle.id().clone();
        let keep_awake_id = keep_awake.id().clone();
        let quit_id = quit.id().clone();
        let callback_state = state.clone();
        MenuEvent::set_event_handler(Some(move |event: MenuEvent| {
            if event.id == toggle_id {
                window.toggle();
            } else if event.id == keep_awake_id {
                callback_state
                    .jiggler
                    .send_modify(|enabled| *enabled = !*enabled);
                window.ctx.request_repaint();
            } else if event.id == quit_id {
                window.quit(&callback_state);
            }
        }));
        let icon = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_tooltip("ferrokvm")
            .with_icon(Icon::from_rgba(theme::icon_rgba(), 32, 32)?)
            .build()?;
        Ok(Self {
            _icon: Some(icon),
            keep_awake: Some(keep_awake),
            state,
            status: Status::Ready,
        })
    }

    pub fn status(&self) -> Status {
        self.status.clone()
    }

    pub fn refresh(&self) {
        if let Some(item) = &self.keep_awake {
            item.set_checked(*self.state.jiggler.borrow());
        }
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        MenuEvent::set_event_handler(None::<fn(MenuEvent)>);
    }
}
