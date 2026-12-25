//! Clicks that sort, and clicks beside a window that move items. Windows of plugins are never
//! touched.

use std::sync::Arc;

use soulshale_plugin::abi::events::menu_flag;
use soulshale_plugin::abi::game_mode;
use soulshale_plugin::event::ClickEvent;
use soulshale_plugin::{
    Concurrent, Ctx, Event as _, Load, Owner, Player, Priority, Result, Uuid, event, scheduler,
};

use crate::SoulSort;
use crate::access;
use crate::actions::{self, Move, Note};
use crate::holder::{self, Place};
use crate::logic::arrange::Which;
use crate::logic::container::Kind;
use crate::logic::hotkey::{self, Area, Direction, Hotkey};
use crate::logic::prefs::Feature;
use crate::permissions;
use crate::state::{State, Window};

const OWN: &str = "minecraft:inventory";

pub fn register(load: &mut Load<SoulSort, Concurrent>) -> Result<()> {
    load.on::<event::InventoryClick>()
        .priority(Priority::HIGHEST)
        .ignore_cancelled()
        .handle(|p, ctx, e| {
            if e.flags() & menu_flag::PLUGIN != 0 {
                return crate::menus::on_click(&p.0, ctx, e);
            }
            if e.slot() == hotkey::OUTSIDE {
                beside(&p.0, ctx, e)
            } else {
                sort_click(&p.0, ctx, e)
            }
        })?;
    load.on::<event::InventoryDrag>().handle(|p, _, e| {
        if e.flags() & menu_flag::PLUGIN != 0 {
            crate::menus::on_drag(&p.0, e);
        }
        Ok(())
    })?;
    Ok(())
}

/// The window the player sees, when SoulSort knows it.
fn window(state: &State, player: Uuid, menu_type: &str) -> Option<Window> {
    let players = state.players();
    players
        .windows
        .get(&player.to_u128())
        .filter(|w| w.menu_type == menu_type)
        .cloned()
}

fn wanted(state: &State, ctx: &Ctx<'_>, player: Uuid, feature: Feature) -> Result<bool> {
    Ok(
        permissions::allowed(&state.loaded().settings, player, feature)
            && state.prefs(ctx, player)?.on(feature),
    )
}

/// What a sorting click on this part of the window sorts.
fn place(
    ctx: &Ctx<'_>,
    player: Uuid,
    e: &ClickEvent<'_>,
    window: Option<&Window>,
) -> Result<Option<(Place, &'static str)>> {
    let own = e.menu_type() == OWN;
    let top = if own {
        0
    } else {
        hotkey::top_slots(e.menu_type(), holder::menu_size(ctx, player)? as usize)
    };
    let inventory = |first, len| Place::Player { player, first, len };
    Ok(match hotkey::area(own, e.slot(), top) {
        Some(Area::Container) => window
            .and_then(|w| w.target)
            .map(|t| (t.place, "bar.container")),
        Some(Area::Storage) => Some((inventory(9, 27), "bar.inventory")),
        Some(Area::Hotbar) => Some((inventory(0, 9), "bar.hotbar")),
        None => None,
    })
}

fn sort_click(state: &Arc<State>, ctx: &Ctx<'_>, e: &mut ClickEvent<'_>) -> Result<()> {
    let player = e.player();
    let creative = Player::new(player).info()?.game_mode == game_mode::CREATIVE;
    let Some(key) = hotkey::hotkey(hotkey::Click {
        kind: e.click(),
        button: e.button(),
        slot_empty: e.item().is_empty(),
        cursor_empty: e.cursor().is_empty(),
        creative,
    }) else {
        return Ok(());
    };
    let feature = match key {
        Hotkey::Middle => Feature::MiddleClick,
        Hotkey::Shift => Feature::ShiftClick,
        Hotkey::Double => Feature::DoubleClick,
        Hotkey::ShiftRight => Feature::ShiftRightClick,
    };
    if !wanted(state, ctx, player, feature)? || !access::builds(player)? {
        return Ok(());
    }
    let window = window(state, player, e.menu_type());
    let Some((place, told)) = place(ctx, player, e, window.as_ref())? else {
        return Ok(());
    };
    let needed = match place {
        Place::Player { .. } => permissions::INVENTORY,
        _ => permissions::USE,
    };
    if !permissions::has(player, needed) || !may_change(state, ctx, player, place)? {
        return Ok(());
    }
    e.cancel();
    if !state.cooled_down(player) {
        return Ok(());
    }
    let state = Arc::clone(state);
    let container = window.map(|w| w.container);
    scheduler::run_on(Owner::of_entity(player), 0, move |ctx| {
        // A window closed or replaced meanwhile is not sorted.
        if !matches!(place, Place::Player { .. }) && !still_open(&state, player, container) {
            return Ok(());
        }
        actions::sort(&state, ctx, player, place, Note::Told(told))
    })?;
    Ok(())
}

fn still_open(state: &State, player: Uuid, container: Option<u32>) -> bool {
    let players = state.players();
    players.windows.get(&player.to_u128()).map(|w| w.container) == container
}

fn may_change(state: &State, ctx: &Ctx<'_>, player: Uuid, place: Place) -> Result<bool> {
    match place {
        Place::Block { world, pos } => access::may_use(state, ctx, player, world, pos),
        Place::Entity(entity) => access::may_use_entity(ctx, player, entity),
        Place::Player { .. } | Place::Ender(_) => Ok(true),
    }
}

/// A click beside an open container fills or empties it.
fn beside(state: &Arc<State>, ctx: &Ctx<'_>, e: &mut ClickEvent<'_>) -> Result<()> {
    let player = e.player();
    let cursor_empty = e.cursor().is_empty();
    let Some(direction) = hotkey::outside(e.slot(), e.click(), e.button(), cursor_empty) else {
        return Ok(());
    };
    let Some(window) = window(state, player, e.menu_type()) else {
        return Ok(());
    };
    let Some(target) = window.target else {
        return Ok(());
    };
    let feature = match direction {
        Direction::Fill => Feature::Fill,
        Direction::Empty => Feature::Empty,
    };
    if !wanted(state, ctx, player, feature)?
        || !access::builds(player)?
        || !may_change(state, ctx, player, target.place)?
    {
        return Ok(());
    }
    let Some(which) = state.beside(player, direction) else {
        return Ok(());
    };
    let moving = plan(ctx, player, direction, which, target.place, target.kind)?;
    let (state, container) = (Arc::clone(state), window.container);
    scheduler::run_on(Owner::of_entity(player), 0, move |ctx| {
        if !still_open(&state, player, Some(container)) {
            return Ok(());
        }
        actions::transfer(&state, ctx, player, moving)
    })?;
    Ok(())
}

fn plan(
    ctx: &Ctx<'_>,
    player: Uuid,
    direction: Direction,
    which: Which,
    container: Place,
    kind: Kind,
) -> Result<Move> {
    let inventory = Place::Player {
        player,
        first: 9,
        len: 27,
    };
    let shulker = match container {
        Place::Block { world, pos } => {
            let id = ctx.world(world).block(pos)?.kind()?.name()?;
            id.ends_with("shulker_box")
        }
        _ => false,
    };
    let all = which == Which::All;
    Ok(match direction {
        Direction::Fill => Move {
            from: inventory,
            to: container,
            which,
            refuse_shulkers: shulker,
            then_sort: (all && kind != Kind::Machine).then_some(container),
            note: "bar.filled",
        },
        Direction::Empty => Move {
            from: container,
            to: inventory,
            which,
            refuse_shulkers: false,
            then_sort: all.then_some(inventory),
            note: "bar.emptied",
        },
    })
}
