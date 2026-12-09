//! NanoKVM-USB control services. Hardware access is explicitly opt-in.

pub mod api;
pub mod config;
#[cfg(feature = "desktop")]
pub mod desktop;
pub mod error;
pub mod frame;
#[cfg(feature = "hardware")]
pub mod hardware;
pub mod input;
pub mod jiggler;
pub mod protocol;
pub mod remote;
pub mod service;
pub mod state;
pub mod worker;
