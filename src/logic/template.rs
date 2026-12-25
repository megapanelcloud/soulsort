//! Other plugins' `%plugin_value%` placeholders in `MiniMessage` texts.

/// What one foreign value may take of a text, in characters.
const MAX_FOREIGN: usize = 256;

/// Makes a text literal for `MiniMessage`.
fn escape(text: &str) -> String {
    text.replace('\\', "\\\\").replace('<', "\\<")
}

/// Puts other plugins' values in place of their placeholders, each shown as written: a value
/// never becomes a tag. `ask` gets one `%…%` at a time; one it does not know stays.
pub fn resolve(pattern: &str, mut ask: impl FnMut(&str) -> Option<String>) -> String {
    let mut out = String::with_capacity(pattern.len());
    let mut rest = pattern;
    while let Some((before, after)) = rest.split_once('%') {
        out.push_str(before);
        let token = after
            .split_once('%')
            .filter(|(t, _)| t.contains('_') && !t.contains(char::is_whitespace));
        let Some((token, tail)) = token else {
            out.push('%');
            rest = after;
            continue;
        };
        let written = format!("%{token}%");
        match ask(&written) {
            Some(value) if value != written => {
                let value: String = value.chars().take(MAX_FOREIGN).collect();
                out.push_str(&escape(&value));
            }
            _ => out.push_str(&written),
        }
        rest = tail;
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn foreign_values_never_become_tags() {
        let ask = |token: &str| match token {
            "%a_name%" => Some(r"<red>\<b>".to_owned()),
            _ => Some(token.to_owned()),
        };
        assert_eq!(
            resolve("<gray>100% of %a_name% and %b_x%", ask),
            r"<gray>100% of \<red>\\\<b> and %b_x%"
        );
        assert_eq!(resolve("%a_name%", |_| None), "%a_name%");
    }
}
