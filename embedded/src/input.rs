use core::sync::atomic::{
    AtomicU8, AtomicUsize,
    Ordering::{Acquire, Relaxed, Release},
};

/// Bytes kept, enough for the moves of a game of about 800 plies.
const SIZE: usize = 4096;

/// Received bytes that the engine has not read yet, filled by an interrupt.
pub struct Input {
    bytes: [AtomicU8; SIZE],
    written: AtomicUsize,
    read: AtomicUsize,
}

impl Input {
    pub const fn new() -> Self {
        Self { bytes: [const { AtomicU8::new(0) }; SIZE], written: AtomicUsize::new(0), read: AtomicUsize::new(0) }
    }

    fn byte(&self, i: usize) -> &AtomicU8 {
        &self.bytes[i % SIZE]
    }

    /// Adds a byte, or drops it when the buffer is full.
    pub fn push(&self, byte: u8) {
        let written = self.written.load(Relaxed);
        // The last place is only for a line end, so that a line that is too long still ends.
        let space = if byte == b'\n' { SIZE } else { SIZE - 1 };
        if written.wrapping_sub(self.read.load(Acquire)) < space {
            self.byte(written).store(byte, Relaxed);
            self.written.store(written.wrapping_add(1), Release);
        }
    }

    /// Moves the next complete line to the buffer and returns its length.
    pub fn line(&self, buf: &mut [u8]) -> Option<usize> {
        let read = self.read.load(Relaxed);
        let waiting = self.written.load(Acquire).wrapping_sub(read);
        let at = |i: usize| self.byte(read.wrapping_add(i)).load(Relaxed);
        let len = (0..waiting).find(|&i| at(i) == b'\n')?;
        let n = len.min(buf.len());
        for (i, b) in buf[..n].iter_mut().enumerate() {
            *b = at(i);
        }
        self.read.store(read.wrapping_add(len + 1), Release);
        Some(n)
    }
}
