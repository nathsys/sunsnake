use sunsnake_core::*;

/// Slots per side, a power of two.
#[cfg(feature = "cont-history")]
const SLOTS: usize = 1 << 14;

/// How far the eval was off in earlier positions with the same knights, bishops and kings.
#[cfg(feature = "cont-history")]
pub struct Correction([[i16; SLOTS]; 2]);

#[cfg(feature = "cont-history")]
impl Correction {
    pub const fn new() -> Self {
        Self([[0; SLOTS]; 2])
    }

    /// Centipawns to add to the eval, at most 35.
    pub fn get(&self, pos: &Position) -> i32 {
        self.0[pos.player as usize][slot(pos)] as i32 / 29
    }

    /// Moves the correction towards the difference between the search score and the eval.
    pub fn update(&mut self, pos: &Position, error: i32, depth: i32) {
        let bonus = (error * depth / 8).clamp(-256, 256);
        let h = &mut self.0[pos.player as usize][slot(pos)];
        let v = *h as i32;
        *h = (v + bonus - v * bonus.abs() / 1024) as i16;
    }
}

/// Slot for the knights, bishops and kings of both sides.
#[cfg(feature = "cont-history")]
fn slot(pos: &Position) -> usize {
    let mut h = 0u64;
    for pieces in [pos.pieces_of(0), pos.pieces_of(1)] {
        for piece in [KNIGHT, BISHOP, KING] {
            h = (h ^ pieces[piece]).wrapping_mul(0x9e37_79b9_7f4a_7c15);
            h ^= h >> 32;
        }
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
