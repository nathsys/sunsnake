use sunsnake_core::*;

/// Slots per side, a power of two.
#[cfg(feature = "cont-history")]
const SLOTS: usize = 1 << 14;

/// How far the eval was off in earlier positions with some of the same pieces, by player and group of pieces.
#[cfg(feature = "cont-history")]
pub struct Correction([[[i16; SLOTS]; 3]; 2]);

#[cfg(feature = "cont-history")]
impl Correction {
    pub const fn new() -> Self {
        Self([[[0; SLOTS]; 3]; 2])
    }

    /// Centipawns to add to the eval, at most 118.
    pub fn get(&self, pos: &Position) -> i32 {
        let tables = self.0[pos.player as usize].iter().zip(slots(pos));
        tables.map(|(table, slot)| table[slot] as i32).sum::<i32>() / 26
    }

    /// Moves the correction towards the difference between the search score and the eval.
    pub fn update(&mut self, pos: &Position, error: i32, depth: i32) {
        let bonus = (error * depth / 8).clamp(-256, 256);
        for (table, slot) in self.0[pos.player as usize].iter_mut().zip(slots(pos)) {
            let v = table[slot] as i32;
            table[slot] = (v + bonus - v * bonus.abs() / 1024) as i16;
        }
    }
}

/// Slots for the knights, bishops and kings of both sides, and for everything but the pawns of each side.
#[cfg(feature = "cont-history")]
fn slots(pos: &Position) -> [usize; 3] {
    let (w, b) = (pos.pieces_of(0), pos.pieces_of(1));
    let minor = [w[KNIGHT], w[BISHOP], w[KING], b[KNIGHT], b[BISHOP], b[KING]];
    [slot(&minor), slot(&w[KNIGHT..]), slot(&b[KNIGHT..])]
}

#[cfg(feature = "cont-history")]
fn slot(pieces: &[BitBoard]) -> usize {
    let mut h = 0u64;
    for piece in pieces {
        h = (h ^ piece).wrapping_mul(0x9e37_79b9_7f4a_7c15);
        h ^= h >> 32;
    }
    (h.wrapping_mul(0xd6e8_feb8_6659_fd93) >> (64 - SLOTS.ilog2())) as usize
}

/// Empty stand-in that keeps small boards free of the 64 KB table.
#[cfg(not(feature = "cont-history"))]
pub struct Correction;

#[cfg(not(feature = "cont-history"))]
impl Correction {
    pub const fn new() -> Self {
        Self
    }

    pub fn get(&self, _: &Position) -> i32 {
        0
    }

    pub fn update(&mut self, _: &Position, _: i32, _: i32) {}
}
