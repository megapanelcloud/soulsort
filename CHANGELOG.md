# Changelog

## 0.1.1

- A chest full of shulker boxes full of books no longer stalls the server for half a second per sort. Items the
  sorting method holds equal keep the order they have, instead of being ordered by their whole data.
- Items another plugin marked with its own data stay where they are in a player's inventory; new `[keep]`
  settings.
- Chest minecarts and boats are sorted, filled and emptied only where the protections allow it.
- `/isort <player>` exists only for those with `soulsort.admin`, so its answer no longer tells who is hidden.
- A failed move gives the source its items back even when the destination cannot be restored.
- Values of other plugins' placeholders are shown as written, never read as MiniMessage tags.
- The README no longer asks to unpack the `.soul` file.

When updating: an existing `config.toml` does not get the `[keep]` section by itself. Its defaults apply all the
same; to change them, add the section yourself.

## 0.1.0

First version, for Soulshale 0.1.0-beta.39+mc26.4.1.

- Sorting of chests, barrels, shulker boxes, ender chests, chest minecarts and boats and the own inventory:
  by Shift-click or double-click on an empty slot (middle click in creative mode), on closing or opening, or by
  left-clicking a closed container.
- Filling and emptying a container by clicking beside its window.
- A settings menu per player, `/sort` and `/isort`.
- Category files and sorting method of ChestSort.
- English and German, two placeholders; the texts may use other plugins' placeholders.
- One lock per player for everything that sorts or moves, longer after slow work.
