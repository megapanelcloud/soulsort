//! Text forms: the few values SoulSort reads from the SNBT of item components, and UUIDs.

/// The words of a text component: `"a"`, `{text:"a",extra:[{text:"b"}]}` or `'a'`.
pub fn plain_text(snbt: &str) -> String {
    let trimmed = snbt.trim();
    if trimmed.starts_with(['"', '\'']) {
        return quoted(trimmed).map(|(text, _)| text).unwrap_or_default();
    }
    let mut out = String::new();
    let mut rest = trimmed;
    while !rest.is_empty() {
        if let Some((text, after)) = quoted(rest) {
            // A string after `text:`, or a bare one in a list of lines.
            let before = trimmed
                .get(..trimmed.len() - rest.len())
                .unwrap_or_default();
            let before = before.trim_end();
            if before.ends_with("text:") || before.ends_with(['[', ',']) {
                out.push_str(&text);
            }
            rest = after;
        } else {
            let mut chars = rest.chars();
            chars.next();
            rest = chars.as_str();
        }
    }
    out
}

/// The string at the start of `text` and what follows it.
fn quoted(text: &str) -> Option<(String, &str)> {
    let mut chars = text.char_indices();
    let (_, quote) = chars.next().filter(|(_, c)| matches!(c, '"' | '\''))?;
    let mut out = String::new();
    let mut escaped = false;
    for (at, c) in chars {
        if escaped {
            out.push(c);
            escaped = false;
        } else if c == '\\' {
            escaped = true;
        } else if c == quote {
            return Some((out, text.get(at + 1..)?));
        } else {
            out.push(c);
        }
    }
    None
}

/// The enchantments and levels of an `enchantments` component:
/// `{"minecraft:sharpness":5}` or `{levels:{...}}`.
pub fn enchantments(snbt: &str) -> Vec<(String, u32)> {
    let mut found = Vec::new();
    let mut rest = snbt;
    while let Some(start) = rest.find(['"', '\'']) {
        let Some((name, after)) = rest.get(start..).and_then(quoted) else {
            break;
        };
        let level: String = after
            .trim_start()
            .strip_prefix(':')
            .unwrap_or_default()
            .trim_start()
            .chars()
            .take_while(char::is_ascii_digit)
            .collect();
        if let Ok(level) = level.parse() {
            found.push((name, level));
        }
        rest = after;
    }
    found.sort();
    found
}

/// A number such as `64`.
pub fn number(snbt: &str) -> Option<u32> {
    snbt.trim().parse().ok()
}

/// The potion of a `potion_contents` component (`{potion:"minecraft:swiftness"}`).
pub fn potion(snbt: &str) -> String {
    let text = snbt
        .split_once("potion:")
        .map_or(snbt, |(_, after)| after)
        .trim_start();
    quoted(text)
        .map(|(name, _)| name.trim_start_matches("minecraft:").to_owned())
        .unwrap_or_default()
}

/// A UUID as text, e.g. `00000000-0000-0000-0000-000000000007`.
pub fn uuid(id: u128) -> String {
    let hex = format!("{id:032x}");
    [(0, 8), (8, 12), (12, 16), (16, 20), (20, 32)]
        .map(|(from, to)| hex.get(from..to).unwrap_or_default())
        .join("-")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn texts_are_read_as_words() {
        assert_eq!(plain_text(r#""Excalibur""#), "Excalibur");
        assert_eq!(
            plain_text(r#"{color:"gold",text:"Big \"one\"",extra:[{text:"!"}]}"#),
            r#"Big "one"!"#
        );
        assert_eq!(plain_text(r#"["first",{text:"second"}]"#), "firstsecond");
        assert_eq!(plain_text(""), "");
    }

    #[test]
    fn enchantments_are_listed_by_name() {
        let found = enchantments(r#"{"minecraft:unbreaking":3,"minecraft:sharpness":5}"#);
        assert_eq!(
            found,
            [
                ("minecraft:sharpness".to_owned(), 5),
                ("minecraft:unbreaking".to_owned(), 3)
            ]
        );
        assert_eq!(
            enchantments(r#"{levels:{"a:b":2}}"#),
            [("a:b".to_owned(), 2)]
        );
        assert!(enchantments("{}").is_empty());
    }

    #[test]
    fn uuids_are_hyphenated() {
        assert_eq!(uuid(7), "00000000-0000-0000-0000-000000000007");
    }

    #[test]
    fn numbers_and_potions() {
        assert_eq!(number("16"), Some(16));
        assert_eq!(
            potion(r#"{potion:"minecraft:long_swiftness"}"#),
            "long_swiftness"
        );
        assert_eq!(potion("{custom_color:1}"), "");
    }
}
