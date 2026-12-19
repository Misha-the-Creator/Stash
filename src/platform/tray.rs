//! System tray integration via a StatusNotifierItem.

use std::sync::mpsc::Sender;

use ksni::{menu::StandardItem, MenuItem, Tray};

/// A command the tray sends to the application.
#[derive(Debug, Clone, Copy)]
pub enum TrayCommand {
    /// Show or hide the shelf.
    Toggle,
    /// Quit the application.
    Quit,
}

struct ShelfTray {
    tx: Sender<TrayCommand>,
}

impl Tray for ShelfTray {
    fn id(&self) -> String {
        "stash".to_string()
    }

    fn title(&self) -> String {
        "Stash".to_string()
    }

    fn icon_name(&self) -> String {
        "view-list-symbolic".to_string()
    }

    fn category(&self) -> ksni::Category {
        ksni::Category::ApplicationStatus
    }

    fn activate(&mut self, _x: i32, _y: i32) {
        let _ = self.tx.send(TrayCommand::Toggle);
    }

    fn menu(&self) -> Vec<MenuItem<Self>> {
        vec![
            StandardItem {
                label: "Показать/Скрыть".to_string(),
                activate: Box::new(|this: &mut Self| {
                    let _ = this.tx.send(TrayCommand::Toggle);
                }),
                ..Default::default()
            }
            .into(),
            MenuItem::Separator,
            StandardItem {
                label: "Выход".to_string(),
                activate: Box::new(|this: &mut Self| {
                    let _ = this.tx.send(TrayCommand::Quit);
                }),
                ..Default::default()
            }
            .into(),
        ]
    }
}

/// Spawn the tray icon; commands arrive on the returned channel.
pub fn spawn(tx: Sender<TrayCommand>) {
    ksni::TrayService::new(ShelfTray { tx }).spawn();
}
