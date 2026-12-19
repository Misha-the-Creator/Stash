//! Portable core of the drop shelf: item model, shelf state, and drag-and-drop
//! semantics. Kept free of platform-specific code.

pub mod dnd;
pub mod model;
pub mod zip;

pub use dnd::items_from_uri_list;
pub use model::{is_image_path, ItemKind, Shelf, ShelfItem};
pub use zip::create_zip_from_dir;
