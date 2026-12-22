//! OS-appropriate data locations (ADR-0002).

use std::path::PathBuf;

/// Resolved application directories.
#[derive(Clone, Debug)]
pub struct AppPaths {
    /// Database and blobs.
    pub data: PathBuf,
    /// Settings TOML.
    pub config: PathBuf,
    /// Cache.
    pub cache: PathBuf,
    /// Backups.
    pub backups: PathBuf,
    /// Logs.
    pub logs: PathBuf,
}

impl AppPaths {
    /// Resolve default OS locations, or nest everything under `override_dir`.
    pub fn resolve(override_dir: Option<PathBuf>) -> Self {
        if let Some(root) = override_dir {
            return Self {
                data: root.clone(),
                config: root.join("config"),
                cache: root.join("cache"),
                backups: root.join("backups"),
                logs: root.join("logs"),
            };
        }
        let data = default_data();
        Self {
            backups: data.join("backups"),
            logs: data.join("logs"),
            cache: default_cache(),
            config: default_config(),
            data,
        }
    }

    /// SQLite file.
    pub fn db_path(&self) -> PathBuf {
        self.data.join("contractor.sqlite")
    }

    /// Create every directory.
    pub fn ensure(&self) -> std::io::Result<()> {
        for dir in [&self.data, &self.config, &self.cache, &self.backups, &self.logs] {
            std::fs::create_dir_all(dir)?;
        }
        Ok(())
    }
}

fn home() -> PathBuf {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
}

fn default_data() -> PathBuf {
    if cfg!(target_os = "macos") {
        home().join("Library/Application Support/contractor-app")
    } else if cfg!(target_os = "windows") {
        std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(home)
            .join("contractor-app")
    } else {
        std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| home().join(".local/share"))
            .join("contractor-app")
    }
}

fn default_config() -> PathBuf {
    if cfg!(target_os = "macos") {
        home().join("Library/Application Support/contractor-app")
    } else if cfg!(target_os = "windows") {
        default_data()
    } else {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| home().join(".config"))
            .join("contractor-app")
    }
}

fn default_cache() -> PathBuf {
    if cfg!(target_os = "macos") {
        home().join("Library/Caches/contractor-app")
    } else if cfg!(target_os = "windows") {
        std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(home)
            .join("contractor-app/cache")
    } else {
        std::env::var_os("XDG_CACHE_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| home().join(".cache"))
            .join("contractor-app")
    }
}
