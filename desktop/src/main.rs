mod datagen;

use std::fmt;
use std::io::{self, BufRead, Write as _};
use std::sync::mpsc::{Receiver, channel};
use std::time::Instant;
use sunsnake::tt::Entry;
use sunsnake::uci::Options;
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
    // Usage: sunsnake datagen <threads> <games per thread> <out dir>.
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(String::as_str) == Some("datagen") {
        let num = |i: usize| args.get(i).and_then(|v| v.parse().ok());
        let (Some(threads), Some(games), Some(dir)) = (num(2), num(3), args.get(4)) else {
            eprintln!("usage: sunsnake datagen <threads> <games per thread> <out dir>");
            std::process::exit(1);
        };
        if let Err(e) = datagen::run(threads, games, std::path::Path::new(dir)) {
            eprintln!("datagen failed: {e}");
            std::process::exit(1);
        }
        return;
    }

    let (tx, rx) = channel();
    std::thread::spawn(move || {
        for line in io::stdin().lock().lines() {
            let Ok(line) = line else { break };
            if tx.send(line).is_err() {
                break;
            }
        }
    });
    let mut host = Desktop { rx, start: Instant::now() };
    let mut options = Options::default();
    loop {
        let mut tt = vec![Entry::default(); (options.hash_mb << 20) / size_of::<Entry>()];
        if !uci::run(&mut host, &mut tt, &mut options) {
            break;
        }
    }
}
