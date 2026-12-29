use crate::nnue::{Accumulator, LANES};
use core::arch::naked_asm;
use core::cell::{Cell, UnsafeCell};
use core::mem::MaybeUninit;

/// Weights of features that are kept in RAM.
const ROWS: usize = 128;

unsafe extern "C" {
    /// Copies words from flash as fast as the chip can, written by the board.
    fn copy_flash(from: *const Accumulator, to: *mut Accumulator, words: usize);
}

struct Cache {
    rows: [UnsafeCell<Accumulator>; ROWS],
    /// Feature in each row.
    features: [Cell<u16>; ROWS],
    /// Row of each feature plus one, or zero if it isn't there.
    index: [Cell<u8>; 768],
    next: Cell<usize>,
}

// SAFETY: a microcontroller searches with one thread.
unsafe impl Sync for Cache {}

static CACHE: Cache = Cache {
    rows: [const { UnsafeCell::new(Accumulator { vals: [0; LANES] }) }; ROWS],
    features: [const { Cell::new(0) }; ROWS],
    index: [const { Cell::new(0) }; 768],
    next: Cell::new(0),
};

/// Changes pairs of values so that adding two pairs as one number doesn't carry between the values.
pub const fn pair(mut acc: Accumulator) -> Accumulator {
    let mut i = 0;
    while i < LANES {
        acc.vals[i] = acc.vals[i].wrapping_sub((acc.vals[i] & 0x8000) << 1);
        i += 1;
    }
    acc
}

/// Returns the weights of a feature from RAM, valid until two other features are asked for.
pub fn row(weights: &[Accumulator], f: usize) -> &Accumulator {
    let next = CACHE.next.get();
    let i = CACHE.index[f].get() as usize;
    // The two oldest rows are copied again, because the next two features could replace them.
    if i > 0 && (i - 1).wrapping_sub(next) % ROWS > 1 {
        return unsafe { &*CACHE.rows[i - 1].get() };
    }
    CACHE.index[CACHE.features[next].replace(f as u16) as usize].set(0);
    CACHE.index[f].set(next as u8 + 1);
    CACHE.next.set((next + 1) % ROWS);
    let row = CACHE.rows[next].get();
    // SAFETY: this replaces the oldest row, which nothing uses any more.
    unsafe {
        copy_flash(&weights[f], row, LANES);
        &*row
    }
}

/// Applies the next two pairs of a row to r4 and r5.
#[rustfmt::skip]
macro_rules! apply_row {
    ($op:literal, $row:literal) => {
        concat!(
            "ldmia ", $row, "!, {{r6, r7}}\n",
            $op, " r4, r4, r6\n",
            $op, " r5, r5, r7",
        )
    };
}

/// Writes acc + add - sub into out.
#[unsafe(naked)]
pub extern "C" fn add_sub(out: &mut MaybeUninit<Accumulator>, acc: &Accumulator, add: &Accumulator, sub: &Accumulator) {
    naked_asm!(
        "push {{r4-r7}}",
        "movs r4, #{lanes}",
        "lsls r4, r4, #2",
        "adds r4, r4, r0",
        "mov r12, r4",
        "2:",
        ".rept 8",
        "ldmia r1!, {{r4, r5}}",
        apply_row!("adds", "r2"),
        apply_row!("subs", "r3"),
        "stmia r0!, {{r4, r5}}",
        ".endr",
        "cmp r0, r12",
        "bne 2b",
        "pop {{r4-r7}}",
        "bx lr",
        lanes = const LANES,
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
        "push {{r4-r7, lr}}",
        "mov r7, r8",
        "push {{r7}}",
        "movs r4, #{lanes}",
        "lsls r4, r4, #2",
        "adds r4, r4, r0",
        "mov r12, r4",
        // r3 jumps between both rows, because there are no registers left for a second pointer.
        "ldr r4, [sp, #24]",
        "subs r4, r4, r3",
        "rsbs r5, r4, #0",
        "mov r8, r5",
        "subs r4, #8",
        "mov lr, r4",
        "2:",
        ".rept 8",
        "ldmia r1!, {{r4, r5}}",
        apply_row!("adds", "r2"),
        apply_row!("subs", "r3"),
        "add r3, lr",
        apply_row!("subs", "r3"),
        "add r3, r8",
        "stmia r0!, {{r4, r5}}",
        ".endr",
        "cmp r0, r12",
        "bne 2b",
        "pop {{r7}}",
        "mov r8, r7",
        "pop {{r4-r7, pc}}",
        lanes = const LANES,
    )
}

/// Adds the activated neuron in r4 times the weight in r6 to r2.
#[rustfmt::skip]
macro_rules! add_neuron {
    ($weight:literal) => {
        concat!(
            "bmi 4f\n",
            "cmp r4, #255\n",
            "bls 3f\n",
            "movs r4, #255\n",
            "3:\n",
            $weight, "\n",
            "muls r6, r4, r6\n",
            "muls r6, r4, r6\n",
            "adds r2, r2, r6\n",
            "4:",
        )
    };
}

/// Returns the sum of the activated neurons times their output weights.
#[unsafe(naked)]
pub extern "C" fn dot(acc: &Accumulator, weights: &Accumulator) -> i32 {
    naked_asm!(
        "push {{r4-r7}}",
        "movs r2, #0",
        "movs r7, #128",
        "lsls r7, r7, #8",
        "movs r4, #{lanes}",
        "lsls r4, r4, #2",
        "adds r4, r4, r0",
        "mov r12, r4",
        "2:",
        ".rept 4",
        "ldmia r0!, {{r3}}",
        "ldmia r1!, {{r5}}",
        "sxth r4, r3",
        "cmp r4, #0",
        add_neuron!("sxth r6, r5"),
        "adds r3, r3, r7",
        "asrs r4, r3, #16",
        add_neuron!("asrs r6, r5, #16"),
        ".endr",
        "cmp r0, r12",
        "bne 2b",
        "mov r0, r2",
        "pop {{r4-r7}}",
        "bx lr",
        lanes = const LANES,
    )
}
