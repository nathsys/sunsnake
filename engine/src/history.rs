use sunsnake_core::{Hash, Position, has_move};

pub const HISTORY_CAP: usize = 256;

#[derive(Clone)]
pub struct History {
    hashes: [Hash; HISTORY_CAP],
    len: usize,
}

impl Default for History {
    fn default() -> Self {
        Self { hashes: [0; HISTORY_CAP], len: 0 }
    }
}

impl History {
    pub fn push(&mut self, h: Hash) {
        if self.len >= HISTORY_CAP {
            return;
        }
        self.hashes[self.len] = h;
        self.len += 1;
    }

    pub fn pop(&mut self) {
        self.len = self.len.saturating_sub(1);
    }

    pub fn clear(&mut self) {
        self.len = 0;
    }

    /// Number of stored hashes.
    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// True if hash occurred an even number of plies ago (>= 4) within the last halfmove plies.
    pub fn is_repetition(&self, hash: Hash, halfmove: u8) -> bool {
        self.hashes[..self.len].iter().rev().take(halfmove as usize).skip(3).step_by(2).any(|&h| h == hash)
    }

    /// Whether the side to move can go back to an earlier position with one move.
    pub fn can_repeat(&self, pos: &Position) -> bool {
        let earlier = self.hashes[..self.len].iter().rev().take(pos.halfmove as usize);
        earlier.skip(2).step_by(2).any(|&h| has_move(pos, pos.hash ^ h))
    }
}
