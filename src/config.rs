//! The settings of `config.toml`.

use serde::Deserialize;

use crate::logic::keep::Keep;
use crate::logic::key::{self, Part};

/// The `config.toml` a new server gets.
pub const DEFAULTS: &str = include_str!("../config.toml");

/// When a container is sorted by itself.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum When {
    #[default]
    Close,
    Open,
    Both,
}

impl When {
    pub fn on_open(self) -> bool {
        self != When::Close
    }

    pub fn on_close(self) -> bool {
        self != When::Open
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct Automatic {
    pub containers: bool,
    pub inventory: bool,
    pub containers_by_default: bool,
    pub inventory_by_default: bool,
    pub when: When,
    pub hint: bool,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct Hotkeys {
    pub enabled: bool,
    pub cooldown: u64,
    pub middle_click: bool,
    pub shift_click: bool,
    pub double_click: bool,
    pub shift_right_click: bool,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct Transfer {
    pub enabled: bool,
    pub fill_by_default: bool,
    pub empty_by_default: bool,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct LeftClick {
    pub enabled: bool,
    pub on_by_default: bool,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct Sorting {
    pub method: String,
    pub disabled_worlds: Vec<String>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct Feedback {
    pub action_bar: bool,
    pub sound: bool,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct Settings {
    pub automatic: Automatic,
    pub hotkeys: Hotkeys,
    pub transfer: Transfer,
    pub left_click: LeftClick,
    pub sorting: Sorting,
    pub keep: Keep,
    pub feedback: Feedback,
    /// The parts of `sorting.method`.
    #[serde(skip)]
    pub method: Vec<Part>,
}

impl Default for Automatic {
    fn default() -> Self {
        Automatic {
            containers: true,
            inventory: true,
            containers_by_default: false,
            inventory_by_default: false,
            when: When::Close,
            hint: true,
        }
    }
}

impl Default for Hotkeys {
    fn default() -> Self {
        Hotkeys {
            enabled: true,
            cooldown: 200,
            middle_click: true,
            shift_click: true,
            double_click: true,
            shift_right_click: true,
        }
    }
}

impl Default for Transfer {
    fn default() -> Self {
        Transfer {
            enabled: true,
            fill_by_default: false,
            empty_by_default: false,
        }
    }
}

impl Default for LeftClick {
    fn default() -> Self {
        LeftClick {
            enabled: true,
            on_by_default: false,
        }
    }
}

impl Default for Sorting {
    fn default() -> Self {
        Sorting {
            method: "category,itemsFirst,name,color,customName".to_owned(),
            disabled_worlds: Vec::new(),
        }
    }
}

impl Default for Feedback {
    fn default() -> Self {
        Feedback {
            action_bar: true,
            sound: true,
        }
    }
}

impl Settings {
    pub fn parse(text: &str) -> Result<Settings, String> {
        let mut settings: Settings = toml::from_str(text).map_err(|e| e.to_string())?;
        settings.method = key::parse_method(&settings.sorting.method)?;
        Ok(settings)
    }

    /// The settings used when `config.toml` cannot be read.
    pub fn fallback() -> Settings {
        Settings::parse(DEFAULTS).unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shipped_config_is_the_default() {
        let shipped = Settings::parse(DEFAULTS).unwrap();
        let built_in = Settings::parse("").unwrap();
        assert_eq!(format!("{shipped:?}"), format!("{built_in:?}"));
    }

    #[test]
    fn a_wrong_value_is_told() {
        assert!(Settings::parse("[automatic]\nwhen = \"never\"").is_err());
        assert!(Settings::parse("[sorting]\nmethod = \"size\"").is_err());
    }
}
