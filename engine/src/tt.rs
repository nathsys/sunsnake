use core::sync::atomic::AtomicU8;
use core::sync::atomic::Ordering::Relaxed;
use sunsnake_core::{Hash, Move};

pub const EXACT: u8 = 0;
pub const LOWER: u8 = 1;
pub const UPPER: u8 = 2;

#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Entry {
    pub mv: Move,
    pub score: i16,
    pub depth: i8,
    pub bound: u8,
}

impl Entry {
    pub fn new(mv: Move, score: i16, depth: i8, bound: u8) -> Self {
        Self { mv, score, depth, bound }
    }
}

/// One packed entry that threads share without locks.
#[cfg(target_has_atomic = "64")]
#[derive(Default)]
pub struct Slot(core::sync::atomic::AtomicU64);

#[cfg(target_has_atomic = "64")]
impl Slot {
    fn load(&self) -> u64 {
        self.0.load(Relaxed)
    }

    fn store(&self, v: u64) {
        self.0.store(v, Relaxed);
    }
}

/// One packed entry as two halves, for single-threaded targets without 64-bit atomics.
#[cfg(not(target_has_atomic = "64"))]
#[derive(Default)]
pub struct Slot([core::sync::atomic::AtomicU32; 2]);

#[cfg(not(target_has_atomic = "64"))]
impl Slot {
    fn load(&self) -> u64 {
        self.0[0].load(Relaxed) as u64 | (self.0[1].load(Relaxed) as u64) << 32
    }

    fn store(&self, v: u64) {
        self.0[0].store(v as u32, Relaxed);
        self.0[1].store((v >> 32) as u32, Relaxed);
    }
}

/// Packs an entry with its key and age: move, score, depth, bound in 2 bits, age in 6 bits, key in 16 bits.
fn pack(e: Entry, key: u16, age: u8) -> u64 {
    e.mv as u64
        | (e.score as u16 as u64) << 16
        | (e.depth as u8 as u64) << 32
        | ((e.bound & 3) as u64) << 40
        | ((age & 63) as u64) << 42
        | (key as u64) << 48
}

/// Entry, key and age of a packed slot.
fn unpack(v: u64) -> (Entry, u16, u8) {
    let e = Entry {
        mv: v as u16,
        score: (v >> 16) as u16 as i16,
        depth: (v >> 32) as u8 as i8,
        bound: (v >> 40) as u8 & 3,
    };
    (e, (v >> 48) as u16, (v >> 42) as u8 & 63)
}

fn key(hash: Hash) -> u16 {
    (hash >> 48) as u16
}

pub struct Tt<'a> {
    slots: &'a [Slot],
    age: AtomicU8,
}

impl<'a> Tt<'a> {
    pub fn new(slots: &'a [Slot]) -> Self {
        Self { slots, age: AtomicU8::new(0) }
    }

    fn slot(&self, hash: Hash) -> Option<&Slot> {
        if self.slots.is_empty() { None } else { Some(&self.slots[hash as usize % self.slots.len()]) }
    }

    pub fn probe(&self, hash: Hash) -> Option<Entry> {
        let (e, k, _) = unpack(self.slot(hash)?.load());
        if k == key(hash) && e.mv != 0 { Some(e) } else { None }
    }

    pub fn store(&self, hash: Hash, entry: Entry) {
        let Some(slot) = self.slot(hash) else { return };
        let age = self.age.load(Relaxed) & 63;
        let (old, old_key, old_age) = unpack(slot.load());
        if old.mv != 0 && old_age == age && old_key != key(hash) && entry.depth < old.depth {
            return;
        }
        slot.store(pack(entry, key(hash), age));
    }

    pub fn new_search(&self) {
        self.age.fetch_add(1, Relaxed);
    }

    pub fn clear(&self) {
        for s in self.slots {
            s.store(0);
        }
    }
}

impl Default for Tt<'_> {
    fn default() -> Self {
        Tt::new(&[])
    }
}
