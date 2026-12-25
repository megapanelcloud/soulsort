//! One player's lock on the work that costs tick time: sorting and moving.

use std::time::{Duration, Instant};

use super::arrange::Which;
use super::hotkey::Direction;

/// How soon a second click beside a window counts as a double click.
const DOUBLE_CLICK: Duration = Duration::from_millis(500);
/// Work that took long keeps the lock closed this many times as long, so that one player's
/// heavy container takes at most about a tenth of the server's time.
const SHARE: u32 = 10;

#[derive(Clone, Copy, Debug, Default)]
pub struct Throttle {
    used: Option<Instant>,
    /// How long the last work took.
    cost: Duration,
    /// The last accepted click beside a window.
    beside: Option<(Direction, Instant)>,
}

impl Throttle {
    /// Whether work may start again, `wait` after the last or longer after costly work;
    /// counts this time if so.
    pub fn take(&mut self, now: Instant, wait: Duration) -> bool {
        let wait = wait.max(self.cost.saturating_mul(SHARE));
        let soon = self.used.is_some_and(|at| now.duration_since(at) < wait);
        if !soon {
            self.used = Some(now);
        }
        !soon
    }

    /// Notes work that ended at `now` and took `cost`.
    pub fn worked(&mut self, now: Instant, cost: Duration) {
        self.used = Some(now);
        self.cost = cost;
    }

    /// What a click beside a window moves; nothing while locked. The second click of a double
    /// click passes the lock, once, and only after a first click that passed it.
    pub fn beside(&mut self, now: Instant, wait: Duration, direction: Direction) -> Option<Which> {
        match self.beside.take() {
            Some((last, at)) if last == direction && now.duration_since(at) < DOUBLE_CLICK => {
                self.used = Some(now);
                Some(Which::All)
            }
            _ if self.take(now, wait) => {
                self.beside = Some((direction, now));
                Some(Which::Matching)
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WAIT: Duration = Duration::from_millis(200);

    fn after(start: Instant, millis: u64) -> Instant {
        start + Duration::from_millis(millis)
    }

    #[test]
    fn one_lock_until_the_wait_is_over() {
        let (mut lock, start) = (Throttle::default(), Instant::now());
        assert!(lock.take(start, WAIT));
        assert!(!lock.take(after(start, 199), WAIT));
        assert!(lock.take(after(start, 200), WAIT));
    }

    #[test]
    fn costly_work_keeps_the_lock_closed_longer() {
        let (mut lock, start) = (Throttle::default(), Instant::now());
        lock.worked(start, Duration::from_millis(150));
        assert!(!lock.take(after(start, 1499), WAIT));
        assert!(lock.take(after(start, 1500), WAIT));
        lock.worked(after(start, 1500), Duration::from_millis(1));
        assert!(lock.take(after(start, 1700), WAIT));
    }

    #[test]
    fn a_double_click_passes_the_lock_once() {
        let (mut lock, start) = (Throttle::default(), Instant::now());
        let click = |lock: &mut Throttle, at| lock.beside(after(start, at), WAIT, Direction::Fill);
        assert_eq!(click(&mut lock, 0), Some(Which::Matching));
        assert_eq!(click(&mut lock, 100), Some(Which::All));
        assert_eq!(click(&mut lock, 150), None);
        assert_eq!(click(&mut lock, 180), None);
    }

    #[test]
    fn a_refused_click_starts_no_double_click() {
        let (mut lock, start) = (Throttle::default(), Instant::now());
        assert!(lock.take(start, WAIT));
        assert_eq!(lock.beside(after(start, 50), WAIT, Direction::Fill), None);
        let later = lock.beside(after(start, 250), WAIT, Direction::Fill);
        assert_eq!(later, Some(Which::Matching));
    }

    #[test]
    fn a_flood_of_clicks_is_held_back() {
        let (mut lock, start) = (Throttle::default(), Instant::now());
        let passed = (0..40)
            .filter(|n| {
                lock.beside(after(start, n * 25), WAIT, Direction::Empty)
                    .is_some()
            })
            .count();
        assert!(passed <= 10, "{passed} of 40 clicks in one second");
    }
}
