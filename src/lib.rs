//! SoulSort: sorts chests, barrels, shulker boxes and inventories.
//!
//! A native Soulshale port of the Bukkit plugin `ChestSort` by mfnalex (JEFF Media GbR), under
//! the GPL-3.0; see `NOTICE`.

use std::path::Path;
use std::sync::Arc;

use soulshale_plugin::{Concurrent, ConcurrentPlugin, Ctx, Error, Load, Result, data_dir};

use crate::config::Settings;
use crate::messages::Texts;
use crate::state::{Loaded, State};

pub mod access;
pub mod actions;
pub mod commands;
pub mod config;
pub mod events;
pub mod handover;
pub mod holder;
pub mod logic;
pub mod menus;
pub mod messages;
pub mod permissions;
pub mod placeholders;
pub mod sorting;
pub mod state;
pub mod storage;
pub mod target;

/// The plugin.
#[derive(Debug)]
pub struct SoulSort(pub(crate) Arc<State>);

fn read_settings(data: &Path) -> std::result::Result<Settings, String> {
    let text = std::fs::read_to_string(data.join("config.toml")).map_err(|e| e.to_string())?;
    Settings::parse(&text)
}

/// Everything read from the plugin's folder, or why it cannot be.
fn read_folder(data: &Path) -> std::result::Result<Loaded, String> {
    Ok(Loaded {
        settings: read_settings(data)?,
        categories: storage::categories(data).map_err(|e| format!("categories: {e}"))?,
        texts: Texts::load(data),
    })
}

/// What to start with: a broken file means the defaults until `/sort reload`.
fn start(data: &Path) -> Loaded {
    read_folder(data).unwrap_or_else(|why| {
        soulshale_plugin::error!("{why}; the default settings are used until /sort reload");
        Loaded {
            settings: Settings::fallback(),
            categories: storage::categories(data).unwrap_or_default(),
            texts: Texts::load(data),
        }
    })
}

impl ConcurrentPlugin for SoulSort {
    fn load(load: &mut Load<Self, Concurrent>) -> Result<Self> {
        if let Err(e) = load.config(config::DEFAULTS) {
            soulshale_plugin::error!("config.toml cannot be written: {e}");
        }
        let data = data_dir().map_err(|e| Error::msg(format!("no plugin folder: {e}")))?;
        let lock_check = load.event_kind("lockblock:check")?;
        let loaded = start(&data);
        let state = Arc::new(State::new(data, loaded, lock_check));
        permissions::register(load)?;
        events::register(load)?;
        commands::register(load)?;
        placeholders::register(&state)?;
        Ok(SoulSort(state))
    }

    fn disable(&self, ctx: &Ctx<'_>) -> Result<()> {
        // Nobody would guard the menu's icons any more: they would become real items.
        menus::close_all(&self.0, ctx);
        Ok(())
    }

    fn save_state(&self) -> Vec<u8> {
        self.0.save()
    }

    fn restore_state(&self, state: &[u8]) {
        self.0.restore(state);
    }
}

soulshale_plugin::export_plugin!(concurrent SoulSort);
