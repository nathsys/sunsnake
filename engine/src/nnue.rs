use sunsnake_core::*;

pub const HIDDEN: usize = 128;
const SCALE: i32 = 400;
const QA: i32 = 255;
const QB: i32 = 64;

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

    /// Updates the accumulator from the parent to the child position.
    pub fn update(&mut self, net: &Network, parent: &Position, child: &Position, perspective: usize) {
        for color in 0..2 {
            for piece in 0..6 {
                let old = parent.pieces[piece] & parent.color[color];
                let new = child.pieces[piece] & child.color[color];
                bits(old & !new).for_each(|s| self.sub(net, feature(perspective, color, piece, s)));
                bits(new & !old).for_each(|s| self.add(net, feature(perspective, color, piece, s)));
            }
        }
    }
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
