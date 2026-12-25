//! Sorting and moving: read the stacks, let `logic` place them, prove that nothing is lost or
//! copied, then write what changed.

use soulshale_plugin::abi::block_state;
use soulshale_plugin::{Ctx, Error, ErrorCode, ItemStack, Key, Result, item_type, raw};

use crate::holder::{Place, empty};
use crate::logic::arrange::{self, Cells, Stack, Which};
use crate::logic::category::Category;
use crate::logic::keep::Keep;
use crate::logic::key::{self, Facts, Part};
use crate::logic::snbt;

/// One stack of a group, its encoded form and its largest stack size.
struct Group {
    stack: ItemStack,
    kind: Key,
    wire: Vec<u8>,
    max: u32,
}

/// The different items met so far: stacks of one group are alike.
#[derive(Default)]
struct Groups {
    list: Vec<Group>,
}

impl Groups {
    fn of(&mut self, stack: &ItemStack) -> Result<(usize, u32)> {
        let kind = stack.kind()?;
        let wire = encoded(stack)?;
        for (group, other) in self.list.iter().enumerate() {
            if other.kind == kind && arrange::alike(&other.wire, &wire, || other.stack.same(stack))?
            {
                return Ok((group, other.max));
            }
        }
        let max = snbt::number(&component(stack, "minecraft:max_stack_size")?).unwrap_or(1);
        self.list.push(Group {
            stack: stack.try_clone()?,
            kind,
            wire,
            max,
        });
        Ok((self.list.len() - 1, max))
    }
}

/// Everything a stack holds as bytes, its count aside.
fn encoded(stack: &ItemStack) -> Result<Vec<u8>> {
    let one = stack.try_clone()?;
    one.set_count(1)?;
    raw::items::to_wire(one.handle())
}

/// The SNBT of a component, empty when the stack has none.
fn component(stack: &ItemStack, name: &str) -> Result<String> {
    match stack.component(name) {
        Err(e) if e.code() == ErrorCode::NotFound => Ok(String::new()),
        other => other,
    }
}

/// The stacks of a place as they were read.
struct Area {
    place: Place,
    stacks: Vec<ItemStack>,
    cells: Cells,
    limit: u32,
}

/// Whether another plugin's claim keeps the stack in its slot.
fn held(stack: &ItemStack, keep: &Keep) -> Result<bool> {
    let id = if keep.items.is_empty() {
        String::new()
    } else {
        stack.kind()?.name()?
    };
    // Reading the data keys writes out the whole stack: only for stacks that have any.
    let keys = if keep.plugin_items && !component(stack, "minecraft:custom_data")?.is_empty() {
        stack.data_keys()?
    } else {
        Vec::new()
    };
    Ok(keep.holds(&id, &keys))
}

/// Reads a place. With `keep`, the stacks it names stay in a player's inventory.
fn read(
    ctx: &Ctx<'_>,
    place: Place,
    side: usize,
    groups: &mut Groups,
    keep: &Keep,
) -> Result<Area> {
    let stacks = place.read(ctx)?;
    let limit = place.limit(ctx)?;
    let mut slots = Vec::with_capacity(stacks.len());
    for stack in &stacks {
        if stack.is_empty() {
            slots.push(None);
            continue;
        }
        let (group, max) = groups.of(stack)?;
        slots.push(Some(Stack {
            group,
            count: stack.count()?,
            max: max.min(limit),
            held: matches!(place, Place::Player { .. }) && held(stack, keep)?,
        }));
    }
    Ok(Area {
        place,
        cells: arrange::cells(side, &slots),
        stacks,
        limit,
    })
}

fn facts(stack: &ItemStack, kind: Key) -> Result<Facts> {
    let mut enchantments = snbt::enchantments(&component(stack, "minecraft:enchantments")?);
    let stored = component(stack, "minecraft:stored_enchantments")?;
    enchantments.extend(snbt::enchantments(&stored));
    Ok(Facts {
        id: kind.name()?,
        block: item_type(kind)?.block_state != block_state::NONE,
        custom_name: snbt::plain_text(&component(stack, "minecraft:custom_name")?),
        lore: snbt::plain_text(&component(stack, "minecraft:lore")?),
        enchantments,
        potion: snbt::potion(&component(stack, "minecraft:potion_contents")?),
    })
}

/// The place of every group in the sorted order. Groups the sorting method holds equal keep the
/// order `cells` has them in, so that sorting again changes nothing. Their whole data is not
/// compared: writing out a shulker box full of books stalls the server.
fn ranks(
    groups: &Groups,
    cells: &Cells,
    method: &[Part],
    categories: &[Category],
) -> Result<Vec<usize>> {
    let mut keys = Vec::with_capacity(groups.list.len());
    for group in &groups.list {
        let facts = facts(&group.stack, group.kind)?;
        keys.push((key::key(method, categories, &facts), facts.id));
    }
    Ok(key::ranks(&keys, &arrange::firsts(cells, keys.len())))
}

/// A new stack for every slot of `after` that differs from the area's.
fn changes(area: &Area, after: &Cells, sources: &[&Area]) -> Result<Vec<(usize, ItemStack)>> {
    let mut changes = Vec::new();
    for (slot, (old, new)) in area.cells.iter().zip(after).enumerate() {
        if !arrange::changed(old.as_ref(), new.as_ref()) {
            continue;
        }
        let stack = match new {
            None => empty(),
            Some(cell) => {
                let source = sources
                    .get(cell.side)
                    .and_then(|a| a.stacks.get(cell.from))
                    .ok_or_else(|| Error::msg("a stack without a source"))?;
                let stack = source.try_clone()?;
                stack.set_count(cell.stack.count)?;
                stack
            }
        };
        changes.push((slot, stack));
    }
    Ok(changes)
}

/// The stacks the area had in the given slots, to put them back.
fn originals(area: &Area, changes: &[(usize, ItemStack)]) -> Result<Vec<(usize, ItemStack)>> {
    changes
        .iter()
        .map(|(slot, _)| {
            let stack = match area.stacks.get(*slot).filter(|s| !s.is_empty()) {
                Some(stack) => stack.try_clone()?,
                None => empty(),
            };
            Ok((*slot, stack))
        })
        .collect()
}

/// Writes and reads back, so that a slot that cut or refused a stack does not go unnoticed.
fn store(ctx: &Ctx<'_>, place: Place, slots: &[(usize, ItemStack)]) -> Result<()> {
    place.write(ctx, slots)?;
    let now = place.read(ctx)?;
    for (slot, stack) in slots {
        let kept = match now.get(*slot) {
            Some(found) if found.is_empty() => stack.is_empty(),
            Some(found) => !stack.is_empty() && found.count()? == stack.count()?,
            None => false,
        };
        if !kept {
            return Err(Error::msg("a slot did not take its stack"));
        }
    }
    Ok(())
}

/// Sorts a place; whether anything moved.
pub fn sort(
    ctx: &Ctx<'_>,
    place: Place,
    method: &[Part],
    cats: &[Category],
    keep: &Keep,
) -> Result<bool> {
    let mut groups = Groups::default();
    let area = read(ctx, place, 0, &mut groups, keep)?;
    let after = arrange::sort(&area.cells, &ranks(&groups, &area.cells, method, cats)?);
    if !arrange::conserves(&[&area.cells], &[&after]) {
        return Err(Error::msg(
            "sorting would lose or copy items; nothing was changed",
        ));
    }
    let new = changes(&area, &after, &[&area])?;
    if new.is_empty() {
        return Ok(false);
    }
    let old = originals(&area, &new)?;
    if let Err(e) = store(ctx, place, &new) {
        place.write(ctx, &old)?;
        return Err(e);
    }
    Ok(true)
}

/// Moves stacks from one place into another; whether anything moved.
pub fn transfer(
    ctx: &Ctx<'_>,
    from: Place,
    to: Place,
    which: Which,
    refuse_shulkers: bool,
    keep: &Keep,
) -> Result<bool> {
    let mut groups = Groups::default();
    let source = read(ctx, from, 0, &mut groups, keep)?;
    let target = read(ctx, to, 1, &mut groups, keep)?;
    let mut refused = Vec::new();
    for group in &groups.list {
        refused.push(refuse_shulkers && group.kind.name()?.ends_with("shulker_box"));
    }
    let (mut left, mut filled) = (source.cells.clone(), target.cells.clone());
    arrange::transfer(&mut left, &mut filled, which, target.limit, |group| {
        !refused.get(group).copied().unwrap_or(false)
    });
    if !arrange::conserves(&[&source.cells, &target.cells], &[&left, &filled]) {
        return Err(Error::msg(
            "moving would lose or copy items; nothing was changed",
        ));
    }
    let sources = [&source, &target];
    let take = changes(&source, &left, &sources)?;
    let give = changes(&target, &filled, &sources)?;
    if take.is_empty() {
        return Ok(false);
    }
    let back = originals(&source, &take)?;
    let undo = originals(&target, &give)?;
    // Take first, then give; if either fails, what was changed is put back.
    if let Err(e) = store(ctx, source.place, &take) {
        source.place.write(ctx, &back)?;
        return Err(e);
    }
    if let Err(e) = store(ctx, target.place, &give) {
        // Each side on its own: the source gets its stacks back even if the target fails.
        for (place, old) in [(target.place, &undo), (source.place, &back)] {
            if let Err(failed) = place.write(ctx, old) {
                soulshale_plugin::error!("stacks could not be put back into {place:?}: {failed}");
            }
        }
        return Err(e);
    }
    Ok(true)
}
