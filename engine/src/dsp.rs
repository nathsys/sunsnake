use crate::nnue::{Accumulator, HIDDEN};
use core::arch::naked_asm;
use core::mem::MaybeUninit;

/// Loop rounds over an accumulator, at eight numbers per round.
const ROUNDS: usize = HIDDEN / 8;

/// Adds the next eight weights of a row to r4-r7, or subtracts them.
#[rustfmt::skip]
macro_rules! apply_row {
    ($op:literal, $row:literal) => {
        concat!(
            "ldmia ", $row, "!, {{r8-r11}}\n",
            $op, " r4, r4, r8\n",
            $op, " r5, r5, r9\n",
            $op, " r6, r6, r10\n",
            $op, " r7, r7, r11",
        )
    };
}

/// Adds two activated neurons times their weights to r12.
#[rustfmt::skip]
macro_rules! add_pair {
    ($vals:literal, $weights:literal) => {
        concat!(
            "usat16 ", $vals, ", #8, ", $vals, "\n",
            "smulbb r2, ", $vals, ", ", $weights, "\n",
            "smultt r3, ", $vals, ", ", $weights, "\n",
            "pkhbt r2, r2, r3, lsl #16\n",
            "smlad r12, r2, ", $vals, ", r12",
        )
    };
}

/// Returns the weights of a feature.
pub fn row(weights: &[Accumulator], f: usize) -> &Accumulator {
    &weights[f]
}

/// Writes acc + add - sub into out.
#[unsafe(naked)]
pub extern "C" fn add_sub(out: &mut MaybeUninit<Accumulator>, acc: &Accumulator, add: &Accumulator, sub: &Accumulator) {
    naked_asm!(
        "push {{r4-r11, lr}}",
        "mov lr, #{rounds}",
        ".balign 16",
        "2:",
        "ldmia r1!, {{r4-r7}}",
        apply_row!("sadd16", "r2"),
        apply_row!("ssub16", "r3"),
        "stmia r0!, {{r4-r7}}",
        "subs lr, lr, #1",
        "bne 2b",
        "pop {{r4-r11, pc}}",
        rounds = const ROUNDS,
    )
}

/// Writes acc + add - sub1 - sub2 into out.
#[unsafe(naked)]
pub extern "C" fn add_sub_sub(
    out: &mut MaybeUninit<Accumulator>,
    acc: &Accumulator,
    add: &Accumulator,
    sub1: &Accumulator,
    sub2: &Accumulator,
) {
    naked_asm!(
        "push {{r4-r11, lr}}",
        "ldr r12, [sp, #36]",
        "mov lr, #{rounds}",
        ".balign 16",
        "2:",
        "ldmia r1!, {{r4-r7}}",
        apply_row!("sadd16", "r2"),
        apply_row!("ssub16", "r3"),
        apply_row!("ssub16", "r12"),
        "stmia r0!, {{r4-r7}}",
        "subs lr, lr, #1",
        "bne 2b",
        "pop {{r4-r11, pc}}",
        rounds = const ROUNDS,
    )
}

/// Returns the sum of the activated neurons times their output weights.
#[unsafe(naked)]
pub extern "C" fn dot(acc: &Accumulator, weights: &Accumulator) -> i32 {
    naked_asm!(
        "push {{r4-r11, lr}}",
        "mov r12, #0",
        "mov lr, #{rounds}",
        ".balign 16",
        "2:",
        "ldmia r0!, {{r4-r7}}",
        "ldmia r1!, {{r8-r11}}",
        add_pair!("r4", "r8"),
        add_pair!("r5", "r9"),
        add_pair!("r6", "r10"),
        add_pair!("r7", "r11"),
        "subs lr, lr, #1",
        "bne 2b",
        "mov r0, r12",
        "pop {{r4-r11, pc}}",
        rounds = const ROUNDS,
    )
}
