use sunsnake_core::*;

#[cfg(feature = "cont-history")]
use crate::learned::nudge;
#[cfg(feature = "cont-history")]
use crate::params::history_bonus;
use crate::picker::ContHistory;
#[cfg(feature = "cont-history")]
use crate::search::MAX_PLY;

/// Quiet move scores keyed by the piece and square of the move one or two plies back.
#[cfg(feature = "cont-history")]
pub struct Continuation {
    tables: [[[ContHistory; 64]; 6]; 2],
    prev: [(usize, Square); MAX_PLY as usize],
}

#[cfg(feature = "cont-history")]
impl Continuation {
    pub const fn new() -> Self {
        Self { tables: [[[[[0; 64]; 6]; 64]; 6]; 2], prev: [(NONE, 0); MAX_PLY as usize] }
    }

    /// Remember the move that led to this ply.
    pub fn follow(&mut self, ply: usize, piece: usize, to: Square) {
        self.prev[ply] = (piece, to);
    }

    /// Tables for the last two moves that led to this ply.
    pub fn get(&self, ply: usize) -> [Option<&ContHistory>; 2] {
        [0, 1].map(|back| {
            let (pp, pt) = *self.prev.get(ply.wrapping_sub(back))?;
            (pp != NONE).then(|| &self.tables[back][pp][pt])
        })
    }

    /// Reward the cutoff move and punish the quiets tried before it.
    pub fn update(&mut self, pos: &Position, ply: usize, m: Move, tried: &[Move], depth: i32) {
        for (back, table) in self.tables.iter_mut().enumerate().take(ply + 1) {
            let (pp, pt) = self.prev[ply - back];
            if pp == NONE {
                continue;
            }
            for (q, bonus) in tried.iter().map(|&q| (q, -history_bonus(depth))).chain([(m, history_bonus(depth))]) {
                let (from, to, _) = decode(q);
                nudge(&mut table[pp][pt][pos.piece_on(from)][to], bonus);
            }
        }
    }
}

/// Empty stand-in that keeps small boards free of the 576 KB tables.
#[cfg(not(feature = "cont-history"))]
pub struct Continuation;

#[cfg(not(feature = "cont-history"))]
impl Continuation {
    pub const fn new() -> Self {
        Self
    }

    pub fn follow(&mut self, _: usize, _: usize, _: Square) {}

    pub fn get(&self, _: usize) -> [Option<&ContHistory>; 2] {
        [None; 2]
    }

    pub fn update(&mut self, _: &Position, _: usize, _: Move, _: &[Move], _: i32) {}
}
