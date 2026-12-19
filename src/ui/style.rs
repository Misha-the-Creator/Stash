//! Application-wide CSS: a glossy "Frutiger Aero" theme (aqua glass, gloss,
//! soft gradients) for the shelf.

use gtk4 as gtk;
use gtk4::gdk;

const CSS: &str = r#"
window {
  background-color: #2f7fd0;
  background-image: linear-gradient(to bottom,
      #dff4ff 0%, #9cd6ff 38%, #52a9ee 50%,
      #2f7fd0 78%, #1c5fae 100%);
  border-radius: 20px;
  border: 1px solid rgba(255, 255, 255, 0.75);
}

headerbar,
headerbar .title,
headerbar label {
  background: transparent;
  color: #0b3a66;
  text-shadow: 0 1px 0 rgba(255, 255, 255, 0.7);
  box-shadow: none;
  border: none;
}
headerbar button {
  color: #0b3a66;
  background-image: linear-gradient(to bottom,
      rgba(255, 255, 255, 0.75), rgba(255, 255, 255, 0.2));
  border: 1px solid rgba(255, 255, 255, 0.7);
  border-radius: 999px;
  box-shadow: inset 0 1px 1px rgba(255, 255, 255, 0.9);
}
headerbar button:hover {
  background-image: linear-gradient(to bottom,
      rgba(255, 255, 255, 0.8), rgba(255, 255, 255, 0.3));
}

scrolledwindow,
viewport,
flowbox {
  background: transparent;
}

.shelf-hint {
  color: #eaf7ff;
  text-shadow: 0 1px 2px rgba(0, 30, 60, 0.5);
  font-weight: bold;
}

.shelf-tile {
  background-color: #cfeeff;
  background-image: linear-gradient(to bottom,
      rgba(255, 255, 255, 0.98) 0%, rgba(255, 255, 255, 0.6) 45%,
      rgba(150, 215, 255, 0.6) 46%, rgba(90, 180, 245, 0.8) 100%);
  border: 1px solid rgba(255, 255, 255, 0.9);
  border-radius: 16px;
  padding: 8px;
  box-shadow: inset 0 1px 2px rgba(255, 255, 255, 0.95),
              0 2px 6px rgba(0, 40, 80, 0.30);
}
.shelf-tile label {
  color: #0b2f57;
  text-shadow: 0 1px 0 rgba(255, 255, 255, 0.65);
}
.shelf-tile:hover {
  background-image: linear-gradient(to bottom,
      rgba(255, 255, 255, 1) 0%, rgba(255, 255, 255, 0.72) 45%,
      rgba(170, 225, 255, 0.7) 46%, rgba(110, 195, 250, 0.9) 100%);
}
.shelf-tile.shelf-selected {
  background-image: linear-gradient(to bottom,
      rgba(255, 255, 255, 0.98) 0%, rgba(255, 255, 255, 0.62) 45%,
      rgba(120, 235, 205, 0.75) 46%, rgba(30, 185, 150, 0.92) 100%);
  border-color: rgba(255, 255, 255, 1);
}
"#;

/// Install the application stylesheet (no-op if there is no display yet).
pub fn install() {
    let Some(display) = gdk::Display::default() else {
        return;
    };
    let provider = gtk::CssProvider::new();
    provider.load_from_string(CSS);
    gtk::style_context_add_provider_for_display(
        &display,
        &provider,
        gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
    );
}
