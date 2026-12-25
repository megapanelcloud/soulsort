//! Who is here, and in which language.

use std::sync::Arc;

use soulshale_plugin::{Concurrent, Load, Owner, Priority, Result, event, scheduler};

use crate::SoulSort;

pub fn register(load: &mut Load<SoulSort, Concurrent>) -> Result<()> {
    load.on::<event::PlayerClientOptions>().handle(|p, _, e| {
        p.0.set_locale(e.player(), e.locale());
        Ok(())
    })?;
    load.on::<event::PlayerJoin>().handle(|p, _, e| {
        let (state, player) = (Arc::clone(&p.0), e.player());
        // Read the settings once, for the placeholders.
        scheduler::run_on(Owner::of_entity(player), 1, move |ctx| {
            state.prefs(ctx, player).map(drop)
        })?;
        Ok(())
    })?;
    load.on::<event::PlayerLeave>()
        .priority(Priority::MONITOR)
        .handle(|p, _, e| {
            p.0.forget(e.player());
            Ok(())
        })
        .map(drop)
}
