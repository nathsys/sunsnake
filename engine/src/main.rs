use std::fmt;
use std::fmt::Write;
use std::io::{self, BufRead, Write as _};
use std::sync::mpsc::{Receiver, channel};
use std::time::Instant;
use sunsnake::Host;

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

impl Host for Desktop {
    fn read_line(&mut self, buf: &mut [u8]) -> Option<usize> {
        let line = self.rx.try_recv().ok()?;
        let n = line.len().min(buf.iter().len());
        buf[..n].copy_from_slice(&line.as_bytes()[..n]);
        Some(n)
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
    let mut host = Desktop { rx, start: Instant::now() };

    let mut buf = [0u8; 2048];
    loop {
        if let Some(n) = host.read_line(&mut buf) {
            let line = core::str::from_utf8(&buf[..n]).unwrap_or("");
            match line {
                "quit" => break,
                _ => writeln!(host, "echo: {line}").unwrap(),
            }
        }
    }
}
