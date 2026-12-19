//! Runtime detection of the display session and its capabilities.
//!
//! Wayland does not let an ordinary client put a window above others, so that
//! capability is derived from the session (see `shelf-invocation` spec).

/// The display session the app is running in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionType {
    X11,
    Wayland,
    Unknown,
}

/// Platform capabilities that shape which invocation and overlay paths are used.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Capabilities {
    /// Which display session we are on.
    pub session: SessionType,
    /// Whether the shelf can be shown above other windows.
    pub overlay: bool,
}

/// Compute capabilities from the raw environment signals.
///
/// `session_type` is `XDG_SESSION_TYPE`, `wayland_display` is `WAYLAND_DISPLAY`,
/// and `layer_shell` says whether the build can use the layer-shell protocol.
pub fn detect_from(
    session_type: Option<&str>,
    wayland_display: Option<&str>,
    layer_shell: bool,
) -> Capabilities {
    let session = match session_type.map(str::to_ascii_lowercase).as_deref() {
        Some("x11") => SessionType::X11,
        Some("wayland") => SessionType::Wayland,
        _ => {
            if wayland_display.is_some() {
                SessionType::Wayland
            } else {
                SessionType::Unknown
            }
        }
    };

    let overlay = match session {
        SessionType::X11 => true,
        SessionType::Wayland => layer_shell,
        SessionType::Unknown => false,
    };

    Capabilities { session, overlay }
}

/// Whether this build can talk the layer-shell protocol.
///
/// `false` until `gtk4-layer-shell` is vendored into the build (see design.md,
/// "Оверлей и «поверх всего»").
pub const LAYER_SHELL_COMPILED: bool = false;

/// Detect capabilities from the current process environment.
pub fn detect() -> Capabilities {
    let session = std::env::var("XDG_SESSION_TYPE").ok();
    let wayland = std::env::var("WAYLAND_DISPLAY").ok();
    detect_from(session.as_deref(), wayland.as_deref(), LAYER_SHELL_COMPILED)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn x11_has_overlay() {
        let caps = detect_from(Some("x11"), None, false);
        assert_eq!(caps.session, SessionType::X11);
        assert!(caps.overlay);
    }

    #[test]
    fn wayland_without_layer_shell_degrades() {
        let caps = detect_from(Some("wayland"), Some("wayland-0"), false);
        assert_eq!(caps.session, SessionType::Wayland);
        assert!(!caps.overlay, "no overlay without layer-shell");
    }

    #[test]
    fn wayland_with_layer_shell_gets_overlay() {
        let caps = detect_from(Some("wayland"), Some("wayland-0"), true);
        assert_eq!(caps.session, SessionType::Wayland);
        assert!(caps.overlay);
    }

    #[test]
    fn wayland_display_is_a_fallback_signal() {
        let caps = detect_from(None, Some("wayland-1"), false);
        assert_eq!(caps.session, SessionType::Wayland);
    }

    #[test]
    fn unknown_session_is_inert() {
        let caps = detect_from(Some("tty"), None, false);
        assert_eq!(caps.session, SessionType::Unknown);
        assert!(!caps.overlay);
    }
}
