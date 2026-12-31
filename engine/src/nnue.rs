use crate::buckets::{BUCKETS, king_key};
#[cfg(feature = "dsp")]
use crate::dsp::{self, dot};
#[cfg(feature = "big-net")]
use crate::layers::Output;
#[cfg(feature = "m0")]
use crate::m0::{self as dsp, dot};
use core::mem::MaybeUninit;
use sunsnake_core::*;

pub use crate::buckets::RefreshCache;

/// Hidden layer size, larger for the desktop build.
#[cfg(feature = "big-net")]
pub const HIDDEN: usize = 512;
#[cfg(not(feature = "big-net"))]
pub const HIDDEN: usize = 256;
pub(crate) const SCALE: i32 = 400;
pub(crate) const QA: i32 = 255;
#[cfg(not(feature = "big-net"))]
const QB: i32 = 64;

/// Number type of an accumulator, two values in one on a Cortex-M0+ because it has no 16-bit additions.
#[cfg(not(feature = "m0"))]
type Lane = i16;
#[cfg(feature = "m0")]
type Lane = i32;
pub(crate) const LANES: usize = HIDDEN * 2 / size_of::<Lane>();

#[cfg(feature = "big-net")]
pub static NET: Network = unsafe { core::mem::transmute(*include_bytes!("../net512.bin")) };
#[cfg(not(any(feature = "big-net", feature = "m0")))]
pub static NET: Network = unsafe { core::mem::transmute(*include_bytes!("../net.bin")) };
#[cfg(feature = "m0")]
#[allow(long_running_const_eval)]
pub static NET: Network = {
    let mut net: Network = unsafe { core::mem::transmute(*include_bytes!("../net.bin")) };
    net.feature_bias = dsp::pair(net.feature_bias);
    let mut f = 0;
    while f < net.feature_weights.len() {
        net.feature_weights[f] = dsp::pair(net.feature_weights[f]);
        f += 1;
    }
    net
};

#[repr(C, align(64))]
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Accumulator {
    pub vals: [Lane; LANES],
}

#[repr(C)]
pub struct Network {
    feature_weights: [Accumulator; 768 * BUCKETS],
    feature_bias: Accumulator,
    output: Output,
}

/// Sets of output weights chosen by the number of pieces.
pub(crate) const OUTPUTS: usize = 8;

/// Single output layer of the small network.
#[cfg(not(feature = "big-net"))]
#[repr(C)]
struct Output {
    weights: [[Accumulator; 2]; OUTPUTS],
    bias: [i16; OUTPUTS],
}

/// Returns the input index of a piece as seen by one side.
#[inline(always)]
pub fn feature(perspective: usize, color: usize, piece: usize, s: Square) -> usize {
    let mut s = s ^ 7;
    if perspective == 1 {
        s ^= 56;
    }
    (if perspective == color { 0 } else { 384 }) + 64 * piece + s
}

impl Accumulator {
    /// Returns an accumulator holding only the biases.
    pub fn new(net: &Network) -> Self {
        net.feature_bias
    }

    /// Returns the accumulator of a position as seen by one side.
    pub fn refresh(net: &Network, pos: &Position, perspective: usize) -> Self {
        let mut acc = Self::new(net);
        let (base, mirror) = king_key(pos, perspective);
        for color in 0..2 {
            for piece in 0..6 {
                for s in bits(pos.pieces[piece] & pos.color[color]) {
                    acc.add(net, base + (feature(perspective, color, piece, s) ^ mirror));
                }
            }
        }
        acc
    }

    /// Adds the weights of a feature.
    #[inline(always)]
    pub fn add(&mut self, net: &Network, f: usize) {
        for i in 0..LANES {
            self.vals[i] += net.feature_weights[f].vals[i];
        }
    }

    /// Subtracts the weights of a feature.
    #[inline(always)]
    pub fn sub(&mut self, net: &Network, f: usize) {
        for i in 0..LANES {
            self.vals[i] -= net.feature_weights[f].vals[i];
        }
    }

    /// Writes this accumulator with some features added and others subtracted straight into out.
    #[inline(always)]
    fn update<const A: usize, const S: usize>(
        &self,
        net: &Network,
        add: [usize; A],
        sub: [usize; S],
        out: &mut MaybeUninit<Accumulator>,
    ) {
        let (add, sub) = (add.map(|f| &net.feature_weights[f].vals), sub.map(|f| &net.feature_weights[f].vals));
        let out = out.as_mut_ptr().cast::<Lane>();
        for i in 0..LANES {
            let v = add.iter().fold(self.vals[i], |v, w| v + w[i]);
            // SAFETY: an accumulator is an array of lanes.
            unsafe { out.add(i).write(sub.iter().fold(v, |v, w| v - w[i])) };
        }
    }
}

/// Writes both accumulators after a move into out, from the parent position.
pub fn after_move(
    net: &Network,
    pos: &Position,
    m: Move,
    accs: &[Accumulator; 2],
    cache: &mut RefreshCache,
    out: &mut [MaybeUninit<Accumulator>; 2],
) {
    let (from, to, flag) = decode(m);
    let us = pos.player as usize;
    let moved = pos.piece_on(from);
    let placed = if flag & PROMOTION != 0 { KNIGHT + (flag & 3) as usize } else { moved };
    let captured = match flag {
        EP_CAPTURE => Some((PAWN, if us == 0 { to - 8 } else { to + 8 })),
        _ if flag & CAPTURE != 0 => Some((pos.piece_on(to), to)),
        _ => None,
    };
    let back = RANK_8_OFFSET * us;
    let rook = match flag {
        CASTLE_K => Some((back + H1, back + F1)),
        CASTLE_Q => Some((back + A1, back + D1)),
        _ => None,
    };
    for p in 0..2 {
        let (base, mirror) = king_key(pos, p);
        // A king that changes bucket or mirror changes every input of its side.
        if p == us && moved == KING {
            let mut child = *pos;
            make_move_dyn(&mut child, m);
            if king_key(&child, p) != (base, mirror) {
                out[p].write(cache.refresh(net, &child, p));
                continue;
            }
        }
        let input = |color, piece, s| base + (feature(p, color, piece, s) ^ mirror);
        let (add, sub) = (input(us, placed, to), input(us, moved, from));
        #[cfg(any(feature = "dsp", feature = "m0"))]
        if rook.is_none() {
            let row = |f| dsp::row(&net.feature_weights, f);
            let (add, sub) = (row(add), row(sub));
            match captured {
                Some((piece, s)) => {
                    dsp::add_sub_sub(&mut out[p], &accs[p], add, sub, row(input(us ^ 1, piece, s)));
                }
                None => dsp::add_sub(&mut out[p], &accs[p], add, sub),
            }
            continue;
        }
        let (acc, out) = (&accs[p], &mut out[p]);
        match (captured, rook) {
            (Some((piece, s)), _) => acc.update(net, [add], [sub, input(us ^ 1, piece, s)], out),
            (_, Some((rf, rt))) => acc.update(net, [add, input(us, ROOK, rt)], [sub, input(us, ROOK, rf)], out),
            _ => acc.update(net, [add], [sub], out),
        }
    }
}

/// Returns the evaluation for the side to move, given the number of pieces on the board.
pub fn evaluate(net: &Network, us: &Accumulator, them: &Accumulator, pieces: u32) -> i32 {
    net.output.evaluate(us, them, pieces)
}

#[cfg(not(feature = "big-net"))]
impl Output {
    fn evaluate(&self, us: &Accumulator, them: &Accumulator, pieces: u32) -> i32 {
        let b = (pieces as usize - 2) / 4;
        let mut sum = dot(us, &self.weights[b][0]) + dot(them, &self.weights[b][1]);
        sum /= QA;
        sum += self.bias[b] as i32;
        sum *= SCALE;
        sum /= QA * QB;
        sum
    }
}

/// Returns the sum of the activated neurons times their output weights.
#[cfg(not(any(feature = "big-net", feature = "dsp", feature = "m0")))]
#[inline(always)]
fn dot(acc: &Accumulator, weights: &Accumulator) -> i32 {
    acc.vals.iter().zip(&weights.vals).map(|(&x, &w)| lizard(x, w)).sum()
}

#[cfg(not(any(feature = "big-net", feature = "dsp", feature = "m0")))]
#[inline(always)]
fn lizard(x: i16, w: i16) -> i32 {
    let v = x.clamp(0, QA as i16);
    (v * w) as i32 * v as i32
}
