use std::fs;
use std::io;
use std::path::Path;

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct AppConfig {
    pub water_enabled: bool,
    pub stand_enabled: bool,
    pub water_interval_minutes: u32,
    pub stand_interval_minutes: u32,
    pub water_message: String,
    pub stand_message: String,
    pub popup_width: u32,
    pub popup_height: u32,
    pub float_speed: u32,
    pub start_on_login: bool,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            water_enabled: true,
            stand_enabled: true,
            water_interval_minutes: 30,
            stand_interval_minutes: 60,
            water_message: "该喝水了".to_string(),
            stand_message: "该站起来活动一下了".to_string(),
            popup_width: 320,
            popup_height: 160,
            float_speed: 4,
            start_on_login: false,
        }
    }
}

pub fn load_or_create_config(path: &Path) -> io::Result<AppConfig> {
    if !path.exists() {
        let cfg = AppConfig::default();
        save_config(path, &cfg)?;
        return Ok(cfg);
    }

    match fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str::<AppConfig>(&text).ok())
    {
        Some(cfg) => Ok(cfg),
        None => {
            let backup = path.with_extension("json.bak");
            if backup.exists() {
                fs::remove_file(&backup)?;
            }
            fs::rename(path, backup)?;

            let cfg = AppConfig::default();
            save_config(path, &cfg)?;
            Ok(cfg)
        }
    }
}

pub fn save_config(path: &Path, cfg: &AppConfig) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }

    let text = serde_json::to_string_pretty(cfg)
        .map_err(|err| io::Error::new(io::ErrorKind::InvalidData, err))?;
    fs::write(path, text)
}
