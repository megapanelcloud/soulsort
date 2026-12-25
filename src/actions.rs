//! Sorting and moving for a player, with what they see and hear afterwards. Each runs as one
//! task on the owner of what it changes.

use std::sync::Arc;
use std::time::Instant;

use soulshale_plugin::{Ctx, Owner, Player, Result, Uuid, scheduler};

use crate::holder::Place;
use crate::logic::arrange::Which;
use crate::sorting;
use crate::state::State;

/// Vanilla's sound category of players.
const PLAYERS_CATEGORY: u32 = 7;

/// What to tell the player, if anything.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Note {
    /// Sorted by itself: only the sound, and only when something moved.
    Quiet,
    /// Asked for: a line above the hotbar as well.
    Told(&'static str),
}

/// The owner of a place.
pub fn owner(place: Place) -> Owner {
    match place {
        Place::Block { world, pos } => Owner::Region(world, pos),
        Place::Entity(entity) => Owner::of_entity(entity),
        Place::Player { player, .. } | Place::Ender(player) => Owner::of_entity(player),
    }
}

fn feedback(state: &State, ctx: &Ctx<'_>, player: Uuid, moved: bool, note: Note) -> Result<()> {
    let loaded = state.loaded();
    let settings = &loaded.settings.feedback;
    if let Note::Told(key) = note
        && settings.action_bar
    {
        let key = if moved { key } else { "bar.tidy" };
        let language = state.language(player);
        let text = loaded.texts.text(Some(player), language, key, &[]);
        Player::new(player).action_bar(text)?;
    }
    if moved && settings.sound {
        let at = ctx.entity(player).location()?.pos;
        Player::new(player).sound(
            "minecraft:item.book.page_turn",
            PLAYERS_CATEGORY,
            at,
            0.6,
            1.2,
        )?;
    }
    Ok(())
}

/// Sorts now; call on the owner of the place.
pub fn sort(state: &State, ctx: &Ctx<'_>, player: Uuid, place: Place, note: Note) -> Result<()> {
    let loaded = state.loaded();
    let method = &loaded.settings.method;
    let started = Instant::now();
    let keep = &loaded.settings.keep;
    let moved = sorting::sort(ctx, place, method, &loaded.categories, keep);
    state.worked(player, started.elapsed());
    feedback(state, ctx, player, moved?, note)
}

/// Sorts with the next tick of the place's owner.
pub fn sort_later(state: &Arc<State>, player: Uuid, place: Place, note: Note) -> Result<()> {
    let state = Arc::clone(state);
    scheduler::run_on(owner(place), 0, move |ctx| {
        sort(&state, ctx, player, place, note)
    })?;
    Ok(())
}

/// A transfer of stacks between a player and a container.
#[derive(Clone, Copy, Debug)]
pub struct Move {
    pub from: Place,
    pub to: Place,
    pub which: Which,
    /// The destination takes no shulker boxes.
    pub refuse_shulkers: bool,
    /// Sorted afterwards.
    pub then_sort: Option<Place>,
    pub note: &'static str,
}

fn move_and_sort(state: &State, ctx: &Ctx<'_>, moving: Move) -> Result<bool> {
    let loaded = state.loaded();
    let keep = &loaded.settings.keep;
    let moved = sorting::transfer(
        ctx,
        moving.from,
        moving.to,
        moving.which,
        moving.refuse_shulkers,
        keep,
    )?;
    if let Some(place) = moving.then_sort {
        let method = &loaded.settings.method;
        sorting::sort(ctx, place, method, &loaded.categories, keep)?;
    }
    Ok(moved)
}

/// Moves now; call on the owner of both places.
pub fn transfer(state: &State, ctx: &Ctx<'_>, player: Uuid, moving: Move) -> Result<()> {
    let started = Instant::now();
    let moved = move_and_sort(state, ctx, moving);
    state.worked(player, started.elapsed());
    if moved? {
        feedback(state, ctx, player, true, Note::Told(moving.note))
    } else {
        Ok(())
    }
}
