use std::fmt;
use std::io::{self, BufRead, Write as _};
use std::sync::mpsc::{Receiver, channel};
use std::time::Instant;
use sunsnake::tt::Entry;
use sunsnake::{Host, uci};

struct Desktop {
    rx: Receiver<String>,
    start: Instant,
}

impl fmt::Write for Desktop {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        print!("{s}");
        io::stdout().flush().map_err(|_| fmt::Error)
    }
}

/// Copies a line into the buffer.
fn copy_line(line: String, buf: &mut [u8]) -> usize {
    let n = line.len().min(buf.len());
    buf[..n].copy_from_slice(&line.as_bytes()[..n]);
    n
}

impl Host for Desktop {
    fn read_line(&mut self, buf: &mut [u8]) -> Option<usize> {
        Some(copy_line(self.rx.try_recv().ok()?, buf))
    }

    fn wait_line(&mut self, buf: &mut [u8]) -> Option<usize> {
        Some(copy_line(self.rx.recv().ok()?, buf))
    }

    fn now_ms(&self) -> u32 {
        self.start.elapsed().as_millis() as u32
    }
}

fn main() {
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        for line in io::stdin().lock().lines() {
            let Ok(line) = line else { break };
            if tx.send(line).is_err() {
                break;
            }
        }
    });
    let mut tt = vec![Entry::default(); 1 << 20];
    uci::run(&mut Desktop { rx, start: Instant::now() }, &mut tt);
}
