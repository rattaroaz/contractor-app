//! Shell adapter traits. egui types stay out of the signatures.

/// Light, dark, or follow the OS.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThemeMode {
    /// Light.
    Light,
    /// Dark.
    Dark,
    /// Follow the operating system.
    System,
}

/// Window shell.
pub trait AppShell {
    /// Window title.
    fn title(&self) -> &str;
    /// Current theme.
    fn theme(&self) -> ThemeMode;
}

/// Non-blocking file dialogs.
pub trait Dialogs {
    /// Ask for an existing file path.
    fn open_file(&self, title: &str) -> Option<String>;
    /// Ask for a save path.
    fn save_file(&self, title: &str) -> Option<String>;
}

/// Settings persistence.
pub trait SettingsStore {
    /// Load a key.
    fn get(&self, key: &str) -> Option<String>;
    /// Save a key atomically.
    fn set(&mut self, key: &str, value: &str) -> Result<(), crate::UiError>;
}

/// Optional automation bridge for development builds.
pub trait AutomationBridge {
    /// True when automation is compiled in and enabled.
    fn enabled(&self) -> bool;
}
