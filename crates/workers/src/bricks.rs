//! Bricks of a pyramid, made on demand by worker threads and kept within a budget of bytes.
use crate::{Outcome, Pool};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering::Relaxed},
    },
};

/// Which brick of which state. Bricks of different states never answer for each other.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Key {
    /// Stands for one committed state: a run and a moment in it.
    pub state: u64,
    pub level: u8,
    pub at: [u16; 2],
}
/// Tells the maker of a brick that nobody wants it any more.
#[derive(Clone, Default)]
pub struct Stop(Arc<AtomicBool>);
impl Stop {
    pub fn asked(&self) -> bool {
        self.0.load(Relaxed)
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Counts {
    pub made: u64,
    /// Asked for and already here.
    pub found: u64,
    pub evicted: u64,
    /// Given up before they were finished.
    pub cancelled: u64,
    pub failed: u64,
    pub bytes: usize,
    pub most_bytes: usize,
}
struct Held {
    values: Arc<Vec<f32>>,
    used: u64,
}
pub type Make = Arc<dyn Fn(Key, &Stop) -> Option<Vec<f32>> + Send + Sync>;

pub struct Bricks {
    pool: Pool<(Key, Option<Vec<f32>>)>,
    make: Make,
    budget: usize,
    held: HashMap<Key, Held>,
    asked: HashMap<Key, Stop>,
    wanted: Vec<Key>,
    pinned: Vec<Key>,
    now: u64,
    pub counts: Counts,
}
impl Bricks {
    /// `budget` in bytes of brick values.
    pub fn new(threads: usize, budget: usize, make: Make) -> Self {
        Self {
            pool: Pool::new(threads, 4 * threads.max(1)),
            make,
            budget,
            held: HashMap::new(),
            asked: HashMap::new(),
            wanted: vec![],
            pinned: vec![],
            now: 0,
            counts: Counts::default(),
        }
    }
    pub fn get(&self, k: &Key) -> Option<&Arc<Vec<f32>>> {
        self.held.get(k).map(|h| &h.values)
    }
    pub fn pending(&self) -> usize {
        self.asked.len()
    }
    pub fn budget(&self) -> usize {
        self.budget
    }
    /// A smaller budget is met at once, except for what is pinned.
    pub fn set_budget(&mut self, bytes: usize) {
        self.budget = bytes;
        self.evict();
    }
    /// Drop every brick of states that no longer exist.
    pub fn forget(&mut self, gone: impl Fn(&Key) -> bool) {
        self.want(vec![], vec![]);
        self.held.retain(|k, h| {
            let stays = !gone(k);
            self.counts.bytes -= if stays { 0 } else { 4 * h.values.len() };
            stays
        });
    }
    /// What the view needs now, the most important first, and what must stay whatever happens. Work on anything else
    /// is given up.
    pub fn want(&mut self, keys: Vec<Key>, pinned: Vec<Key>) {
        self.now += 1;
        let gone: Vec<Key> =
            self.asked.keys().filter(|k| !keys.contains(k) && !pinned.contains(k)).copied().collect();
        for k in gone {
            if let Some(stop) = self.asked.remove(&k) {
                stop.0.store(true, Relaxed);
                self.counts.cancelled += 1;
            }
        }
        for k in pinned.iter().chain(&keys) {
            if let Some(h) = self.held.get_mut(k) {
                h.used = self.now;
                self.counts.found += 1;
            }
        }
        (self.wanted, self.pinned) = (keys, pinned);
        self.ask();
    }
    fn ask(&mut self) {
        for k in self.pinned.iter().chain(&self.wanted) {
            if self.held.contains_key(k) || self.asked.contains_key(k) {
                continue;
            }
            let (stop, make, key) = (Stop::default(), self.make.clone(), *k);
            let theirs = stop.clone();
            if self.pool.submit(0, 0, move |_| (key, make(key, &theirs))).is_err() {
                // The queue is full. The rest is asked for once something came back.
                return;
            }
            self.asked.insert(key, stop);
        }
    }
    /// Bricks that arrived since the last call.
    pub fn take(&mut self) -> Vec<Key> {
        let mut new = vec![];
        for (_, r) in self.pool.take() {
            let Outcome::Done((k, values)) = r else {
                self.counts.failed += 1;
                continue;
            };
            // Given up in the meantime, and perhaps asked for again since: only the latest request counts.
            let Some(values) = values else { continue };
            if self.asked.remove(&k).is_none() {
                continue;
            }
            self.counts.made += 1;
            self.counts.bytes += 4 * values.len();
            self.held.insert(k, Held { values: Arc::new(values), used: self.now });
            new.push(k);
            self.evict();
        }
        if !new.is_empty() {
            self.ask();
        }
        new.retain(|k| self.held.contains_key(k));
        self.counts.most_bytes = self.counts.most_bytes.max(self.counts.bytes);
        new
    }
    /// The longest unused go first; the pinned never go.
    fn evict(&mut self) {
        while self.counts.bytes > self.budget {
            let oldest = self
                .held
                .iter()
                .filter(|(k, _)| !self.pinned.contains(k))
                .min_by_key(|(k, h)| (h.used, std::cmp::Reverse(k.level), **k))
                .map(|(k, _)| *k);
            let Some(h) = oldest.and_then(|k| self.held.remove(&k)) else { return };
            self.counts.bytes -= 4 * h.values.len();
            self.counts.evicted += 1;
        }
    }
    /// Wait until everything wanted is here, or give up after a while. For tests and pictures.
    pub fn settle(&mut self, most: std::time::Duration) -> bool {
        let start = std::time::Instant::now();
        loop {
            self.take();
            let missing = |k: &Key| !self.held.contains_key(k);
            if !self.pinned.iter().chain(&self.wanted).any(missing) {
                return true;
            }
            if start.elapsed() > most || self.asked.is_empty() {
                return false;
            }
            std::thread::sleep(std::time::Duration::from_micros(200));
        }
    }
}

/// Numbered places for a limited number of things, the longest unused given away first.
pub struct Slots {
    places: Vec<Option<(Key, u64)>>,
    now: u64,
}
impl Slots {
    pub fn new(count: usize) -> Self {
        Self { places: vec![None; count], now: 0 }
    }
    pub fn tick(&mut self) {
        self.now += 1;
    }
    pub fn find(&mut self, k: &Key) -> Option<usize> {
        let i = self.places.iter().position(|p| p.is_some_and(|p| p.0 == *k))?;
        self.places[i] = Some((*k, self.now));
        Some(i)
    }
    /// A place for `k`, unless everything here was used in this tick.
    pub fn claim(&mut self, k: Key) -> Option<usize> {
        let free = self.places.iter().position(Option::is_none);
        let old = || {
            let used = self.places.iter().enumerate().map(|(i, p)| (p.map_or(0, |p| p.1), i));
            used.min().filter(|(t, _)| *t < self.now).map(|(_, i)| i)
        };
        let i = free.or_else(old)?;
        self.places[i] = Some((k, self.now));
        Some(i)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{sync::atomic::AtomicU32, time::Duration};
    const LONG: Duration = Duration::from_secs(5);
    fn key(x: u16) -> Key {
        Key { state: 0, level: 0, at: [x, 0] }
    }
    fn plain(budget: usize) -> Bricks {
        Bricks::new(2, budget, Arc::new(|k, _| Some(vec![k.at[0] as f32; 256])))
    }
    #[test]
    fn a_brick_comes_back_the_same_after_eviction() {
        let mut b = plain(4 * 1024);
        b.want(vec![key(7)], vec![]);
        assert!(b.settle(LONG));
        let first = b.get(&key(7)).unwrap().clone();
        for x in 100..120 {
            b.want(vec![key(x)], vec![]);
            assert!(b.settle(LONG));
            assert!(b.counts.bytes <= b.budget());
        }
        assert!(b.get(&key(7)).is_none() && b.counts.evicted > 0);
        b.want(vec![key(7)], vec![]);
        assert!(b.settle(LONG));
        assert_eq!(b.get(&key(7)).unwrap(), &first);
        assert_eq!(b.counts.most_bytes, 4 * 1024);
    }
    #[test]
    fn the_pinned_brick_stays() {
        let mut b = plain(2 * 1024);
        for x in 100..110 {
            b.want(vec![key(x)], vec![key(1)]);
            assert!(b.settle(LONG));
            assert!(b.get(&key(1)).is_some());
        }
        b.set_budget(0);
        assert!(b.get(&key(1)).is_some() && b.counts.bytes == 1024);
    }
    #[test]
    fn a_brick_nobody_wants_any_more_stops_and_never_shows_up() {
        let (started, stopped) = (Arc::new(AtomicU32::new(0)), Arc::new(AtomicU32::new(0)));
        let (a, z) = (started.clone(), stopped.clone());
        let make: Make = Arc::new(move |k, stop| {
            if k.at[0] == 0 {
                a.store(1, Relaxed);
                while !stop.asked() {
                    std::thread::sleep(Duration::from_millis(1));
                }
                z.store(1, Relaxed);
                return None;
            }
            Some(vec![1.0; 4])
        });
        let mut b = Bricks::new(1, 1 << 20, make);
        b.want(vec![key(0)], vec![]);
        while started.load(Relaxed) == 0 {
            std::thread::yield_now();
        }
        b.want(vec![key(1)], vec![]);
        assert!(b.settle(LONG));
        assert_eq!((stopped.load(Relaxed), b.counts.cancelled), (1, 1));
        assert!(b.get(&key(0)).is_none() && b.get(&key(1)).is_some());
    }
    #[test]
    fn a_place_in_use_is_not_given_away() {
        let mut s = Slots::new(2);
        s.tick();
        assert_eq!((s.claim(key(1)), s.claim(key(2)), s.claim(key(3))), (Some(0), Some(1), None));
        s.tick();
        s.find(&key(1));
        assert_eq!((s.claim(key(3)), s.find(&key(2))), (Some(1), None));
    }
}
