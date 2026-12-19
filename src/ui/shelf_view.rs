//! The shelf view: a stack that shows either an empty-state hint or the grid
//! of item tiles.

use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::mpsc::{Receiver, Sender};
use std::time::Duration;

use gtk4 as gtk;
use gtk4::glib::prelude::*;
use gtk4::prelude::*;

use super::actions;
use super::dnd;
use crate::core::{ItemKind, Shelf, ShelfItem};

/// Pixel size of the generic type icon.
pub const TILE_ICON_SIZE: i32 = 64;
/// Pixel size of an image thumbnail tile.
pub const THUMBNAIL_SIZE: i32 = 96;

/// Themed icon name for a non-image item.
pub fn icon_name_for(kind: ItemKind) -> &'static str {
    match kind {
        ItemKind::Directory => "folder",
        ItemKind::File => "text-x-generic",
    }
}

/// The empty-state hint shown when the shelf holds nothing.
pub const EMPTY_HINT: &str = "Перетащите файлы, папки или картинки сюда";

/// A GTK widget showing the current contents of a [`Shelf`].
///
/// Cloning is cheap (shared `Rc`): every clone refers to the same shelf and
/// widget, which is convenient for signal handlers.
#[derive(Clone)]
pub struct ShelfView {
    stack: gtk::Stack,
    flow: gtk::FlowBox,
    shelf: Rc<RefCell<Shelf>>,
    /// Indices of selected tiles. We manage selection ourselves, because the
    /// FlowBox's built-in rubberband selection would swallow drag-out gestures.
    selected: Rc<RefCell<HashSet<usize>>>,
    /// Current tile widgets, in grid order, for quick selection styling.
    tiles: Rc<RefCell<Vec<gtk::Widget>>>,
    /// Index of the last plainly selected tile, used for Shift+click ranges.
    anchor: Rc<RefCell<Option<usize>>>,
    /// Tile to reduce to on release, when a plain click lands on an already
    /// selected tile of a multi-selection (unless a drag starts).
    pending_reduce: Rc<RefCell<Option<usize>>>,
    /// Whether a drag started since the last press.
    drag_active: Rc<Cell<bool>>,
    /// Path of the folder currently being zipped (its tile shows a spinner).
    busy: Rc<RefCell<Option<PathBuf>>>,
    /// Results of background tasks (zip creation), drained on the main thread.
    task_tx: Sender<Result<PathBuf, String>>,
    task_rx: Rc<RefCell<Receiver<Result<PathBuf, String>>>>,
}

impl ShelfView {
    /// Build an empty shelf view.
    pub fn new() -> Self {
        let flow = gtk::FlowBox::builder()
            .valign(gtk::Align::Start)
            .halign(gtk::Align::Fill)
            .selection_mode(gtk::SelectionMode::None)
            .homogeneous(true)
            .row_spacing(6)
            .column_spacing(6)
            .margin_top(6)
            .margin_bottom(6)
            .margin_start(6)
            .margin_end(6)
            .build();

        let scroller = gtk::ScrolledWindow::builder()
            .child(&flow)
            .vexpand(true)
            .hexpand(true)
            .build();

        let empty = gtk::Label::builder()
            .label(EMPTY_HINT)
            .wrap(true)
            .justify(gtk::Justification::Center)
            .vexpand(true)
            .build();
        empty.add_css_class("shelf-hint");

        let stack = gtk::Stack::new();
        stack.add_named(&scroller, Some("items"));
        stack.add_named(&empty, Some("empty"));
        stack.set_visible_child_name("empty");

        let (task_tx, task_rx) = std::sync::mpsc::channel();
        let view = Self {
            stack,
            flow,
            shelf: Rc::new(RefCell::new(Shelf::new())),
            selected: Rc::new(RefCell::new(HashSet::new())),
            tiles: Rc::new(RefCell::new(Vec::new())),
            anchor: Rc::new(RefCell::new(None)),
            pending_reduce: Rc::new(RefCell::new(None)),
            drag_active: Rc::new(Cell::new(false)),
            busy: Rc::new(RefCell::new(None)),
            task_tx,
            task_rx: Rc::new(RefCell::new(task_rx)),
        };

        {
            let view = view.clone();
            gtk::glib::timeout_add_local(Duration::from_millis(50), move || {
                let results: Vec<_> = {
                    let rx = view.task_rx.borrow();
                    let mut collected = Vec::new();
                    while let Ok(result) = rx.try_recv() {
                        collected.push(result);
                    }
                    collected
                };
                for result in results {
                    view.finish_zip(result);
                }
                gtk::glib::ControlFlow::Continue
            });
        }

        view
    }

    /// The root widget to place in a window.
    pub fn widget(&self) -> &gtk::Stack {
        &self.stack
    }

    /// Number of items currently held.
    pub fn len(&self) -> usize {
        self.shelf.borrow().len()
    }

    /// Whether the shelf holds nothing.
    pub fn is_empty(&self) -> bool {
        self.shelf.borrow().is_empty()
    }

    /// Add items and refresh the view.
    pub fn add_items(&self, items: Vec<ShelfItem>) {
        {
            let mut shelf = self.shelf.borrow_mut();
            for item in items {
                shelf.add(item);
            }
        }
        self.rebuild();
    }

    /// Remove the item at `index` and refresh the view.
    pub fn remove_index(&self, index: usize) {
        self.shelf.borrow_mut().remove(index);
        self.rebuild();
    }

    /// Drop every item and refresh the view.
    pub fn clear(&self) {
        self.shelf.borrow_mut().clear();
        self.rebuild();
    }

    /// Create a zip of `folder` in the background; its tile shows a spinner and
    /// the archive replaces the folder on the shelf.
    pub fn zip_folder_async(&self, folder: PathBuf) {
        *self.busy.borrow_mut() = Some(folder.clone());
        self.rebuild();
        let tx = self.task_tx.clone();
        std::thread::spawn(move || {
            let result = actions::zip_archive_beside(&folder).map_err(|err| err.to_string());
            let _ = tx.send(result);
        });
    }

    fn finish_zip(&self, result: Result<PathBuf, String>) {
        let busy = self.busy.borrow_mut().take();
        match result {
            Ok(path) => {
                if let (Some(folder), Some(zip)) = (busy, ShelfItem::from_path(&path)) {
                    let mut shelf = self.shelf.borrow_mut();
                    match shelf.position_of(&folder) {
                        Some(index) => {
                            shelf.replace(index, zip);
                        }
                        None => shelf.add(zip),
                    }
                }
            }
            Err(err) => eprintln!("Stash: не удалось создать zip: {err}"),
        }
        self.rebuild();
    }

    /// Indices of currently selected tiles, ascending.
    pub fn selected_indices(&self) -> Vec<usize> {
        let mut indices: Vec<usize> = self.selected.borrow().iter().copied().collect();
        indices.sort_unstable();
        indices
    }

    /// Select every item, or clear the selection if everything is selected.
    pub fn toggle_select_all(&self) {
        let count = self.shelf.borrow().len();
        let all_selected = count > 0 && self.selected.borrow().len() == count;
        if all_selected {
            self.selected.borrow_mut().clear();
            *self.anchor.borrow_mut() = None;
        } else {
            {
                let mut selected = self.selected.borrow_mut();
                selected.clear();
                for index in 0..count {
                    selected.insert(index);
                }
            }
            *self.anchor.borrow_mut() = if count > 0 { Some(0) } else { None };
        }
        if std::env::var_os("STASH_DEBUG").is_some() {
            eprintln!(
                "[stash] toggle_select_all count={count} -> selected={}",
                self.selected.borrow().len()
            );
        }
        self.apply_selection();
    }

    /// Update selection for a press on tile `index` and refresh the styling.
    fn handle_press(&self, index: usize, ctrl: bool, shift: bool) {
        self.drag_active.set(false);
        let was_selected = self.selected.borrow().contains(&index);
        {
            let mut selected = self.selected.borrow_mut();
            let mut anchor = self.anchor.borrow_mut();
            update_selection(&mut selected, &mut anchor, index, ctrl, shift);
        }
        let multi = self.selected.borrow().len() > 1;
        *self.pending_reduce.borrow_mut() =
            if !ctrl && !shift && was_selected && multi {
                Some(index)
            } else {
                None
            };
        self.apply_selection();
    }

    /// On release, reduce a plain click on a multi-selection to a single tile,
    /// unless a drag started.
    fn handle_release(&self) {
        if self.drag_active.get() {
            *self.pending_reduce.borrow_mut() = None;
            return;
        }
        if let Some(index) = self.pending_reduce.borrow_mut().take() {
            {
                let mut selected = self.selected.borrow_mut();
                selected.clear();
                selected.insert(index);
            }
            self.apply_selection();
        }
    }

    /// Remember that a drag started, so a plain click must not reduce selection.
    pub fn mark_drag_started(&self) {
        self.drag_active.set(true);
        *self.pending_reduce.borrow_mut() = None;
    }

    /// Reflect the selection set in the tiles' CSS classes.
    fn apply_selection(&self) {
        let selected = self.selected.borrow();
        for (index, tile) in self.tiles.borrow().iter().enumerate() {
            if selected.contains(&index) {
                tile.add_css_class("shelf-selected");
            } else {
                tile.remove_css_class("shelf-selected");
            }
        }
    }

    /// Paths for the given item indices, skipping out-of-range ones.
    pub fn paths_for(&self, indices: &[usize]) -> Vec<std::path::PathBuf> {
        let shelf = self.shelf.borrow();
        indices
            .iter()
            .filter_map(|&i| shelf.items().get(i).map(|item| item.path.clone()))
            .collect()
    }

    /// Rebuild the tiles from the shelf model and show the right stack page.
    pub fn rebuild(&self) {
        while let Some(child) = self.flow.first_child() {
            self.flow.remove(&child);
        }
        self.selected.borrow_mut().clear();
        self.tiles.borrow_mut().clear();
        *self.anchor.borrow_mut() = None;

        let busy = self.busy.borrow().clone();
        let items: Vec<ShelfItem> = self.shelf.borrow().items().to_vec();
        for (index, item) in items.iter().enumerate() {
            let is_busy = busy.as_deref() == Some(item.path.as_path());
            let tile = if is_busy {
                build_busy_tile(item)
            } else {
                let tile = build_tile(item);
                dnd::attach_drag_source(&tile, self.clone(), index);
                attach_context_menu(&tile, self.clone(), index, item.clone());
                attach_selection(&tile, self.clone(), index);
                tile
            };
            tile.add_css_class("shelf-tile");
            self.tiles.borrow_mut().push(tile.clone());
            self.flow.append(&tile);
        }

        if items.is_empty() {
            self.stack.set_visible_child_name("empty");
        } else {
            self.stack.set_visible_child_name("items");
        }
    }
}

impl Default for ShelfView {
    fn default() -> Self {
        Self::new()
    }
}

/// Build one item tile: a visual (icon or thumbnail) above the file name.
fn build_tile(item: &ShelfItem) -> gtk::Widget {
    let container = gtk::Box::new(gtk::Orientation::Vertical, 4);
    container.set_tooltip_text(Some(&item.path.to_string_lossy()));

    let label = gtk::Label::builder()
        .label(&item.name)
        .wrap(true)
        .lines(2)
        .max_width_chars(14)
        .justify(gtk::Justification::Center)
        .ellipsize(gtk::pango::EllipsizeMode::Middle)
        .build();

    container.append(&build_visual(item));
    container.append(&label);
    container.upcast()
}

/// Build the visual for a tile: a thumbnail for images, a type icon otherwise.
fn build_visual(item: &ShelfItem) -> gtk::Widget {
    if item.is_image {
        let picture = gtk::Picture::for_filename(&item.path);
        picture.set_can_shrink(true);
        picture.set_content_fit(gtk::ContentFit::Contain);
        picture.set_size_request(THUMBNAIL_SIZE, THUMBNAIL_SIZE);
        picture.upcast()
    } else {
        let image = gtk::Image::from_icon_name(icon_name_for(item.kind));
        image.set_pixel_size(TILE_ICON_SIZE);
        image.upcast()
    }
}

/// Select a tile on left press (Ctrl toggles), so a following drag-out sees it.
fn attach_selection(tile: &gtk::Widget, view: ShelfView, index: usize) {
    let gesture = gtk::GestureClick::new();
    gesture.set_button(1);
    {
        let view = view.clone();
        gesture.connect_pressed(move |gesture, _, _, _| {
            let state = gesture.current_event_state();
            let ctrl = state.contains(gtk::gdk::ModifierType::CONTROL_MASK);
            let shift = state.contains(gtk::gdk::ModifierType::SHIFT_MASK);
            view.handle_press(index, ctrl, shift);
        });
    }
    {
        let view = view.clone();
        gesture.connect_released(move |_, _, _, _| view.handle_release());
    }
    tile.add_controller(gesture);
}

/// Apply one selection gesture to the selected set and anchor.
///
/// Plain click selects only `index` (unless it is already part of a selection,
/// which is kept so a multi-selection can be dragged). Ctrl toggles the item.
/// Shift selects the range from the anchor to `index`.
fn update_selection(
    selected: &mut HashSet<usize>,
    anchor: &mut Option<usize>,
    index: usize,
    ctrl: bool,
    shift: bool,
) {
    if shift {
        if let Some(start) = *anchor {
            let (lo, hi) = if start <= index {
                (start, index)
            } else {
                (index, start)
            };
            for i in lo..=hi {
                selected.insert(i);
            }
        } else {
            selected.insert(index);
            *anchor = Some(index);
        }
    } else if ctrl {
        if !selected.remove(&index) {
            selected.insert(index);
        }
        *anchor = Some(index);
    } else if !selected.contains(&index) {
        selected.clear();
        selected.insert(index);
        *anchor = Some(index);
    } else {
        // Keep an existing multi-selection for dragging; just move the anchor.
        *anchor = Some(index);
    }
}

/// Build a tile that shows a spinner while its folder is being zipped.
fn build_busy_tile(item: &ShelfItem) -> gtk::Widget {
    let container = gtk::Box::new(gtk::Orientation::Vertical, 4);

    let spinner = gtk::Spinner::new();
    spinner.set_size_request(TILE_ICON_SIZE, TILE_ICON_SIZE);
    spinner.start();

    let label = gtk::Label::builder()
        .label(&item.name)
        .wrap(true)
        .lines(2)
        .max_width_chars(14)
        .justify(gtk::Justification::Center)
        .ellipsize(gtk::pango::EllipsizeMode::Middle)
        .build();

    container.append(&spinner);
    container.append(&label);
    container.upcast()
}

/// Attach a right-click context menu offering the item actions.
fn attach_context_menu(tile: &gtk::Widget, view: ShelfView, index: usize, item: ShelfItem) {
    let popover = build_menu(tile, view, index, item);

    let gesture = gtk::GestureClick::new();
    gesture.set_button(3);
    let weak = popover.downgrade();
    gesture.connect_pressed(move |_, _, _, _| {
        if let Some(popover) = weak.upgrade() {
            popover.popup();
        }
    });
    tile.add_controller(gesture);
}

/// Build the popover menu for a single tile.
fn build_menu(tile: &gtk::Widget, view: ShelfView, index: usize, item: ShelfItem) -> gtk::Popover {
    let popover = gtk::Popover::new();
    let container = gtk::Box::new(gtk::Orientation::Vertical, 0);

    let open = item.clone();
    container.append(&menu_button("Открыть", &popover, move || {
        actions::open_path(&open.path);
    }));

    let reveal = item.clone();
    container.append(&menu_button(
        "Показать в файловом менеджере",
        &popover,
        move || actions::reveal_path(&reveal.path),
    ));

    let copy = item.clone();
    container.append(&menu_button("Скопировать путь", &popover, move || {
        actions::copy_path_to_clipboard(&copy.path);
    }));

    let preview_item = item.clone();
    let preview_tile = tile.clone();
    container.append(&menu_button("Превью", &popover, move || {
        if let Some(window) = preview_tile.root().and_downcast::<gtk::Window>() {
            actions::show_preview(&window, &preview_item);
        }
    }));

    if item.kind == ItemKind::Directory {
        let zip_item = item.clone();
        let zip_view = view.clone();
        container.append(&menu_button("Свернуть в zip", &popover, move || {
            zip_view.zip_folder_async(zip_item.path.clone());
        }));
    }

    let remove_view = view;
    container.append(&menu_button("Убрать с полки", &popover, move || {
        remove_view.remove_index(index);
    }));

    popover.set_child(Some(&container));
    popover.set_parent(tile);
    popover
}

/// A flat menu button that runs `action` and dismisses `popover`.
fn menu_button(label: &str, popover: &gtk::Popover, action: impl Fn() + 'static) -> gtk::Button {
    let button = gtk::Button::with_label(label);
    button.add_css_class("flat");
    button.set_halign(gtk::Align::Fill);

    let weak = popover.downgrade();
    button.connect_clicked(move |_| {
        action();
        if let Some(popover) = weak.upgrade() {
            popover.popdown();
        }
    });
    button
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn icon_names_differ_by_kind() {
        assert_eq!(icon_name_for(ItemKind::Directory), "folder");
        assert_eq!(icon_name_for(ItemKind::File), "text-x-generic");
        assert_ne!(
            icon_name_for(ItemKind::File),
            icon_name_for(ItemKind::Directory)
        );
    }

    #[test]
    fn plain_click_selects_one_and_sets_anchor() {
        let mut selected = HashSet::new();
        let mut anchor = None;

        update_selection(&mut selected, &mut anchor, 2, false, false);

        assert_eq!(selected, HashSet::from([2]));
        assert_eq!(anchor, Some(2));
    }

    #[test]
    fn ctrl_click_toggles() {
        let mut selected = HashSet::from([1]);
        let mut anchor = Some(1);

        update_selection(&mut selected, &mut anchor, 3, true, false);
        assert_eq!(selected, HashSet::from([1, 3]));

        update_selection(&mut selected, &mut anchor, 1, true, false);
        assert_eq!(selected, HashSet::from([3]));
        assert_eq!(anchor, Some(1));
    }

    #[test]
    fn shift_click_selects_range_from_anchor() {
        let mut selected = HashSet::new();
        let mut anchor = None;

        update_selection(&mut selected, &mut anchor, 2, false, false);
        update_selection(&mut selected, &mut anchor, 5, false, true);
        assert_eq!(selected, HashSet::from([2, 3, 4, 5]));

        update_selection(&mut selected, &mut anchor, 1, false, true);
        assert_eq!(selected, HashSet::from([1, 2, 3, 4, 5]));
    }

    #[test]
    fn shift_click_without_anchor_selects_one() {
        let mut selected = HashSet::new();
        let mut anchor = None;

        update_selection(&mut selected, &mut anchor, 4, false, true);

        assert_eq!(selected, HashSet::from([4]));
        assert_eq!(anchor, Some(4));
    }
}
