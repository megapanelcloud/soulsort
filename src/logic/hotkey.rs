//! Which clicks are sorting hotkeys. Click numbers are Vanilla's container click types.

/// Vanilla's click types.
pub mod click {
    pub const PICKUP: u32 = 0;
    pub const QUICK_MOVE: u32 = 1;
    pub const CLONE: u32 = 3;
    pub const PICKUP_ALL: u32 = 6;
}

/// The slot number of a click beside the window.
pub const OUTSIDE: i32 = -999;

/// A click that sorts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hotkey {
    Middle,
    Shift,
    Double,
    ShiftRight,
}

/// What a click looked like.
#[derive(Clone, Copy, Debug)]
pub struct Click {
    pub kind: u32,
    pub button: i32,
    pub slot_empty: bool,
    pub cursor_empty: bool,
    pub creative: bool,
}

/// The hotkey of a click. Clicks that do something in Vanilla only count on an empty slot, or
/// with nothing on the cursor for a double click.
pub fn hotkey(c: Click) -> Option<Hotkey> {
    match (c.kind, c.button) {
        // In creative mode a middle click on a stack copies it.
        (click::CLONE, _) => (!c.creative || c.slot_empty).then_some(Hotkey::Middle),
        (click::PICKUP_ALL, _) => c.cursor_empty.then_some(Hotkey::Double),
        (click::QUICK_MOVE, 0) => c.slot_empty.then_some(Hotkey::Shift),
        (click::QUICK_MOVE, 1) => c.slot_empty.then_some(Hotkey::ShiftRight),
        _ => None,
    }
}

/// The part of a window a slot belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Area {
    /// The container's own slots.
    Container,
    /// The player's inventory without the hotbar.
    Storage,
    Hotbar,
}

/// How many container slots a window of `size` slots has above the player's 36.
pub fn top_slots(menu_type: &str, size: usize) -> usize {
    // A crafter's result slot comes after the player's inventory.
    let behind = usize::from(menu_type == "minecraft:crafter_3x3");
    size.saturating_sub(36 + behind)
}

/// The area of `slot` in a window with `top` container slots above the player's 36. In the
/// player's own inventory screen (`own`) the slots 9 to 35 are the storage and 36 to 44 the
/// hotbar.
pub fn area(own: bool, slot: i32, top: usize) -> Option<Area> {
    let slot = usize::try_from(slot).ok()?;
    let (top, first) = if own { (0, 9) } else { (top, top) };
    match slot {
        s if s < top => Some(Area::Container),
        s if s < first => None,
        s if s < first + 27 => Some(Area::Storage),
        s if s < first + 36 => Some(Area::Hotbar),
        _ => None,
    }
}

/// Where a click beside the window moves items.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Direction {
    /// Left click: from the player into the container.
    Fill,
    /// Right click: from the container to the player.
    Empty,
}

pub fn outside(slot: i32, kind: u32, button: i32, cursor_empty: bool) -> Option<Direction> {
    if slot != OUTSIDE || kind != click::PICKUP || !cursor_empty {
        return None;
    }
    match button {
        0 => Some(Direction::Fill),
        1 => Some(Direction::Empty),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(kind: u32, button: i32, slot_empty: bool) -> Option<Hotkey> {
        hotkey(Click {
            kind,
            button,
            slot_empty,
            cursor_empty: true,
            creative: false,
        })
    }

    #[test]
    fn shift_clicks_only_count_on_empty_slots() {
        assert_eq!(of(click::QUICK_MOVE, 0, true), Some(Hotkey::Shift));
        assert_eq!(of(click::QUICK_MOVE, 1, true), Some(Hotkey::ShiftRight));
        assert_eq!(of(click::QUICK_MOVE, 0, false), None);
        assert_eq!(of(click::PICKUP, 0, true), None);
    }

    #[test]
    fn middle_and_double_clicks() {
        assert_eq!(of(click::CLONE, 2, false), Some(Hotkey::Middle));
        assert_eq!(of(click::PICKUP_ALL, 0, true), Some(Hotkey::Double));
        let mut held = Click {
            kind: click::PICKUP_ALL,
            button: 0,
            slot_empty: true,
            cursor_empty: false,
            creative: true,
        };
        assert_eq!(hotkey(held), None);
        held.kind = click::CLONE;
        held.slot_empty = false;
        assert_eq!(hotkey(held), None);
    }

    #[test]
    fn windows_are_split_into_areas() {
        assert_eq!(area(false, 0, 27), Some(Area::Container));
        assert_eq!(area(false, 27, 27), Some(Area::Storage));
        assert_eq!(area(false, 54, 27), Some(Area::Hotbar));
        assert_eq!(area(false, 63, 27), None);
        assert_eq!(area(true, 4, 9), None);
        assert_eq!(area(true, 9, 9), Some(Area::Storage));
        assert_eq!(area(true, 36, 9), Some(Area::Hotbar));
        assert_eq!(area(true, 45, 9), None);
        assert_eq!(area(true, OUTSIDE, 9), None);
    }

    #[test]
    fn the_crafters_result_slot_is_behind_the_inventory() {
        let top = top_slots("minecraft:crafter_3x3", 46);
        assert_eq!(top, 9);
        assert_eq!(area(false, 36, top), Some(Area::Hotbar));
        assert_eq!(area(false, 45, top), None);
        assert_eq!(top_slots("minecraft:generic_9x3", 63), 27);
    }

    #[test]
    fn only_empty_handed_clicks_beside_the_window_move_items() {
        assert_eq!(
            outside(OUTSIDE, click::PICKUP, 0, true),
            Some(Direction::Fill)
        );
        assert_eq!(
            outside(OUTSIDE, click::PICKUP, 1, true),
            Some(Direction::Empty)
        );
        assert_eq!(outside(OUTSIDE, click::PICKUP, 0, false), None);
        assert_eq!(outside(3, click::PICKUP, 0, true), None);
    }
}
