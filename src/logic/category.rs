//! Category files: one item pattern per line, `*` at the start or end, `#` starts a comment and
//! `sticky=true` keeps the order of the lines. The format is that of `ChestSort`.

/// One category, named after its file.
#[derive(Debug, Default)]
pub struct Category {
    pub name: String,
    sticky: bool,
    patterns: Vec<(Pattern, usize)>,
}

#[derive(Debug)]
struct Pattern {
    text: String,
    open_start: bool,
    open_end: bool,
}

impl Pattern {
    fn new(line: &str) -> Pattern {
        let open_start = line.starts_with('*');
        let line = line.strip_prefix('*').unwrap_or(line);
        let open_end = line.ends_with('*');
        Pattern {
            text: line.strip_suffix('*').unwrap_or(line).to_ascii_lowercase(),
            open_start,
            open_end,
        }
    }

    fn matches(&self, name: &str) -> bool {
        match (self.open_start, self.open_end) {
            (false, false) => name == self.text,
            (true, true) => name.contains(&self.text),
            (true, false) => name.ends_with(&self.text),
            (false, true) => name.starts_with(&self.text),
        }
    }
}

impl Category {
    pub fn parse(name: &str, text: &str) -> Category {
        let mut category = Category {
            name: name.to_owned(),
            ..Category::default()
        };
        for (number, line) in text.lines().enumerate() {
            let line = line.split('#').next().unwrap_or_default();
            let line: String = line.chars().filter(|c| !c.is_whitespace()).collect();
            let line = line.strip_prefix("minecraft:").unwrap_or(&line);
            if let Some(value) = line.strip_prefix("sticky=") {
                category.sticky = value.eq_ignore_ascii_case("true");
            } else if !line.is_empty() {
                category.patterns.push((Pattern::new(line), number + 1));
            }
        }
        category
    }

    /// The line that takes the item, if one does.
    fn line_of(&self, name: &str) -> Option<usize> {
        self.patterns
            .iter()
            .find(|(pattern, _)| pattern.matches(name))
            .map(|(_, line)| *line)
    }
}

/// Where an item stands: the category that takes it first, and its line there.
#[derive(Debug, PartialEq, Eq)]
pub struct Found {
    /// The category's name; `~` (after all names) without one.
    pub category: String,
    pub line: String,
}

/// Looks an item id up in the categories, which are in the order of their names.
pub fn find(categories: &[Category], id: &str) -> Found {
    let name = id.strip_prefix("minecraft:").unwrap_or(id);
    let hit = categories
        .iter()
        .find_map(|c| c.line_of(name).map(|line| (c, line)));
    match hit {
        Some((category, line)) => {
            let line = format!("{line:05}");
            let sticky = if category.sticky {
                format!("~{line}")
            } else {
                String::new()
            };
            Found {
                category: format!("{}{sticky}", category.name),
                line,
            }
        }
        None => Found {
            category: "~".to_owned(),
            line: "00000".to_owned(),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patterns_match_at_either_end() {
        let c = Category::parse("900-a", "bow\n*_sword\nmusic_disc_*\n*coral* # all\n");
        for name in ["bow", "iron_sword", "music_disc_cat", "dead_coral_fan"] {
            assert!(c.line_of(name).is_some(), "{name}");
        }
        assert!(c.line_of("crossbow").is_none());
    }

    #[test]
    fn the_first_category_wins_and_sticky_ones_keep_their_order() {
        let list = [
            Category::parse("900-a", "sticky=true\n# comment\ndirt\nsand\n"),
            Category::parse("910-b", "minecraft:sand\nstone\n"),
        ];
        assert_eq!(find(&list, "minecraft:sand").category, "900-a~00004");
        assert_eq!(find(&list, "minecraft:stone").category, "910-b");
        assert_eq!(find(&list, "minecraft:egg").category, "~");
    }
}
