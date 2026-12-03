use serde::{Deserialize, Serialize};
use std::fs::{self, create_dir_all, File};
use std::io::{BufReader, BufWriter, Write};
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    pub default_quality: String,
    pub hardware_decoding: bool,
    /// Use the integrated player for explicit Shorts queues on supported builds.
    pub shorts_in_app: bool,
    /// Risky native Wayland interop; intentionally opt-in, even on new installs.
    pub shorts_native_wayland: bool,
    /// Experimental: allow external MPV to continue after closing Rusty.
    pub standalone_mpv: bool,
    pub external_player: String,
    pub save_history: bool,
    pub color_scheme: String,
    pub accent_color: String,
    /// User-added home topic chips; each string is also its YouTube search phrase.
    pub custom_home_categories: Vec<String>,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            default_quality: "360p".to_string(),
            hardware_decoding: true,
            shorts_in_app: true,
            shorts_native_wayland: false,
            standalone_mpv: false,
            external_player: "mpv".to_string(),
            save_history: true,
            color_scheme: "dark".to_string(),
            accent_color: "terracotta".to_string(),
            custom_home_categories: Vec::new(),
        }
    }
}

pub struct SettingsStore {
    path: PathBuf,
}

impl SettingsStore {
    pub fn new() -> Self {
        let config_dir = glib::user_config_dir().join("youtube-rusty");
        let _ = create_dir_all(&config_dir);
        Self::with_path(config_dir.join("settings.json"))
    }

    pub fn with_path(path: PathBuf) -> Self {
        if let Some(parent) = path.parent() {
            let _ = create_dir_all(parent);
        }
        Self { path }
    }

    pub fn load(&self) -> AppSettings {
        if !self.path.exists() {
            return AppSettings::default();
        }
        if let Ok(file) = File::open(&self.path) {
            let reader = BufReader::new(file);
            if let Ok(settings) = serde_json::from_reader(reader) {
                return settings;
            }
        }
        AppSettings::default()
    }

    pub fn save(&self, settings: &AppSettings) {
        if let Some(parent) = self.path.parent() {
            let _ = create_dir_all(parent);
        }
        let tmp_path = self.path.with_extension("json.tmp");
        if let Ok(file) = File::create(&tmp_path) {
            let mut writer = BufWriter::new(file);
            if serde_json::to_writer_pretty(&mut writer, settings).is_ok()
                && writer.flush().is_ok()
            {
                let _ = fs::rename(&tmp_path, &self.path);
                return;
            }
        }
        let _ = fs::remove_file(&tmp_path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_settings_roundtrip() {
        let path = std::env::temp_dir().join("yr_settings_test.json");
        let _ = fs::remove_file(&path);
        let store = SettingsStore::with_path(path.clone());

        let mut s = store.load();
        assert_eq!(s.default_quality, "360p");
        assert_eq!(s.accent_color, "terracotta");
        assert!(!s.standalone_mpv);
        assert!(s.shorts_in_app);
        assert!(!s.shorts_native_wayland);

        s.standalone_mpv = true;
        s.shorts_in_app = false;
        s.shorts_native_wayland = true;
        s.default_quality = "720p".to_string();
        s.accent_color = "forest".to_string();
        s.custom_home_categories = vec!["Science".to_string(), "Woodworking".to_string()];
        store.save(&s);

        let loaded = store.load();
        assert_eq!(loaded.default_quality, "720p");
        assert!(loaded.standalone_mpv);
        assert!(!loaded.shorts_in_app);
        assert!(loaded.shorts_native_wayland);
        assert_eq!(loaded.accent_color, "forest");
        assert_eq!(
            loaded.custom_home_categories,
            vec!["Science".to_string(), "Woodworking".to_string()]
        );
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn older_settings_without_custom_categories_still_load() {
        let path = std::env::temp_dir().join("yr_settings_old_schema_test.json");
        let _ = fs::remove_file(&path);
        fs::write(
            &path,
            r#"{
                "default_quality":"720p",
                "hardware_decoding":true,
                "external_player":"mpv",
                "save_history":true,
                "color_scheme":"dark",
                "accent_color":"terracotta"
            }"#,
        )
        .expect("write legacy settings fixture");

        let loaded = SettingsStore::with_path(path.clone()).load();
        assert_eq!(loaded.default_quality, "720p");
        assert!(loaded.custom_home_categories.is_empty());
        assert!(!loaded.standalone_mpv);
        assert!(loaded.shorts_in_app, "older installations default to in-window Shorts");
        assert!(!loaded.shorts_native_wayland, "native graphics remains opt-in");
        assert_eq!(loaded.external_player, "mpv");
        assert!(loaded.hardware_decoding && loaded.save_history);
        let _ = fs::remove_file(&path);
    }
}
