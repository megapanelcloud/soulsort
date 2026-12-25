//! What the running plugin knows. Its locks are only held to read or change these fields, never
//! across a call into the server.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, RwLock};
use std::time::{Duration, Instant};

use soulshale_plugin::{Ctx, Result, Uuid};

use crate::config::Settings;
use crate::handover;
use crate::logic::arrange::Which;
use crate::logic::category::Category;
use crate::logic::hotkey::Direction;
use crate::logic::prefs::{Feature, Prefs};
use crate::logic::throttle::Throttle;
use crate::messages::{Language, Texts};
use crate::storage;
use crate::target::Target;

/// The window a player has open, when no plugin made it.
#[derive(Clone, Debug)]
pub struct Window {
    pub container: u32,
    pub menu_type: String,
    /// The container it shows; `None` for windows SoulSort does not sort.
    pub target: Option<Target>,
}

/// What is read from the plugin's folder.
#[derive(Debug)]
pub struct Loaded {
    pub settings: Settings,
    pub categories: Vec<Category>,
    pub texts: Texts,
}

/// What is known of the players who are online.
#[derive(Debug, Default)]
pub struct Players {
    /// What the players chose; `None` for one who has the defaults, whatever those are now.
    prefs: HashMap<u128, Option<Prefs>>,
    languages: HashMap<u128, Language>,
    pub windows: HashMap<u128, Window>,
    /// Players who have the settings menu open.
    pub in_menu: HashSet<u128>,
    /// The entity a player right-clicked last.
    pub clicked: HashMap<u128, Uuid>,
    throttles: HashMap<u128, Throttle>,
    hinted: HashSet<u128>,
}

#[derive(Debug)]
pub struct State {
    /// The plugin's folder.
    pub data: PathBuf,
    loaded: RwLock<Arc<Loaded>>,
    players: Mutex<Players>,
    generation: AtomicU32,
    /// `LockBlock`'s event that asks whether a player may use a block.
    pub lock_check: u32,
}

impl State {
    pub fn new(data: PathBuf, loaded: Loaded, lock_check: u32) -> State {
        let generation = AtomicU32::new(storage::generation(&data));
        State {
            data,
            loaded: RwLock::new(Arc::new(loaded)),
            players: Mutex::default(),
            generation,
            lock_check,
        }
    }

    pub fn loaded(&self) -> Arc<Loaded> {
        Arc::clone(&self.loaded.read().unwrap_or_else(PoisonError::into_inner))
    }

    pub fn replace(&self, loaded: Loaded) {
        *self.loaded.write().unwrap_or_else(PoisonError::into_inner) = Arc::new(loaded);
    }

    pub fn players(&self) -> MutexGuard<'_, Players> {
        self.players.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn language(&self, player: Uuid) -> Language {
        let players = self.players();
        players
            .languages
            .get(&player.to_u128())
            .copied()
            .unwrap_or_default()
    }

    pub fn set_locale(&self, player: Uuid, locale: &str) {
        let language = Language::of_locale(locale);
        self.players().languages.insert(player.to_u128(), language);
    }

    /// Sends a chat message in the player's language.
    pub fn tell(&self, player: Uuid, key: &str, values: &[(&str, &str)]) {
        let language = self.language(player);
        self.loaded().texts.send(player, language, key, values);
    }

    /// What a player who never chose anything has.
    fn defaults(&self) -> Prefs {
        let loaded = self.loaded();
        let s = &loaded.settings;
        let mut prefs = Prefs::default();
        for (feature, on) in [
            (Feature::Chests, s.automatic.containers_by_default),
            (Feature::Inventory, s.automatic.inventory_by_default),
            (Feature::MiddleClick, s.hotkeys.middle_click),
            (Feature::ShiftClick, s.hotkeys.shift_click),
            (Feature::DoubleClick, s.hotkeys.double_click),
            (Feature::ShiftRightClick, s.hotkeys.shift_right_click),
            (Feature::Fill, s.transfer.fill_by_default),
            (Feature::Empty, s.transfer.empty_by_default),
            (Feature::LeftClick, s.left_click.on_by_default),
        ] {
            prefs.set(feature, on);
        }
        prefs
    }

    /// A player's settings. Call with the context of the player's world.
    pub fn prefs(&self, ctx: &Ctx<'_>, player: Uuid) -> Result<Prefs> {
        if let Some(prefs) = self.cached_prefs(player) {
            return Ok(prefs);
        }
        let generation = self.generation.load(Ordering::Relaxed);
        let stored = storage::read_prefs(ctx, player, generation)?;
        self.players().prefs.insert(player.to_u128(), stored);
        Ok(stored.unwrap_or_else(|| self.defaults()))
    }

    /// A player's settings if they are known already, from any thread.
    pub fn cached_prefs(&self, player: Uuid) -> Option<Prefs> {
        let known = self.players().prefs.get(&player.to_u128()).copied();
        known.map(|chosen| chosen.unwrap_or_else(|| self.defaults()))
    }

    pub fn set_pref(&self, ctx: &Ctx<'_>, player: Uuid, feature: Feature, on: bool) -> Result<()> {
        let mut prefs = self.prefs(ctx, player)?;
        prefs.set(feature, on);
        self.players().prefs.insert(player.to_u128(), Some(prefs));
        let generation = self.generation.load(Ordering::Relaxed);
        storage::write_prefs(ctx, player, prefs, generation)
    }

    /// Gives one online player the defaults again.
    pub fn reset_player(&self, ctx: &Ctx<'_>, player: Uuid) -> Result<()> {
        self.players().prefs.insert(player.to_u128(), None);
        storage::remove_prefs(ctx, player)
    }

    /// Gives everybody the defaults again, also players who are away.
    pub fn reset_all(&self) -> std::io::Result<()> {
        let generation = self.generation.load(Ordering::Relaxed) + 1;
        // Saved first: a reset that would be gone after a restart does not happen at all.
        storage::write_generation(&self.data, generation)?;
        self.generation.store(generation, Ordering::Relaxed);
        self.players().prefs.values_mut().for_each(|p| *p = None);
        Ok(())
    }

    /// What the next build needs after a development reload.
    pub fn save(&self) -> Vec<u8> {
        let players = self.players();
        handover::encode(&players.languages, &players.windows)
    }

    /// Takes over what [`State::save`] wrote.
    pub fn restore(&self, bytes: &[u8]) {
        let (languages, windows) = handover::decode(bytes);
        let mut players = self.players();
        players.languages.extend(languages);
        players.windows.extend(windows);
    }

    pub fn forget(&self, player: Uuid) {
        let id = player.to_u128();
        let mut players = self.players();
        players.prefs.remove(&id);
        players.languages.remove(&id);
        players.windows.remove(&id);
        players.in_menu.remove(&id);
        players.clicked.remove(&id);
        players.throttles.remove(&id);
        players.hinted.remove(&id);
    }

    /// Runs `ask` on the player's lock, with the time it has to stay closed.
    fn throttle<T>(
        &self,
        player: Uuid,
        ask: impl FnOnce(&mut Throttle, Instant, Duration) -> T,
    ) -> T {
        let wait = Duration::from_millis(self.loaded().settings.hotkeys.cooldown);
        let now = Instant::now();
        let mut players = self.players();
        let lock = players.throttles.entry(player.to_u128()).or_default();
        ask(lock, now, wait)
    }

    /// Whether something may sort for the player again; counts this time if so. Every trigger
    /// asks this one lock.
    pub fn cooled_down(&self, player: Uuid) -> bool {
        self.throttle(player, Throttle::take)
    }

    /// Notes how long sorting or moving for the player took.
    pub fn worked(&self, player: Uuid, cost: Duration) {
        self.throttle(player, |lock, now, _| lock.worked(now, cost));
    }

    /// Counts a click beside a window; what it moves, if anything.
    pub fn beside(&self, player: Uuid, direction: Direction) -> Option<Which> {
        self.throttle(player, |lock, now, wait| lock.beside(now, wait, direction))
    }

    /// Whether the player was not told yet how to turn sorting on or off; counts as told.
    pub fn first_hint(&self, player: Uuid) -> bool {
        self.players().hinted.insert(player.to_u128())
    }
}
