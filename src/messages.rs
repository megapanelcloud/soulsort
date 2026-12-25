//! What players read, in the language of their game: `lang/<locale>.json` in the plugin's
//! folder, in `MiniMessage`, with English for anything missing.

use std::collections::HashMap;
use std::path::Path;

use serde::{Deserialize, Serialize};
use soulshale_plugin::{Player, Text, Uuid, services};

const SHIPPED: [(&str, &str); 2] = [
    ("en_us", include_str!("../lang/en_us.json")),
    ("de_de", include_str!("../lang/de_de.json")),
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Language {
    #[default]
    English,
    German,
}

impl Language {
    pub fn of_locale(locale: &str) -> Language {
        if locale.to_ascii_lowercase().starts_with("de") {
            Language::German
        } else {
            Language::English
        }
    }
}

type Table = HashMap<String, String>;

/// The texts of both languages.
#[derive(Debug, Default)]
pub struct Texts([Table; 2]);

fn table(shipped: &str, file: &Path) -> Table {
    let mut table: Table = serde_json::from_str(shipped).unwrap_or_default();
    match std::fs::read_to_string(file) {
        Ok(text) => match serde_json::from_str::<Table>(&text) {
            Ok(own) => table.extend(own),
            Err(e) => soulshale_plugin::warn!("{}: {e}; shipped texts are used", file.display()),
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => soulshale_plugin::warn!("{}: {e}", file.display()),
    }
    table
}

/// Puts the values in place of `{name}`, in one pass, so that a value is never read as a name.
pub fn fill(pattern: &str, values: &[(&str, &str)]) -> String {
    let mut out = String::with_capacity(pattern.len());
    let mut rest = pattern;
    while let Some((head, tail)) = rest.split_once('{') {
        out.push_str(head);
        let hit = values.iter().find_map(|(name, value)| {
            let after = tail.strip_prefix(name)?.strip_prefix('}')?;
            Some((*value, after))
        });
        if let Some((value, after)) = hit {
            out.push_str(value);
            rest = after;
        } else {
            out.push('{');
            rest = tail;
        }
    }
    out.push_str(rest);
    out
}

impl Texts {
    pub fn load(data: &Path) -> Texts {
        let folder = data.join("lang");
        Texts(
            SHIPPED.map(|(locale, shipped)| table(shipped, &folder.join(format!("{locale}.json")))),
        )
    }

    /// The text as written in `lang/`, when somebody has it.
    pub fn pattern(&self, language: Language, key: &str) -> Option<&str> {
        let [english, german] = &self.0;
        let own = match language {
            Language::English => english,
            Language::German => german,
        };
        own.get(key)
            .or_else(|| english.get(key))
            .map(String::as_str)
    }

    /// The markup of a text as `player` reads it, other plugins' placeholders filled in; the
    /// key itself when nobody has the text.
    pub fn markup(
        &self,
        player: Option<Uuid>,
        language: Language,
        key: &str,
        values: &[(&str, &str)],
    ) -> String {
        let pattern = self.pattern(language, key).unwrap_or(key);
        // Resolved before the values go in: a value is never read as a placeholder.
        let resolved = pattern
            .contains('%')
            .then(|| services::resolve_placeholders(player, pattern).ok())
            .flatten();
        fill(resolved.as_deref().unwrap_or(pattern), values)
    }

    pub fn text(
        &self,
        player: Option<Uuid>,
        language: Language,
        key: &str,
        values: &[(&str, &str)],
    ) -> Text {
        Text::mini(&self.markup(player, language, key, values))
    }

    /// Sends a chat message with the plugin's prefix.
    pub fn send(&self, player: Uuid, language: Language, key: &str, values: &[(&str, &str)]) {
        let line = format!(
            "{}{}",
            self.markup(Some(player), language, "prefix", &[]),
            self.markup(Some(player), language, key, values)
        );
        if let Err(e) = Player::new(player).send(Text::mini(&line)) {
            soulshale_plugin::debug!("message not sent: {e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_are_put_in_once() {
        let filled = fill("{a} and {b}, {c}", &[("a", "{b}"), ("b", "2")]);
        assert_eq!(filled, "{b} and 2, {c}");
    }

    #[test]
    fn both_languages_have_the_same_texts() {
        let keys = |shipped: &str| {
            let table: Table = serde_json::from_str(shipped).unwrap();
            let mut keys: Vec<String> = table.into_keys().collect();
            keys.sort();
            keys
        };
        assert_eq!(keys(SHIPPED[0].1), keys(SHIPPED[1].1));
    }
}
