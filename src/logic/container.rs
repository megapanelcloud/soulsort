//! Which blocks and entities are containers to sort. Furnaces, brewing stands, crafters and
//! every other block with slots of their own jobs are left alone.

use serde::{Deserialize, Serialize};

/// How a container may be sorted.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind {
    /// Chests, barrels, shulker boxes: by hotkey and by itself.
    Storage,
    /// The player's ender chest: by hotkey and by itself.
    Ender,
    /// Hoppers, droppers and dispensers: only by hotkey, their slot order may run a machine.
    Machine,
}

fn plain(id: &str) -> &str {
    id.strip_prefix("minecraft:").unwrap_or(id)
}

pub fn block(id: &str) -> Option<Kind> {
    let name = plain(id);
    match name {
        "chest" | "trapped_chest" | "barrel" | "shulker_box" => Some(Kind::Storage),
        "ender_chest" => Some(Kind::Ender),
        "hopper" | "dropper" | "dispenser" => Some(Kind::Machine),
        _ if name.ends_with("_shulker_box") || name.ends_with("copper_chest") => {
            Some(Kind::Storage)
        }
        _ => None,
    }
}

pub fn entity(id: &str) -> Option<Kind> {
    let name = plain(id);
    match name {
        "chest_minecart" => Some(Kind::Storage),
        "hopper_minecart" => Some(Kind::Machine),
        _ if name.ends_with("_chest_boat") || name.ends_with("_chest_raft") => Some(Kind::Storage),
        _ => None,
    }
}

/// The entities a window without a block may show, the likeliest first: the one the player
/// clicked, then the one they sit in, whose inventory opens without a click.
pub fn candidates<T>(clicked: Option<T>, ridden: Option<T>) -> impl Iterator<Item = T> {
    clicked.into_iter().chain(ridden)
}

/// Whether a window of this type can show a container of this kind.
pub fn shown_in(menu_type: &str, kind: Kind) -> bool {
    match plain(menu_type) {
        "generic_9x3" => kind != Kind::Machine,
        "generic_9x6" | "shulker_box" => kind == Kind::Storage,
        "hopper" | "generic_3x3" => kind == Kind::Machine,
        _ => false,
    }
}

/// The offset (x, z) from one half of a double chest to the other; `None` for a single chest.
pub fn partner(chest_type: &str, facing: &str) -> Option<(i32, i32)> {
    let (x, z) = match facing {
        "north" => (0, -1),
        "south" => (0, 1),
        "west" => (-1, 0),
        "east" => (1, 0),
        _ => return None,
    };
    // Vanilla's `getConnectedDirection`: clockwise for the left half.
    match chest_type {
        "left" => Some((-z, x)),
        "right" => Some((z, -x)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_clicked_container_comes_before_the_ridden_one() {
        let order: Vec<&str> = candidates(Some("minecart"), Some("boat")).collect();
        assert_eq!(order, ["minecart", "boat"]);
        assert_eq!(candidates(None, Some("boat")).next(), Some("boat"));
    }

    #[test]
    fn only_storage_blocks_count() {
        for id in [
            "minecraft:chest",
            "minecraft:red_shulker_box",
            "minecraft:waxed_copper_chest",
        ] {
            assert_eq!(block(id), Some(Kind::Storage), "{id}");
        }
        for id in [
            "minecraft:furnace",
            "minecraft:crafter",
            "minecraft:brewing_stand",
            "stone",
        ] {
            assert_eq!(block(id), None, "{id}");
        }
        assert_eq!(block("minecraft:hopper"), Some(Kind::Machine));
        assert_eq!(entity("minecraft:oak_chest_boat"), Some(Kind::Storage));
        assert_eq!(entity("minecraft:villager"), None);
    }

    #[test]
    fn windows_must_fit_the_container() {
        assert!(shown_in("minecraft:generic_9x3", Kind::Ender));
        assert!(!shown_in("minecraft:generic_9x4", Kind::Storage));
        assert!(!shown_in("minecraft:furnace", Kind::Storage));
        assert!(shown_in("minecraft:generic_3x3", Kind::Machine));
    }

    #[test]
    fn halves_of_double_chests() {
        // A chest facing north: the left half has its partner to the east.
        assert_eq!(partner("left", "north"), Some((1, 0)));
        assert_eq!(partner("right", "north"), Some((-1, 0)));
        assert_eq!(partner("left", "east"), Some((0, 1)));
        assert_eq!(partner("single", "east"), None);
    }
}
