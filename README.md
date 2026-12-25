<img src="docs/images/icon.png" width="96" align="right" alt="">

# SoulSort

Tidy chests by themselves on [Soulshale](https://github.com/hthoene/soulshale) servers: chests, barrels,
shulker boxes and inventories are sorted automatically or with one click. SoulSort is a native port of
[ChestSort](https://github.com/mfnalex/ChestSort) by **mfnalex** (JEFF Media GbR) and keeps its sorting
rules, its category files and its hotkeys.

![A large chest before and after sorting](docs/images/before-after.png)

*The same chest, before and after one click.*

> [!TIP]
> **Need a Minecraft server?** Host your Soulshale server at [MegaPanel](https://megapanel.cloud/): free Soulshale package, plugins, console and backups in one panel.

## What it does

- **One click sorts**: shift-click or double-click an empty slot. The click says what to sort: the container,
  your inventory or your hotbar.
- **By itself, if you like**: each player can have containers sorted when they close them, and their own
  inventory when they close that.
- **Fill and empty**: click beside an open chest to move everything that fits into it, or out of it.
- **Your choice per player**: `/sort` opens a menu with a switch for everything.
- **Your order**: category files decide what comes first; the method is a line in the config.
- **Careful with items**: stacks merge only when they are identical, data included, and never beyond their
  stack size. Every result is checked against what was there before it is written.
- **Leaves held items alone**: an item another plugin marked as its own, a menu compass for example, keeps
  its slot in your inventory ([`[keep]`](docs/CONFIGURATION.md#keep)).

![The settings menu](docs/images/settings.png)

*Every switch is explained in its tooltip.*

## Install

1. Use Soulshale `0.1.0-beta.39+mc26.4.1` or newer.
2. Put `soulsort-<version>.soul` into the server's `plugins/` folder, as it is. The released package is built
   for Linux x86_64; for other platforms build the plugin yourself with `cargo build --release`.
3. Start the server. `config.toml` and `categories/` appear in `plugins/soulsort/`.

To update, replace the `.soul` file; the folder `plugins/soulsort/` with your settings stays. If you unpacked
0.1.0 into that folder, delete `plugin.toml`, `libsoulsort.so` and, unless you changed texts, `lang/` there.

An existing `config.toml` does not get new sections by itself. `[keep]`, new in 0.1.1, applies with its defaults
all the same; to change them, add the section yourself, see [Configuration](docs/CONFIGURATION.md).

No other plugin is needed.

## For players

Automatic sorting starts turned off, so that nobody's hand-made order is lost. Turn it on in `/sort`, or with
`/sort on` and `/isort on`.

| In an open window | What happens |
|---|---|
| Shift-click or shift-right-click an empty slot | sorts that part: container, inventory or hotbar |
| Double-click an empty slot | the same |
| Middle-click an empty slot, **creative mode only** | the same |
| Left click beside the window | adds to the container what it already holds; twice: everything but the hotbar |
| Right click beside the window | takes from it what you already carry; twice: everything |

Left-clicking a closed chest, barrel or shulker box sorts it without opening it.

The two clicks beside the window and the left click on a closed chest start turned off; players turn them on in
`/sort`. A Minecraft client sends middle clicks only in creative mode, where a middle click on an item copies it.

## Commands

![The command help in the chat](docs/images/help.png)

| Command | Permission | What it does |
|---|---|---|
| `/sort`, `/chestsort` | `soulsort.use` | Opens your settings |
| `/sort on`, `off`, `toggle` | `soulsort.automatic` | Automatic sorting of containers |
| `/sort help` | `soulsort.use` | The commands |
| `/isort`, `/invsort`, `/inventorysort` | `soulsort.use.inventory` | Sorts your inventory, not the hotbar |
| `/isort hotbar`, `all`, `inv` | `soulsort.use.inventory` | Sorts the hotbar, both or the inventory |
| `/isort on`, `off`, `toggle` | `soulsort.automatic` | Automatic sorting of your inventory |
| `/isort <player> [hotbar\|all\|inv]` | `soulsort.admin` | Sorts someone's inventory; also from the console |
| `/sort reload` | `soulsort.reload` | Reads config, categories and texts again |
| `/sort reset [player]` | `soulsort.admin` | Gives everybody, or one online player, the defaults again |

`/sort resetplayersettings` is the same as `/sort reset`.

## Permissions

| Node | Default | For |
|---|---|---|
| `soulsort.use` | everyone | Sorting containers and the settings menu |
| `soulsort.use.inventory` | everyone | Sorting the own inventory |
| `soulsort.automatic` | everyone | Automatic sorting |
| `soulsort.hotkey.middleclick` | everyone | Middle click (creative mode) |
| `soulsort.hotkey.shiftclick` | everyone | Shift click |
| `soulsort.hotkey.doubleclick` | everyone | Double click |
| `soulsort.hotkey.shiftrightclick` | everyone | Shift right click |
| `soulsort.hotkey.leftclick` | everyone | Filling: left click beside the window |
| `soulsort.hotkey.rightclick` | everyone | Emptying: right click beside the window |
| `soulsort.hotkey.outside` | everyone | Left click on a closed container |
| `soulsort.reload` | operators | `/sort reload` |
| `soulsort.admin` | operators | `/sort reset`, `/isort <player>` |

## Settings

`plugins/soulsort/config.toml` explains itself; [docs/CONFIGURATION.md](docs/CONFIGURATION.md) has the details,
also on the category files. To change texts, copy `lang/en_us.json` or `lang/de_de.json` out of the package
(it is a zip file) into `plugins/soulsort/lang/` and edit it there; players see the texts in their game's
language, and they may hold placeholders of other plugins.

Sorting and moving cost server time, so each player has one lock for all of their triggers (clicks, closing and
opening, `/isort`): `hotkeys.cooldown`, 200 ms by default, and ten times as long as their last sort or move
took if that is more. A trigger during the lock does nothing.

After the plugin is turned off and on again (not after `/sort reload`), players who stayed online read English
until their client sends its settings again, for example when they rejoin: Soulshale has no way to ask for a
player's language. A development reload (`soulshale plugin reload soulsort`) keeps languages and open
containers.

## Placeholders

With [soulshale-placeholders](https://github.com/MobilGame06/soulshale-placeholders):

| Placeholder | Value | Example |
|---|---|---|
| `%soulsort_sortingenabled%` | whether the player has containers sorted automatically | `true` |
| `%soulsort_invsortingenabled%` | the same for their inventory | `false` |

Both are empty for players who are not online.

## What gets sorted, and what never

| Sorted | Only by hotkey | Never |
|---|---|---|
| Chests, double chests, trapped and copper chests, barrels, shulker boxes, ender chests, chest minecarts, chest boats and rafts, your inventory | Hoppers, droppers, dispensers, hopper minecarts | Furnaces, brewing stands, crafters, anvils and other work blocks, villager trades, menus of plugins |

Hoppers, droppers and dispensers are left alone by automatic sorting because their slot order can run a machine.

- **Protections** are asked before anything changes: Soulshale's protection service, for chest minecarts and
  boats where they are, and, for blocks, [LockBlock](https://github.com/megapanelcloud/lockblock) if installed.
  Spectators and players in adventure mode never sort.
- **Shops** of [SoulMarket](https://github.com/megapanelcloud/soulmarket): a left click does not sort their
  chest. Whoever can open the chest sorts it like any other.
- A container is read, sorted and written in one step on the thread that owns it, so a hopper or a second player
  cannot slip in between. Players who look into the same chest see it change.

## Differences to ChestSort

Kept: the sorting method and category files, the hotkeys and their permissions (as `soulsort.*`), automatic
sorting per player, inventory and hotbar apart, filling and emptying, `/sort` and `/isort`.

Changed: the settings menu is new; automatic sorting of a player starts turned off; everybody may use the
plugin without setting up permissions.

Not ported: the plugin API and events, hooks for containers of other plugins (PlayerVaults, Minepacks,
AdvancedChests and the like, CrackShot), chests carried by llamas, donkeys and mules, the update checker and
statistics, and the settings `allow-commands`, `allow-gui` and the list of blocked inventory holders. Player
settings of the Bukkit plugin are not taken over.

## License and credits

SoulSort is licensed under the [GPL-3.0](LICENSE). It is a port of
[ChestSort](https://github.com/mfnalex/ChestSort) by mfnalex (JEFF Media GbR), also GPL-3.0; see [NOTICE](NOTICE).
The licenses of the libraries in the package are in `THIRD_PARTY_LICENSES`.
The MegaPanel name and logo are not covered by the GPL-3.0 license.

---
Made by [MegaPanel](https://megapanel.cloud/) · Host your Soulshale server now at [megapanel.cloud](https://megapanel.cloud/)

Not an official Minecraft product. Not approved by or associated with Mojang or Microsoft.
