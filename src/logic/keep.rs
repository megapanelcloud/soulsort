//! Which stacks stay where they are in a player's inventory: other plugins hold items there, a
//! menu compass for example, and writing slots directly asks none of them.

use serde::Deserialize;

/// The `[keep]` settings.
#[derive(Clone, Debug, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct Keep {
    /// Items another plugin marked with its own data stay.
    pub plugin_items: bool,
    /// Plugins whose marked items are ordinary items, named as in their data keys.
    pub movable_plugins: Vec<String>,
    /// Item types that always stay.
    pub items: Vec<String>,
}

impl Default for Keep {
    fn default() -> Self {
        // `talismans` and `ecoitems` mark older items of those plugins, which hold none in place.
        let movable = [
            "soulcrates",
            "souleco",
            "soulharvest",
            "soulsilk",
            "talismans",
            "ecoitems",
        ];
        Keep {
            plugin_items: true,
            movable_plugins: movable.map(String::from).to_vec(),
            items: Vec::new(),
        }
    }
}

impl Keep {
    /// Whether an item of type `id` stays, `keys` being the plugin data it carries
    /// (`plugin:name`).
    pub fn holds(&self, id: &str, keys: &[String]) -> bool {
        let named = self
            .items
            .iter()
            .any(|item| item == id || id.strip_prefix("minecraft:") == Some(item));
        let marked = || {
            keys.iter().any(|key| {
                let plugin = key
                    .split_once(':')
                    .map_or(key.as_str(), |(plugin, _)| plugin);
                !self.movable_plugins.iter().any(|movable| movable == plugin)
            })
        };
        named || self.plugin_items && marked()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(list: &[&str]) -> Vec<String> {
        list.iter().map(ToString::to_string).collect()
    }

    #[test]
    fn marked_items_stay_unless_their_plugin_is_listed() {
        let keep = Keep::default();
        assert!(keep.holds("minecraft:compass", &keys(&["hub:selector"])));
        assert!(!keep.holds("minecraft:compass", &[]));
        let crate_key = keys(&["soulcrates:key", "soulcrates:seal"]);
        assert!(!keep.holds("minecraft:tripwire_hook", &crate_key));
        assert!(keep.holds("minecraft:stick", &keys(&["soulcrates:key", "hub:bound"])));
        let off = Keep {
            plugin_items: false,
            ..keep
        };
        assert!(!off.holds("minecraft:compass", &keys(&["hub:selector"])));
    }

    #[test]
    fn old_talismans_and_ecoitems_move() {
        let keep = Keep::default();
        for key in ["talismans:talisman", "ecoitems:item"] {
            assert!(!keep.holds("minecraft:player_head", &keys(&[key])), "{key}");
        }
    }

    #[test]
    fn listed_item_types_always_stay() {
        let keep = Keep {
            items: keys(&["compass", "minecraft:clock"]),
            ..Keep::default()
        };
        assert!(keep.holds("minecraft:compass", &[]));
        assert!(keep.holds("minecraft:clock", &[]));
        assert!(!keep.holds("minecraft:recovery_compass", &[]));
    }
}
