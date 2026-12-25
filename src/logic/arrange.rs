//! Where every item goes. Nothing here creates or destroys items: the results only say which
//! stack a slot is copied from and how many it holds, and [`conserves`] proves that the totals
//! stay.

use std::collections::BTreeMap;

/// A stack as the arranging sees it: stacks of one `group` are the same item with the same
/// components.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stack {
    pub group: usize,
    pub count: u32,
    /// The most one slot takes.
    pub max: u32,
    /// Another plugin holds it in its slot.
    pub held: bool,
}

/// What a slot holds afterwards: `count` items like those of the slot `from` had before
/// (`side` 0 is the first of the two areas of a transfer, else 0).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cell {
    pub side: usize,
    pub from: usize,
    pub stack: Stack,
}

/// The contents of an area, one entry per slot.
pub type Cells = Vec<Option<Cell>>;

/// The cells of an area before anything moved.
pub fn cells(side: usize, slots: &[Option<Stack>]) -> Cells {
    slots
        .iter()
        .enumerate()
        .map(|(from, slot)| slot.map(|stack| Cell { side, from, stack }))
        .collect()
}

/// Stacks above their maximum stay where they are: writing them would cut them. So do held
/// ones.
fn fixed(cell: Option<&Cell>) -> bool {
    cell.is_some_and(|c| c.stack.held || c.stack.count > c.stack.max || c.stack.count == 0)
}

/// Stacks encoding to more bytes than this are only told apart by those bytes.
const HEAVY: usize = 4096;

/// Whether two stacks of one type are the same item. Equal bytes (count aside) always are.
/// Small stacks with different bytes may still be (maps have no order), so `compare` asks the
/// server. It copies both stacks each time, which stalls a tick for shulker boxes full of
/// books: heavy ones with different bytes count as different, and are then never merged.
pub fn alike<E>(a: &[u8], b: &[u8], compare: impl FnOnce() -> Result<bool, E>) -> Result<bool, E> {
    if a == b {
        return Ok(true);
    }
    Ok(a.len() <= HEAVY && b.len() <= HEAVY && compare()?)
}

/// For each of `groups` groups, the first slot [`sort`] takes a stack of it from;
/// `usize::MAX` for a group without one.
pub fn firsts(cells: &Cells, groups: usize) -> Vec<usize> {
    let mut firsts = vec![usize::MAX; groups];
    for (slot, cell) in cells.iter().enumerate() {
        if let Some(cell) = cell.as_ref().filter(|c| !fixed(Some(c)))
            && let Some(first) = firsts.get_mut(cell.stack.group)
        {
            *first = slot.min(*first);
        }
    }
    firsts
}

/// Sorts an area: equal stacks are merged and put in the order of their groups, `rank[group]`
/// being a group's place.
pub fn sort(before: &Cells, rank: &[usize]) -> Cells {
    let mut groups: BTreeMap<usize, (u32, Cell)> = BTreeMap::new();
    for cell in before.iter().flatten().filter(|c| !fixed(Some(c))) {
        let place = rank.get(cell.stack.group).copied().unwrap_or(usize::MAX);
        groups
            .entry(place)
            .and_modify(|(total, _)| *total += cell.stack.count)
            .or_insert((cell.stack.count, *cell));
    }
    let mut stacks = groups.into_values().flat_map(|(total, cell)| {
        let max = cell.stack.max.max(1);
        let count = total.div_ceil(max);
        (0..count).map(move |i| {
            let count = if i + 1 < count { max } else { total - max * i };
            Cell {
                stack: Stack {
                    count,
                    ..cell.stack
                },
                ..cell
            }
        })
    });
    before
        .iter()
        .map(|slot| {
            if fixed(slot.as_ref()) {
                *slot
            } else {
                stacks.next()
            }
        })
        .collect()
}

/// Which items a transfer moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Which {
    All,
    /// Only kinds the destination already holds.
    Matching,
}

/// Moves stacks of `source` into `target`: onto equal stacks first, then into empty slots. What
/// does not fit stays. `accepts` says which groups the target takes at all, `limit` how many
/// items one of its slots takes.
pub fn transfer(
    source: &mut Cells,
    target: &mut Cells,
    which: Which,
    limit: u32,
    accepts: impl Fn(usize) -> bool,
) {
    let held: Vec<usize> = target.iter().flatten().map(|c| c.stack.group).collect();
    for slot in source.iter_mut() {
        let Some(mut cell) = *slot else { continue };
        let group = cell.stack.group;
        if fixed(Some(&cell))
            || !accepts(group)
            || which == Which::Matching && !held.contains(&group)
        {
            continue;
        }
        for other in target.iter_mut().flatten() {
            if other.stack.group == group && !fixed(Some(other)) {
                let room = other.stack.max.saturating_sub(other.stack.count);
                let moved = cell.stack.count.min(room);
                other.stack.count += moved;
                cell.stack.count -= moved;
            }
        }
        for free in target.iter_mut().filter(|t| t.is_none()) {
            if cell.stack.count == 0 {
                break;
            }
            let max = cell.stack.max.min(limit).max(1);
            let moved = cell.stack.count.min(max);
            cell.stack.count -= moved;
            *free = Some(Cell {
                stack: Stack {
                    count: moved,
                    max,
                    ..cell.stack
                },
                ..cell
            });
        }
        *slot = (cell.stack.count > 0).then_some(cell);
    }
}

fn totals<'a>(areas: impl IntoIterator<Item = &'a Cells>) -> BTreeMap<usize, u64> {
    let mut totals = BTreeMap::new();
    for cell in areas.into_iter().flatten().flatten() {
        *totals.entry(cell.stack.group).or_insert(0) += u64::from(cell.stack.count);
    }
    totals
}

/// Whether the areas hold exactly the items they held before, and no stack grew above its
/// maximum.
pub fn conserves(before: &[&Cells], after: &[&Cells]) -> bool {
    let grown = before
        .iter()
        .zip(after)
        .flat_map(|(b, a)| b.iter().zip(a.iter()))
        .any(|(b, a)| a != b && fixed(a.as_ref()));
    !grown && totals(before.iter().copied()) == totals(after.iter().copied())
}

/// Whether a slot must be written: it holds another group or count than before.
pub fn changed(before: Option<&Cell>, after: Option<&Cell>) -> bool {
    before.map(|c| c.stack) != after.map(|c| c.stack)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(slots: &[(usize, u32)]) -> Cells {
        let stacks: Vec<Option<Stack>> = slots
            .iter()
            .map(|&(group, count)| {
                (count > 0).then_some(Stack {
                    group,
                    count,
                    max: 64,
                    held: false,
                })
            })
            .collect();
        cells(0, &stacks)
    }

    fn view(cells: &Cells) -> Vec<(usize, u32)> {
        cells
            .iter()
            .map(|c| c.map_or((0, 0), |c| (c.stack.group, c.stack.count)))
            .collect()
    }

    #[test]
    fn equal_stacks_merge_and_follow_the_ranks() {
        let before = area(&[(1, 40), (0, 0), (0, 5), (1, 40), (0, 60)]);
        let after = sort(&before, &[1, 0]);
        assert_eq!(view(&after), [(1, 64), (1, 16), (0, 64), (0, 1), (0, 0)]);
        assert!(conserves(&[&before], &[&after]));
    }

    #[test]
    fn oversized_stacks_stay_where_they_are() {
        let before = area(&[(1, 10), (0, 99), (1, 10)]);
        let after = sort(&before, &[0, 1]);
        assert_eq!(view(&after), [(1, 20), (0, 99), (0, 0)]);
        assert!(conserves(&[&before], &[&after]));
    }

    #[test]
    fn only_small_stacks_with_other_bytes_are_compared() {
        let heavy = vec![1; HEAVY + 1];
        let mut other = heavy.clone();
        other[HEAVY] = 2;
        let never = || -> Result<bool, ()> { panic!("not asked") };
        assert_eq!(alike(&heavy, &heavy.clone(), never), Ok(true));
        assert_eq!(alike(&heavy, &other, never), Ok(false));
        assert_eq!(alike(&[1], &heavy, never), Ok(false));
        assert_eq!(alike(&[1], &[2], || Ok::<_, ()>(true)), Ok(true));
        assert_eq!(alike(&[1], &[2], || Ok::<_, ()>(false)), Ok(false));
    }

    #[test]
    fn held_stacks_are_neither_moved_nor_filled_up() {
        let mut before = area(&[(1, 10), (0, 5), (0, 3)]);
        if let Some(cell) = before[1].as_mut() {
            cell.stack.held = true;
        }
        assert_eq!(view(&sort(&before, &[0, 1])), [(0, 3), (0, 5), (1, 10)]);
        let (mut source, mut target) = (area(&[(0, 7)]), before.clone());
        target[2] = None;
        transfer(&mut source, &mut target, Which::Matching, 64, |_| true);
        assert_eq!(view(&target), [(1, 10), (0, 5), (0, 7)]);
    }

    #[test]
    fn equal_groups_sorted_again_stay_put() {
        // Groups 0 and 1 are equal to the method; the oversized stack of group 1 lies before
        // the place group 0 moves to.
        let tied = |cells: &Cells| {
            let ranks = crate::logic::key::ranks(&["b", "b", "a"], &firsts(cells, 3));
            sort(cells, &ranks)
        };
        let once = tied(&area(&[(0, 1), (1, 99), (1, 1), (2, 1)]));
        assert_eq!(view(&once), [(2, 1), (1, 99), (0, 1), (1, 1)]);
        assert_eq!(view(&tied(&once)), view(&once));
    }

    #[test]
    fn sorting_twice_changes_nothing() {
        let rank = [2, 0, 1];
        let once = sort(&area(&[(0, 3), (1, 64), (2, 1), (1, 7), (0, 64)]), &rank);
        let twice = sort(&once, &rank);
        assert!(
            once.iter()
                .zip(&twice)
                .all(|(a, b)| !changed(a.as_ref(), b.as_ref()))
        );
    }

    #[test]
    fn every_mix_of_stacks_is_conserved() {
        let mut seed = 7u64;
        for _ in 0..2000 {
            let mut next = |limit: u64| {
                seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
                (seed >> 33) % limit
            };
            let stacks: Vec<(usize, u32)> = (0..27)
                .map(|_| {
                    let group = next(5) as usize;
                    (group, if next(3) == 0 { 0 } else { next(80) as u32 })
                })
                .collect();
            let before = area(&stacks);
            let after = sort(&before, &[4, 2, 0, 1, 3]);
            assert!(conserves(&[&before], &[&after]), "{stacks:?}");
            let mut from = before.clone();
            let mut to = area(&stacks.iter().rev().copied().collect::<Vec<_>>());
            let old = (from.clone(), to.clone());
            transfer(&mut from, &mut to, Which::All, 64, |group| group != 3);
            assert!(conserves(&[&old.0, &old.1], &[&from, &to]), "{stacks:?}");
        }
    }

    #[test]
    fn a_transfer_fills_stacks_then_free_slots_and_keeps_the_rest() {
        let mut from = area(&[(0, 50), (1, 5), (0, 50)]);
        let mut to = area(&[(0, 60), (0, 0)]);
        transfer(&mut from, &mut to, Which::All, 64, |_| true);
        assert_eq!(view(&to), [(0, 64), (0, 64)]);
        assert_eq!(view(&from), [(0, 0), (1, 5), (0, 32)]);
    }

    #[test]
    fn a_target_with_smaller_slots_takes_less_per_slot() {
        let mut from = area(&[(0, 40)]);
        let mut to = area(&[(0, 0), (0, 0)]);
        transfer(&mut from, &mut to, Which::All, 16, |_| true);
        assert_eq!(view(&to), [(0, 16), (0, 16)]);
        assert_eq!(view(&from), [(0, 8)]);
    }

    #[test]
    fn matching_moves_only_what_is_there_already() {
        let mut from = area(&[(0, 5), (1, 5)]);
        let mut to = area(&[(1, 1), (0, 0)]);
        transfer(&mut from, &mut to, Which::Matching, 64, |_| true);
        assert_eq!(view(&from), [(0, 5), (0, 0)]);
        assert_eq!(view(&to), [(1, 6), (0, 0)]);
    }

    #[test]
    fn a_loss_or_a_copy_is_noticed() {
        let before = area(&[(0, 5)]);
        assert!(!conserves(&[&before], &[&area(&[(0, 4)])]));
        assert!(!conserves(&[&before], &[&area(&[(1, 5)])]));
    }
}
