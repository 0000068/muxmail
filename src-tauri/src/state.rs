use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use tauri::ipc::Channel;

#[derive(Clone, Copy, Default, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Tab {
    #[default]
    Mail,
    Temp,
}

impl Tab {
    pub fn label(self) -> &'static str {
        match self {
            Self::Mail => "mail",
            Self::Temp => "temp",
        }
    }
}

#[derive(Default)]
struct Selection {
    active: Tab,
    sidebar: Option<Channel<Tab>>,
}

#[derive(Default)]
pub struct Tabs(Mutex<Selection>);

impl Tabs {
    pub fn active(&self) -> Tab {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).active
    }

    pub fn connect(&self, sidebar: Channel<Tab>) -> tauri::Result<()> {
        let mut selection = self.0.lock().unwrap_or_else(|e| e.into_inner());
        sidebar.send(selection.active)?;
        selection.sidebar = Some(sidebar);
        Ok(())
    }

    pub fn select(&self, tab: Tab) -> tauri::Result<()> {
        let mut selection = self.0.lock().unwrap_or_else(|e| e.into_inner());
        selection.active = tab;
        if let Some(sidebar) = &selection.sidebar {
            if let Err(error) = sidebar.send(tab) {
                eprintln!("Cannot send tab selection to sidebar: {error}");
                selection.sidebar = None;
            }
        }
        Ok(())
    }
}
