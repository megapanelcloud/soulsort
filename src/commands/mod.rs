//! `/sort` (also `/chestsort`) and `/isort` (also `/invsort`, `/inventorysort`).

mod isort;
mod sort;

use soulshale_plugin::{Concurrent, Load, Result, Sender, Uuid};

use crate::SoulSort;
use crate::logic::prefs::Feature;
use crate::permissions;
use crate::state::State;

pub fn register(load: &mut Load<SoulSort, Concurrent>) -> Result<()> {
    for name in ["sort", "chestsort"] {
        load.command(sort::tree(name))?;
    }
    for name in ["isort", "invsort", "inventorysort"] {
        load.command(isort::tree(name))?;
    }
    Ok(())
}

/// Brigadier's result of a command that ran.
fn done(result: Result<()>) -> Result<i32> {
    result.map(|()| 1)
}

/// The sender's id when it is a player; others are told.
fn player_of(state: &State, inv: &soulshale_plugin::Invocation<'_>) -> Result<Option<Uuid>> {
    if let Sender::Player(player) = inv.sender() {
        return Ok(Some(player));
    }
    reply(state, inv, "error.players", &[])?;
    Ok(None)
}

/// Answers whoever typed the command.
fn reply(
    state: &State,
    inv: &soulshale_plugin::Invocation<'_>,
    key: &str,
    values: &[(&str, &str)],
) -> Result<()> {
    let player = match inv.sender() {
        Sender::Player(player) => Some(player),
        _ => None,
    };
    let language = player.map_or_else(Default::default, |p| state.language(p));
    let loaded = state.loaded();
    let line = format!(
        "{}{}",
        loaded.texts.markup(player, language, "prefix", &[]),
        loaded.texts.markup(player, language, key, values)
    );
    inv.reply(&soulshale_plugin::Text::mini(&line))
}

/// Turns a player's automatic sorting on or off, or flips it.
fn switch(
    state: &State,
    ctx: &soulshale_plugin::Ctx<'_>,
    inv: &soulshale_plugin::Invocation<'_>,
    feature: Feature,
    on: Option<bool>,
) -> Result<()> {
    let Some(player) = player_of(state, inv)? else {
        return Ok(());
    };
    if !permissions::allowed(&state.loaded().settings, player, feature) {
        return reply(state, inv, "error.not-allowed", &[]);
    }
    let on = match on {
        Some(on) => on,
        None => !state.prefs(ctx, player)?.on(feature),
    };
    state.set_pref(ctx, player, feature, on)?;
    let key = match (feature, on) {
        (Feature::Chests, true) => "chests.on",
        (Feature::Chests, false) => "chests.off",
        (_, true) => "inventory.on",
        (_, false) => "inventory.off",
    };
    reply(state, inv, key, &[])
}

/// The clickable list of commands the sender may use.
fn help(
    state: &State,
    inv: &soulshale_plugin::Invocation<'_>,
    lines: &[(&str, &str, &str)],
) -> Result<()> {
    let Some(player) = player_of(state, inv)? else {
        return Ok(());
    };
    let language = state.language(player);
    state.tell(player, "help.title", &[]);
    let loaded = state.loaded();
    for (command, key, node) in lines {
        if node.is_empty() || permissions::has(player, node) {
            let text = loaded.texts.markup(Some(player), language, key, &[]);
            let values = [("command", *command), ("text", text.as_str())];
            let line = loaded
                .texts
                .text(Some(player), language, "help.line", &values);
            inv.reply(&line)?;
        }
    }
    Ok(())
}
