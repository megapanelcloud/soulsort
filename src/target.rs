//! Which container a window or a block is. A window counts only when its slots show exactly
//! that container, so that a plugin's view of something else is never sorted as it.

use soulshale_plugin::abi::BlockPos;
use soulshale_plugin::{Ctx, ItemStack, Player, Result, Uuid, WorldHandle};

use crate::holder::{self, Place};
use crate::logic::container::{self, Kind};

/// A container SoulSort may sort.
#[derive(Clone, Copy, Debug)]
pub struct Target {
    pub place: Place,
    pub kind: Kind,
}

/// The id of the block at a position, e.g. `minecraft:chest`.
fn block_id(ctx: &Ctx<'_>, world: WorldHandle, pos: BlockPos) -> Result<String> {
    ctx.world(world).block(pos)?.kind()?.name()
}

/// The container block at a position.
pub fn block(
    ctx: &Ctx<'_>,
    world: WorldHandle,
    pos: BlockPos,
    player: Uuid,
) -> Result<Option<Target>> {
    Ok(container::block(&block_id(ctx, world, pos)?).map(|kind| {
        let place = match kind {
            Kind::Ender => Place::Ender(player),
            _ => Place::Block { world, pos },
        };
        Target { place, kind }
    }))
}

/// A block and, for a double chest, its other half.
pub fn halves(ctx: &Ctx<'_>, world: WorldHandle, pos: BlockPos) -> Result<Vec<BlockPos>> {
    let state = ctx.world(world).block(pos)?;
    let properties = state.properties()?;
    let property = |name: &str| {
        properties
            .iter()
            .find(|(key, _)| key == name)
            .map_or("", |(_, value)| value.as_str())
    };
    let mut halves = vec![pos];
    if let Some((x, z)) = container::partner(property("type"), property("facing")) {
        let other = BlockPos {
            x: pos.x + x,
            y: pos.y,
            z: pos.z + z,
        };
        if ctx.world(world).block(other)?.kind()? == state.kind()? {
            halves.push(other);
        }
    }
    Ok(halves)
}

/// The chest minecart or chest boat among the entities the player may have opened.
fn entity(ctx: &Ctx<'_>, player: Uuid, clicked: Option<Uuid>) -> Result<Vec<Target>> {
    let ridden = ctx.entity(player).vehicle()?;
    let mut found = Vec::new();
    for uuid in container::candidates(clicked, ridden) {
        // An entity that is gone by now is no candidate.
        let Ok(kind) = ctx.entity(uuid).kind() else {
            continue;
        };
        if let Some(kind) = container::entity(&kind.name()?) {
            found.push(Target {
                place: Place::Entity(uuid),
                kind,
            });
        }
    }
    Ok(found)
}

fn alike(a: &ItemStack, b: &ItemStack) -> Result<bool> {
    Ok(match (a.is_empty(), b.is_empty()) {
        (true, true) => true,
        (false, false) => a.count()? == b.count()? && a.same(b)?,
        _ => false,
    })
}

/// Whether the container's part of the player's window shows these slots.
fn shows(ctx: &Ctx<'_>, player: Uuid, place: Place) -> Result<bool> {
    let held = place.read(ctx)?;
    let size = holder::menu_size(ctx, player)? as usize;
    if size != held.len() + 36 {
        return Ok(false);
    }
    let count = u32::try_from(held.len()).unwrap_or(0);
    let shown = holder::menu_slots(ctx, player, count)?;
    for (a, b) in shown.iter().zip(&held) {
        if !alike(a, b)? {
            return Ok(false);
        }
    }
    Ok(true)
}

/// What the window a player just opened shows: the block that opened it, or an entity.
pub fn of_window(
    ctx: &Ctx<'_>,
    player: Uuid,
    menu_type: &str,
    block_at: Option<BlockPos>,
    clicked: Option<Uuid>,
) -> Result<Option<Target>> {
    let candidates = match block_at {
        Some(pos) => {
            let world = Player::new(player).info()?.world;
            block(ctx, world, pos, player)?.into_iter().collect()
        }
        None => entity(ctx, player, clicked)?,
    };
    for target in candidates {
        if container::shown_in(menu_type, target.kind) && shows(ctx, player, target.place)? {
            return Ok(Some(target));
        }
    }
    Ok(None)
}
