//! XDG autostart integration: launch Stash hidden at session login.

use std::io;
use std::path::PathBuf;

use gtk4::glib;

fn autostart_dir() -> PathBuf {
    glib::user_config_dir().join("autostart")
}

/// Path of the autostart desktop entry.
pub fn desktop_path() -> PathBuf {
    autostart_dir().join("stash.desktop")
}

/// Whether autostart is currently enabled.
pub fn is_enabled() -> bool {
    desktop_path().exists()
}

/// Enable autostart by writing a desktop entry that launches Stash hidden.
pub fn enable() -> io::Result<()> {
    let exe = std::env::current_exe()?;
    std::fs::create_dir_all(autostart_dir())?;
    let content = format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Name=Stash\n\
         Comment=Transient drop shelf\n\
         Exec={} --hidden\n\
         Icon=stash\n\
         Terminal=false\n\
         X-GNOME-Autostart-enabled=true\n",
        exe.display()
    );
    std::fs::write(desktop_path(), content)
}

/// Disable autostart.
pub fn disable() -> io::Result<()> {
    let path = desktop_path();
    if path.exists() {
        std::fs::remove_file(path)?;
    }
    Ok(())
}
