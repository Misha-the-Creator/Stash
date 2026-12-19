//! Item model of the shelf and its in-memory list.
//!
//! The shelf stores references (paths) to files and directories, never copies.

use std::path::{Path, PathBuf};

/// What kind of filesystem entry an item points to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemKind {
    File,
    Directory,
}

/// A single entry parked on the shelf: a reference to a path plus metadata.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShelfItem {
    /// Absolute or relative path as received; not normalized.
    pub path: PathBuf,
    /// Display name (file name component).
    pub name: String,
    /// File or directory.
    pub kind: ItemKind,
    /// True when the item is an image file (drives thumbnail previews).
    pub is_image: bool,
}

impl ShelfItem {
    /// Build an item from a path, deriving its metadata from the filesystem.
    ///
    /// Returns `None` for paths that do not exist or are neither a file nor a
    /// directory, so unsupported content is ignored upstream (see `drop-shelf`
    /// spec: "Приём перетаскиваемых элементов").
    pub fn from_path(path: impl Into<PathBuf>) -> Option<Self> {
        let path = path.into();
        let meta = std::fs::symlink_metadata(&path).ok()?;
        let kind = if meta.is_dir() {
            ItemKind::Directory
        } else if meta.is_file() {
            ItemKind::File
        } else {
            return None;
        };
        let name = path.file_name()?.to_string_lossy().into_owned();
        let is_image = kind == ItemKind::File && is_image_path(&path);
        Some(Self {
            path,
            name,
            kind,
            is_image,
        })
    }
}

/// Recognized image file extensions (lowercase, without the dot).
const IMAGE_EXTENSIONS: &[&str] = &[
    "png", "jpg", "jpeg", "gif", "bmp", "webp", "tif", "tiff", "svg",
];

/// Whether a path looks like an image, based on its extension.
pub fn is_image_path(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .map(|ext| IMAGE_EXTENSIONS.contains(&ext.to_ascii_lowercase().as_str()))
        .unwrap_or(false)
}

/// The shelf: an ordered list of items held in memory only.
///
/// The list is intentionally ephemeral - it is not persisted between runs
/// (see `drop-shelf` spec: "Эфемерный жизненный цикл").
#[derive(Debug, Default, Clone)]
pub struct Shelf {
    items: Vec<ShelfItem>,
}

impl Shelf {
    /// An empty shelf.
    pub fn new() -> Self {
        Self::default()
    }

    /// Number of items currently held.
    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// Whether the shelf holds no items.
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// The items, in insertion order.
    pub fn items(&self) -> &[ShelfItem] {
        &self.items
    }

    /// Append an item.
    pub fn add(&mut self, item: ShelfItem) {
        self.items.push(item);
    }

    /// Remove and return the item at `index`, if any.
    pub fn remove(&mut self, index: usize) -> Option<ShelfItem> {
        if index < self.items.len() {
            Some(self.items.remove(index))
        } else {
            None
        }
    }

    /// Replace the item at `index`, returning the previous one.
    pub fn replace(&mut self, index: usize, item: ShelfItem) -> Option<ShelfItem> {
        if index < self.items.len() {
            Some(std::mem::replace(&mut self.items[index], item))
        } else {
            None
        }
    }

    /// Position of the first item with the given path.
    pub fn position_of(&self, path: &Path) -> Option<usize> {
        self.items.iter().position(|item| item.path == path)
    }

    /// Drop every item (see `drop-shelf` spec: "Очистка полки").
    pub fn clear(&mut self) {
        self.items.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_file(name: &str) -> PathBuf {
        let dir = std::env::temp_dir();
        let path = dir.join(name);
        std::fs::write(&path, b"x").expect("write temp file");
        path
    }

    #[test]
    fn add_and_remove_items() {
        let mut shelf = Shelf::new();
        assert!(shelf.is_empty());

        let file = temp_file("shelf_add_remove.txt");
        shelf.add(ShelfItem::from_path(&file).unwrap());
        assert_eq!(shelf.len(), 1);

        let removed = shelf.remove(0).expect("remove item 0");
        assert_eq!(removed.path, file);
        assert!(shelf.is_empty());
        assert!(shelf.remove(0).is_none());
    }

    #[test]
    fn clear_empties_the_shelf() {
        let mut shelf = Shelf::new();
        shelf.add(ShelfItem::from_path(temp_file("shelf_clear_a.txt")).unwrap());
        shelf.add(ShelfItem::from_path(temp_file("shelf_clear_b.txt")).unwrap());
        assert_eq!(shelf.len(), 2);

        shelf.clear();
        assert!(shelf.is_empty());
        assert_eq!(shelf.len(), 0);
    }

    #[test]
    fn clear_does_not_touch_files_on_disk() {
        let file = temp_file("shelf_clear_keeps_file.txt");
        let mut shelf = Shelf::new();
        shelf.add(ShelfItem::from_path(&file).unwrap());

        shelf.clear();

        assert!(file.exists(), "clearing the shelf must not delete the file");
    }

    #[test]
    fn directory_is_recognized() {
        let dir = std::env::temp_dir().join("shelf_dir_item");
        std::fs::create_dir_all(&dir).unwrap();
        let item = ShelfItem::from_path(&dir).unwrap();
        assert_eq!(item.kind, ItemKind::Directory);
        assert!(!item.is_image);
    }

    #[test]
    fn image_detection_is_case_insensitive() {
        assert!(is_image_path(Path::new("/a/photo.PNG")));
        assert!(is_image_path(Path::new("/a/photo.jpeg")));
        assert!(!is_image_path(Path::new("/a/notes.txt")));
        assert!(!is_image_path(Path::new("/a/noext")));

        let img = temp_file("shelf_photo.WEBP");
        let item = ShelfItem::from_path(&img).unwrap();
        assert!(item.is_image);
    }

    #[test]
    fn nonexistent_path_is_rejected() {
        assert!(ShelfItem::from_path("/definitely/not/here/xyz").is_none());
    }

    #[test]
    fn new_shelf_starts_empty() {
        let shelf = Shelf::new();
        assert!(shelf.is_empty());
        assert_eq!(shelf.len(), 0);
        assert!(shelf.items().is_empty());
    }

    #[test]
    fn shelf_is_empty_after_all_items_removed() {
        let mut shelf = Shelf::new();
        for name in ["ephemeral_a.txt", "ephemeral_b.txt", "ephemeral_c.txt"] {
            shelf.add(ShelfItem::from_path(temp_file(name)).unwrap());
        }
        assert_eq!(shelf.len(), 3);

        while !shelf.is_empty() {
            shelf.remove(0);
        }
        assert!(shelf.is_empty());
        assert_eq!(shelf.len(), 0);
    }
}
