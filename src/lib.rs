//! Stash — a transient drop shelf for Linux (a DropOver-like tool).
//!
//! The crate is split into a portable `core`, the GTK `ui`, and platform
//! `platform` adapters that isolate X11/Wayland differences.

pub mod core;
pub mod platform;
pub mod ui;
