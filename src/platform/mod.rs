//! Platform adapters that isolate X11 and Wayland differences behind a common
//! interface so the core and UI stay portable.

pub mod autostart;
pub mod config;
pub mod detect;
pub mod tray;
pub mod x11;

pub use detect::{detect, detect_from, Capabilities, SessionType, LAYER_SHELL_COMPILED};
pub use x11::{DEFAULT_HOTKEY, ShelfSignal};