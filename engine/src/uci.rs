use crate::Host;
use crate::search::Search;
use sunsnake_core::{Move, Position, make_move_dyn, move_to_string, parse_move};

/// Apply the moves that are in the arg string.
/// If parsing a move fails, it aborts.
pub fn apply_moves(args: &str, pos: &mut Position) {
    for m in args.split_ascii_whitespace() {
        let Some(m) = parse_move(pos, m) else { return };
        make_move_dyn(pos, m);
    }
}

/// Process "position ..." commands.
fn process_position_cmd(args: &str, pos: &mut Position) -> Option<()> {
    let (setup, moves) = args.split_once("moves").unwrap_or((args, ""));
    let setup = setup.trim();
    *pos = if setup == "startpos" { Position::default() } else { Position::from_fen(setup.strip_prefix("fen")?)? };
    apply_moves(moves, pos);
    Some(())
}

/// Perform a search.
fn go<H: Host>(host: &mut H, pos: &Position, args: &str) -> Option<Move> {
    let mut depth = 5;
    let mut words = args.split_ascii_whitespace();
    while let Some(w) = words.next() {
        if w == "depth" {
            if let Some(d) = words.next().and_then(|s| s.parse().ok()) {
                depth = d;
            }
        }
    }
    Search::new(host).search(pos, depth)
}

/// Process an input line.
pub fn process<H: Host>(line: &str, host: &mut H, pos: &mut Position) -> bool {
    let line = line.trim();
    let (cmd, rest) = line.split_once(' ').unwrap_or((line, ""));
    let mut reply = |s| writeln!(host, "{s}").is_ok();
    match cmd {
        "quit" => return false,
        "uci" => return reply("id name Sunsnake\nid author nathsys\nuciok"),
        "isready" => return reply("readyok"),
        "ucinewgame" => pos.reset(),
        "position" => {
            process_position_cmd(rest, pos);
        }
        "go" => {
            let ok = match go(host, pos, rest) {
                Some(m) => writeln!(host, "bestmove {}", move_to_string(m)),
                None => writeln!(host, "bestmove 0000"),
            };
            return ok.is_ok();
        }
        _ => {}
    }
    true
}

/// Loop that processes input lines.
pub fn run<H: Host>(host: &mut H) {
    let mut buf = [0u8; 2048];
    let mut pos = Position::default();
    loop {
        let Some(n) = host.read_line(&mut buf) else { continue };
        let line = core::str::from_utf8(&buf[..n]).unwrap_or("");
        if !process(line, host, &mut pos) {
            break;
        }
    }
}
