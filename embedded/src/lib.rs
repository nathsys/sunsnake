#![no_std]
mod input;

use core::fmt::{self, Write};
use core::sync::atomic::{AtomicU32, Ordering::Relaxed};
use input::Input;
use sunsnake::tt::Tt;
use sunsnake::uci::{self, Options};

pub use sunsnake::tt::Slot;

/// Stack kept free for the evaluation and interrupts at the end of a deep line.
const STACK_RESERVE: usize = 8192;

static INPUT: Input = Input::new();
static MS: AtomicU32 = AtomicU32::new(0);

/// Everything the engine needs from a chip, next to calls of receive and tick.
pub struct Board<'a, W> {
    /// Output to the PC.
    pub serial: W,
    /// Hash table, best as large as the free RAM allows.
    pub table: &'a [Slot],
    /// Table of static evals, a power of two in size or empty.
    pub evals: &'a [Slot],
    /// Lowest address that the stack can grow to.
    pub stack_end: usize,
    /// Waits for the next interrupt.
    pub sleep: fn(),
}

/// Takes a byte from the PC, called by the serial interrupt.
pub fn receive(byte: u8) {
    INPUT.push(byte);
}

/// Counts a millisecond, called by a timer interrupt.
pub fn tick() {
    MS.store(MS.load(Relaxed).wrapping_add(1), Relaxed);
}

/// Plays over the serial port forever.
pub fn run<W: Write>(board: Board<W>) -> ! {
    let (table, evals) = (board.table, board.evals);
    let mut host = Host(board);
    let mut options = Options::default();
    // The table has a fixed size, so quit and a new Hash size both just start over.
    loop {
        uci::run(&mut host, Tt::with_tables(table, evals), &mut options);
    }
}

struct Host<'a, W>(Board<'a, W>);

impl<W: Write> Write for Host<'_, W> {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        self.0.serial.write_str(s)
    }
}

impl<W: Write> sunsnake::Host for Host<'_, W> {
    /// About 5 ms on a 100 MHz Cortex-M4.
    const CHECK_INTERVAL: u64 = 64;

    fn read_line(&mut self, buf: &mut [u8]) -> Option<usize> {
        INPUT.line(buf)
    }

    fn wait_line(&mut self, buf: &mut [u8]) -> Option<usize> {
        loop {
            if let Some(n) = INPUT.line(buf) {
                return Some(n);
            }
            (self.0.sleep)();
        }
    }

    fn now_ms(&self) -> u32 {
        MS.load(Relaxed)
    }

    fn stack_low(&self) -> bool {
        stack_pointer() < self.0.stack_end + STACK_RESERVE
    }
}

/// Address of a local variable, which is where the stack ends now.
#[inline(never)]
fn stack_pointer() -> usize {
    let local = 0u8;
    &raw const local as usize
}
