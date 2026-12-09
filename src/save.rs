use serde::{Deserialize, Serialize};
use std::env;
use std::fs;
use std::io;
use std::path::PathBuf;

pub const SAVE_VERSION: u32 = 3;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct SaveData {
    pub version: u32,
    pub echoes: u32,
    pub runs: u32,
    pub best_room: u32,
    pub vitality: u32,
    pub damage: u32,
    pub dash: u32,
    /// Reduced particle density for slower handhelds.  Old saves get the
    /// full effect without a version bump.
    #[serde(default)]
    pub fx_lite: bool,
    /// Screen shake on impacts.  The switch exists because the shake is the
    /// first thing that hurts on a small handheld screen.
    #[serde(default = "default_true")]
    pub shake: bool,
    /// Moving weather over the painted backdrop.
    #[serde(default = "default_true")]
    pub weather: bool,
    /// Target frame rate the host applies every time it changes.
    #[serde(default = "default_fps")]
    pub fps: u32,
    /// 显示方式：0 窗口、1 全屏。画面本身按窗口尺寸等比缩放，这里只记
    /// 玩家挑的那一种，省得每次开机都要重挑。
    #[serde(default)]
    pub window: u8,
    /// Sound on/off.  Kept in the save because a player who plays after dark
    /// should not have to re-mute the game every launch.
    #[serde(default = "default_true")]
    pub sound: bool,
    /// Last character the player picked in the shelter, so the run keeps it.
    #[serde(default)]
    pub hero: usize,
    /// Bit per character slot.  Two starters are open from the first boot;
    /// the rest are bought with echoes at the roster terminal, which is what
    /// makes a run's payout mean something after the first clear.
    #[serde(default = "default_unlocked")]
    pub unlocked: u32,
    /// Supplies bought in the shelter for the next run only.  Applied and
    /// cleared the moment the run starts.
    #[serde(default)]
    pub kit_shield: u32,
    #[serde(default)]
    pub kit_coins: u32,
    #[serde(default)]
    pub kit_health: u32,
    /// 记忆档案柜: one bit per chapter that has been walked through.  Seven
    /// bits, so the cabinet reads as the route itself and a run that stops in
    /// chapter four leaves the last three slots dark.
    #[serde(default)]
    pub archives: u32,
    /// 结局: bit 0 封口, bit 1 接管, bit 2 行者.  Set once, kept forever;
    /// the walker bit also carries a permanent starting shield.
    #[serde(default)]
    pub endings: u32,
    /// 成就灯牌: one bit per lamp on the cabinet wall.  A lamp is lit the
    /// moment its condition is met and never goes out; see `LAMPS`.
    #[serde(default)]
    pub lamps: u32,
    /// 天赋盘: five branches by forty layers, one byte per layer holding the
    /// slot that was bought (255 = not yet).  The thousand nodes are generated
    /// from `(branch, layer, slot)`, so this is the whole state.
    #[serde(default)]
    pub talents: Vec<u8>,
}

fn default_true() -> bool {
    true
}

fn default_fps() -> u32 {
    60
}

/// Slots 0 and 1 are open out of the box (see `HEROES` unlock costs).
fn default_unlocked() -> u32 {
    0b000_0011
}

impl Default for SaveData {
    fn default() -> Self {
        Self {
            version: SAVE_VERSION,
            echoes: 0,
            runs: 0,
            best_room: 0,
            vitality: 0,
            damage: 0,
            dash: 0,
            fx_lite: false,
            shake: true,
            weather: true,
            fps: 60,
            window: 0,
            sound: true,
            hero: 0,
            unlocked: default_unlocked(),
            kit_shield: 0,
            kit_coins: 0,
            kit_health: 0,
            archives: 0,
            endings: 0,
            lamps: 0,
            talents: Vec::new(),
        }
    }
}

#[derive(Deserialize)]
struct LegacySave {
    version: u32,
    echoes: u32,
    runs: u32,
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
    if let Ok(mut data) = serde_json::from_str::<SaveData>(&text) {
        match data.version {
            // Current.
            3 => return data,
            // 0.8.0 wrote a version-2 save: same fields, no 天赋盘 yet, so it
            // opens with an empty board instead of being thrown away.
            2 => {
                data.version = 3;
                data.talents.clear();
                return data;
            }
            _ => {}
        }
    }
    if let Ok(old) = serde_json::from_str::<LegacySave>(&text) {
        if old.version == 1 {
            return SaveData {
                version: SAVE_VERSION,
                echoes: old.echoes,
                runs: old.runs,
                ..SaveData::default()
            };
        }
    }
    SaveData::default()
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
        assert_eq!(save.runs, 0);
        assert_eq!(save.best_room, 0);
    }

    #[test]
    fn json_round_trip_keeps_values() {
        let save = SaveData {
            version: SAVE_VERSION,
            echoes: 42,
            runs: 7,
            best_room: 3,
            vitality: 1,
            damage: 2,
            dash: 1,
            fx_lite: true,
            shake: false,
            weather: false,
            fps: 144,
            window: 1,
            sound: false,
            hero: 3,
            unlocked: 0b001_1011,
            kit_shield: 2,
            kit_coins: 1,
            kit_health: 0,
            archives: 0b010_1011,
            endings: 0b101,
            lamps: 0b0100_0011,
            talents: vec![3, 255, 0],
        };
        let text = serde_json::to_string(&save).unwrap();
        let parsed: SaveData = serde_json::from_str(&text).unwrap();
        assert_eq!(parsed, save);
    }

    #[test]
    fn saves_without_shelter_settings_keep_the_defaults() {
        let text = r#"{"version":2,"echoes":5,"runs":1,"best_room":2,"vitality":0,"damage":0,"dash":0,"fx_lite":false}"#;
        let data: SaveData = serde_json::from_str(text).unwrap();
        assert!(data.shake);
        assert!(data.weather);
        assert!(data.sound);
        assert_eq!(data.fps, 60);
        assert_eq!(data.hero, 0);
        assert_eq!(data.kit_shield + data.kit_coins + data.kit_health, 0);
    }

    #[test]
    fn version_one_save_migrates() {
        let text = r#"{"version":1,"echoes":99,"runs":4}"#;
        let old: LegacySave = serde_json::from_str(text).unwrap();
        let migrated = SaveData {
            version: SAVE_VERSION,
            echoes: old.echoes,
            runs: old.runs,
            ..SaveData::default()
        };
        assert_eq!(migrated.echoes, 99);
        assert_eq!(migrated.runs, 4);
        assert_eq!(migrated.version, SAVE_VERSION);
    }

    #[test]
    fn saves_without_fx_setting_default_to_full_effects() {
        let text = r#"{"version":2,"echoes":8,"runs":2,"best_room":1,"vitality":0,"damage":0,"dash":0}"#;
        let data: SaveData = serde_json::from_str(text).unwrap();
        assert!(!data.fx_lite);
    }

    #[test]
    fn saves_without_a_window_setting_open_windowed() {
        let text = r#"{"version":3,"echoes":0,"runs":0,"best_room":0,"vitality":0,"damage":0,"dash":0}"#;
        let data: SaveData = serde_json::from_str(text).unwrap();
        assert_eq!(data.window, 0);
    }

    #[test]
    fn unknown_version_is_not_migrated() {
        let text = r#"{"version":99,"echoes":999,"runs":999}"#;
        let old: LegacySave = serde_json::from_str(text).unwrap();
        assert_ne!(old.version, 1);
    }
}
