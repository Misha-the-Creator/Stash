<p align="center">
  <img src="packaging/stash.svg" width="112" alt="Stash logo">
</p>

<h1 align="center">Stash</h1>

<p align="center">
  A transient drop shelf for Linux — park files, folders and images,
  then drag them anywhere.
</p>

<p align="center">
  <img alt="License: MIT" src="https://img.shields.io/badge/license-MIT-blue.svg">
  <img alt="Platform: Linux" src="https://img.shields.io/badge/platform-Linux-2f7fd0.svg">
  <img alt="Built with Rust" src="https://img.shields.io/badge/built%20with-Rust-ff7043.svg">
  <img alt="UI: GTK4" src="https://img.shields.io/badge/UI-GTK4-3584e4.svg">
</p>

![Stash — a glossy floating shelf with a few parked files](assets/screenshot.png)

## Why

Dragging a file straight into the target is awkward: the target window is often
hidden behind another one, and you have to keep the mouse button held the whole
way. Stash puts a temporary **floating shelf** in between — drop your items on
it, then take your time and drag them out to wherever they belong.

## Features

- **Drop in, drag out** — park files, folders and images, then drag them to
  another app: file manager, editor, browser, chat, anything.
- **References, not copies** — the shelf stores paths, never duplicates your
  data, and is empty again the next time you launch it.
- **Multi-select** — click, `Ctrl+click`, `Shift+click` for a range, or `Ctrl+A`
  to toggle select-all; drag the whole selection out in one go.
- **Item actions** (right-click) — Open, Reveal in file manager, Copy path,
  Preview, Remove.
- **Compress a folder** — right-click a folder → *Compress to zip*: creates
  `<name>.zip` next to it and swaps the folder for the archive on the shelf
  (the folder on disk is untouched). Runs in the background with a spinner on
  the tile.
- **Global hotkey** — summon or hide the shelf from anywhere. Default
  `Super+Shift+D`, fully reconfigurable, applied instantly and saved.
- **System tray** — show/hide and quit from a StatusNotifierItem.
- **Centered, always on top** — the shelf appears in the middle of the screen
  and stays above other windows (X11).
- **Start at login** — optional; starts hidden so only the hotkey/tray brings
  it up.
- **Frutiger Aero styling** — glossy aqua glass, because a shelf deserves it.

## Install

### From a release `.deb`

```sh
sudo apt install ./stash_<version>_amd64.deb
```

Then launch **Stash** from your app grid, or run `stash`.

### From source

Requirements: Rust (stable) and the GTK4 / libadwaita development packages.

```sh
# Debian / Ubuntu
sudo apt install libgtk-4-dev libadwaita-1-dev
# Arch
sudo pacman -S gtk4 libadwaita
# Fedora
sudo dnf install gtk4-devel libadwaita-devel

git clone <repo-url> stash && cd stash
cargo build --release
./target/release/stash
```

## Usage

| Action | How |
| --- | --- |
| Add items | Drag files / folders / images onto the shelf |
| Take items | Drag a tile out into another app |
| Select | `click` · `Ctrl+click` · `Shift+click` · `Ctrl+A` |
| Item actions | Right-click a tile |
| Compress a folder | Right-click a folder → **Compress to zip** |
| Clear the shelf | Button in the header |
| Hide | `Escape` or the hotkey |
| Show / hide from anywhere | Global hotkey or tray icon |

## Configuration

- **Hotkey** — the gear button in the shelf, or the `STASH_HOTKEY` env var
  (which takes priority).
- **Start at login** — checkbox in settings; writes
  `~/.config/autostart/stash.desktop`.

State lives in `~/.config/stash/hotkey`; zips are staged in `~/.cache/stash/`.

| Env var | Effect |
| --- | --- |
| `STASH_HOTKEY` | Override the hotkey, e.g. `STASH_HOTKEY=Ctrl+Alt+D` |
| `STASH_START_HIDDEN=1` | Start without showing the window (same as `--hidden`) |
| `STASH_DEBUG=1` | Verbose logs (prefixed `[stash]`) |

## Platform support

Stash is built for honest degradation — a missing capability never blocks the app.

| Session | Drag in/out | Summon | Always on top | Tray |
| --- | :---: | --- | :---: | :---: |
| **X11** | ✅ | global hotkey | ✅ | ✅ |
| **KDE / wlroots (Wayland)** | ✅ | tray | planned | ✅ |
| **GNOME / Wayland** | ✅ | tray | ❌ | ✅ |

A regular Wayland client cannot grab global keys or observe the pointer, so the
global hotkey is currently **X11-only** (a GlobalShortcuts-portal path and a
layer-shell overlay are on the roadmap).

## Packaging

```sh
./packaging/build-deb.sh   # -> stash_<version>_<arch>.deb
```

## Development

```sh
cargo test     # unit tests
cargo run      # run the app
```

## Roadmap

- [ ] Flatpak
- [ ] Global hotkey on Wayland (GlobalShortcuts portal)
- [ ] Layer-shell overlay on wlroots / KDE
- [ ] More item actions

## License

MIT.
