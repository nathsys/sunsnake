#![no_std]
use core::fmt::{self, Write};
use core::sync::atomic::{AtomicU8, Ordering::Relaxed};
use sunsnake::tt::{Slot, Tt};
use sunsnake::uci::{self, Options};
use sunsnake_core::*;

/// Hash table of 16 MB.
static TABLE: [Slot; 1 << 21] = [const { Slot::new() }; 1 << 21];
/// Most moves shown of the line the engine expects.
const LINE_LENGTH: usize = 7;
/// Text from the page, one command per line.
static INPUT: [AtomicU8; 8192] = [const { AtomicU8::new(0) }; 8192];

#[link(wasm_import_module = "page")]
unsafe extern "C" {
    /// Milliseconds since the page was opened.
    safe fn now() -> f64;
    /// Passes text to the page.
    fn print(text: *const u8, len: usize);
}

struct Web {
    next: usize,
    end: usize,
}

impl Write for Web {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        // SAFETY: the page only reads the text during the call.
        unsafe { print(s.as_ptr(), s.len()) };
        Ok(())
    }
}

impl sunsnake::Host for Web {
    /// The page stops a search by ending its worker.
    fn read_line(&mut self, _: &mut [u8]) -> Option<usize> {
        None
    }

    fn wait_line(&mut self, buf: &mut [u8]) -> Option<usize> {
        if self.next >= self.end {
            return None;
        }
        let mut n = 0;
        while self.next < self.end {
            let byte = INPUT[self.next].load(Relaxed);
            self.next += 1;
            if byte == b'\n' {
                break;
            }
            if n < buf.len() {
                buf[n] = byte;
                n += 1;
            }
        }
        Some(n)
    }

    fn now_ms(&self) -> u32 {
        now() as u32
    }
}

/// Address where the page writes its commands.
#[unsafe(no_mangle)]
pub extern "C" fn input() -> *const AtomicU8 {
    INPUT.as_ptr()
}

/// Runs the UCI commands in the first bytes of the input.
#[unsafe(no_mangle)]
pub extern "C" fn run(len: usize) {
    uci::run(&mut Web { next: 0, end: len.min(INPUT.len()) }, &TABLE, &mut Options::default());
}

/// Prints the board, legal moves and result after the moves in the input.
#[unsafe(no_mangle)]
pub extern "C" fn position(len: usize) {
    let mut web = Web { next: 0, end: len.min(INPUT.len()) };
    let (pos, hashes) = replay(&mut web);
    let _ = write_position(&mut web, &pos, &hashes);
}

/// Prints the moves the engine expects after the moves in the input, from its hash table.
#[unsafe(no_mangle)]
pub extern "C" fn line(len: usize) {
    let mut web = Web { next: 0, end: len.min(INPUT.len()) };
    let (mut pos, _) = replay(&mut web);
    let tt = Tt::new(&TABLE);
    let _ = write!(web, "line");
    for _ in 0..LINE_LENGTH {
        let Some(m) = tt.probe(pos.hash).map(|e| e.mv).filter(|&m| is_legal_dyn(&pos, m)) else { break };
        let _ = write!(web, " {}", move_to_string(m));
        make_move_dyn(&mut pos, m);
    }
    let _ = writeln!(web);
}

/// Position after the moves in the input, with the hashes of the last positions.
fn replay(web: &mut Web) -> (Position, [Hash; 1024]) {
    let mut pos = Position::from_fen(START_FEN).unwrap();
    let mut hashes = [0; 1024];
    let mut plies = 0;
    hashes[0] = pos.hash;
    let mut buf = [0; 8];
    while let Some(n) = sunsnake::Host::wait_line(web, &mut buf) {
        let Some(m) = core::str::from_utf8(&buf[..n]).ok().and_then(|s| parse_move(&pos, s)) else { break };
        make_move_dyn(&mut pos, m);
        plies += 1;
        hashes[plies % hashes.len()] = pos.hash;
    }
    (pos, hashes)
}

fn write_position(out: &mut Web, pos: &Position, hashes: &[Hash]) -> fmt::Result {
    write!(out, "board ")?;
    for s in (0..64).rev() {
        let piece = b"pnbrqk."[pos.piece_on(s)] as char;
        let white = pos.color[0] >> s & 1 == 1;
        write!(out, "{}", if white { piece.to_ascii_uppercase() } else { piece })?;
    }
    write!(out, "\ncheck {}\nmoves", pos.in_check())?;
    let moves = generate_moves_dyn(pos);
    for &m in moves.iter() {
        write!(out, " {}", move_to_string(m))?;
    }
    let result = match () {
        _ if moves.is_empty() && pos.in_check() => "checkmate",
        _ if moves.is_empty() => "stalemate",
        _ if pos.halfmove >= 100 => "fifty",
        _ if hashes.iter().filter(|&&h| h == pos.hash).count() >= 3 => "repetition",
        _ if !can_mate(pos) => "material",
        _ => "none",
    };
    writeln!(out, "\nresult {result}")
}

/// Whether there is enough material left for a checkmate.
fn can_mate(pos: &Position) -> bool {
    let minor = pos.pieces[KNIGHT] | pos.pieces[BISHOP];
    pos.pieces[PAWN] | pos.pieces[ROOK] | pos.pieces[QUEEN] != 0 || minor.count_ones() > 1
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    core::arch::wasm32::unreachable()
}
