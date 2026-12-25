//! What a development reload hands to the next build: without it players read English until
//! their client says its language again, and an open container ignores clicks.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use soulshale_plugin::Uuid;
use soulshale_plugin::abi::{BlockPos, WorldHandle};

use crate::holder::Place;
use crate::logic::container::Kind;
use crate::messages::Language;
use crate::state::Window;
use crate::target::Target;

/// A [`Place`] a window can show.
#[derive(Serialize, Deserialize)]
enum SavedPlace {
    Block(u32, u32, i32, i32, i32),
    Entity(u128),
    Ender(u128),
}

#[derive(Serialize, Deserialize)]
struct SavedWindow {
    player: u128,
    container: u32,
    menu_type: String,
    target: Option<(SavedPlace, Kind)>,
}

#[derive(Default, Serialize, Deserialize)]
struct Saved {
    languages: Vec<(u128, Language)>,
    windows: Vec<SavedWindow>,
}

fn save_place(place: Place) -> Option<SavedPlace> {
    Some(match place {
        Place::Block { world, pos } => {
            SavedPlace::Block(world.index, world.generation, pos.x, pos.y, pos.z)
        }
        Place::Entity(entity) => SavedPlace::Entity(entity.to_u128()),
        Place::Ender(player) => SavedPlace::Ender(player.to_u128()),
        Place::Player { .. } => return None,
    })
}

fn load_place(place: &SavedPlace) -> Place {
    match *place {
        SavedPlace::Block(index, generation, x, y, z) => Place::Block {
            world: WorldHandle { index, generation },
            pos: BlockPos { x, y, z },
        },
        SavedPlace::Entity(entity) => Place::Entity(Uuid::from_u128(entity)),
        SavedPlace::Ender(player) => Place::Ender(Uuid::from_u128(player)),
    }
}

pub fn encode(languages: &HashMap<u128, Language>, windows: &HashMap<u128, Window>) -> Vec<u8> {
    let saved = Saved {
        languages: languages.iter().map(|(p, l)| (*p, *l)).collect(),
        windows: windows
            .iter()
            .map(|(player, window)| SavedWindow {
                player: *player,
                container: window.container,
                menu_type: window.menu_type.clone(),
                target: window
                    .target
                    .and_then(|t| save_place(t.place).map(|p| (p, t.kind))),
            })
            .collect(),
    };
    serde_json::to_vec(&saved).unwrap_or_default()
}

/// The languages and windows; empty for bytes of another layout.
pub fn decode(bytes: &[u8]) -> (HashMap<u128, Language>, HashMap<u128, Window>) {
    let saved: Saved = serde_json::from_slice(bytes).unwrap_or_default();
    let windows = saved.windows.into_iter().map(|w| {
        let target = w.target.map(|(place, kind)| Target {
            place: load_place(&place),
            kind,
        });
        let window = Window {
            container: w.container,
            menu_type: w.menu_type,
            target,
        };
        (w.player, window)
    });
    (saved.languages.into_iter().collect(), windows.collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn languages_and_open_containers_survive_a_reload() {
        let chest = Target {
            place: Place::Block {
                world: WorldHandle {
                    index: 2,
                    generation: 7,
                },
                pos: BlockPos { x: -1, y: 64, z: 3 },
            },
            kind: Kind::Storage,
        };
        let window = Window {
            container: 4,
            menu_type: "minecraft:generic_9x3".to_owned(),
            target: Some(chest),
        };
        let languages = HashMap::from([(u128::MAX, Language::German)]);
        let windows = HashMap::from([(u128::MAX, window)]);
        let (read_languages, read_windows) = decode(&encode(&languages, &windows));
        assert_eq!(read_languages, languages);
        assert_eq!(format!("{read_windows:?}"), format!("{windows:?}"));
    }

    #[test]
    fn foreign_bytes_give_nothing() {
        let (languages, windows) = decode(b"other");
        assert!(languages.is_empty() && windows.is_empty());
    }
}
