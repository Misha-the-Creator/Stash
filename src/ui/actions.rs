//! Item actions: open, reveal in file manager, copy path, and preview.
//!
//! See `shelf-item-actions` spec.

use std::path::{Path, PathBuf};

use gtk4 as gtk;
use gtk4::gdk;
use gtk4::gio;
use gtk4::glib;
use gtk4::glib::prelude::*;
use gtk4::prelude::*;

use crate::core::{create_zip_from_dir, ItemKind, ShelfItem};

/// Open an item with its default application (files) or the file manager (dirs).
pub fn open_path(path: &Path) {
    if let Ok(uri) = glib::filename_to_uri(path, None::<&str>) {
        let _ = gio::AppInfo::launch_default_for_uri(&uri, None::<&gio::AppLaunchContext>);
    }
}

/// Reveal an item in the file manager with it selected, via the freedesktop
/// `org.freedesktop.FileManager1.ShowItems` interface.
pub fn reveal_path(path: &Path) {
    let Ok(uri) = glib::filename_to_uri(path, None::<&str>) else {
        return;
    };
    let Ok(connection) = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE) else {
        return;
    };
    let params = (vec![uri.as_str()], "").to_variant();
    let _ = connection.call_sync(
        Some("org.freedesktop.FileManager1"),
        "/org/freedesktop/FileManager1",
        "org.freedesktop.FileManager1",
        "ShowItems",
        Some(&params),
        None,
        gio::DBusCallFlags::NONE,
        -1,
        gio::Cancellable::NONE,
    );
}

/// Copy an absolute path to the system clipboard.
pub fn copy_path_to_clipboard(path: &Path) {
    if let Some(display) = gdk::Display::default() {
        display.clipboard().set_text(&path.to_string_lossy());
    }
}

/// Create a `<name>.zip` archive of a folder next to it and return its path.
pub fn zip_archive_beside(path: &Path) -> std::io::Result<PathBuf> {
    let name = path.file_name().ok_or_else(|| {
        std::io::Error::new(std::io::ErrorKind::InvalidInput, "no file name")
    })?;
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    let destination = parent.join(format!("{}.zip", name.to_string_lossy()));
    create_zip_from_dir(path, &destination)?;
    Ok(destination)
}

/// Show a preview window for an item.
pub fn show_preview(parent: &impl IsA<gtk::Window>, item: &ShelfItem) {
    let window = gtk::Window::builder()
        .transient_for(parent)
        .modal(true)
        .title(&item.name)
        .default_width(520)
        .default_height(420)
        .build();

    let container = gtk::Box::new(gtk::Orientation::Vertical, 12);
    container.set_margin_top(12);
    container.set_margin_bottom(12);
    container.set_margin_start(12);
    container.set_margin_end(12);

    if item.is_image {
        let picture = gtk::Picture::for_filename(&item.path);
        picture.set_can_shrink(true);
        picture.set_content_fit(gtk::ContentFit::Contain);
        picture.set_vexpand(true);
        container.append(&picture);
    } else {
        let label = gtk::Label::builder()
            .label(describe(item))
            .wrap(true)
            .justify(gtk::Justification::Center)
            .vexpand(true)
            .build();
        container.append(&label);
    }

    window.set_child(Some(&container));
    window.present();
}

/// Human-readable description of an item for the preview window.
pub fn describe(item: &ShelfItem) -> String {
    let kind = match item.kind {
        ItemKind::Directory => "Папка",
        ItemKind::File => "Файл",
    };
    let size = std::fs::metadata(&item.path)
        .map(|meta| human_size(meta.len()))
        .unwrap_or_default();
    format!("{}\n{}\n{}", item.name, kind, size)
}

/// Format a byte count in binary units.
pub fn human_size(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["Б", "КиБ", "МиБ", "ГиБ", "ТиБ"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{} {}", bytes, UNITS[unit])
    } else {
        format!("{:.1} {}", value, UNITS[unit])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn human_size_uses_binary_units() {
        assert_eq!(human_size(0), "0 Б");
        assert_eq!(human_size(512), "512 Б");
        assert_eq!(human_size(1024), "1.0 КиБ");
        assert_eq!(human_size(1536), "1.5 КиБ");
        assert_eq!(human_size(1024 * 1024), "1.0 МиБ");
    }

    #[test]
    fn zip_archive_beside_creates_zip_next_to_folder() {
        let dir = std::env::temp_dir().join("stash_action_zip_src");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("a.txt"), b"hello").unwrap();

        let archive = zip_archive_beside(&dir).unwrap();
        assert!(archive.exists());
        assert!(archive.to_string_lossy().ends_with("stash_action_zip_src.zip"));

        let _ = std::fs::remove_file(&archive);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
