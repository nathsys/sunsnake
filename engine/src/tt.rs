use sunsnake_core::{Hash, Move};

pub const EXACT: u8 = 0;
pub const LOWER: u8 = 1;
pub const UPPER: u8 = 2;

#[derive(Clone, Copy, Default)]
pub struct Entry {
    key: u32,
    pub mv: Move,
    pub score: i16,
    pub depth: i8,
    pub bound: u8,
    age: u8,
}

impl Entry {
    /// Entry without a key, which store fills in.
    pub fn new(mv: Move, score: i16, depth: i8, bound: u8) -> Self {
        Self { key: 0, mv, score, depth, bound, age: 0 }
    }
}

pub struct Tt<'a> {
    entries: &'a mut [Entry],
    age: u8,
}

fn key(hash: Hash) -> u32 {
    (hash >> 32) as u32
}

impl<'a> Tt<'a> {
    pub fn new(entries: &'a mut [Entry]) -> Self {
        Self { entries, age: 0 }
    }

    fn slot(&self, hash: Hash) -> Option<usize> {
        if self.entries.is_empty() { None } else { Some(hash as usize % self.entries.len()) }
    }

    pub fn probe(&self, hash: Hash) -> Option<Entry> {
        let i = self.slot(hash)?;
        let e = self.entries[i];
        if e.key == key(hash) && e.mv != 0 { Some(e) } else { None }
    }

    pub fn store(&mut self, hash: Hash, mut entry: Entry) {
        let Some(i) = self.slot(hash) else { return };
        let old = self.entries[i];
        if old.mv != 0 && old.age == self.age && old.key != key(hash) && entry.depth < old.depth {
            return;
        }
        entry.key = key(hash);
        entry.age = self.age;
        self.entries[i] = entry;
    }

    pub fn new_search(&mut self) {
        self.age = self.age.wrapping_add(1);
    }

    pub fn clear(&mut self) {
        self.entries.fill(Entry::default());
    }
}

impl Default for Tt<'_> {
    fn default() -> Self {
        Tt::new(&mut [])
    }
}
