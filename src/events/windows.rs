//! Containers being opened and closed: which container a window shows, and the automatic
//! sorting.

use std::sync::Arc;

use soulshale_plugin::abi::events::menu_flag;
use soulshale_plugin::event::MenuEvent;
use soulshale_plugin::{Concurrent, Ctx, Load, Owner, Priority, Result, Uuid, event, scheduler};

use crate::SoulSort;
use crate::access;
use crate::actions::{self, Note};
use crate::holder::Place;
use crate::logic::container::Kind;
use crate::logic::prefs::Feature;
use crate::permissions;
use crate::state::{State, Window};
use crate::target::{self, Target};

/// The window of a player's own inventory.
const OWN: &str = "minecraft:inventory";
/// Closing for these reasons sorts nothing: the player or the container is gone.
const GONE: u32 = menu_flag::PLAYER_LEFT | menu_flag::WORLD_LEFT | menu_flag::UNUSABLE;

pub fn register(load: &mut Load<SoulSort, Concurrent>) -> Result<()> {
    load.on::<event::InventoryOpen>()
        .priority(Priority::MONITOR)
        .ignore_cancelled()
        .nested()
        .handle(|p, _, e| on_open(&p.0, e))?;
    load.on::<event::InventoryClose>()
        .nested()
        .handle(|p, ctx, e| on_close(&p.0, ctx, e))?;
    Ok(())
}

fn on_open(state: &Arc<State>, e: &mut MenuEvent<'_>) -> Result<()> {
    let player = e.player();
    let id = player.to_u128();
    if e.flags() & menu_flag::PLUGIN != 0 {
        state.players().windows.remove(&id);
        return Ok(());
    }
    let clicked = state.players().clicked.remove(&id);
    let block = e.has_pos().then(|| e.pos());
    let (container, menu_type) = (e.container(), e.menu_type().to_owned());
    let window = Window {
        container,
        menu_type: menu_type.clone(),
        target: None,
    };
    state.players().windows.insert(id, window);
    // The event comes before the window is open, and its slots tell what it shows.
    let state = Arc::clone(state);
    scheduler::run_on(Owner::of_entity(player), 0, move |ctx| {
        let target = target::of_window(ctx, player, &menu_type, block, clicked)?;
        opened(&state, ctx, player, container, target)
    })?;
    Ok(())
}

/// The window is open and SoulSort knows what it shows.
fn opened(
    state: &Arc<State>,
    ctx: &Ctx<'_>,
    player: Uuid,
    container: u32,
    target: Option<Target>,
) -> Result<()> {
    match state.players().windows.get_mut(&player.to_u128()) {
        Some(window) if window.container == container => window.target = target,
        // Closed or replaced meanwhile.
        _ => return Ok(()),
    }
    let Some(target) = target else {
        return Ok(());
    };
    if !sorts_itself(state, ctx, player, target)? {
        return Ok(());
    }
    if state.loaded().settings.automatic.when.on_open() && state.cooled_down(player) {
        actions::sort_later(state, player, target.place, Note::Quiet)?;
    }
    Ok(())
}

/// Whether this player's use of the container sorts it; tells them once how to change that.
fn sorts_itself(state: &State, ctx: &Ctx<'_>, player: Uuid, target: Target) -> Result<bool> {
    let loaded = state.loaded();
    if target.kind == Kind::Machine
        || !permissions::allowed(&loaded.settings, player, Feature::Chests)
        || !access::builds(player)?
        || access::disabled(state, soulshale_plugin::Player::new(player).info()?.world)
    {
        return Ok(false);
    }
    // The settings menu and the hint need the player's own choice.
    let on = state.prefs(ctx, player)?.on(Feature::Chests);
    if loaded.settings.automatic.hint && state.first_hint(player) {
        state.tell(player, if on { "hint.on" } else { "hint.off" }, &[]);
    }
    // A protection may let a player look into a container and not change it.
    match target.place {
        Place::Block { world, pos } => Ok(on && access::may_use(state, ctx, player, world, pos)?),
        Place::Entity(entity) => Ok(on && access::may_use_entity(ctx, player, entity)?),
        Place::Player { .. } | Place::Ender(_) => Ok(on),
    }
}

fn on_close(state: &Arc<State>, ctx: &Ctx<'_>, e: &mut MenuEvent<'_>) -> Result<()> {
    let player = e.player();
    let id = player.to_u128();
    let gone = e.flags() & GONE != 0;
    if e.menu_type() == OWN {
        return if gone {
            Ok(())
        } else {
            close_own(state, ctx, player)
        };
    }
    let window = {
        let mut players = state.players();
        players.in_menu.remove(&id);
        match players.windows.get(&id) {
            Some(w) if w.container == e.container() => players.windows.remove(&id),
            _ => None,
        }
    };
    let Some(target) = window.and_then(|w| w.target).filter(|_| !gone) else {
        return Ok(());
    };
    if state.loaded().settings.automatic.when.on_close()
        && sorts_itself(state, ctx, player, target)?
        && state.cooled_down(player)
    {
        actions::sort_later(state, player, target.place, Note::Quiet)?;
    }
    Ok(())
}

/// The player closed their own inventory.
fn close_own(state: &Arc<State>, ctx: &Ctx<'_>, player: Uuid) -> Result<()> {
    let loaded = state.loaded();
    if !permissions::allowed(&loaded.settings, player, Feature::Inventory)
        || !state.prefs(ctx, player)?.on(Feature::Inventory)
        || !access::builds(player)?
        || access::disabled(state, soulshale_plugin::Player::new(player).info()?.world)
        || !state.cooled_down(player)
    {
        return Ok(());
    }
    let place = Place::Player {
        player,
        first: 9,
        len: 27,
    };
    actions::sort_later(state, player, place, Note::Quiet)
}
