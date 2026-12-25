//! What SoulSort keeps: the category files and the reset counter in its folder, and every
//! player's settings in the player's own data.

use std::fs;
use std::io;
use std::path::Path;

use soulshale_plugin::{Ctx, DataHolder as _, Result, Uuid};

use crate::logic::category::Category;
use crate::logic::prefs::Prefs;

/// The category files a new server gets.
const DEFAULT_CATEGORIES: [(&str, &str); 12] = [
    ("900-weapons", include_str!("../categories/900-weapons.txt")),
    (
        "905-common-tools",
        include_str!("../categories/905-common-tools.txt"),
    ),
    (
        "907-other-tools",
        include_str!("../categories/907-other-tools.txt"),
    ),
    ("909-food", include_str!("../categories/909-food.txt")),
    (
        "910-valuables",
        include_str!("../categories/910-valuables.txt"),
    ),
    (
        "920-armor-and-arrows",
        include_str!("../categories/920-armor-and-arrows.txt"),
    ),
    ("930-brewing", include_str!("../categories/930-brewing.txt")),
    (
        "950-redstone",
        include_str!("../categories/950-redstone.txt"),
    ),
    ("960-wood", include_str!("../categories/960-wood.txt")),
    ("970-stone", include_str!("../categories/970-stone.txt")),
    ("980-plants", include_str!("../categories/980-plants.txt")),
    ("981-corals", include_str!("../categories/981-corals.txt")),
];

/// The player data key of the settings.
const PREFS: &str = "settings";

/// The categories of the folder `categories`, in the order of their file names. A server that
/// has no such folder gets the default files.
pub fn categories(data: &Path) -> io::Result<Vec<Category>> {
    let folder = data.join("categories");
    if !folder.exists() {
        fs::create_dir_all(&folder)?;
        for (name, text) in DEFAULT_CATEGORIES {
            fs::write(folder.join(format!("{name}.txt")), text)?;
        }
    }
    let mut found = Vec::new();
    for entry in fs::read_dir(&folder)? {
        let path = entry?.path();
        let text_file = path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("txt"));
        if let Some(name) = path.file_stem().and_then(|n| n.to_str())
            && text_file
        {
            found.push(Category::parse(name, &fs::read_to_string(&path)?));
        }
    }
    found.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(found)
}

/// How often everybody's settings were reset.
pub fn generation(data: &Path) -> u32 {
    fs::read_to_string(data.join("generation"))
        .ok()
        .and_then(|text| text.trim().parse().ok())
        .unwrap_or(0)
}

pub fn write_generation(data: &Path, generation: u32) -> io::Result<()> {
    // Beside it and renamed: a half written counter would bring old settings back.
    let next = data.join("generation.new");
    fs::write(&next, generation.to_string())?;
    fs::rename(next, data.join("generation"))
}

/// The settings a player has stored, unless they are from before a reset. Call with the context
/// of the player's world.
pub fn read_prefs(ctx: &Ctx<'_>, player: Uuid, generation: u32) -> Result<Option<Prefs>> {
    let text = ctx.entity(player).get_data::<String>(PREFS)?;
    Ok(text.and_then(|t| Prefs::decode(&t, generation)))
}

pub fn write_prefs(ctx: &Ctx<'_>, player: Uuid, prefs: Prefs, generation: u32) -> Result<()> {
    ctx.entity(player).put_data(PREFS, prefs.encode(generation))
}

pub fn remove_prefs(ctx: &Ctx<'_>, player: Uuid) -> Result<()> {
    ctx.entity(player).remove_data(PREFS)
}
