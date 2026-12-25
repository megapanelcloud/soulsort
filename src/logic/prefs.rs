//! What one player has turned on.

/// A thing a player turns on or off.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Feature {
    Chests,
    Inventory,
    MiddleClick,
    ShiftClick,
    DoubleClick,
    ShiftRightClick,
    Fill,
    Empty,
    LeftClick,
}

/// Every feature, in the order of their stored bits.
pub const FEATURES: [Feature; 9] = [
    Feature::Chests,
    Feature::Inventory,
    Feature::MiddleClick,
    Feature::ShiftClick,
    Feature::DoubleClick,
    Feature::ShiftRightClick,
    Feature::Fill,
    Feature::Empty,
    Feature::LeftClick,
];

/// A player's settings.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Prefs(u16);

impl Prefs {
    pub fn on(self, feature: Feature) -> bool {
        self.0 & (1 << feature as u16) != 0
    }

    pub fn set(&mut self, feature: Feature, on: bool) {
        let bit = 1 << feature as u16;
        self.0 = if on { self.0 | bit } else { self.0 & !bit };
    }

    /// The stored form. `generation` grows when an operator resets everybody.
    pub fn encode(self, generation: u32) -> String {
        format!("{generation}:{}", self.0)
    }

    /// The settings of a stored form, unless it is from before the last reset.
    pub fn decode(text: &str, generation: u32) -> Option<Prefs> {
        let (stored, bits) = text.split_once(':')?;
        (stored.parse() == Ok(generation))
            .then(|| bits.parse().ok().map(Prefs))
            .flatten()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn features_keep_their_own_bits() {
        let mut prefs = Prefs::default();
        for feature in FEATURES {
            prefs.set(feature, true);
            assert!(prefs.on(feature));
        }
        prefs.set(Feature::Fill, false);
        assert!(!prefs.on(Feature::Fill) && prefs.on(Feature::Empty));
    }

    #[test]
    fn a_reset_forgets_stored_settings() {
        let mut prefs = Prefs::default();
        prefs.set(Feature::Chests, true);
        let stored = prefs.encode(2);
        assert_eq!(Prefs::decode(&stored, 2), Some(prefs));
        assert_eq!(Prefs::decode(&stored, 3), None);
        assert_eq!(Prefs::decode("nonsense", 2), None);
    }
}
