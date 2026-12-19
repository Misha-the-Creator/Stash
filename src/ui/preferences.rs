//! Small preferences dialog for editing the global hotkey.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::mpsc::Sender;

use gtk4 as gtk;
use gtk4::prelude::*;

use crate::platform::{config, x11};

/// Open a modal dialog to edit the global hotkey.
///
/// `current` holds the active combination; on save it is updated and the new
/// value is sent through `control` so the X11 hook re-grabs it immediately.
pub fn open_hotkey_dialog(
    parent: &impl IsA<gtk::Window>,
    current: Rc<RefCell<String>>,
    control: Option<Sender<String>>,
) {
    let dialog = gtk::Window::builder()
        .transient_for(parent)
        .modal(true)
        .title("Сочетание клавиш")
        .default_width(400)
        .resizable(false)
        .build();

    let container = gtk::Box::new(gtk::Orientation::Vertical, 12);
    container.set_margin_top(16);
    container.set_margin_bottom(16);
    container.set_margin_start(16);
    container.set_margin_end(16);

    let description = gtk::Label::builder()
        .label(
            "Сочетание для показа и скрытия полки. Формат: модификаторы через «+» и клавиша, \
             например Ctrl+Alt+D, Super+Shift+D или F9.",
        )
        .wrap(true)
        .xalign(0.0)
        .build();

    let entry = gtk::Entry::builder()
        .text(current.borrow().as_str())
        .placeholder_text("Ctrl+Alt+D")
        .build();

    let hint = gtk::Label::builder().xalign(0.0).build();
    hint.add_css_class("dim-label");

    let autostart = gtk::CheckButton::with_label("Запускать при входе в систему");
    autostart.set_active(crate::platform::autostart::is_enabled());
    autostart.connect_toggled(|check| {
        let result = if check.is_active() {
            crate::platform::autostart::enable()
        } else {
            crate::platform::autostart::disable()
        };
        if let Err(err) = result {
            eprintln!("Stash: не удалось настроить автозапуск: {err}");
        }
    });

    let buttons = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    buttons.set_halign(gtk::Align::End);
    let cancel = gtk::Button::with_label("Отмена");
    let save = gtk::Button::with_label("Сохранить");
    save.add_css_class("suggested-action");
    buttons.append(&cancel);
    buttons.append(&save);

    container.append(&description);
    container.append(&entry);
    container.append(&hint);
    container.append(&autostart);
    container.append(&buttons);
    dialog.set_child(Some(&container));

    {
        let dialog = dialog.clone();
        cancel.connect_clicked(move |_| dialog.close());
    }

    {
        let dialog = dialog.clone();
        let entry = entry.clone();
        let hint = hint.clone();
        let current = current.clone();
        let control = control.clone();
        save.connect_clicked(move |_| {
            let spec = entry.text().to_string().trim().to_string();
            if !x11::is_valid_hotkey(&spec) {
                hint.set_text("Неверное сочетание. Пример: Ctrl+Alt+D");
                return;
            }
            match config::save_hotkey(&spec) {
                Ok(()) => {
                    *current.borrow_mut() = spec.clone();
                    if let Some(control) = &control {
                        let _ = control.send(spec);
                    }
                    dialog.close();
                }
                Err(err) => hint.set_text(&format!("Не удалось сохранить: {err}")),
            }
        });
    }

    entry.connect_activate({
        let save = save.clone();
        move |_| save.emit_clicked()
    });

    dialog.present();
}
