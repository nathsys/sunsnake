use crate::Host;
use crate::eval::evaluate;
use crate::history::History;
use crate::tt::{EXACT, Entry, LOWER, Tt, UPPER};
use core::cmp::Reverse;
use sunsnake_core::*;

pub const INF: i32 = 32_000;
pub const MATE: i32 = 30_000;
const MAX_PLY: i32 = 256;
const NULL_R: i32 = 2;

/// Mate score relative to this node.
fn to_tt(score: i32, ply: i32) -> i32 {
    if score > MATE - MAX_PLY {
        score + ply
    } else if score < -(MATE - MAX_PLY) {
        score - ply
    } else {
        score
    }
}

/// Mate score relative to the root.
fn from_tt(score: i32, ply: i32) -> i32 {
    if score > MATE - MAX_PLY {
        score - ply
    } else if score < -(MATE - MAX_PLY) {
        score + ply
    } else {
        score
    }
}

pub struct Search<'a, 'b, H: Host> {
    host: &'a mut H,
    /// Hashes of earlier positions.
    history: &'a mut History,
    start: u32,
    budget: u32,
    nodes: u64,
    stopped: bool,
    quit: bool,
    one_depth_done: bool,
    tt: &'a mut Tt<'b>,
    killers: [[Move; 2]; MAX_PLY as usize],
}

/// Scores a move, used to sort a move list on which moves are more likely to be good moves.
#[inline(always)]
fn move_score(pos: &Position, m: Move, killers: Option<&[Move; 2]>) -> i32 {
    let (from, to, flag) = decode(m);
    if flag & CAPTURE == 0 {
        if flag & PROMOTION != 0 {
            return (1000 + flag - PROMOTION) as i32;
        }
        // Killer moves.
        if let Some(k) = killers {
            if m == k[0] {
                return 900;
            }
            if m == k[1] {
                return 800;
            }
        }
        return 0;
    }
    let to_piece = if flag == EP_CAPTURE { PAWN } else { pos.piece_on(to) };
    (1000 + to_piece * 8 - pos.piece_on(from)) as i32
}

fn sort_movelist(mut moves: MoveList, pos: &Position, killers: Option<&[Move; 2]>) -> MoveList {
    moves.sort_unstable_by_key(|&m| Reverse(move_score(pos, m, killers)));
    moves
}

impl<'a, 'b, H: Host> Search<'a, 'b, H> {
    pub fn new(host: &'a mut H, history: &'a mut History, tt: &'a mut Tt<'b>, budget: Option<u32>) -> Self {
        Self {
            host,
            history,
            start: 0,
            budget: budget.unwrap_or(u32::MAX),
            nodes: 0,
            stopped: false,
            quit: false,
            one_depth_done: false,
            tt,
            killers: [[0u16; 2]; MAX_PLY as usize],
        }
    }

    fn store(&mut self, hash: Hash, mv: Move, score: i32, depth: i32, bound: u8, ply: i32) {
        if self.stopped || mv == 0 {
            return;
        }
        self.tt.store(hash, Entry::new(mv, to_tt(score, ply) as i16, depth as i8, bound));
    }

    fn check_stop(&mut self) -> bool {
        let mut buf = [0u8; 16];
        if let Some(n) = self.host.read_line(&mut buf) {
            match core::str::from_utf8(&buf[..n]).unwrap_or("").trim() {
                "stop" => self.budget = 0,
                "quit" => {
                    self.budget = 0;
                    self.quit = true;
                }
                "isready" => {
                    let _ = writeln!(self.host, "readyok");
                }
                _ => {}
            }
        }
        if !self.one_depth_done {
            return false;
        }
        self.stopped = self.stopped || self.host.now_ms().wrapping_sub(self.start) >= self.budget;
        self.stopped
    }

    /// Evaluate captures until none are left.
    fn quiesce(&mut self, pos: &Position, mut alpha: i32, beta: i32) -> i32 {
        self.nodes += 1;
        if self.stopped || (self.nodes & 2047 == 0 && self.check_stop()) {
            return 0;
        }
        let stand_pat = evaluate(pos);
        if stand_pat >= beta {
            return stand_pat;
        } else if stand_pat > alpha {
            alpha = stand_pat;
        }
        for &cap in sort_movelist(generate_captures_dyn(pos), pos, None).iter() {
            let mut child = *pos;
            make_move_dyn(&mut child, cap);
            self.history.push(pos.hash);
            let score = -self.quiesce(&child, -beta, -alpha);
            self.history.pop();
            if score >= beta {
                return score;
            } else if score > alpha {
                alpha = score;
            }
        }

        alpha
    }

    /// Negamax with alpha beta pruning.
    fn negamax(&mut self, pos: &Position, depth: i32, mut alpha: i32, beta: i32, ply: i32) -> i32 {
        self.nodes += 1;

        // Guards.
        if self.stopped || (self.nodes & 2047 == 0 && self.check_stop()) {
            return 0;
        }
        if pos.halfmove >= 100 || self.history.is_repetition(pos.hash, pos.halfmove) {
            return 0;
        }
        if depth <= 0 {
            return self.quiesce(pos, alpha, beta);
        }

        // Transposition table pruning.
        let alpha_orig = alpha;
        let entry = self.tt.probe(pos.hash);
        let tt_move = entry.map(|e| e.mv);

        if let Some(e) = entry
            && e.depth as i32 >= depth
        {
            let score = from_tt(e.score as i32, ply);
            let usable = match e.bound {
                EXACT => true,
                LOWER => score >= beta,
                UPPER => score <= alpha,
                _ => false,
            };
            if usable {
                return score;
            }
        }

        // Null-move pruning.
        let us = pos.player as usize;
        if depth >= 3 && !pos.in_check() && pos.pieces_of(us)[KNIGHT..=QUEEN].iter().any(|&b| b != 0) {
            let mut child = *pos;
            make_null_move(&mut child);
            child.halfmove = 0;
            let score = -self.negamax(&child, depth - 1 - NULL_R, -beta, -beta + 1, ply + 1);
            if score >= beta {
                return beta;
            }
        }

        // Move loop.
        let mut moves = sort_movelist(generate_moves_dyn(pos), pos, Some(&self.killers[ply as usize]));
        if moves.is_empty() {
            return if pos.in_check() { -MATE + ply } else { 0 };
        }
        moves.move_to_front(tt_move);
        let mut best = moves[0];

        for &m in moves.iter() {
            let mut child = *pos;
            make_move_dyn(&mut child, m);
            self.history.push(pos.hash);
            let score = -self.negamax(&child, depth - 1, -beta, -alpha, ply + 1);
            self.history.pop();
            if score >= beta {
                self.store(pos.hash, m, score, depth, LOWER, ply);
                if m & CAPTURE == 0 && self.killers[ply as usize][0] != m {
                    self.killers[ply as usize][1] = self.killers[ply as usize][0];
                    self.killers[ply as usize][0] = m;
                }
                return score;
            }
            if score > alpha {
                alpha = score;
                best = m;
            }
        }

        let bound = if alpha > alpha_orig { EXACT } else { UPPER };
        self.store(pos.hash, best, alpha, depth, bound, ply);
        alpha
    }

    /// Internal search function, returns best move and its score.
    fn search_root(&mut self, pos: &Position, depth: i32, prev_best: Option<Move>) -> Option<(Move, i32)> {
        let mut ret = None;

        let (mut alpha, beta) = (-INF, INF);

        for &m in sort_movelist(generate_moves_dyn(pos), pos, None).move_to_front(prev_best).iter() {
            let mut child = *pos;
            make_move_dyn(&mut child, m);
            self.history.push(pos.hash);
            let score = -self.negamax(&child, depth - 1, -beta, -alpha, 1);
            self.history.pop();
            if score > alpha {
                alpha = score;
                ret = Some((m, score));
            }
        }
        ret
    }

    /// Entry search function, returns best move.
    pub fn search(&mut self, pos: &Position, max_depth: Option<u32>) -> (Option<Move>, bool) {
        self.start = self.host.now_ms();
        let mut best = None;
        for depth in 1..=(max_depth.unwrap_or(64).max(1) as i32) {
            if let Some((m, s)) = self.search_root(pos, depth, best) {
                if self.stopped {
                    break;
                }
                best = Some(m);
                let nodes = self.nodes;
                let mv_str: MoveName = move_to_string(m);
                let _ = writeln!(self.host, "info depth {depth} score cp {s} nodes {nodes} pv {mv_str}");
                self.one_depth_done = true;
            }
        }
        (best, self.quit)
    }
}
