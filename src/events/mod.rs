//! The connection to what happens in the game.

mod blocks;
mod hotkeys;
mod players;
mod windows;

use soulshale_plugin::{Concurrent, Load, Result};

use crate::SoulSort;

pub fn register(load: &mut Load<SoulSort, Concurrent>) -> Result<()> {
    players::register(load)?;
    windows::register(load)?;
    hotkeys::register(load)?;
    blocks::register(load)
}
