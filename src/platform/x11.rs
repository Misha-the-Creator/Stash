//! Minimal X11 helpers used by the shelf: always-on-top, a global hotkey, and
//! window centring.
//!
//! All X11-specific behavior lives here so the rest of the app stays portable.
//! Wayland has no equivalent for global input, so these features degrade there.

use std::sync::mpsc::{Receiver, Sender};
use std::thread;
use std::time::Duration;

use gtk4::glib::translate::IntoGlib;
use x11rb::connection::Connection;
use x11rb::errors::ReplyError;
use x11rb::protocol::xproto::{
    Atom, AtomEnum, ClientMessageData, ClientMessageEvent, ConfigureWindowAux,
    ConnectionExt as _, EventMask, GrabMode, ModMask,
};
use x11rb::protocol::Event;
use x11rb::rust_connection::RustConnection;

const NET_WM_STATE: &str = "_NET_WM_STATE";
const NET_WM_STATE_ABOVE: &str = "_NET_WM_STATE_ABOVE";
const NET_WM_STATE_SKIP_TASKBAR: &str = "_NET_WM_STATE_SKIP_TASKBAR";
const NET_WM_STATE_SKIP_PAGER: &str = "_NET_WM_STATE_SKIP_PAGER";
const NET_WM_PID: &str = "_NET_WM_PID";

/// Default global hotkey combination.
pub const DEFAULT_HOTKEY: &str = "SUPER+SHIFT+D";

/// A signal from the X11 hotkey hook to the GTK main thread.
#[derive(Debug, Clone, Copy)]
pub enum ShelfSignal {
    /// Hotkey pressed: toggle the shelf.
    Toggle,
}

fn atom(conn: &RustConnection, name: &str) -> Result<Atom, ReplyError> {
    Ok(conn.intern_atom(false, name.as_bytes())?.reply()?.atom)
}

fn find_windows_by_pid(
    conn: &RustConnection,
    root: u32,
    pid: u32,
) -> Result<Vec<u32>, Box<dyn std::error::Error>> {
    let wm_pid = atom(conn, NET_WM_PID)?;
    let tree = conn.query_tree(root)?.reply()?;
    let mut windows = Vec::new();
    for window in tree.children {
        let prop = conn
            .get_property(false, window, wm_pid, AtomEnum::CARDINAL, 0, 1)?
            .reply()?;
        let is_ours = prop
            .value32()
            .map(|mut values| values.next() == Some(pid))
            .unwrap_or(false);
        if is_ours {
            windows.push(window);
        }
    }
    Ok(windows)
}

/// Ask the window manager to keep every top-level window owned by `pid` above
/// other windows and out of the task switcher (it is a palette). Returns how
/// many windows were touched.
pub fn set_shelf_state(pid: u32) -> Result<usize, Box<dyn std::error::Error>> {
    let (conn, screen_num) = x11rb::connect(None)?;
    let root = conn.setup().roots[screen_num].root;

    let wm_state = atom(&conn, NET_WM_STATE)?;
    let atoms = [
        atom(&conn, NET_WM_STATE_ABOVE)?,
        atom(&conn, NET_WM_STATE_SKIP_TASKBAR)?,
        atom(&conn, NET_WM_STATE_SKIP_PAGER)?,
    ];

    let windows = find_windows_by_pid(&conn, root, pid)?;
    for window in &windows {
        // _NET_WM_STATE carries at most two atoms per message: action=add(1).
        for pair in atoms.chunks(2) {
            let first = pair[0];
            let second = pair.get(1).copied().unwrap_or(0);
            let data = ClientMessageData::from([1u32, first, second, 1u32, 0u32]);
            let event = ClientMessageEvent::new(32, *window, wm_state, data);
            conn.send_event(
                false,
                root,
                EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY,
                event,
            )?;
        }
    }

    conn.flush()?;
    Ok(windows.len())
}

/// Centre every top-level window owned by `pid` on the screen.
///
/// Uses EWMH `_NET_MOVERESIZE_WINDOW` (a move request the WM honours) with X11
/// pixel coordinates, so it stays correct under display scaling.
pub fn center_own_windows(pid: u32) -> Result<(), Box<dyn std::error::Error>> {
    let (conn, screen_num) = x11rb::connect(None)?;
    let screen = &conn.setup().roots[screen_num];
    let root = screen.root;
    let screen_w = screen.width_in_pixels as i32;
    let screen_h = screen.height_in_pixels as i32;

    for window in find_windows_by_pid(&conn, root, pid)? {
        let geometry = conn.get_geometry(window)?.reply()?;
        let w = geometry.width as i32;
        let h = geometry.height as i32;
        // Skip tiny helper windows.
        if w < 32 || h < 32 {
            continue;
        }
        let x = (screen_w - w) / 2;
        let y = (screen_h - h) / 2;
        if std::env::var_os("STASH_DEBUG").is_some() {
            eprintln!("[stash] center: {w}x{h} on {screen_w}x{screen_h} -> {x},{y}");
        }
        // Plain client move request; mutter honours it for mapped windows.
        conn.configure_window(window, &ConfigureWindowAux::new().x(x).y(y))?;
    }
    conn.flush()?;
    Ok(())
}

/// Parse a spec like `SUPER+SHIFT+D` into modifiers and a keysym.
fn parse_hotkey(spec: &str) -> Option<(ModMask, u32)> {
    let mut mods = ModMask::from(0u16);
    let mut keysym = 0u32;

    for part in spec.split('+').map(str::trim).filter(|p| !p.is_empty()) {
        match part.to_ascii_uppercase().as_str() {
            "SHIFT" => mods |= ModMask::SHIFT,
            "CTRL" | "CONTROL" => mods |= ModMask::CONTROL,
            "ALT" => mods |= ModMask::M1,
            "SUPER" | "WIN" | "META" | "MOD4" => mods |= ModMask::M4,
            other => {
                keysym = gtk4::gdk::Key::from_name(other)
                    .map(|key| key.into_glib())
                    .unwrap_or(0);
            }
        }
    }

    if keysym == 0 {
        None
    } else {
        Some((mods, keysym))
    }
}

/// Whether `spec` parses as a usable hotkey combination.
pub fn is_valid_hotkey(spec: &str) -> bool {
    parse_hotkey(spec).is_some()
}

/// Resolve a keysym to the first keycode that maps to it.
fn keycode_for_keysym(conn: &RustConnection, keysym: u32) -> Option<u8> {
    let setup = conn.setup();
    let min = setup.min_keycode;
    let max = setup.max_keycode;
    let count = max - min + 1;
    let reply = conn.get_keyboard_mapping(min, count).ok()?.reply().ok()?;
    let per_keycode = reply.keysyms.len() / count as usize;
    if per_keycode == 0 {
        return None;
    }

    for keycode in min..=max {
        for level in 0..per_keycode {
            if reply.keysyms[(keycode - min) as usize * per_keycode + level] == keysym {
                return Some(keycode);
            }
        }
    }
    None
}

fn ungrab_all(conn: &RustConnection, root: u32, grabbed: &mut Vec<(u8, ModMask)>) {
    for (keycode, mods) in grabbed.drain(..) {
        let _ = conn.ungrab_key(keycode, root, mods);
    }
    let _ = conn.flush();
}

/// (Re)grab `spec`, releasing any previous grabs first.
fn apply_hotkey(conn: &RustConnection, root: u32, spec: &str, grabbed: &mut Vec<(u8, ModMask)>) {
    let Some((mods, keysym)) = parse_hotkey(spec) else {
        eprintln!("Stash: не удалось разобрать хоткей '{spec}'");
        return;
    };
    let Some(keycode) = keycode_for_keysym(conn, keysym) else {
        eprintln!("Stash: хоткей, клавиша не найдена в раскладке");
        return;
    };

    ungrab_all(conn, root, grabbed);

    // Grab with and without Caps Lock / Num Lock so the hotkey still fires.
    let combos = [
        mods,
        mods | ModMask::LOCK,
        mods | ModMask::M2,
        mods | ModMask::LOCK | ModMask::M2,
    ];
    for combo in combos {
        match conn.grab_key(true, root, combo, keycode, GrabMode::ASYNC, GrabMode::ASYNC) {
            Ok(cookie) => {
                if let Err(err) = cookie.check() {
                    eprintln!("Stash: не удалось захватить хоткей: {err}");
                } else {
                    grabbed.push((keycode, combo));
                }
            }
            Err(err) => eprintln!("Stash: grab_key: {err}"),
        }
    }
    let _ = conn.flush();
    if std::env::var_os("STASH_DEBUG").is_some() {
        eprintln!("[stash] hotkey set to '{spec}'");
    }
}

/// Start a thread that grabs the hotkey and sends [`ShelfSignal::Toggle`] on
/// press. New combinations arriving on `control` are applied immediately.
pub fn spawn_hotkey(initial: String, tx: Sender<ShelfSignal>, control: Receiver<String>) {
    thread::spawn(move || {
        let (conn, screen_num) = match x11rb::connect(None) {
            Ok(pair) => pair,
            Err(err) => {
                eprintln!("Stash: хоткей, нет соединения с X11: {err}");
                return;
            }
        };
        let root = conn.setup().roots[screen_num].root;
        let mut grabbed: Vec<(u8, ModMask)> = Vec::new();
        apply_hotkey(&conn, root, &initial, &mut grabbed);

        loop {
            while let Ok(spec) = control.try_recv() {
                apply_hotkey(&conn, root, &spec, &mut grabbed);
            }

            loop {
                match conn.poll_for_event() {
                    Ok(Some(Event::KeyPress(event))) => {
                        if std::env::var_os("STASH_DEBUG").is_some() {
                            eprintln!("[stash] hotkey: KeyPress state={:?}", event.state);
                        }
                        if tx.send(ShelfSignal::Toggle).is_err() {
                            return;
                        }
                    }
                    Ok(Some(_)) => {}
                    Ok(None) => break,
                    Err(err) => {
                        if std::env::var_os("STASH_DEBUG").is_some() {
                            eprintln!("[stash] hotkey: poll error: {err}");
                        }
                        return;
                    }
                }
            }

            thread::sleep(Duration::from_millis(20));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_modifiers_and_key() {
        let (mods, keysym) = parse_hotkey("SUPER+SHIFT+D").unwrap();
        assert_eq!(mods, ModMask::M4 | ModMask::SHIFT);
        assert_ne!(keysym, 0);
    }

    #[test]
    fn rejects_empty_hotkey() {
        assert!(parse_hotkey("").is_none());
        assert!(parse_hotkey("SUPER+SHIFT").is_none());
    }

    #[test]
    fn validates_common_combinations() {
        assert!(is_valid_hotkey("Ctrl+Alt+D"));
        assert!(is_valid_hotkey("F9"));
        assert!(!is_valid_hotkey("not a key"));
    }
}
