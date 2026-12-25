//! What decides the order of two items: the parts named by `[sorting] method`.

use super::category::{self, Category};
use super::name;

/// A part of the sorting method.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Category,
    KeepCategoryOrder,
    ItemsFirst,
    BlocksFirst,
    Tier,
    Name,
    Color,
    CustomName,
    Lore,
}

const PARTS: [(&str, Part); 9] = [
    ("category", Part::Category),
    ("keepCategoryOrder", Part::KeepCategoryOrder),
    ("itemsFirst", Part::ItemsFirst),
    ("blocksFirst", Part::BlocksFirst),
    ("tier", Part::Tier),
    ("name", Part::Name),
    ("color", Part::Color),
    ("customName", Part::CustomName),
    ("lore", Part::Lore),
];

/// The parts of a method such as `category,name` (braces as in `ChestSort` are fine too).
pub fn parse_method(method: &str) -> Result<Vec<Part>, String> {
    method
        .split(',')
        .map(|word| word.trim().trim_matches(['{', '}']))
        .filter(|word| !word.is_empty())
        .map(|word| {
            PARTS
                .iter()
                .find(|(name, _)| name.eq_ignore_ascii_case(word))
                .map(|(_, part)| *part)
                .ok_or_else(|| format!("unknown part '{word}' of the sorting method"))
        })
        .collect()
}

/// What an item is, as far as the order cares.
#[derive(Clone, Debug, Default)]
pub struct Facts {
    pub id: String,
    pub block: bool,
    pub custom_name: String,
    pub lore: String,
    /// Enchantments and stored enchantments with their levels.
    pub enchantments: Vec<(String, u32)>,
    pub potion: String,
}

/// Stronger enchanted items come first, then by the names of the enchantments.
fn enchanted(list: &[(String, u32)]) -> String {
    let strength: u32 = list.iter().map(|(_, level)| level).sum();
    let mut out = format!("{:010}", u32::MAX - strength);
    for (name, level) in list {
        out.push_str(&format!(",{name},{:010}", u32::MAX - level));
    }
    out
}

/// The sort key of an item; keys compare part by part.
pub fn key(method: &[Part], categories: &[Category], facts: &Facts) -> Vec<String> {
    let (name, color) = name::sortable(&facts.id);
    let found = category::find(categories, &facts.id);
    method
        .iter()
        .map(|part| match part {
            Part::Category => found.category.clone(),
            Part::KeepCategoryOrder => found.line.clone(),
            Part::ItemsFirst => u8::from(facts.block).to_string(),
            Part::BlocksFirst => u8::from(!facts.block).to_string(),
            Part::Tier => name::tier(&facts.id).to_owned(),
            Part::Name => format!("{name},{},{}", enchanted(&facts.enchantments), facts.potion),
            Part::Color => color.clone(),
            Part::CustomName => facts.custom_name.to_lowercase(),
            Part::Lore => facts.lore.to_lowercase(),
        })
        .collect()
}

/// The place of every key in the sorted order. Only keys that are equal are ordered by `tie`,
/// which is asked for them alone, as it is costly.
pub fn ranks<K: Ord, T: Ord, E>(
    keys: &[K],
    mut tie: impl FnMut(usize) -> Result<T, E>,
) -> Result<Vec<usize>, E> {
    let mut order: Vec<(&K, usize)> = keys.iter().zip(0..).collect();
    order.sort();
    let mut ranks = vec![0; keys.len()];
    let mut place = 0;
    for run in order.chunk_by(|a, b| a.0 == b.0) {
        let mut tied = Vec::with_capacity(run.len());
        for &(_, index) in run {
            let by = if run.len() > 1 {
                Some(tie(index)?)
            } else {
                None
            };
            tied.push((by, index));
        }
        tied.sort();
        for (_, index) in tied {
            if let Some(rank) = ranks.get_mut(index) {
                *rank = place;
            }
            place += 1;
        }
    }
    Ok(ranks)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn facts(id: &str) -> Facts {
        Facts {
            id: format!("minecraft:{id}"),
            ..Facts::default()
        }
    }

    fn sorted(method: &str, categories: &[Category], mut items: Vec<Facts>) -> Vec<String> {
        let method = parse_method(method).unwrap();
        items.sort_by_cached_key(|f| key(&method, categories, f));
        items
            .iter()
            .map(|f| f.id.replace("minecraft:", ""))
            .collect()
    }

    #[test]
    fn categories_then_items_before_blocks_then_names() {
        let categories = [Category::parse("900-tools", "*_pickaxe")];
        let mut stone = facts("stone");
        stone.block = true;
        let items = vec![stone, facts("stick"), facts("iron_pickaxe"), facts("apple")];
        assert_eq!(
            sorted("{category},{itemsFirst},{name}", &categories, items),
            ["iron_pickaxe", "apple", "stick", "stone"]
        );
    }

    #[test]
    fn stronger_enchantments_come_first() {
        let mut weak = facts("iron_sword");
        weak.custom_name = "weak".into();
        weak.enchantments = vec![("sharpness".into(), 1)];
        let mut strong = facts("iron_sword");
        strong.custom_name = "strong".into();
        strong.enchantments = vec![("sharpness".into(), 5)];
        let mut plain = facts("iron_sword");
        plain.custom_name = "plain".into();
        let method = parse_method("name").unwrap();
        let of = |f: &Facts| key(&method, &[], f);
        assert!(of(&strong) < of(&weak) && of(&weak) < of(&plain));
    }

    #[test]
    fn whole_data_is_only_asked_for_equal_keys() {
        let mut asked = Vec::new();
        let ranks = ranks(&["b", "a", "c", "a"], |index| {
            asked.push(index);
            Ok::<_, ()>(10 - index)
        });
        assert_eq!(ranks, Ok(vec![2, 1, 3, 0]));
        assert_eq!(asked, [1, 3]);
    }

    #[test]
    fn unknown_parts_are_refused() {
        assert!(parse_method("name,size").is_err());
        assert_eq!(
            parse_method("Name, color,").unwrap(),
            [Part::Name, Part::Color]
        );
    }
}
