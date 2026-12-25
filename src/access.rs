//! Who may have a container sorted: the protection plugins are asked as for opening it, and
//! players who only watch never sort.

use soulshale_plugin::abi::{BlockPos, game_mode};
use soulshale_plugin::services::{self, Action};
use soulshale_plugin::{Ctx, DataHolder as _, Player, Result, Uuid, World, WorldHandle};

use crate::logic::snbt;
use crate::state::State;
use crate::target;

/// The sign data of `SoulMarket`'s shops.
const SHOP_DATA: &str = "soulmarket:shop";

/// Whether the player takes part: spectators and adventurers never change containers.
pub fn builds(player: Uuid) -> Result<bool> {
    let mode = Player::new(player).info()?.game_mode;
    Ok(mode == game_mode::SURVIVAL || mode == game_mode::CREATIVE)
}

/// Whether the world is one of `sorting.disabled-worlds`.
pub fn disabled(state: &State, world: WorldHandle) -> bool {
    let loaded = state.loaded();
    let names = &loaded.settings.sorting.disabled_worlds;
    if names.is_empty() {
        return false;
    }
    let dimension = World(world).dimension().unwrap_or_default();
    names.iter().any(|name| {
        *name == dimension
            || World::find(name).is_ok_and(|found| {
                (found.0.index, found.0.generation) == (world.index, world.generation)
            })
    })
}

/// Whether a shop of `SoulMarket` hangs on or stands on the block.
fn is_shop(ctx: &Ctx<'_>, world: WorldHandle, pos: BlockPos) -> bool {
    let around = [(1, 0, 0), (-1, 0, 0), (0, 0, 1), (0, 0, -1), (0, 1, 0)];
    around.iter().any(|(x, y, z)| {
        let at = BlockPos {
            x: pos.x + x,
            y: pos.y + y,
            z: pos.z + z,
        };
        // Blocks without a block entity have no data: not a shop.
        let data = ctx
            .world(world)
            .block_entity_at(at)
            .get_data::<String>(SHOP_DATA);
        matches!(data, Ok(Some(_)))
    })
}

/// Whether the protections let the player use the chest of a minecart or boat where it is.
pub fn may_use_entity(ctx: &Ctx<'_>, player: Uuid, entity: Uuid) -> Result<bool> {
    let at = ctx.entity(entity).location()?;
    let block = |value: f64| value.floor() as i32;
    let pos = BlockPos {
        x: block(at.pos.x),
        y: block(at.pos.y),
        z: block(at.pos.z),
    };
    services::may(Some(player), Action::Interact, World(at.world), pos)
}

/// Whether the player may use every half of the container block.
pub fn may_use(
    state: &State,
    ctx: &Ctx<'_>,
    player: Uuid,
    world: WorldHandle,
    pos: BlockPos,
) -> Result<bool> {
    let dimension = World(world).dimension()?;
    for half in target::halves(ctx, world, pos)? {
        if !services::may(Some(player), Action::Interact, World(world), half)? {
            return Ok(false);
        }
        let id = snbt::uuid(player.to_u128());
        let question = format!("{id} {} {} {} {dimension}", half.x, half.y, half.z);
        // True means a handler cancelled the question: the lock says no.
        if ctx.fire(state.lock_check, question.as_bytes())? {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Whether a click on the closed block may sort it: as [`may_use`], and neither a shop nor
/// locked with a key the player does not hold.
pub fn may_sort_closed(
    state: &State,
    ctx: &Ctx<'_>,
    player: Uuid,
    world: WorldHandle,
    pos: BlockPos,
) -> Result<bool> {
    let hand = ctx.entity(player).slot("weapon.mainhand")?;
    for half in target::halves(ctx, world, pos)? {
        if is_shop(ctx, world, half) || !unlocks(ctx, world, half, &hand)? {
            return Ok(false);
        }
    }
    may_use(state, ctx, player, world, pos)
}

fn unlocks(
    ctx: &Ctx<'_>,
    world: WorldHandle,
    pos: BlockPos,
    hand: &soulshale_plugin::ItemStack,
) -> Result<bool> {
    soulshale_plugin::raw::menu_targets::unlocks(ctx, world, pos, hand.handle())
}
