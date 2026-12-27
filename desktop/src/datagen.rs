//! Self-play data generation for NNUE training.

use std::fs::File;
use std::io::{self, BufWriter, Write as _};
use std::path::Path;
use std::time::Instant;
use sunsnake::Host;
use sunsnake::history::History;
use sunsnake::learned::Learned;
use sunsnake::search::{MATE, Search};
use sunsnake::tt::{Slot, Tt};
use sunsnake_core::*;

const NODES: u64 = 5000;
const RANDOM_PLIES: usize = 8;
const MAX_PLIES: usize = 400;
const WIN_SCORE: i32 = 2500;
const TT_ENTRIES: usize = 1 << 16;

/// Host that discards all output and never has input.
struct Silent {
    start: Instant,
}

impl core::fmt::Write for Silent {
    fn write_str(&mut self, _: &str) -> core::fmt::Result {
        Ok(())
    }
}

impl Host for Silent {
    fn read_line(&mut self, _: &mut [u8]) -> Option<usize> {
        None
    }

    fn wait_line(&mut self, _: &mut [u8]) -> Option<usize> {
        None
    }

    fn now_ms(&self) -> u32 {
        self.start.elapsed().as_millis() as u32
    }
}

/// Xorshift random number generator.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    /// Random number below n.
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
}

/// A recorded position with its search score from white's point of view.
struct Sample {
    fen: String,
    score: i32,
}

/// Plays random moves from the start position, or None when the game ended during them.
fn random_opening(rng: &mut Rng, history: &mut History) -> Option<Position> {
    let mut pos = Position::default();
    for _ in 0..RANDOM_PLIES {
        let moves = generate_moves_dyn(&pos);
        if moves.is_empty() {
            return None;
        }
        let m = moves[rng.below(moves.len())];
        history.push(pos.hash);
        make_move_dyn(&mut pos, m);
        if pos.halfmove == 0 {
            history.clear();
        }
    }
    if generate_moves_dyn(&pos).is_empty() {
        return None;
    }
    Some(pos)
}

/// Whether neither side can mate: bare kings plus at most one minor piece.
fn insufficient_material(pos: &Position) -> bool {
    pos.occ.count_ones() <= 3 && pos.pieces[PAWN] | pos.pieces[ROOK] | pos.pieces[QUEEN] == 0
}

/// Plays one self-play game and writes its samples, labelled with the result.
fn play_game(rng: &mut Rng, tt_buf: &[Slot], out: &mut impl io::Write) -> io::Result<()> {
    let mut history = History::default();
    let Some(mut pos) = random_opening(rng, &mut history) else { return Ok(()) };
    let tt = Tt::with_evals(tt_buf);
    tt.clear();
    let mut learned = Learned::new();
    let mut host = Silent { start: Instant::now() };
    let mut samples: Vec<Sample> = Vec::new();

    // Result from white's point of view: 1.0 win, 0.5 draw, 0.0 loss.
    let result: f32 = 'game: {
        for _ in 0..MAX_PLIES {
            if pos.halfmove >= 100 || history.is_repetition(pos.hash, pos.halfmove) || insufficient_material(&pos) {
                break 'game 0.5;
            }
            tt.new_search();
            let (best, _) =
                Search::new(&mut host, &mut history, &mut learned, &tt, None).with_node_limit(NODES).search(&pos, None);
            let Some((m, score)) = best else {
                if pos.in_check() {
                    break 'game if pos.player == Player::White { 0.0 } else { 1.0 };
                }
                break 'game 0.5;
            };

            let white_score = if pos.player == Player::White { score } else { -score };
            if white_score.abs() >= WIN_SCORE {
                break 'game if white_score > 0 { 1.0 } else { 0.0 };
            }

            // Only quiet positions, so the score matches the static position.
            if !pos.in_check() && m & (CAPTURE | PROMOTION) == 0 && score.abs() < MATE - 256 {
                samples.push(Sample { fen: pos.to_string(), score: white_score });
            }

            history.push(pos.hash);
            make_move_dyn(&mut pos, m);
            if pos.halfmove == 0 {
                history.clear();
            }
        }
        0.5
    };

    for s in &samples {
        writeln!(out, "{} | {} | {:.1}", s.fen, s.score, result)?;
    }
    Ok(())
}

/// Generates games on several threads, each writing to its own file in dir.
pub fn run(threads: usize, games: usize, dir: &Path) -> io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos() as u64;
    std::thread::scope(|scope| {
        for t in 0..threads {
            let path = dir.join(format!("data_{seed}_{t}.txt"));
            let builder = std::thread::Builder::new().stack_size(crate::SEARCH_STACK);
            builder.spawn_scoped(scope, move || -> io::Result<()> {
                let mut rng = Rng(seed ^ (t as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
                let tt_buf: Vec<Slot> = (0..TT_ENTRIES).map(|_| Slot::default()).collect();
                let mut out = BufWriter::new(File::create(&path)?);
                for g in 0..games {
                    play_game(&mut rng, &tt_buf, &mut out)?;
                    if t == 0 && g % 100 == 0 {
                        eprintln!("thread 0: {g}/{games} games");
                    }
                }
                out.flush()
            })?;
        }
        Ok(())
    })
}
