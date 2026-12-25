//! `/sort`: the settings menu, automatic chest sorting and the admin's commands.

use soulshale_plugin::{ArgType, Command, Ctx, Invocation, Owner, Player, Result, scheduler};

use super::{done, help, player_of, reply, switch};
use crate::SoulSort;
use crate::logic::prefs::Feature;
use crate::permissions as node;
use crate::{menus, read_folder};

const HELP: [(&str, &str, &str); 5] = [
    ("/sort", "help.sort", ""),
    ("/sort toggle", "help.sort-toggle", ""),
    ("/isort", "help.isort", ""),
    ("/sort reload", "help.reload", node::RELOAD),
    ("/sort reset [player]", "help.reset", node::ADMIN),
];

type Tree = Command<SoulSort, soulshale_plugin::Concurrent>;

fn open(p: &SoulSort, ctx: &Ctx<'_>, inv: &Invocation<'_>) -> Result<()> {
    match player_of(&p.0, inv)? {
        Some(player) => menus::open(&p.0, ctx, player),
        None => Ok(()),
    }
}

fn set(name: &str, on: Option<bool>) -> Tree {
    Command::literal(name)
        .executes(move |p: &SoulSort, ctx, inv| done(switch(&p.0, ctx, inv, Feature::Chests, on)))
}

fn reload(p: &SoulSort, inv: &Invocation<'_>) -> Result<()> {
    match read_folder(&p.0.data) {
        Ok(loaded) => {
            p.0.replace(loaded);
            reply(&p.0, inv, "reload.done", &[])
        }
        Err(why) => {
            let why = why.replace('<', "\\<");
            reply(&p.0, inv, "reload.failed", &[("why", &why)])
        }
    }
}

fn reset_all(p: &SoulSort, inv: &Invocation<'_>) -> Result<()> {
    match p.0.reset_all() {
        Ok(()) => reply(&p.0, inv, "reset.all", &[]),
        Err(e) => {
            soulshale_plugin::error!("the reset is not saved: {e}");
            let why = e.to_string().replace('<', "\\<");
            reply(&p.0, inv, "reset.failed", &[("why", &why)])
        }
    }
}

fn reset_one(p: &SoulSort, inv: &Invocation<'_>) -> Result<()> {
    let Some(&target) = inv.players("player").first() else {
        return Ok(());
    };
    let name = Player::new(target).name()?;
    let state = std::sync::Arc::clone(&p.0);
    scheduler::run_on(Owner::of_entity(target), 0, move |ctx| {
        state.reset_player(ctx, target)
    })?;
    reply(&p.0, inv, "reset.player", &[("player", &name)])
}

pub fn tree(name: &str) -> Tree {
    let reset = Command::literal("reset")
        .requires(node::ADMIN)
        .executes(|p: &SoulSort, _, inv| done(reset_all(p, inv)))
        .then(
            Command::argument("player", ArgType::Player)
                .executes(|p: &SoulSort, _, inv| done(reset_one(p, inv))),
        );
    Command::literal(name)
        .requires(node::USE)
        .executes(|p: &SoulSort, ctx, inv| done(open(p, ctx, inv)))
        .then(set("on", Some(true)))
        .then(set("off", Some(false)))
        .then(set("toggle", None))
        .then(
            Command::literal("hotkeys").executes(|p: &SoulSort, ctx, inv| done(open(p, ctx, inv))),
        )
        .then(
            Command::literal("help").executes(|p: &SoulSort, _, inv| done(help(&p.0, inv, &HELP))),
        )
        .then(
            Command::literal("reload")
                .requires(node::RELOAD)
                .executes(|p: &SoulSort, _, inv| done(reload(p, inv))),
        )
        .then(
            Command::literal("resetplayersettings")
                .requires(node::ADMIN)
                .executes(|p: &SoulSort, _, inv| done(reset_all(p, inv))),
        )
        .then(reset)
}
