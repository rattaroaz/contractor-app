//! Atomic TOML settings.

use std::path::{Path, PathBuf};

use ca_files::{AtomicFileWriter, CraftAtomicWriter};
use serde::{Deserialize, Serialize};

/// Persisted UI and backup settings.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// light, dark, or system.
    pub theme: String,
    /// UI scale.
    pub ui_scale: f32,
    /// Date format.
    pub date_format: String,
    /// Currency display.
    pub currency: String,
    /// Backup schedule.
    pub backup_schedule: String,
    /// Daily retention.
    pub retain_daily: u32,
    /// Weekly retention.
    pub retain_weekly: u32,
    /// Monthly retention.
    pub retain_monthly: u32,
    /// Log level.
    pub log_level: String,
    /// Local MCP enabled.
    pub mcp_enabled: bool,
    /// Proposal expiry days.
    pub proposal_expiry_days: u32,
    /// Window width.
    pub window_width: f32,
    /// Window height.
    pub window_height: f32,
    /// Window x.
    pub window_x: f32,
    /// Window y.
    pub window_y: f32,
    /// Layout JSON.
    pub layout: String,
    /// Optional privacy-respecting update check. Off by default.
    pub update_check_enabled: bool,
    /// Optional local database and blob encryption. Off by default.
    pub encrypt_local_data: bool,
    /// Optional crash-report submission. Off by default.
    pub crash_submit_consent: bool,
    /// Audit retention in days. Archives stay on disk.
    pub audit_retain_days: u32,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: "system".into(),
            ui_scale: 1.0,
            date_format: "YYYY-MM-DD".into(),
            currency: "USD".into(),
            backup_schedule: "daily".into(),
            retain_daily: 7,
            retain_weekly: 4,
            retain_monthly: 12,
            log_level: "info".into(),
            mcp_enabled: false,
            proposal_expiry_days: 14,
            window_width: 1280.0,
            window_height: 800.0,
            window_x: 40.0,
            window_y: 40.0,
            layout: "default".into(),
            update_check_enabled: false,
            encrypt_local_data: false,
            crash_submit_consent: false,
            audit_retain_days: 365,
        }
    }
}

/// Settings file path.
pub fn settings_path(config_dir: &Path) -> PathBuf {
    config_dir.join("settings.toml")
}

/// Load settings, recovering from a backup copy or defaults.
pub fn load(config_dir: &Path) -> Settings {
    let path = settings_path(config_dir);
    if let Ok(text) = std::fs::read_to_string(&path)
        && let Ok(settings) = toml::from_str(&text)
    {
        return settings;
    }
    let backup = path.with_extension("toml.bak");
    if let Ok(text) = std::fs::read_to_string(&backup)
        && let Ok(settings) = toml::from_str(&text)
    {
        return settings;
    }
    Settings::default()
}

/// Save settings atomically and keep a backup copy.
pub fn save(config_dir: &Path, settings: &Settings) -> Result<(), String> {
    std::fs::create_dir_all(config_dir).map_err(|e| e.to_string())?;
    let path = settings_path(config_dir);
    if path.exists() {
        let _ = std::fs::copy(&path, path.with_extension("toml.bak"));
    }
    let text = toml::to_string_pretty(settings).map_err(|e| e.to_string())?;
    CraftAtomicWriter
        .write_atomic(&path, text.as_bytes())
        .map_err(|e| e.to_string())?;
    let _ = std::fs::copy(&path, path.with_extension("toml.bak"));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn p1_t8_settings_round_trip_and_corrupt_recovery() {
        let dir = tempfile::tempdir().unwrap();
        let settings = Settings {
            theme: "dark".into(),
            ..Settings::default()
        };
        save(dir.path(), &settings).unwrap();
        let loaded = load(dir.path());
        assert_eq!(loaded.theme, "dark");
        std::fs::write(settings_path(dir.path()), "not toml [[[").unwrap();
        let recovered = load(dir.path());
        assert_eq!(recovered.theme, "dark");
    }
}
