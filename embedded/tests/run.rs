use std::fmt;
use std::sync::mpsc::{Sender, channel};
use std::time::Duration;
use sunsnake_embedded::{Board, Slot, receive, run, tick};

static TABLE: [Slot; 1024] = [const { Slot::new() }; 1024];

struct Serial(Sender<String>);

impl fmt::Write for Serial {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        self.0.send(s.to_string()).map_err(|_| fmt::Error)
    }
}

/// Plays the role of a chip, with one thread as the engine and one as the interrupts.
#[test]
fn plays_over_serial() {
    let (tx, rx) = channel();
    let sleep = || std::thread::sleep(Duration::from_millis(1));
    std::thread::Builder::new()
        .stack_size(16 << 20)
        .spawn(move || run(Board { serial: Serial(tx), table: &TABLE, evals: &[], stack_end: 0, sleep }))
        .unwrap();
    let send = |s: &str| s.bytes().for_each(receive);
    let wait = |word: &str| {
        let mut out = String::new();
        while !out.contains(word) {
            tick();
            out += &rx.recv_timeout(Duration::from_secs(20)).expect("the engine should answer");
        }
        out
    };

    send("uci\r\nisready\r\n");
    assert!(wait("readyok").contains("uciok"));

    send("position fen 6k1/5ppp/8/8/8/8/8/R3K3 w - - 0 1\ngo depth 3\n");
    assert!(wait("bestmove").contains("mate 1"));

    // A line that is too long is cut off, and the next one still works.
    send(&"x".repeat(10_000));
    send("\n");
    std::thread::sleep(Duration::from_millis(200));
    send("isready\n");
    wait("readyok");

    // Quit starts over instead of ending.
    send("quit\nisready\n");
    wait("readyok");
}
