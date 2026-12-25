//! The permission nodes, and what a player may turn on.

use soulshale_plugin::{Concurrent, Load, PermissionDefault, Player, Result, Uuid};

use crate::SoulSort;
use crate::config::Settings;
use crate::logic::prefs::Feature;

pub const USE: &str = "soulsort.use";
pub const INVENTORY: &str = "soulsort.use.inventory";
pub const AUTOMATIC: &str = "soulsort.automatic";
pub const RELOAD: &str = "soulsort.reload";
pub const ADMIN: &str = "soulsort.admin";

/// The node of a hotkey or transfer feature; the names are those of `ChestSort`.
fn hotkey(feature: Feature) -> Option<&'static str> {
    Some(match feature {
        Feature::Chests | Feature::Inventory => return None,
        Feature::MiddleClick => "soulsort.hotkey.middleclick",
        Feature::ShiftClick => "soulsort.hotkey.shiftclick",
        Feature::DoubleClick => "soulsort.hotkey.doubleclick",
        Feature::ShiftRightClick => "soulsort.hotkey.shiftrightclick",
        Feature::Fill => "soulsort.hotkey.leftclick",
        Feature::Empty => "soulsort.hotkey.rightclick",
        Feature::LeftClick => "soulsort.hotkey.outside",
    })
}

pub fn register(load: &mut Load<SoulSort, Concurrent>) -> Result<()> {
    for node in [USE, INVENTORY, AUTOMATIC] {
        load.permission(node, PermissionDefault::True)?;
    }
    for node in crate::logic::prefs::FEATURES.into_iter().filter_map(hotkey) {
        load.permission(node, PermissionDefault::True)?;
    }
    load.permission(RELOAD, PermissionDefault::Op)?;
    load.permission(ADMIN, PermissionDefault::Op)
}

pub fn has(player: Uuid, node: &str) -> bool {
    Player::new(player).has_permission(node).unwrap_or(false)
}

/// Whether the config turns a feature on at all.
fn offered(settings: &Settings, feature: Feature) -> bool {
    match feature {
        Feature::Chests => settings.automatic.containers,
        Feature::Inventory => settings.automatic.inventory,
        Feature::Fill | Feature::Empty => settings.transfer.enabled,
        Feature::LeftClick => settings.left_click.enabled,
        _ => settings.hotkeys.enabled,
    }
}

/// Whether this player may have the feature.
pub fn allowed(settings: &Settings, player: Uuid, feature: Feature) -> bool {
    if !offered(settings, feature) {
        return false;
    }
    match feature {
        Feature::Chests => has(player, USE) && has(player, AUTOMATIC),
        Feature::Inventory => has(player, INVENTORY) && has(player, AUTOMATIC),
        Feature::Fill | Feature::Empty | Feature::LeftClick => {
            has(player, USE) && hotkey(feature).is_some_and(|node| has(player, node))
        }
        _ => {
            (has(player, USE) || has(player, INVENTORY))
                && hotkey(feature).is_some_and(|node| has(player, node))
        }
    }
}
