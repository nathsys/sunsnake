use sunsnake_core::*;

#[cfg(feature = "cont-history")]
use crate::learned::nudge;
#[cfg(feature = "cont-history")]
use crate::params::history_bonus;
#[cfg(feature = "cont-history")]
use crate::picker::ContHistory;
use crate::picker::ContTables;
#[cfg(feature = "cont-history")]
use crate::search::MAX_PLY;

/// Slots for pawn structures and the side to move, a power of two.
#[cfg(feature = "cont-history")]
const PAWN_SLOTS: usize = 1 << 10;

/// Quiet move scores keyed by the piece and square of the move one to three plies back, and by the pawn structure.
#[cfg(feature = "cont-history")]
pub struct Continuation {
    tables: [[[ContHistory; 64]; 6]; 3],
    prev: [(usize, Square); MAX_PLY as usize],
    pawns: [ContHistory; PAWN_SLOTS],
    /// Pawn slot of the position at each ply.
    slots: [usize; MAX_PLY as usize],
}

#[cfg(feature = "cont-history")]
impl Continuation {
    pub const fn new() -> Self {
        Self {
            tables: [[[[[0; 64]; 6]; 64]; 6]; 3],
            prev: [(NONE, 0); MAX_PLY as usize],
            pawns: [[[0; 64]; 6]; PAWN_SLOTS],
            slots: [0; MAX_PLY as usize],
        }
    }

    /// Remember the move that led to this ply.
    pub fn follow(&mut self, ply: usize, piece: usize, to: Square) {
        self.prev[ply] = (piece, to);
    }

    /// Remember the pawn structure at this ply.
    pub fn enter(&mut self, ply: usize, pos: &Position) {
        self.slots[ply] = pawn_slot(pos);
    }

    /// Tables for the last three moves that led to this ply and for its pawn structure.
    pub fn get(&self, ply: usize) -> ContTables<'_> {
        let [a, b, c] = [0, 1, 2].map(|back| {
            let (pp, pt) = *self.prev.get(ply.wrapping_sub(back))?;
            (pp != NONE).then(|| &self.tables[back][pp][pt])
        });
        [a, b, c, Some(&self.pawns[self.slots[ply]])]
    }

    /// Reward the cutoff move and punish the quiets tried before it.
    pub fn update(&mut self, pos: &Position, ply: usize, m: Move, tried: &[Move], depth: i32) {
        let prev = &self.prev;
        let last = self.tables.iter_mut().enumerate().take(ply + 1).filter_map(|(back, table)| {
            let (pp, pt) = prev[ply - back];
            (pp != NONE).then(|| &mut table[pp][pt])
        });
        for table in last.chain([&mut self.pawns[self.slots[ply]]]) {
            for (q, bonus) in tried.iter().map(|&q| (q, -history_bonus(depth))).chain([(m, history_bonus(depth))]) {
                let (from, to, _) = decode(q);
                nudge(&mut table[pos.piece_on(from)][to], bonus);
            }
        }
    }
}

/// Slot for the pawns of both sides and the side to move.
#[cfg(feature = "cont-history")]
fn pawn_slot(pos: &Position) -> usize {
    let [white, black] = [0, 1].map(|c| pos.pieces_of(c)[PAWN]);
    let h = (white.wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ black).wrapping_mul(0xd6e8_feb8_6659_fd93);
    let slots = (PAWN_SLOTS / 2) as u64;
    let slot = (h ^ h >> 29).wrapping_mul(0x9e37_79b9_7f4a_7c15) >> (64 - slots.ilog2());
    slot as usize * 2 + pos.player as usize
}

/// Empty stand-in that keeps small boards free of the 1.6 MB tables.
#[cfg(not(feature = "cont-history"))]
pub struct Continuation;

#[cfg(not(feature = "cont-history"))]
impl Continuation {
    pub const fn new() -> Self {
        Self
    }

    pub fn follow(&mut self, _: usize, _: usize, _: Square) {}

    pub fn enter(&mut self, _: usize, _: &Position) {}

    pub fn get(&self, _: usize) -> ContTables<'_> {
        [None; 4]
    }

    pub fn update(&mut self, _: &Position, _: usize, _: Move, _: &[Move], _: i32) {}
}
