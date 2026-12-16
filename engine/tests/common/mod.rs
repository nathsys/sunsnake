use std::cell::Cell;
use std::collections::VecDeque;
use std::fmt;
use sunsnake::Host;

/// Test host: records output, feeds queued input lines, and has a fake clock
/// that advances 1 ms every time it is read.
#[derive(Default)]
pub struct Mock {
    pub out: String,
    pub input: VecDeque<&'static str>,
    pub clock: Cell<u32>,
}

impl Mock {
    pub fn with_input(lines: &[&'static str]) -> Self {
        Self { input: lines.iter().copied().collect(), ..Self::default() }
    }
}

impl fmt::Write for Mock {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        self.out.push_str(s);
        Ok(())
    }
}

impl Host for Mock {
    fn read_line(&mut self, buf: &mut [u8]) -> Option<usize> {
        let line = self.input.pop_front()?;
        let n = line.len().min(buf.len());
        buf[..n].copy_from_slice(&line.as_bytes()[..n]);
        Some(n)
    }

    fn now_ms(&self) -> u32 {
        let t = self.clock.get();
        self.clock.set(t + 1);
        t
    }
}
