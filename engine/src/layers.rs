use crate::nnue::{Accumulator, HIDDEN, QA, SCALE};

const L1: usize = 16;
const L2: usize = 32;
/// Sets of output layers chosen by the number of pieces.
const OUTPUTS: usize = 8;
const QL1: i32 = 1024;

/// Output layers of the desktop network: pairwise products, then 16 and 32 neurons.
#[repr(C)]
pub struct Output {
    /// Grouped by pairs of inputs, so pairs that are zero can be skipped.
    l1_weights: [[[[i16; 2]; L1]; HIDDEN / 2]; OUTPUTS],
    l1_bias: [[f32; L1]; OUTPUTS],
    l2_weights: [[[f32; L2]; L1]; OUTPUTS],
    l2_bias: [[f32; L2]; OUTPUTS],
    l3_weights: [[f32; L2]; OUTPUTS],
    l3_bias: [f32; OUTPUTS],
}

impl Output {
    /// Returns the evaluation for the side to move.
    pub fn evaluate(&self, us: &Accumulator, them: &Accumulator, pieces: u32) -> i32 {
        let b = (pieces as usize - 2) / 4;
        let inputs = [pairwise(us), pairwise(them)];
        let sums = hidden_sums(inputs.as_flattened(), &self.l1_weights[b]);
        let scale = 256.0 / (QA * QA * QL1) as f32;
        let mut l2 = self.l2_bias[b];
        let l1: [f32; L1] = core::array::from_fn(|i| screlu(sums[i] as f32 * scale + self.l1_bias[b][i]));
        for i in 0..L1 {
            for j in 0..L2 {
                l2[j] += self.l2_weights[b][i][j] * l1[i];
            }
        }
        let mut lanes = [0.0; 8];
        for (weights, vals) in self.l3_weights[b].chunks_exact(8).zip(l2.chunks_exact(8)) {
            for j in 0..8 {
                lanes[j] += weights[j] * screlu(vals[j]);
            }
        }
        ((self.l3_bias[b] + lanes.iter().sum::<f32>()) * SCALE as f32) as i32
    }
}

#[inline(always)]
fn screlu(x: f32) -> f32 {
    let v = x.clamp(0.0, 1.0);
    v * v
}

/// Returns the products of the two clipped halves of an accumulator.
#[inline(always)]
fn pairwise(acc: &Accumulator) -> [i16; HIDDEN / 2] {
    let (a, b) = acc.vals.split_at(HIDDEN / 2);
    let clip = |x: i16| x.clamp(0, QA as i16) as u16;
    core::array::from_fn(|i| ((clip(a[i]) * clip(b[i])) >> 8) as i16)
}

/// Returns the sums of the first layer, visiting only input pairs that are not zero.
#[cfg(not(all(target_arch = "x86_64", target_feature = "avx2")))]
fn hidden_sums(inputs: &[i16], weights: &[[[i16; 2]; L1]]) -> [i32; L1] {
    let mut sums = [0; L1];
    for (pair, w) in inputs.chunks_exact(2).zip(weights) {
        let (x, y) = (pair[0] as i32, pair[1] as i32);
        if x | y != 0 {
            for i in 0..L1 {
                sums[i] += x * w[i][0] as i32 + y * w[i][1] as i32;
            }
        }
    }
    sums
}

/// Returns the sums of the first layer, visiting only input pairs that are not zero.
#[cfg(all(target_arch = "x86_64", target_feature = "avx2"))]
fn hidden_sums(inputs: &[i16], weights: &[[[i16; 2]; L1]]) -> [i32; L1] {
    use core::arch::x86_64::*;
    let mut sums = [0; L1];
    // SAFETY: AVX2 is enabled at compile time, chunks hold 64 pairs of inputs and each pair has 64 bytes of weights.
    unsafe {
        let mut acc = [_mm256_setzero_si256(); 4];
        for (chunk, weights) in inputs.chunks_exact(128).zip(weights.chunks_exact(64)) {
            let pairs = chunk.as_ptr() as *const i32;
            let mut mask = nonzero(pairs) as u64 | (nonzero(pairs.add(32)) as u64) << 32;
            while mask != 0 {
                // Two sets of sums let the additions overlap.
                for half in [0, 2] {
                    if mask == 0 {
                        break;
                    }
                    let i = mask.trailing_zeros() as usize;
                    mask &= mask - 1;
                    let x = _mm256_set1_epi32(pairs.add(i).read_unaligned());
                    let w = weights[i].as_ptr() as *const __m256i;
                    acc[half] = _mm256_add_epi32(acc[half], _mm256_madd_epi16(x, _mm256_loadu_si256(w)));
                    acc[half + 1] = _mm256_add_epi32(acc[half + 1], _mm256_madd_epi16(x, _mm256_loadu_si256(w.add(1))));
                }
            }
        }
        let out = sums.as_mut_ptr() as *mut __m256i;
        _mm256_storeu_si256(out, _mm256_add_epi32(acc[0], acc[2]));
        _mm256_storeu_si256(out.add(1), _mm256_add_epi32(acc[1], acc[3]));
    }
    sums
}

/// Returns a bit for each of the next 32 input pairs that is not zero.
#[cfg(all(target_arch = "x86_64", target_feature = "avx2"))]
#[inline(always)]
unsafe fn nonzero(pairs: *const i32) -> u32 {
    use core::arch::x86_64::*;
    // SAFETY: the caller passes 32 readable pairs.
    unsafe {
        let zero = |i: usize| {
            let v = _mm256_loadu_si256(pairs.add(8 * i) as *const __m256i);
            _mm256_cmpeq_epi32(v, _mm256_setzero_si256())
        };
        let bytes = _mm256_packs_epi16(_mm256_packs_epi32(zero(0), zero(1)), _mm256_packs_epi32(zero(2), zero(3)));
        // Packing works per 128-bit half, so put the bytes back in order.
        let order = _mm256_setr_epi32(0, 4, 1, 5, 2, 6, 3, 7);
        !_mm256_movemask_epi8(_mm256_permutevar8x32_epi32(bytes, order)) as u32
    }
}
