use sunsnake_core::*;

#[cfg(feature = "cont-history")]
use crate::params::{HISTORY_MAX, history_bonus};
use crate::picker::ContHistory;
#[cfg(feature = "cont-history")]
use crate::search::MAX_PLY;

/// Quiet move scores keyed by the piece and square of the previous move.
#[cfg(feature = "cont-history")]
pub struct Continuation {
    table: [[ContHistory; 64]; 6],
    prev: [(usize, Square); MAX_PLY as usize],
}

#[cfg(feature = "cont-history")]
impl Continuation {
    pub const fn new() -> Self {
        Self { table: [[[[0; 64]; 6]; 64]; 6], prev: [(NONE, 0); MAX_PLY as usize] }
    }

    /// Remember the move that led to this ply.
    pub fn follow(&mut self, ply: usize, piece: usize, to: Square) {
        self.prev[ply] = (piece, to);
    }

    /// Table for the move that led to this ply.
    pub fn get(&self, ply: usize) -> Option<&ContHistory> {
        let (pp, pt) = self.prev[ply];
        (pp != NONE).then(|| &self.table[pp][pt])
    }

    /// Reward the cutoff move and punish the quiets tried before it.
    pub fn update(&mut self, pos: &Position, ply: usize, m: Move, tried: &[Move], depth: i32) {
        let (pp, pt) = self.prev[ply];
        if pp == NONE {
            return;
        }
        for (q, bonus) in tried.iter().map(|&q| (q, -history_bonus(depth))).chain([(m, history_bonus(depth))]) {
            let (from, to, _) = decode(q);
            let h = &mut self.table[pp][pt][pos.piece_on(from)][to];
            let v = *h as i32;
            *h = (v + bonus - v * bonus.abs() / HISTORY_MAX) as i16;
        }
    }
}

/// Empty stand-in that keeps small boards free of the 288 KB table.
#[cfg(not(feature = "cont-history"))]
pub struct Continuation;

#[cfg(not(feature = "cont-history"))]
impl Continuation {
    pub const fn new() -> Self {
        Self
    }

    pub fn follow(&mut self, _: usize, _: usize, _: Square) {}

    pub fn get(&self, _: usize) -> Option<&ContHistory> {
        None
    }

    pub fn update(&mut self, _: &Position, _: usize, _: Move, _: &[Move], _: i32) {}
}
