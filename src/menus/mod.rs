//! The settings menu of `/sort`: an icon for every feature and its state below it.

use std::sync::Arc;

use soulshale_plugin::event::{ClickEvent, DragEvent};
use soulshale_plugin::{
    Ctx, ItemMeta, ItemStack, LockedSlots, Menu, Owner, Player, Result, Uuid, scheduler,
};

use crate::logic::prefs::{Feature, Prefs};
use crate::messages::Language;
use crate::permissions;
use crate::state::{Loaded, State};

const MENU_TYPE: &str = "minecraft:generic_9x6";
const SIZE: u32 = 54;
const BUTTONS: LockedSlots = LockedSlots::top(SIZE);
const INFO: u32 = 4;
const CLOSE: u32 = 49;

/// A feature's slot, its icon and the name of its texts. The state is shown one row below.
const ICONS: [(Feature, u32, &str, &str); 9] = [
    (Feature::Chests, 11, "minecraft:chest", "chests"),
    (Feature::LeftClick, 13, "minecraft:barrel", "left-click"),
    (Feature::Inventory, 15, "minecraft:bundle", "inventory"),
    (Feature::ShiftClick, 28, "minecraft:feather", "shift-click"),
    (
        Feature::DoubleClick,
        29,
        "minecraft:repeater",
        "double-click",
    ),
    (
        Feature::ShiftRightClick,
        30,
        "minecraft:comparator",
        "shift-right-click",
    ),
    // Last: only the creative mode's client sends it.
    (
        Feature::MiddleClick,
        31,
        "minecraft:stone_button",
        "middle-click",
    ),
    (Feature::Fill, 33, "minecraft:hopper", "fill"),
    (Feature::Empty, 34, "minecraft:dropper", "empty"),
];

/// What the menu is drawn from.
struct Look<'a> {
    loaded: &'a Loaded,
    language: Language,
    player: Uuid,
    prefs: Prefs,
}

impl Look<'_> {
    fn text(&self, key: &str) -> soulshale_plugin::Text {
        // Lore is italic and purple unless told otherwise.
        let markup = self
            .loaded
            .texts
            .markup(Some(self.player), self.language, key, &[]);
        soulshale_plugin::Text::mini(&format!("<!italic>{markup}"))
    }

    fn item(&self, kind: &str, name: &str, lore: &[String], glint: bool) -> Result<ItemStack> {
        let lines: Vec<soulshale_plugin::Text> = lore.iter().map(|k| self.text(k)).collect();
        let meta = ItemMeta::new()
            .item_name(self.text(name))
            .lore(lines)
            .glint(glint)
            .hide("minecraft:enchantments")
            .hide("minecraft:bundle_contents");
        ItemStack::of(kind, 1)?.with(&meta)
    }

    /// The icon and the state of one feature.
    fn feature(&self, index: usize) -> Result<Vec<(u32, ItemStack)>> {
        let Some(&(feature, slot, icon, key)) = ICONS.get(index) else {
            return Ok(Vec::new());
        };
        let name = format!("feature.{key}");
        let allowed = permissions::allowed(&self.loaded.settings, self.player, feature);
        let on = allowed && self.prefs.on(feature);
        let (dye, state, action) = match (allowed, on) {
            (false, _) => ("minecraft:red_dye", "menu.locked", None),
            (true, true) => ("minecraft:lime_dye", "menu.on", Some("menu.turn-off")),
            (true, false) => ("minecraft:gray_dye", "menu.off", Some("menu.turn-on")),
        };
        let mut lore: Vec<String> = (1..=3)
            .map(|n| format!("{name}.{n}"))
            .filter(|k| self.loaded.texts.pattern(self.language, k).is_some())
            .collect();
        lore.push(state.to_owned());
        lore.extend(action.map(str::to_owned));
        let click: Vec<String> = action.map(str::to_owned).into_iter().collect();
        Ok(vec![
            (slot, self.item(icon, &name, &lore, on)?),
            (slot + 9, self.item(dye, state, &click, false)?),
        ])
    }

    fn all(&self) -> Result<Vec<(u32, ItemStack)>> {
        let pane = ItemMeta::new().hide_tooltip();
        let border = ItemStack::of("minecraft:black_stained_glass_pane", 1)?.with(&pane)?;
        let mut items = Vec::new();
        for slot in 0..SIZE {
            items.push((slot, border.try_clone()?));
        }
        let info: Vec<String> = (1..=4).map(|n| format!("menu.info.{n}")).collect();
        items.push((
            INFO,
            self.item("minecraft:book", "menu.info", &info, false)?,
        ));
        items.push((
            CLOSE,
            self.item("minecraft:barrier", "menu.close", &[], false)?,
        ));
        for index in 0..ICONS.len() {
            items.extend(self.feature(index)?);
        }
        Ok(items)
    }
}

/// Opens the menu for a player.
pub fn open(state: &State, ctx: &Ctx<'_>, player: Uuid) -> Result<()> {
    let loaded = state.loaded();
    let look = Look {
        loaded: &loaded,
        language: state.language(player),
        player,
        prefs: state.prefs(ctx, player)?,
    };
    let title = loaded
        .texts
        .text(Some(player), look.language, "menu.title", &[]);
    let mut menu = Menu::chest(6, title);
    // Later items of a slot replace the border.
    for (slot, item) in look.all()? {
        menu = menu.set(slot, item);
    }
    ctx.player(player).open(&menu)?;
    state.players().in_menu.insert(player.to_u128());
    Ok(())
}

/// Closes every open settings menu.
pub fn close_all(state: &State, ctx: &Ctx<'_>) {
    let open: Vec<u128> = state.players().in_menu.iter().copied().collect();
    for player in open {
        if let Err(e) = ctx.player(Uuid::from_u128(player)).close_menu() {
            soulshale_plugin::warn!("a settings menu stays open: {e}");
        }
    }
}

fn is_ours(state: &State, player: Uuid) -> bool {
    state.players().in_menu.contains(&player.to_u128())
}

/// A click in a window a plugin made.
pub fn on_click(state: &Arc<State>, ctx: &Ctx<'_>, e: &mut ClickEvent<'_>) -> Result<()> {
    let player = e.player();
    if e.menu_type() != MENU_TYPE || !is_ours(state, player) {
        return Ok(());
    }
    BUTTONS.guard_click(e);
    let Ok(slot) = u32::try_from(e.slot()) else {
        return Ok(());
    };
    let hit = ICONS
        .iter()
        .position(|(_, at, _, _)| slot == *at || slot == *at + 9);
    if slot == CLOSE {
        let state = Arc::clone(state);
        scheduler::run_on(Owner::of_entity(player), 0, move |ctx| {
            if is_ours(&state, player) {
                ctx.player(player).close_menu()?;
            }
            Ok(())
        })?;
    } else if let Some(index) = hit {
        toggle(state, ctx, player, index)?;
    }
    Ok(())
}

fn toggle(state: &Arc<State>, ctx: &Ctx<'_>, player: Uuid, index: usize) -> Result<()> {
    let Some(&(feature, ..)) = ICONS.get(index) else {
        return Ok(());
    };
    if !permissions::allowed(&state.loaded().settings, player, feature) {
        return Ok(());
    }
    let on = !state.prefs(ctx, player)?.on(feature);
    state.set_pref(ctx, player, feature, on)?;
    let state = Arc::clone(state);
    scheduler::run_on(Owner::of_entity(player), 0, move |ctx| {
        redraw(&state, ctx, player, index)
    })?;
    Ok(())
}

fn redraw(state: &State, ctx: &Ctx<'_>, player: Uuid, index: usize) -> Result<()> {
    // Writing into another window would leave real items there.
    if !is_ours(state, player) {
        return Ok(());
    }
    let loaded = state.loaded();
    let look = Look {
        loaded: &loaded,
        language: state.language(player),
        player,
        prefs: state.prefs(ctx, player)?,
    };
    for (slot, item) in look.feature(index)? {
        ctx.player(player).menu().set_slot(slot, &item)?;
    }
    click_sound(state, ctx, player)
}

fn click_sound(state: &State, ctx: &Ctx<'_>, player: Uuid) -> Result<()> {
    if !state.loaded().settings.feedback.sound {
        return Ok(());
    }
    let at = ctx.entity(player).location()?.pos;
    Player::new(player).sound("minecraft:ui.button.click", 7, at, 0.4, 1.2)
}

/// A drag in a window a plugin made.
pub fn on_drag(state: &State, e: &mut DragEvent<'_>) {
    if e.menu_type() == MENU_TYPE && is_ours(state, e.player()) {
        BUTTONS.guard_drag(e);
    }
}
