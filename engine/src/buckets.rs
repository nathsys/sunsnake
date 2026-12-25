#[cfg(feature = "big-net")]
use crate::nnue::feature;
use crate::nnue::{Accumulator, Network};
use sunsnake_core::*;

/// Sets of input weights chosen by the king square, only for the desktop network.
#[cfg(feature = "big-net")]
pub const BUCKETS: usize = 4;
#[cfg(not(feature = "big-net"))]
pub const BUCKETS: usize = 1;

/// King bucket by square on the a-d files, from the side's own back rank.
#[cfg(feature = "big-net")]
#[rustfmt::skip]
const LAYOUT: [usize; 32] = [
    0, 0, 1, 1,
    2, 2, 2, 2,
    3, 3, 3, 3,
    3, 3, 3, 3,
    3, 3, 3, 3,
    3, 3, 3, 3,
    3, 3, 3, 3,
    3, 3, 3, 3,
];

/// Returns the first input of a side's king bucket and the mask that mirrors files for a king on e-h.
#[cfg(feature = "big-net")]
#[inline(always)]
pub fn king_key(pos: &Position, perspective: usize) -> (usize, usize) {
    let king = (pos.pieces[KING] & pos.color[perspective]).trailing_zeros() as usize;
    // Feature 0 to 63 is the square as the side sees it.
    let square = feature(perspective, perspective, 0, king);
    let (rank, file) = (square / 8, square % 8);
    let (file, mirror) = if file > 3 { (7 - file, 7) } else { (file, 0) };
    (768 * LAYOUT[4 * rank + file], mirror)
}

#[cfg(not(feature = "big-net"))]
#[inline(always)]
pub fn king_key(_: &Position, _: usize) -> (usize, usize) {
    (0, 0)
}

/// An accumulator and the pieces it was computed from.
#[cfg(feature = "big-net")]
#[derive(Clone, Copy)]
struct Cached {
    acc: Accumulator,
    pieces: [[BitBoard; 6]; 2],
}

/// Last accumulator for each side, mirror and king bucket.
#[cfg(feature = "big-net")]
pub struct RefreshCache {
    entries: [[[Cached; BUCKETS]; 2]; 2],
}

#[cfg(feature = "big-net")]
impl RefreshCache {
    pub fn new(net: &Network) -> Self {
        Self { entries: [[[Cached { acc: Accumulator::new(net), pieces: [[0; 6]; 2] }; BUCKETS]; 2]; 2] }
    }

    /// Returns the accumulator of a position, updating the cached one with the pieces that differ.
    pub fn refresh(&mut self, net: &Network, pos: &Position, perspective: usize) -> Accumulator {
        let (base, mirror) = king_key(pos, perspective);
        let Cached { acc, pieces } = &mut self.entries[perspective][mirror & 1][base / 768];
        for color in 0..2 {
            for piece in 0..6 {
                let now = pos.pieces[piece] & pos.color[color];
                let old = core::mem::replace(&mut pieces[color][piece], now);
                for s in bits(now & !old) {
                    acc.add(net, base + (feature(perspective, color, piece, s) ^ mirror));
                }
                for s in bits(old & !now) {
                    acc.sub(net, base + (feature(perspective, color, piece, s) ^ mirror));
                }
            }
        }
        *acc
    }
}

/// Empty stand-in for networks without king buckets, which never refresh.
#[cfg(not(feature = "big-net"))]
pub struct RefreshCache;

#[cfg(not(feature = "big-net"))]
impl RefreshCache {
    pub fn new(_: &Network) -> Self {
        Self
    }

    pub fn refresh(&mut self, net: &Network, pos: &Position, perspective: usize) -> Accumulator {
        Accumulator::refresh(net, pos, perspective)
    }
}
