//! A left click on a closed container, and the entity a player opens.

use std::sync::Arc;

use soulshale_plugin::abi::events::interact;
use soulshale_plugin::abi::{game_mode, hand};
use soulshale_plugin::event::InteractEvent;
use soulshale_plugin::{Concurrent, Ctx, Load, Player, Priority, Result, event};

use crate::SoulSort;
use crate::access;
use crate::actions::{self, Note};
use crate::logic::container::Kind;
use crate::logic::prefs::Feature;
use crate::permissions;
use crate::state::State;
use crate::target;

pub fn register(load: &mut Load<SoulSort, Concurrent>) -> Result<()> {
    load.on::<event::PlayerInteractEntity>()
        .priority(Priority::MONITOR)
        .ignore_cancelled()
        .handle(|p, _, e| {
            let id = e.player().to_u128();
            p.0.players().clicked.insert(id, e.entity());
            Ok(())
        })?;
    load.on::<event::PlayerInteract>()
        .priority(Priority::HIGHEST)
        .ignore_cancelled()
        .handle(|p, ctx, e| left_click(&p.0, ctx, e))?;
    Ok(())
}

fn left_click(state: &Arc<State>, ctx: &Ctx<'_>, e: &mut InteractEvent<'_>) -> Result<()> {
    if e.action() != interact::LEFT_CLICK_BLOCK || e.hand() != hand::MAIN {
        return Ok(());
    }
    let (player, world, pos) = (e.player(), e.world(), e.pos());
    let Some(target) = target::block(ctx, world, pos, player)? else {
        return Ok(());
    };
    let loaded = state.loaded();
    // In creative mode the click breaks the block.
    if target.kind != Kind::Storage
        || Player::new(player).info()?.game_mode != game_mode::SURVIVAL
        || !permissions::allowed(&loaded.settings, player, Feature::LeftClick)
        || !state.prefs(ctx, player)?.on(Feature::LeftClick)
        || access::disabled(state, world)
        || !access::may_sort_closed(state, ctx, player, world, pos)?
        || !state.cooled_down(player)
    {
        return Ok(());
    }
    actions::sort_later(state, player, target.place, Note::Told("bar.container"))
}
