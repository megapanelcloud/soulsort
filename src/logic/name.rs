//! The name an item sorts by: colours and wood types move behind the name, so that all wool or
//! all logs stay together. The rules follow `ChestSortOrganizer` of `ChestSort`.

/// Dye colours in the order they sort in.
const COLORS: [&str; 16] = [
    "white",
    "light_gray",
    "gray",
    "black",
    "brown",
    "red",
    "orange",
    "yellow",
    "lime",
    "green",
    "cyan",
    "light_blue",
    "blue",
    "magenta",
    "purple",
    "pink",
];

/// Wood types; `dark_oak` and `pale_oak` come before `oak`.
const WOODS: [&str; 12] = [
    "acacia", "bamboo", "birch", "cherry", "crimson", "dark_oak", "jungle", "mangrove", "pale_oak",
    "oak", "spruce", "warped",
];

/// Armour, head to feet.
const ARMOR: [&str; 4] = ["helmet", "chestplate", "leggings", "boots"];

/// The name an item sorts by and its colour or wood type (empty without one).
pub fn sortable(id: &str) -> (String, String) {
    let mut name = id.strip_prefix("minecraft:").unwrap_or(id).to_owned();
    let mut shade = String::new();
    for (order, color) in COLORS.iter().enumerate() {
        if let Some(rest) = name.strip_prefix(color).and_then(|r| r.strip_prefix('_')) {
            name = rest.to_owned();
            shade = format!("{:02}_{color}", order + 1);
            break;
        }
    }
    if let Some((rest, wood)) = without_wood(&name) {
        name = rest;
        shade = wood.to_owned();
    }
    (reorder(name), shade)
}

/// `oak_stairs` is `stairs` of oak, `stripped_oak_log` a `log_stripped` of oak.
fn without_wood(name: &str) -> Option<(String, &'static str)> {
    for wood in WOODS {
        if let Some(rest) = name
            .strip_prefix("stripped_")
            .and_then(|r| r.strip_prefix(wood))
        {
            let rest = match rest {
                "_log" | "_stem" => "log_stripped",
                "_wood" | "_hyphae" => "log_wood_stripped",
                _ => continue,
            };
            return Some((rest.to_owned(), wood));
        }
        if let Some(rest) = name.strip_prefix(wood).and_then(|r| r.strip_prefix('_')) {
            let rest = match rest {
                "wood" | "hyphae" => "log_wood",
                // Plain logs sort before the stripped ones.
                "log" | "stem" => "log_a",
                other => other,
            };
            return Some((rest.to_owned(), wood));
        }
    }
    None
}

/// Puts the part that groups items in front.
fn reorder(name: String) -> String {
    if let Some(animal) = name.strip_suffix("_egg") {
        return format!("egg_{animal}");
    }
    if let Some(stone) = name.strip_prefix("polished_") {
        return format!("{stone}_polished");
    }
    match name.as_str() {
        "wet_sponge" => return "sponge_wet".to_owned(),
        "carved_pumpkin" => return "pumpkin_carved".to_owned(),
        _ => {}
    }
    if let Some(material) = name.strip_suffix("_horse_armor") {
        return format!("horse_armor_{material}");
    }
    for (order, piece) in ARMOR.iter().enumerate() {
        if let Some(material) = name.strip_suffix(piece) {
            return format!("{material}{}_{piece}", order + 1);
        }
    }
    name
}

/// Better materials first; `{tier}` of the sorting method.
pub fn tier(id: &str) -> &'static str {
    let name = id.strip_prefix("minecraft:").unwrap_or(id);
    let tiers = [
        ("netherite", "10"),
        ("diamond", "20"),
        ("gold", "30"),
        ("iron", "40"),
        ("copper", "45"),
        ("stone", "50"),
        ("wood", "60"),
    ];
    tiers
        .iter()
        .find(|(material, _)| name.contains(material))
        .map_or("99", |(_, order)| order)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(id: &str) -> (String, String) {
        sortable(id)
    }

    #[test]
    fn colours_and_woods_move_behind_the_name() {
        assert_eq!(of("minecraft:red_wool"), ("wool".into(), "06_red".into()));
        assert_eq!(of("minecraft:light_blue_wool").1, "12_light_blue");
        assert_eq!(
            of("minecraft:dark_oak_stairs"),
            ("stairs".into(), "dark_oak".into())
        );
        assert_eq!(of("minecraft:oak_log"), ("log_a".into(), "oak".into()));
        assert_eq!(of("minecraft:stripped_birch_log").0, "log_stripped");
        assert_eq!(
            of("minecraft:stripped_warped_hyphae").0,
            "log_wood_stripped"
        );
    }

    #[test]
    fn words_that_only_start_like_a_colour_stay() {
        assert_eq!(of("minecraft:redstone"), ("redstone".into(), String::new()));
        assert_eq!(of("minecraft:greenstone").1, "");
    }

    #[test]
    fn groups_come_in_front() {
        assert_eq!(of("minecraft:cow_spawn_egg").0, "egg_cow_spawn");
        assert_eq!(of("minecraft:polished_andesite").0, "andesite_polished");
        assert_eq!(of("minecraft:iron_horse_armor").0, "horse_armor_iron");
    }

    #[test]
    fn armour_is_ordered_head_to_feet() {
        let names: Vec<String> = ["boots", "helmet", "leggings", "chestplate"]
            .iter()
            .map(|p| of(&format!("minecraft:iron_{p}")).0)
            .collect();
        let mut sorted = names.clone();
        sorted.sort();
        assert_eq!(
            sorted,
            [
                "iron_1_helmet",
                "iron_2_chestplate",
                "iron_3_leggings",
                "iron_4_boots"
            ]
        );
    }

    #[test]
    fn better_tiers_come_first() {
        assert!(tier("minecraft:diamond_sword") < tier("minecraft:iron_sword"));
        assert_eq!(tier("minecraft:apple"), "99");
    }
}
