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

/// Adds the neurons in a and b times the weights in x and y to r12 while loading the next ones, two instructions at a time on a Cortex-M7.
#[rustfmt::skip]
macro_rules! add_step {
    ($a:literal, $b:literal, $x:literal, $y:literal => $c:literal, $d:literal, $z:literal, $w:literal) => {
        concat!(
            "smulbb r3, ", $b, ", ", $y, "\n",
            "ldr ", $d, ", [r0, #4]\n",
            "smultt ", $y, ", ", $b, ", ", $y, "\n",
            "smulbb r2, ", $a, ", ", $x, "\n",
            "ldr ", $c, ", [r0], #8\n",
            "usat16 ", $d, ", #8, ", $d, "\n",
            "smultt ", $x, ", ", $a, ", ", $x, "\n",
            "ldrd ", $z, ", ", $w, ", [r1], #8\n",
            "pkhbt r3, r3, ", $y, ", lsl #16\n",
            "pkhbt r2, r2, ", $x, ", lsl #16\n",
            "smlad r12, r3, ", $b, ", r12\n",
            "usat16 ", $c, ", #8, ", $c, "\n",
            "smlad r12, r2, ", $a, ", r12",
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
        "pld [r2, #32]",
        "pld [r3, #32]",
        ".rept 2",
        "ldmia r1!, {{r4-r7}}",
        apply_row!("sadd16", "r2"),
        apply_row!("ssub16", "r3"),
        "stmia r0!, {{r4-r7}}",
        ".endr",
        "subs lr, lr, #1",
        "bne 2b",
        "pop {{r4-r11, pc}}",
        rounds = const ROUNDS / 2,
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
        "pld [r2, #32]",
        "pld [r3, #32]",
        "pld [r12, #32]",
        ".rept 2",
        "ldmia r1!, {{r4-r7}}",
        apply_row!("sadd16", "r2"),
        apply_row!("ssub16", "r3"),
        apply_row!("ssub16", "r12"),
        "stmia r0!, {{r4-r7}}",
        ".endr",
        "subs lr, lr, #1",
        "bne 2b",
        "pop {{r4-r11, pc}}",
        rounds = const ROUNDS / 2,
    )
}

/// Returns the sum of the activated neurons times their output weights.
#[unsafe(naked)]
pub extern "C" fn dot(acc: &Accumulator, weights: &Accumulator) -> i32 {
    naked_asm!(
        "push {{r4-r11, lr}}",
        "mov r12, #0",
        "mov lr, #{rounds}",
        "ldrd r4, r5, [r0], #8",
        "ldrd r8, r9, [r1], #8",
        "usat16 r4, #8, r4",
        "usat16 r5, #8, r5",
        ".balign 16",
        "2:",
        add_step!("r4", "r5", "r8", "r9" => "r6", "r7", "r10", "r11"),
        "subs lr, lr, #1",
        add_step!("r6", "r7", "r10", "r11" => "r4", "r5", "r8", "r9"),
        "bne 2b",
        add_step!("r4", "r5", "r8", "r9" => "r6", "r7", "r10", "r11"),
        // Nothing is left to load, so the last step loads the same numbers again.
        "sub r0, r0, #8",
        "sub r1, r1, #8",
        add_step!("r6", "r7", "r10", "r11" => "r4", "r5", "r8", "r9"),
        "mov r0, r12",
        "pop {{r4-r11, pc}}",
        rounds = const ROUNDS - 1,
    )
}
