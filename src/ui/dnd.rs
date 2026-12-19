//! Drop-target and drag-source wiring.
//!
//! Accepts the two shapes a Linux drag source may offer (GTK `GdkFileList` and
//! `text/uri-list`), and produces drag content for the selected items.

use std::path::PathBuf;

use gtk4 as gtk;
use gtk4::gdk;
use gtk4::gio;
use gtk4::glib;
use gtk4::glib::prelude::*;
use gtk4::prelude::*;

use super::shelf_view::ShelfView;
use crate::core::{items_from_uri_list, ShelfItem};

/// Attach a drop target to `widget` that feeds parsed items into `view`.
pub fn attach_drop_target(widget: &impl IsA<gtk::Widget>, view: ShelfView) {
    let target = gtk::DropTarget::new(gdk::FileList::static_type(), gdk::DragAction::COPY);
    target.set_types(&[gdk::FileList::static_type(), glib::Type::STRING]);

    target.connect_drop(move |_, value, _, _| {
        let items = items_from_drop_value(value);
        if items.is_empty() {
            return false;
        }
        view.add_items(items);
        true
    });

    widget.add_controller(target);
}

/// Attach a drag source to a tile so it can be dragged out to other apps.
///
/// `index` is the tile's position in the shelf; if the tile is part of the
/// current selection the whole selection is dragged.
pub fn attach_drag_source(widget: &impl IsA<gtk::Widget>, view: ShelfView, index: usize) {
    let source = gtk::DragSource::new();
    source.set_actions(gdk::DragAction::COPY);

    {
        let view = view.clone();
        source.connect_drag_begin(move |_, _| view.mark_drag_started());
    }

    source.connect_prepare(move |_, _, _| {
        let indices = {
            let selected = view.selected_indices();
            if selected.contains(&index) {
                selected
            } else {
                vec![index]
            }
        };
        let paths = view.paths_for(&indices);
        if paths.is_empty() {
            return None;
        }
        Some(provider_for_paths(&paths))
    });

    widget.add_controller(source);
}

/// Extract shelf items from a dropped value, accepting either shape.
pub fn items_from_drop_value(value: &glib::Value) -> Vec<ShelfItem> {
    if let Ok(list) = value.get::<gdk::FileList>() {
        return list
            .files()
            .iter()
            .filter_map(|file| file.path())
            .filter_map(ShelfItem::from_path)
            .collect();
    }
    if let Ok(text) = value.get::<String>() {
        return items_from_uri_list(&text);
    }
    Vec::new()
}

/// Expose `paths` both as a GTK file list and as `text/uri-list`, so both GTK
/// and non-GTK drop targets accept the drag.
pub fn provider_for_paths(paths: &[PathBuf]) -> gdk::ContentProvider {
    let files: Vec<gio::File> = paths.iter().map(gio::File::for_path).collect();
    let list = gdk::FileList::from_array(&files);
    let list_provider = gdk::ContentProvider::for_value(&list.to_value());

    let bytes = glib::Bytes::from(uri_list_text(paths).as_bytes());
    let uri_provider = gdk::ContentProvider::for_bytes("text/uri-list", &bytes);

    gdk::ContentProvider::new_union(&[list_provider, uri_provider])
}

/// Render a `text/uri-list` payload (CRLF-terminated lines) for `paths`.
pub fn uri_list_text(paths: &[PathBuf]) -> String {
    let mut text = String::new();
    for path in paths {
        if let Ok(uri) = glib::filename_to_uri(path, None::<&str>) {
            text.push_str(uri.as_str());
            text.push_str("\r\n");
        }
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_file(name: &str) -> PathBuf {
        let path = std::env::temp_dir().join(name);
        std::fs::write(&path, b"x").expect("write temp file");
        path
    }

    #[test]
    fn string_value_is_parsed_as_uri_list() {
        let file = temp_file("drop_value_string.txt");
        let value = format!("file://{}", file.display()).to_value();
        let items = items_from_drop_value(&value);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].path, file);
    }

    #[test]
    fn file_list_value_is_parsed() {
        let file = temp_file("drop_value_filelist.txt");
        let gfile = gtk::gio::File::for_path(&file);
        let list = gdk::FileList::from_array(&[gfile]);
        let value = list.to_value();
        let items = items_from_drop_value(&value);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].path, file);
    }

    #[test]
    fn unsupported_value_yields_nothing() {
        let value = "not a uri".to_value();
        assert!(items_from_drop_value(&value).is_empty());
    }

    #[test]
    fn uri_list_text_encodes_spaces_and_terminates_lines() {
        let text = uri_list_text(&[PathBuf::from("/tmp/a b.txt")]);
        assert!(text.contains("%20"), "spaces must be percent-encoded: {text}");
        assert!(text.ends_with("\r\n"));
        assert!(text.starts_with("file:///tmp/a%20b.txt"));
    }

    #[test]
    fn uri_list_text_has_one_line_per_path() {
        let text = uri_list_text(&[PathBuf::from("/a/x"), PathBuf::from("/b/y")]);
        assert_eq!(text.matches("\r\n").count(), 2);
    }
}
