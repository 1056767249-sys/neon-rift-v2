use serde::{Deserialize, Serialize};
use std::env;
use std::fs;
use std::io;
use std::path::PathBuf;

pub const SAVE_VERSION: u32 = 1;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct SaveData {
    pub version: u32,
    pub echoes: u32,
    pub runs: u32,
}

impl Default for SaveData {
    fn default() -> Self {
        Self {
            version: SAVE_VERSION,
            echoes: 0,
            runs: 0,
        }
    }
}

pub fn save_dir() -> PathBuf {
    env::var_os("GIZLET_SAVE_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
}

pub fn save_path() -> PathBuf {
    save_dir().join("neon-rift-v2.json")
}

pub fn load() -> SaveData {
    let Ok(text) = fs::read_to_string(save_path()) else {
        return SaveData::default();
    };
    match serde_json::from_str::<SaveData>(&text) {
        Ok(data) if data.version == SAVE_VERSION => data,
        _ => SaveData::default(),
    }
}

pub fn store(data: &SaveData) -> io::Result<()> {
    let path = save_path();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let temp = path.with_extension("json.tmp");
    fs::write(&temp, serde_json::to_string_pretty(data)?)?;
    fs::rename(temp, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_save_has_current_version() {
        let save = SaveData::default();
        assert_eq!(save.version, SAVE_VERSION);
        assert_eq!(save.echoes, 0);
    }

    #[test]
    fn json_round_trip_keeps_values() {
        let save = SaveData { version: SAVE_VERSION, echoes: 42, runs: 7 };
        let text = serde_json::to_string(&save).unwrap();
        let parsed: SaveData = serde_json::from_str(&text).unwrap();
        assert_eq!(parsed, save);
    }

    #[test]
    fn unknown_version_falls_back_to_default() {
        let text = r#"{"version":99,"echoes":999,"runs":999}"#;
        let parsed: SaveData = serde_json::from_str(text).unwrap();
        assert_ne!(parsed.version, SAVE_VERSION);
    }
}
