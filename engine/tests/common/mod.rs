use std::cell::Cell;
use std::collections::VecDeque;
use std::fmt;
use sunsnake::Host;

/// Test host with queued input and a fake clock.
#[derive(Default)]
pub struct Mock {
    pub out: String,
    pub input: VecDeque<&'static str>,
    pub clock: Cell<u32>,
}

impl Mock {
    #[allow(dead_code)]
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

    fn wait_line(&mut self, buf: &mut [u8]) -> Option<usize> {
        self.read_line(buf)
    }

    fn now_ms(&self) -> u32 {
        let t = self.clock.get();
        self.clock.set(t + 1);
        t
    }

    fn parallel(&mut self, threads: usize, helper: &(dyn Fn(usize) + Sync), main: &mut dyn FnMut(&mut Self)) {
        std::thread::scope(|s| {
            for i in 1..threads {
                s.spawn(move || helper(i));
            }
            main(self);
        });
    }
}

/// Score of an info line, with mates converted back to plies.
#[allow(dead_code)]
pub fn parse_score(line: &str) -> Option<i32> {
    let mut words = line.split_whitespace().skip_while(|&w| w != "score").skip(1);
    let (kind, value) = (words.next()?, words.next()?.parse::<i32>().ok()?);
    Some(match kind {
        "mate" if value > 0 => sunsnake::search::MATE - (2 * value - 1),
        "mate" => -(sunsnake::search::MATE + 2 * value),
        _ => value,
    })
}
