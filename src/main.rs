use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use adw::prelude::*;
use stash::platform::{self, config, tray, x11, SessionType};
use stash::ui::{attach_drop_target, open_hotkey_dialog, style, ShelfView};
use gtk4 as gtk;
use libadwaita as adw;

fn main() -> gtk::glib::ExitCode {
    let app = adw::Application::builder()
        .application_id("ru.stash.Stash")
        .build();

    app.connect_activate(|app| {
        style::install();

        let view = ShelfView::new();
        attach_drop_target(view.widget(), view.clone());

        // "Clear shelf" action: empties the shelf without touching files on disk.
        let clear_button = gtk::Button::from_icon_name("edit-clear-all-symbolic");
        clear_button.set_tooltip_text(Some("Очистить полку"));
        {
            let view = view.clone();
            clear_button.connect_clicked(move |_| view.clear());
        }

        // "Hotkey" action: opens the hotkey preferences dialog.
        let hotkey_button = gtk::Button::from_icon_name("preferences-system-symbolic");
        hotkey_button.set_tooltip_text(Some("Сочетание клавиш"));

        let header = adw::HeaderBar::new();
        header.pack_end(&hotkey_button);
        header.pack_end(&clear_button);

        let toolbar_view = adw::ToolbarView::new();
        toolbar_view.add_top_bar(&header);
        toolbar_view.set_content(Some(view.widget()));

        let window = adw::ApplicationWindow::builder()
            .application(app)
            .title("Stash")
            .default_width(360)
            .default_height(320)
            .content(&toolbar_view)
            .build();
        window.set_icon_name(Some("stash"));

        let capabilities = platform::detect();
        let pid = std::process::id();
        let debug = std::env::var_os("STASH_DEBUG").is_some();
        let current_hotkey = Rc::new(RefCell::new(resolve_hotkey()));
        // Whether the shelf is shown; under autostart it starts hidden.
        let start_hidden = std::env::args().any(|arg| arg == "--hidden")
            || std::env::var_os("STASH_START_HIDDEN").is_some();
        let shown = Rc::new(Cell::new(false));

        // Escape hides the shelf; Ctrl+A selects every item. Handled in the
        // capture phase so the FlowBox's built-in Ctrl+A does not swallow it.
        let key = gtk::EventControllerKey::new();
        key.set_propagation_phase(gtk::PropagationPhase::Capture);
        {
            let window = window.clone();
            let shown = shown.clone();
            let view = view.clone();
            key.connect_key_pressed(move |_, keyval, _, state| {
                if debug {
                    eprintln!("[stash] key keyval={keyval:?} state={state:?}");
                }
                if keyval == gtk::gdk::Key::Escape {
                    hide(&window, pid, &shown);
                    gtk::glib::Propagation::Stop
                } else if keyval == gtk::gdk::Key::a
                    && state.contains(gtk::gdk::ModifierType::CONTROL_MASK)
                {
                    view.toggle_select_all();
                    gtk::glib::Propagation::Stop
                } else {
                    gtk::glib::Propagation::Proceed
                }
            });
        }
        window.add_controller(key);

        // System tray: toggle the shelf or quit from its menu.
        let (tray_tx, tray_rx) = std::sync::mpsc::channel::<tray::TrayCommand>();
        tray::spawn(tray_tx);
        {
            let window = window.clone();
            let shown = shown.clone();
            let app = app.clone();
            let is_x11 = capabilities.session == SessionType::X11;
            gtk::glib::timeout_add_local(Duration::from_millis(60), move || {
                while let Ok(command) = tray_rx.try_recv() {
                    match command {
                        tray::TrayCommand::Toggle => toggle_shelf(&window, pid, &shown, is_x11),
                        tray::TrayCommand::Quit => app.quit(),
                    }
                }
                gtk::glib::ControlFlow::Continue
            });
        }

        let mut hotkey_control = None;

        if capabilities.session == SessionType::X11 {
            // Keep the shelf above other windows and out of the task switcher,
            // and centre it as soon as it is mapped.
            window.connect_map(move |_| {
                let _ = x11::center_own_windows(pid);
                let _ = x11::set_shelf_state(pid);
            });

            // Global hotkey, reconfigurable at runtime.
            let (tx, rx) = std::sync::mpsc::channel::<x11::ShelfSignal>();
            let (control_tx, control_rx) = std::sync::mpsc::channel::<String>();
            x11::spawn_hotkey(current_hotkey.borrow().clone(), tx, control_rx);
            hotkey_control = Some(control_tx);

            let window = window.clone();
            let shown = shown.clone();
            let debug = std::env::var_os("STASH_DEBUG").is_some();
            gtk::glib::timeout_add_local(Duration::from_millis(40), move || {
                while let Ok(x11::ShelfSignal::Toggle) = rx.try_recv() {
                    if debug {
                        eprintln!("[stash] hotkey toggle shown={}", shown.get());
                    }
                    toggle_shelf(&window, pid, &shown, true);
                }
                gtk::glib::ControlFlow::Continue
            });
        }

        {
            let window = window.clone();
            let current = current_hotkey.clone();
            hotkey_button.connect_clicked(move |_| {
                open_hotkey_dialog(&window, current.clone(), hotkey_control.clone());
            });
        }

        if start_hidden {
            // Start hidden; hotkey/tray summon the shelf. Realize so the X
            // window exists and can be centred on first show.
            gtk::prelude::WidgetExt::realize(&window);
        } else if capabilities.session == SessionType::X11 {
            show_centered(&window, pid, &shown);
        } else {
            window.set_visible(true);
            window.present();
            shown.set(true);
        }
    });

    app.run_with_args(&{
        // Strip our own flag before GApplication parses argv.
        let args: Vec<String> = std::env::args().filter(|arg| arg != "--hidden").collect();
        args
    })
}

/// Resolve the hotkey: environment override, then saved config, then default.
fn resolve_hotkey() -> String {
    if let Ok(env) = std::env::var("STASH_HOTKEY") {
        let env = env.trim();
        if !env.is_empty() {
            return env.to_string();
        }
    }
    config::load_hotkey().unwrap_or_else(|| x11::DEFAULT_HOTKEY.to_string())
}

/// Toggle shelf visibility.
fn toggle_shelf(window: &adw::ApplicationWindow, pid: u32, shown: &Cell<bool>, x11: bool) {
    if shown.get() {
        if x11 {
            hide(window, pid, shown);
        } else {
            window.set_visible(false);
            shown.set(false);
        }
    } else if x11 {
        show_centered(window, pid, shown);
    } else {
        window.set_visible(true);
        window.present();
        shown.set(true);
    }
}

/// Hide the shelf (unmap). The position hint set on show avoids a misplaced
/// first frame when it maps again.
fn hide(window: &adw::ApplicationWindow, _pid: u32, shown: &Cell<bool>) {
    if std::env::var_os("STASH_DEBUG").is_some() {
        eprintln!("[stash] hide");
    }
    window.set_visible(false);
    shown.set(false);
}

/// Show the shelf centred on screen.
fn show_centered(window: &adw::ApplicationWindow, pid: u32, shown: &Cell<bool>) {
    // Realize first so the X window exists, then ask the WM to centre it.
    gtk::prelude::WidgetExt::realize(window);
    let _ = x11::center_own_windows(pid);
    window.set_visible(true);
    window.present();
    let _ = x11::set_shelf_state(pid);
    shown.set(true);

    // The WM may place the window itself right after mapping; re-centre shortly
    // after so the final position is centred regardless.
    for delay in [80u64, 220, 420] {
        gtk::glib::timeout_add_local_once(Duration::from_millis(delay), move || {
            let _ = x11::center_own_windows(pid);
        });
    }
}
