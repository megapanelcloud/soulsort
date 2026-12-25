//! `/isort`: sorts the inventory now, or turns its automatic sorting on or off.

use soulshale_plugin::{
    ArgType, Command, Invocation, Owner, Player, Result, Sender, Uuid, scheduler,
};

use super::{done, help, player_of, reply, switch};
use crate::SoulSort;
use crate::access;
use crate::actions::{self, Note};
use crate::holder::Place;
use crate::logic::prefs::Feature;
use crate::permissions as node;

const HELP: [(&str, &str, &str); 5] = [
    ("/isort", "help.isort", ""),
    ("/isort hotbar", "help.isort-hotbar", ""),
    ("/isort all", "help.isort-all", ""),
    ("/isort toggle", "help.isort-toggle", ""),
    ("/isort <player>", "help.isort-other", node::ADMIN),
];

type Tree = Command<SoulSort, soulshale_plugin::Concurrent>;

/// The slots `/isort` sorts.
#[derive(Clone, Copy)]
enum Part {
    Storage,
    Hotbar,
    All,
}

const PARTS: [(&str, Part); 3] = [
    ("inv", Part::Storage),
    ("hotbar", Part::Hotbar),
    ("all", Part::All),
];

impl Part {
    fn place(self, player: Uuid) -> (Place, &'static str) {
        let (first, len, note) = match self {
            Part::Storage => (9, 27, "bar.inventory"),
            Part::Hotbar => (0, 9, "bar.hotbar"),
            Part::All => (0, 36, "bar.inventory"),
        };
        (Place::Player { player, first, len }, note)
    }
}

/// Sorts a player's inventory on their own owner.
fn sort(p: &SoulSort, player: Uuid, part: Part) -> Result<()> {
    let state = std::sync::Arc::clone(&p.0);
    let (place, note) = part.place(player);
    scheduler::run_on(Owner::of_entity(player), 0, move |ctx| {
        actions::sort(&state, ctx, player, place, Note::Told(note))
    })?;
    Ok(())
}

fn own(p: &SoulSort, inv: &Invocation<'_>, part: Part) -> Result<()> {
    let Some(player) = player_of(&p.0, inv)? else {
        return Ok(());
    };
    if !access::builds(player)? {
        return reply(&p.0, inv, "error.permission", &[]);
    }
    if !p.0.cooled_down(player) {
        return Ok(());
    }
    sort(p, player, part)
}

/// The console or an admin sorts somebody's inventory.
fn other(p: &SoulSort, inv: &Invocation<'_>, part: Part) -> Result<()> {
    if let Sender::Player(sender) = inv.sender()
        && !node::has(sender, node::ADMIN)
    {
        return reply(&p.0, inv, "error.permission", &[]);
    }
    let Some(&target) = inv.players("player").first() else {
        return Ok(());
    };
    let name = Player::new(target).name()?;
    sort(p, target, part)?;
    reply(&p.0, inv, "admin.sorted", &[("player", &name)])
}

fn set(name: &str, on: Option<bool>) -> Tree {
    Command::literal(name).executes(move |p: &SoulSort, ctx, inv| {
        done(switch(&p.0, ctx, inv, Feature::Inventory, on))
    })
}

pub fn tree(name: &str) -> Tree {
    let mut somebody = Command::argument("player", ArgType::Player)
        .executes(|p: &SoulSort, _, inv| done(other(p, inv, Part::Storage)));
    let mut root = Command::literal(name)
        .requires(node::INVENTORY)
        .executes(|p: &SoulSort, _, inv| done(own(p, inv, Part::Storage)))
        .then(set("on", Some(true)))
        .then(set("off", Some(false)))
        .then(set("toggle", None))
        .then(
            Command::literal("help").executes(|p: &SoulSort, _, inv| done(help(&p.0, inv, &HELP))),
        );
    for (word, part) in PARTS {
        root = root.then(
            Command::literal(word).executes(move |p: &SoulSort, _, inv| done(own(p, inv, part))),
        );
        somebody = somebody.then(
            Command::literal(word).executes(move |p: &SoulSort, _, inv| done(other(p, inv, part))),
        );
    }
    root.then(somebody)
}
