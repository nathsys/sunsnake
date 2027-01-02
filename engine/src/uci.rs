use crate::ideas;
use crate::learned::Learned;
use crate::params::{hard_limit, soft_limit, style};
use crate::search::{Limits, Search};
use crate::tt::Tt;
use crate::{Host, history::History};
use core::sync::atomic::{AtomicBool, Ordering::Relaxed};
use sunsnake_core::{Move, Position, is_legal_dyn, make_move_dyn, move_to_string, parse_move};

/// Longest input line, smaller on a microcontroller.
const BUFFSIZE: usize = if cfg!(target_os = "none") { 4096 } else { 8192 };
pub const DEFAULT_HASH_MB: usize = 16;
pub const MAX_HASH_MB: usize = 65536;
pub const MAX_THREADS: usize = 64;

/// Settings from setoption that the host keeps when it reallocates the hash table.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Options {
    pub hash_mb: usize,
    pub threads: usize,
    /// Bonus for keeping our pieces, negative to trade them.
    pub style: i32,
}

impl Default for Options {
    fn default() -> Self {
        Self { hash_mb: DEFAULT_HASH_MB, threads: 1, style: 0 }
    }
}

/// Position and history of the game.
#[derive(Default)]
pub struct Game<'a> {
    pub pos: Position,
    pub history: History,
    pub learned: Learned,
    pub tt: Tt<'a>,
    pub options: Options,
    /// Set when the hash size changed and the table must be reallocated.
    pub resize: bool,
}

impl<'a> Game<'a> {
    fn reset(&mut self) {
        self.pos.reset();
        self.history.clear();
        self.learned = Learned::new();
        self.tt.clear();
    }
}

/// Apply the moves that are in the arg string.
/// If parsing a move fails, it aborts.
fn apply_moves(args: &str, game: &mut Game) {
    for m in args.split_ascii_whitespace() {
        let Some(m) = parse_move(&game.pos, m) else { return };
        game.history.push(game.pos.hash);
        make_move_dyn(&mut game.pos, m);
        if game.pos.halfmove == 0 {
            game.history.clear();
        }
    }
}

/// Process "position ..." commands.
fn process_position_cmd(args: &str, game: &mut Game) -> Option<()> {
    game.history.clear();
    let (setup, moves) = args.split_once("moves").unwrap_or((args, ""));
    let setup = setup.trim();
    game.pos = if setup == "startpos" { Position::default() } else { Position::from_fen(setup.strip_prefix("fen")?)? };
    apply_moves(moves, game);
    Some(())
}

/// Time kept back per move for communication delays.
pub const MOVE_OVERHEAD: u32 = 50;

/// Soft and hard search limits in ms, or None for no limit.
pub fn time_budget(movetime: Option<u32>, time: Option<u32>, inc: u32) -> Option<Limits> {
    let (soft, hard) = match movetime {
        Some(m) => {
            let t = m.saturating_sub(MOVE_OVERHEAD);
            (t, t)
        }
        None => {
            let t = time?;
            let soft = soft_limit(t, inc);
            let hard = hard_limit(t, soft).min(t.saturating_sub(MOVE_OVERHEAD) / 2);
            (soft.min(hard), hard)
        }
    };
    Some(Limits { soft: soft.max(5), hard: hard.max(5) })
}

/// Host for helper threads, which neither read input nor print.
struct Quiet;

impl core::fmt::Write for Quiet {
    fn write_str(&mut self, _: &str) -> core::fmt::Result {
        Ok(())
    }
}

impl Host for Quiet {
    fn read_line(&mut self, _: &mut [u8]) -> Option<usize> {
        None
    }

    fn wait_line(&mut self, _: &mut [u8]) -> Option<usize> {
        None
    }

    fn now_ms(&self) -> u32 {
        0
    }
}

/// Perform a search.
/// Returns a move (if successful) and a quit flag (true if a quit was requested).
fn go<H: Host>(host: &mut H, game: &mut Game, args: &str) -> (Option<Move>, bool) {
    let (mut depth, mut movetime, mut time, mut inc) = (None, None, [None; 2], [0; 2]);
    let mut words = args.split_ascii_whitespace();
    // Parse as i64 so negative times (GUIs send them when flagging) clamp to 0 instead of failing.
    let num = |w: &mut core::str::SplitAsciiWhitespace| {
        w.next()?.parse::<i64>().ok().map(|v| v.clamp(0, u32::MAX as i64) as u32)
    };
    let mut ponder = false;

    while let Some(w) = words.next() {
        match w {
            "depth" => depth = num(&mut words),
            "movetime" => movetime = num(&mut words),
            "wtime" => time[0] = num(&mut words),
            "btime" => time[1] = num(&mut words),
            "winc" => inc[0] = num(&mut words).unwrap_or(0),
            "binc" => inc[1] = num(&mut words).unwrap_or(0),
            "ponder" => ponder = true,
            _ => {}
        }
    }

    let me = game.pos.player as usize;
    let budget = time_budget(movetime, time[me], inc[me]);
    game.tt.new_search();
    let (pos, tt, stop) = (game.pos, &game.tt, AtomicBool::new(false));
    let history = game.history.clone();
    // Helpers search the same position until the main search ends, sharing what they find through the table.
    let style = game.options.style;
    let helper = |_: usize| {
        let (mut history, mut learned) = (history.clone(), Learned::new());
        Search::new(&mut Quiet, &mut history, &mut learned, tt, None)
            .with_shared_stop(&stop)
            .with_style(me, style)
            .search(&pos, None);
    };
    let mut result = (None, false);
    host.parallel(game.options.threads, &helper, &mut |host| {
        let mut search = Search::new(host, &mut game.history, &mut game.learned, tt, budget).with_style(me, style);
        if ponder {
            search.ponder();
        }
        result = search.search(&pos, depth);
        stop.store(true, Relaxed);
    });
    let (best, quit) = result;
    (best.map(|(m, _)| m), quit)
}

/// Expected reply to m from the hash table, if it is legal.
fn ponder_move(pos: &Position, m: Move, tt: &Tt) -> Option<Move> {
    let mut child = *pos;
    make_move_dyn(&mut child, m);
    let reply = tt.probe(child.hash)?.mv;
    is_legal_dyn(&child, reply).then_some(reply)
}

/// Applies a setoption command of the form name <id> value <x>.
fn set_option(args: &str, game: &mut Game) {
    let Some((name, value)) = args.strip_prefix("name ").and_then(|a| a.split_once(" value ")) else { return };
    // The value is the title, rating, type and name of the opponent.
    if name.trim().eq_ignore_ascii_case("uci_opponent") {
        let rating = value.split_ascii_whitespace().nth(1).and_then(|r| r.parse().ok());
        game.options.style = rating.map_or(0, style);
        return;
    }
    if let Ok(value) = value.trim().parse() {
        ideas::set(name.trim(), value);
    }
    let Ok(value) = value.trim().parse::<usize>() else { return };
    if name.trim().eq_ignore_ascii_case("hash") {
        let mb = value.clamp(1, MAX_HASH_MB);
        game.resize |= mb != game.options.hash_mb;
        game.options.hash_mb = mb;
    } else if name.trim().eq_ignore_ascii_case("threads") {
        game.options.threads = value.clamp(1, MAX_THREADS);
    }
}

/// Process an input line.
pub fn process<H: Host>(line: &str, host: &mut H, game: &mut Game) -> bool {
    let line = line.trim();
    let (cmd, rest) = line.split_once(' ').unwrap_or((line, ""));
    let mut reply = |s| writeln!(host, "{s}").is_ok();
    match cmd {
        "quit" => return false,
        "uci" => {
            let _ = writeln!(host, "id name Sunsnake {}\nid author nathsys", env!("CARGO_PKG_VERSION"));
            for name in ideas::NAMES {
                let _ = writeln!(host, "option name {name} type check default true");
            }
            return writeln!(
                host,
                "option name Hash type spin default {DEFAULT_HASH_MB} min 1 max {MAX_HASH_MB}\noption name Threads type spin default 1 min 1 max {MAX_THREADS}\noption name UCI_Opponent type string default <empty>\nuciok"
            )
            .is_ok();
        }
        "isready" => return reply("readyok"),
        "ucinewgame" => game.reset(),
        "setoption" => set_option(rest, game),
        "position" => {
            process_position_cmd(rest, game);
        }
        "go" => {
            let (m, quit) = go(host, game, rest);
            let ok = match m {
                Some(m) => match ponder_move(&game.pos, m, &game.tt) {
                    Some(p) => writeln!(host, "bestmove {} ponder {}", move_to_string(m), move_to_string(p)),
                    None => writeln!(host, "bestmove {}", move_to_string(m)),
                },
                None => writeln!(host, "bestmove 0000"),
            };
            // If quit is true, exit.
            return ok.is_ok() && !quit;
        }
        _ => {}
    }
    true
}

/// Loop that processes input lines.
/// Returns true when the hash size changed, so the host should reallocate the table and run again.
pub fn run<H: Host>(host: &mut H, tt: Tt, options: &mut Options) -> bool {
    let mut buf = [0u8; BUFFSIZE];
    let mut game = Game { tt, options: *options, ..Default::default() };
    while let Some(n) = host.wait_line(&mut buf) {
        let line = core::str::from_utf8(&buf[..n]).unwrap_or("");
        let keep_going = process(line, host, &mut game);
        *options = game.options;
        if !keep_going {
            return false;
        }
        if game.resize {
            return true;
        }
    }
    false
}
