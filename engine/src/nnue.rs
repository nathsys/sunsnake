use sunsnake_core::*;

/// Hidden layer size, larger for the desktop build.
#[cfg(feature = "big-net")]
pub const HIDDEN: usize = 512;
#[cfg(not(feature = "big-net"))]
pub const HIDDEN: usize = 256;
const SCALE: i32 = 400;
const QA: i32 = 255;
const QB: i32 = 64;

#[cfg(feature = "big-net")]
pub static NET: Network = unsafe { core::mem::transmute(*include_bytes!("../net512.bin")) };
#[cfg(not(feature = "big-net"))]
pub static NET: Network = unsafe { core::mem::transmute(*include_bytes!("../net.bin")) };

#[repr(C, align(64))]
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Accumulator {
    pub vals: [i16; HIDDEN],
}

#[repr(C)]
pub struct Network {
    feature_weights: [Accumulator; 768],
    feature_bias: Accumulator,
    output_weights: [i16; 2 * HIDDEN],
    output_bias: i16,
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
        for color in 0..2 {
            for piece in 0..6 {
                for s in bits(pos.pieces[piece] & pos.color[color]) {
                    acc.add(net, feature(perspective, color, piece, s));
                }
            }
        }
        acc
    }

    /// Adds the weights of a feature.
    #[inline(always)]
    pub fn add(&mut self, net: &Network, f: usize) {
        for i in 0..HIDDEN {
            self.vals[i] += net.feature_weights[f].vals[i];
        }
    }

    /// Subtracts the weights of a feature.
    #[inline(always)]
    pub fn sub(&mut self, net: &Network, f: usize) {
        for i in 0..HIDDEN {
            self.vals[i] -= net.feature_weights[f].vals[i];
        }
    }

    /// Returns this accumulator with one feature added and one subtracted.
    #[inline(always)]
    fn add_sub(&self, net: &Network, add: usize, sub: usize) -> Self {
        let (a, s) = (&net.feature_weights[add].vals, &net.feature_weights[sub].vals);
        let mut vals = [0; HIDDEN];
        for i in 0..HIDDEN {
            vals[i] = self.vals[i] + a[i] - s[i];
        }
        Self { vals }
    }

    /// Returns this accumulator with one feature added and two subtracted.
    #[inline(always)]
    fn add_sub_sub(&self, net: &Network, add: usize, sub1: usize, sub2: usize) -> Self {
        let (a, s1, s2) =
            (&net.feature_weights[add].vals, &net.feature_weights[sub1].vals, &net.feature_weights[sub2].vals);
        let mut vals = [0; HIDDEN];
        for i in 0..HIDDEN {
            vals[i] = self.vals[i] + a[i] - s1[i] - s2[i];
        }
        Self { vals }
    }

    /// Returns this accumulator with two features added and two subtracted.
    #[inline(always)]
    fn add2_sub2(&self, net: &Network, add: [usize; 2], sub: [usize; 2]) -> Self {
        self.add_sub(net, add[0], sub[0]).add_sub(net, add[1], sub[1])
    }
}

/// Returns both accumulators after a move, from the parent position.
pub fn after_move(net: &Network, pos: &Position, m: Move, accs: &[Accumulator; 2]) -> [Accumulator; 2] {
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
    core::array::from_fn(|p| {
        let (add, sub) = (feature(p, us, placed, to), feature(p, us, moved, from));
        match (captured, rook) {
            (Some((piece, s)), _) => accs[p].add_sub_sub(net, add, sub, feature(p, us ^ 1, piece, s)),
            (_, Some((rf, rt))) => {
                accs[p].add2_sub2(net, [add, feature(p, us, ROOK, rt)], [sub, feature(p, us, ROOK, rf)])
            }
            _ => accs[p].add_sub(net, add, sub),
        }
    })
}

/// Returns the evaluation for the side to move.
pub fn evaluate(net: &Network, us: &Accumulator, them: &Accumulator) -> i32 {
    let mut sum = 0;
    for i in 0..HIDDEN {
        sum += lizard(us.vals[i], net.output_weights[i]);
        sum += lizard(them.vals[i], net.output_weights[HIDDEN + i]);
    }
    sum /= QA;
    sum += net.output_bias as i32;
    sum *= SCALE;
    sum /= QA * QB;
    sum
}

#[inline(always)]
fn lizard(x: i16, w: i16) -> i32 {
    let v = x.clamp(0, QA as i16);
    (v * w) as i32 * v as i32
}
