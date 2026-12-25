# Configuration

`plugins/soulsort/config.toml` is written at the first start. `/sort reload` reads it, the category files and
the texts again. A file that cannot be read is reported and the previous settings stay.

## `[automatic]`

| Key | Default | Meaning |
|---|---|---|
| `containers` | `true` | Players may have containers sorted automatically |
| `inventory` | `true` | Players may have their inventory sorted automatically |
| `containers-by-default` | `false` | What a player has who never chose. `true` rearranges hand-sorted chests of everybody |
| `inventory-by-default` | `false` | The same for the inventory |
| `when` | `"close"` | `"close"`, `"open"` or `"both"` |
| `hint` | `true` | Tell a player once per visit how to change automatic sorting |

The inventory is always sorted when it is closed.

## `[hotkeys]`

`enabled` turns all sorting clicks off at once. `middle-click`, `shift-click`, `double-click` and
`shift-right-click` are what a new player starts with. A Minecraft client sends middle clicks only in creative
mode, so Shift-click and double-click are the ways to sort in survival.

`cooldown` is the time in milliseconds between two sorts or moves of one player, whatever triggers them: a
sorting click, a click beside the window, a left click on a closed container, closing or opening, and `/isort`.
If the player's last sort or move took long, the lock lasts ten times that long instead, so that one heavy
container cannot slow the server down. A trigger during the lock does nothing; the second click of a double
click beside the window still works.

## `[transfer]` and `[left-click]`

`enabled` offers filling and emptying, or the left click on a closed container, at all;
`fill-by-default`, `empty-by-default` and `on-by-default` are what a new player starts with.

## `[sorting]`

`method` is a list of parts; items are compared by the first part, equal ones by the next. Items that are equal
in all of them, but not the same, keep the order the container has them in, so sorting again changes nothing.

| Part | Sorts by |
|---|---|
| `category` | the category file that takes the item |
| `keepCategoryOrder` | the line in that file |
| `itemsFirst`, `blocksFirst` | whether the item places a block |
| `tier` | the material of tools and armour |
| `name` | the name, with colours and wood types behind it, then enchantments and potions |
| `color` | the colour or wood type |
| `customName` | the name given at an anvil |
| `lore` | the lore |

`disabled-worlds` lists worlds, by name or dimension, without automatic and left-click sorting. Hotkeys and
commands still work there.

## `[keep]`

Other plugins may hold items in a player's inventory, a menu compass for example. SoulSort writes slots
directly, so such a plugin is not asked. These items therefore stay in their slot: they are not sorted, not
moved into a container, and nothing is stacked onto them. In chests and other containers everything is sorted.

| Key | Default | Meaning |
|---|---|---|
| `plugin-items` | `true` | Items that carry data of a plugin (Bukkit's persistent data) stay |
| `movable-plugins` | `["soulcrates", "souleco", "soulharvest", "soulsilk", "talismans", "ecoitems"]` | Plugins whose marked items are ordinary items; the name is the part before the `:` of their data keys |
| `items` | `[]` | Item types that always stay, e.g. `["minecraft:compass"]`, for items a plugin knows by name or type only |

If items of a plugin no longer sort, and that plugin does not hold them in place, add it to `movable-plugins`.

## `[feedback]`

`action-bar` shows a short line after a click or command; `sound` plays a quiet page turn when something moved.

## Category files

`plugins/soulsort/categories/*.txt`, in the order of their file names; the first file that takes an item
wins, and items no file takes come last. The format is that of ChestSort:

```
# A comment
sticky=true
bow
*_sword
music_disc_*
```

A line is an item id without `minecraft:`; `*` stands for anything at the start or end. With `sticky=true`
the items keep the order of the lines. To get the default files back, delete the folder and reload.
