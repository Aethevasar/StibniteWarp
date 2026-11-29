use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub interface: String,
    pub auto_connect: bool,
    pub notifications: bool,
    pub use_zapret: bool,
    pub zapret_dir: Option<String>,
    pub theme: String,
    pub auto_hide_nav: bool,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            interface: "awg0".to_string(),
            auto_connect: false,
            notifications: true,
            use_zapret: true,
            zapret_dir: None,
            theme: "dark".to_string(),
            auto_hide_nav: false,
        }
    }
}

impl AppConfig {
    pub fn config_path() -> PathBuf {
        let mut dir = dirs::config_dir().unwrap_or_else(|| PathBuf::from("/tmp"));
        dir.push("stibnitewarp");
        let _ = fs::create_dir_all(&dir);
        dir.push("config.json");
        dir
    }

    pub fn load() -> Self {
        let path = Self::config_path();
        if let Ok(data) = fs::read_to_string(&path) {
            if let Ok(cfg) = serde_json::from_str::<AppConfig>(&data) {
                return cfg;
            }
        }
        let cfg = Self::default();
        cfg.save();
        cfg
    }

    pub fn save(&self) {
        let path = Self::config_path();
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = fs::write(path, json);
        }
    }
}
