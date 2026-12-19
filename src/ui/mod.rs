//! GTK4 user interface of the shelf: the shelf window, item tiles, and menus.

pub mod actions;
pub mod dnd;
pub mod preferences;
pub mod shelf_view;
pub mod style;

pub use dnd::{attach_drop_target, items_from_drop_value};
pub use preferences::open_hotkey_dialog;
pub use shelf_view::{icon_name_for, ShelfView};
