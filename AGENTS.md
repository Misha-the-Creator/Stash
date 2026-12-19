# AGENTS.md

## Project

- **Stash** — GTK4 + libadwaita desktop app (Rust, edition 2021): a transient
  drop shelf (a DropOver-like) for Linux. Crate, lib and binary are all named
  `stash`. The repo directory is still `dropover` (old name) — leave it.
- Git repo (branch `main`) with remote `origin` =
  `github.com/Misha-the-Creator/Stash`. It uses the **SHA-256 object format**
  (the remote does too) — if you ever re-init, use `git init --object-format=sha256`.
- UI strings, code comments and OpenSpec artifacts are written in **Russian**;
  match that when editing.
- Primary target is **X11** (global hotkey, window centering, tray). Wayland is
  a graceful-degradation target: no global pointer/hotkey on GNOME/Wayland.
  `gtk4-layer-shell` is not available (`LAYER_SHELL_COMPILED = false`).

## Commands

- `cargo build`, `cargo run`, `cargo test`
- single test: `cargo test <substring>`
- package: `./packaging/build-deb.sh` → `stash_<version>_<arch>.deb` (uses `dpkg-deb`; installing the package needs sudo)
- Build needs system dev packages: `sudo apt install libgtk-4-dev libadwaita-1-dev`

## Layout

- Lib crate `stash` (`src/lib.rs`):
  - `core/` — portable, no GTK: item model, `text/uri-list` parsing, own store-method zip writer
  - `ui/` — GTK4: `shelf_view`, `dnd`, `actions`, `preferences`, `style`
  - `platform/` — `detect`, `x11`, `config`, `tray`, `autostart`
- `src/main.rs` is the binary; it uses the lib as `stash::…`.
- Tests are **pure-logic unit tests only** (parsing, zip, selection rules, hotkey parsing, platform detection). There are no GUI/integration tests — GTK widgets are verified by running the app.

## Toolchain / GTK gotchas (these cost real time)

- gtk-rs version APIs are feature-gated. Keep `gtk4 = { features = ["v4_14"] }`
  and `libadwaita = { features = ["v1_5"] }` in `Cargo.toml`, or methods like
  `FlowBox::append`, `gdk::FileList`, `adw::ToolbarView` silently don't exist.
- `GtkApplication` rejects unknown argv. The custom `--hidden` flag is filtered
  out of the args before `app.run_with_args` in `main.rs`; add new flags the same way.
- **Single instance:** re-launching while an instance runs just activates it.
  Before testing a rebuilt binary, run `pkill -x stash`.
- Shelf selection is **custom, not `FlowBox`'s**: the box uses
  `SelectionMode::None` because FlowBox's rubberband selection swallows drag-out
  gestures. See `ShelfView` fields `selected` / `pending_reduce` / `drag_active`.
  Ctrl+A is handled in the **capture** phase because FlowBox binds Ctrl+A itself.
- Window centering on X11 uses EWMH `_NET_MOVERESIZE_WINDOW` / `ConfigureWindow`
  in **physical pixels** (`platform/x11.rs`); GDK coordinates are logical
  (display is scaled). The WM may re-place the window; re-show realizes the
  window before `present`.
- GTK objects are not `Send`. Cross-thread results (hotkey, tray, zip task) are
  delivered over an `mpsc` channel drained by a `glib::timeout_add_local` loop.

## Runtime config

- Env vars: `STASH_HOTKEY` (override combo), `STASH_START_HIDDEN=1` (same as `--hidden`), `STASH_DEBUG=1` (verbose logs prefixed `[stash]`).
- Files: `~/.config/stash/hotkey`, `~/.cache/stash/` (zip temp), `~/.config/autostart/stash.desktop`.
- Identity: app id `ru.stash.Stash`, icon name `stash`, window title `Stash`.

## Verifying GUI on this machine (X11)

- The session is X11 with `DISPLAY` set. Available tools: `xdotool`, `xprop`,
  `xwininfo`, `import` (ImageMagick). No `gnome-screenshot` / `rsvg-convert`.
- To screenshot and inspect: `import -window <xid> out.png`, then view the PNG.
  For the icon `packaging/stash.svg`, render it with librsvg via PyGObject
  (`python3` + `gi.repository.Rsvg`) — ImageMagick's `convert` renders it wrong
  (no gradients).
- Trigger the black-box behaviors with `xdotool key F9` (a no-modifier key is
  reliable; synthetic modifier combos via xdotool are flaky). The hotkey is a
  global `XGrabKey` grab, so focus does not matter.

## OpenSpec

- This repo uses OpenSpec (schema `spec-driven`). The active change is
  `add-drop-shelf` under `openspec/changes/`.
- State: `openspec status --change add-drop-shelf --json`; artifact templates:
  `openspec instructions <artifact> --change add-drop-shelf --json`; gate:
  `openspec validate add-drop-shelf --strict`.
- Progress lives in the `- [x]` checkboxes of
  `openspec/changes/add-drop-shelf/tasks.md`. Never hand-create a change
  directory — use `openspec new change`.
