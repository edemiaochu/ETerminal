use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::theme::ThemeName;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub theme: ThemeName,
    pub font_size: f32,
    pub scrollback: usize,
    pub profile: Option<String>,
    pub window_width: f32,
    pub window_height: f32,
    pub window_maximized: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            theme: ThemeName::SystemDark,
            font_size: 24.0,
            scrollback: 10_000,
            profile: None,
            window_width: 1400.0,
            window_height: 900.0,
            window_maximized: false,
        }
    }
}

impl Config {
    pub fn load() -> Self {
        let Some(path) = Self::path() else {
            return Self::default();
        };
        let Ok(text) = fs::read_to_string(&path) else {
            return Self::default();
        };
        serde_json::from_str(&text).unwrap_or_default()
    }

    pub fn save(&self) {
        let Some(path) = Self::path() else {
            return;
        };
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(text) = serde_json::to_string_pretty(self) {
            let _ = fs::write(path, text);
        }
    }

    pub fn path() -> Option<PathBuf> {
        dirs::config_dir().map(|dir| dir.join("ETerminal").join("config.json"))
    }

    pub fn font_size_clamped(mut self) -> Self {
        self.font_size = self.font_size.clamp(9.0, 28.0);
        self.scrollback = self.scrollback.clamp(1000, 200_000);
        self.window_width = self.window_width.clamp(480.0, 6000.0);
        self.window_height = self.window_height.clamp(320.0, 4000.0);
        self
    }
}
