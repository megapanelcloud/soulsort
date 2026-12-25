//! Reading and writing the slots of a container or of a player, always all in one callback on
//! the owner of the holder: nothing else can touch the slots in between.

use soulshale_plugin::abi::inventories::{Holder, holder};
use soulshale_plugin::abi::{self, BlockPos, Uuid, WorldHandle, item_stack};
use soulshale_plugin::{Ctx, ErrorCode, ItemStack, Result, raw};

/// The slots of an ender chest.
const ENDER_SLOTS: u32 = 27;
/// What one slot takes unless a plugin lowered it.
const SLOT_LIMIT: u32 = 99;

/// A run of slots.
#[derive(Clone, Copy, Debug)]
pub enum Place {
    /// The container of a block; a double chest is one of 54 slots.
    Block { world: WorldHandle, pos: BlockPos },
    /// A chest minecart or chest boat.
    Entity(Uuid),
    /// `len` slots of a player's inventory from `first` on.
    Player { player: Uuid, first: u32, len: u32 },
    /// A player's ender chest.
    Ender(Uuid),
}

fn record(kind: u32, entity: Uuid, world: WorldHandle, pos: BlockPos) -> Holder {
    Holder {
        size: abi::size_of::<Holder>(),
        kind,
        entity,
        pos,
        world,
        container: 0,
    }
}

const NOWHERE: (WorldHandle, BlockPos) = (
    WorldHandle {
        index: 0,
        generation: 0,
    },
    BlockPos { x: 0, y: 0, z: 0 },
);

fn of_entity(kind: u32, entity: Uuid) -> Holder {
    record(kind, entity, NOWHERE.0, NOWHERE.1)
}

/// An empty stack.
pub fn empty() -> ItemStack {
    ItemStack::from_handle(item_stack::EMPTY)
}

/// Copies of the first `count` slots of a player's open window.
pub fn menu_slots(ctx: &Ctx<'_>, player: Uuid, count: u32) -> Result<Vec<ItemStack>> {
    read_holder(ctx, &of_entity(holder::MENU, player), 0, count)
}

/// The number of slots of a player's open window, the player's 36 included.
pub fn menu_size(ctx: &Ctx<'_>, player: Uuid) -> Result<u32> {
    raw::inventories::holder_size(ctx, &of_entity(holder::MENU, player))
}

fn read_holder(ctx: &Ctx<'_>, holder: &Holder, first: u32, count: u32) -> Result<Vec<ItemStack>> {
    let mut out = vec![item_stack::EMPTY; count as usize];
    raw::inventories::slots(ctx, holder, first, &mut out)?;
    Ok(out.into_iter().map(ItemStack::from_handle).collect())
}

impl Place {
    /// The holder and the number of its first slot, for all but the ender chest.
    fn holder(self) -> Option<(Holder, u32)> {
        match self {
            Place::Block { world, pos } => Some((record(holder::BLOCK, NOWHERE_ID, world, pos), 0)),
            Place::Entity(entity) => Some((of_entity(holder::ENTITY, entity), 0)),
            Place::Player { player, first, .. } => Some((of_entity(holder::ENTITY, player), first)),
            Place::Ender(_) => None,
        }
    }

    pub fn read(self, ctx: &Ctx<'_>) -> Result<Vec<ItemStack>> {
        match (self, self.holder()) {
            (Place::Ender(player), _) => (0..ENDER_SLOTS)
                .map(|i| ctx.entity(player).slot(&format!("enderchest.{i}")))
                .collect(),
            (Place::Player { len, .. }, Some((holder, first))) => {
                read_holder(ctx, &holder, first, len)
            }
            (_, Some((holder, first))) => {
                let size = raw::inventories::holder_size(ctx, &holder)?;
                read_holder(ctx, &holder, first, size)
            }
            (_, None) => Ok(Vec::new()),
        }
    }

    /// The most items one of its slots takes: other plugins may lower it for a block.
    pub fn limit(self, ctx: &Ctx<'_>) -> Result<u32> {
        let Some((holder, _)) = self
            .holder()
            .filter(|_| matches!(self, Place::Block { .. }))
        else {
            return Ok(SLOT_LIMIT);
        };
        match raw::inventories::holder_max_stack(ctx, &holder) {
            // Soulshale beta.39 answers `WrongOwner` for a hopper, on its own owner too.
            Err(e) if matches!(e.code(), ErrorCode::Unsupported | ErrorCode::WrongOwner) => {
                Ok(SLOT_LIMIT)
            }
            other => other,
        }
    }

    /// Writes the given slots (in rising order), neighbours in one call.
    pub fn write(self, ctx: &Ctx<'_>, slots: &[(usize, ItemStack)]) -> Result<()> {
        if let Place::Ender(player) = self {
            for (slot, stack) in slots {
                ctx.entity(player)
                    .set_slot(&format!("enderchest.{slot}"), stack)?;
            }
            return Ok(());
        }
        let Some((holder, first)) = self.holder() else {
            return Ok(());
        };
        for run in slots.chunk_by(|a, b| a.0 + 1 == b.0) {
            let Some((start, _)) = run.first() else {
                continue;
            };
            let start = u32::try_from(*start).unwrap_or(u32::MAX);
            let handles: Vec<abi::ItemStack> = run.iter().map(|(_, s)| s.handle()).collect();
            raw::inventories::set_slots(ctx, &holder, first.saturating_add(start), &handles)?;
        }
        Ok(())
    }
}

const NOWHERE_ID: Uuid = Uuid::from_u128(0);
