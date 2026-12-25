//! `%soulsort_sortingenabled%` and `%soulsort_invsortingenabled%`.

use std::sync::Arc;

use soulshale_plugin::Result;
use soulshale_plugin::services::{self, ServicePriority};

use crate::logic::prefs::{Feature, Prefs};
use crate::state::State;

/// The feature a placeholder asks about.
fn feature(name: &str) -> Option<Feature> {
    match name {
        "sortingenabled" => Some(Feature::Chests),
        "invsortingenabled" => Some(Feature::Inventory),
        _ => None,
    }
}

/// The value of a placeholder; `None` for one that does not exist. Empty without the settings
/// of an online player.
fn value(name: &str, prefs: impl FnOnce() -> Option<Prefs>) -> Option<String> {
    let feature = feature(name)?;
    Some(prefs().map_or_else(String::new, |p| p.on(feature).to_string()))
}

pub fn register(state: &Arc<State>) -> Result<()> {
    let state = Arc::clone(state);
    services::register_placeholders("soulsort", ServicePriority::Normal, move |player, name| {
        value(name, || player.and_then(|p| state.cached_prefs(p)))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answers_say_what_the_player_has_on() {
        let mut prefs = Prefs::default();
        prefs.set(Feature::Chests, true);
        let ask = |name| value(name, || Some(prefs));
        assert_eq!(ask("sortingenabled").as_deref(), Some("true"));
        assert_eq!(ask("invsortingenabled").as_deref(), Some("false"));
        assert_eq!(ask("nothing"), None);
        assert_eq!(value("sortingenabled", || None).as_deref(), Some(""));
    }
}
