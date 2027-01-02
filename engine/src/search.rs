mod accs;
mod depth;
mod pruning;

use crate::Host;
use crate::history::History;
use crate::ideas::{Idea::*, on, when};
use crate::learned::{Learned, nudge};
#[cfg(feature = "nnue")]
use crate::nnue::{NET, RefreshCache};
use crate::params::*;
use crate::picker::{MovePicker, danger, victim};
use crate::see::see_ge;
use crate::tt::{EXACT, Entry, LOWER, Tt, UPPER};
#[cfg(not(feature = "nnue"))]
use accs::RefreshCache;
use accs::{Accs, child_accs, evaluate, root_accs};
use core::sync::atomic::{AtomicBool, Ordering::Relaxed};
use depth::{can_reduce, internal_reduction};
use pruning::{check_squares, late};
use sunsnake_core::*;

pub const INF: i32 = 32_000;
pub const MATE: i32 = 30_000;
pub(crate) const MAX_PLY: i32 = 256;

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

/// UCI score as centipawns or moves to mate.
fn uci_score(score: i32) -> (&'static str, i32) {
    if score.abs() > MATE - MAX_PLY {
        let moves = (MATE - score.abs() + 1) / 2;
        ("mate", if score > 0 { moves } else { -moves })
    } else {
        ("cp", score)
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

/// Whether a score is a forced mate for either side.
fn is_mate(score: i32) -> bool {
    score.abs() >= MATE - MAX_PLY
}

/// Whether a move is not a capture or promotion.
fn is_quiet(m: Move) -> bool {
    m & (CAPTURE | PROMOTION) == 0
}

/// A position in the search tree and what the ideas know about it.
struct Node<'p> {
    pos: &'p Position,
    accs: &'p Accs<'p>,
    depth: i32,
    alpha: i32,
    beta: i32,
    ply: i32,
    /// Whether this can be the main line, where the exact score matters.
    pv: bool,
    in_check: bool,
    /// Move that a singular extension leaves out, or 0.
    excluded: Move,
    /// Static eval, -INF in check.
    eval: i32,
    /// Whether the eval went up since our last move, or is good enough already.
    improving: bool,
}

pub struct Search<'a, 'b, H: Host> {
    host: &'a mut H,
    /// Hashes of earlier positions.
    history: &'a mut History,
    learned: &'a mut Learned,
    start: u32,
    limits: Limits,
    nodes: u64,
    stopped: bool,
    quit: bool,
    one_depth_done: bool,
    tt: &'a Tt<'b>,
    /// Squares the opponent attacks, per ply.
    threats: [BitBoard; MAX_PLY as usize],
    node_limit: u64,
    /// Set by the main thread to end a helper's search.
    shared_stop: Option<&'a AtomicBool>,
    excluded: [Move; MAX_PLY as usize],
    pondering: bool,
    ponder_limits: Limits,
    /// Plies where a beta cutoff is expected.
    cut: [bool; MAX_PLY as usize + 1],
    /// Static eval per ply, -INF in check.
    evals: [i32; MAX_PLY as usize],
    /// Reduction of the move that led to each ply.
    reductions: [i32; MAX_PLY as usize + 1],
    root_depth: i32,
    /// Width of the window at the root.
    root_window: i32,
    /// Nodes spent on the best root move.
    best_nodes: u64,
    /// Bonus per player for having pieces on the board.
    style: [i32; 2],
    cache: RefreshCache,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Limits {
    pub soft: u32,
    pub hard: u32,
}

impl<'a, 'b, H: Host> Search<'a, 'b, H> {
    pub fn new(
        host: &'a mut H,
        history: &'a mut History,
        learned: &'a mut Learned,
        tt: &'a Tt<'b>,
        budget: Option<Limits>,
    ) -> Self {
        Self {
            host,
            history,
            learned,
            start: 0,
            limits: budget.unwrap_or(Limits { soft: u32::MAX, hard: u32::MAX }),
            nodes: 0,
            stopped: false,
            quit: false,
            one_depth_done: false,
            tt,
            threats: [0; MAX_PLY as usize],
            node_limit: u64::MAX,
            shared_stop: None,
            excluded: [0; MAX_PLY as usize],
            pondering: false,
            ponder_limits: Limits { soft: u32::MAX, hard: u32::MAX },
            cut: [false; MAX_PLY as usize + 1],
            evals: [-INF; MAX_PLY as usize],
            reductions: [0; MAX_PLY as usize + 1],
            root_depth: 0,
            root_window: 1,
            best_nodes: 0,
            style: [0; 2],
            #[cfg(feature = "nnue")]
            cache: RefreshCache::new(&NET),
            #[cfg(not(feature = "nnue"))]
            cache: RefreshCache,
        }
    }

    /// Ends the search as soon as the flag is set, for helper threads.
    pub fn with_shared_stop(mut self, stop: &'a AtomicBool) -> Self {
        self.shared_stop = Some(stop);
        self
    }

    /// Stops deepening after this many nodes, and aborts at a multiple of it.
    pub fn with_node_limit(mut self, nodes: u64) -> Self {
        self.node_limit = nodes;
        self
    }

    /// Makes the player keep pieces, or trade them if the bonus is negative.
    pub fn with_style(mut self, player: usize, bonus: i32) -> Self {
        self.style[player] = bonus;
        self.style[player ^ 1] = -bonus;
        self
    }

    /// Searches without limits until ponderhit, then switches to the real budget.
    pub fn ponder(&mut self) {
        self.ponder_limits = self.limits;
        self.limits = Limits { soft: u32::MAX, hard: u32::MAX };
        self.pondering = true;
    }

    fn store(&mut self, hash: Hash, mv: Move, score: i32, depth: i32, bound: u8, ply: i32) {
        if self.stopped || mv == 0 {
            return;
        }
        self.tt.store(hash, Entry::new(mv, to_tt(score, ply) as i16, depth as i8, bound));
    }

    /// Handles a command that arrives during the search.
    fn handle_command(&mut self, cmd: &str) {
        match cmd.trim() {
            "stop" => {
                self.limits.hard = 0;
                self.pondering = false;
            }
            "quit" => {
                self.limits.hard = 0;
                self.quit = true;
            }
            "isready" => {
                let _ = writeln!(self.host, "readyok");
            }
            "ponderhit" => {
                self.limits = self.ponder_limits;
                self.start = self.host.now_ms();
                self.pondering = false;
            }
            _ => {}
        }
    }

    /// Blocks until ponderhit, stop or quit when the search ended while pondering.
    fn wait_for_ponder_end(&mut self) {
        let mut buf = [0u8; 16];
        while self.pondering && !self.quit {
            let Some(n) = self.host.wait_line(&mut buf) else {
                return;
            };
            self.handle_command(core::str::from_utf8(&buf[..n]).unwrap_or(""));
        }
    }

    fn check_stop(&mut self) -> bool {
        if self.shared_stop.is_some_and(|s| s.load(Relaxed)) {
            self.stopped = true;
            return true;
        }
        let mut buf = [0u8; 16];
        if let Some(n) = self.host.read_line(&mut buf) {
            self.handle_command(core::str::from_utf8(&buf[..n]).unwrap_or(""));
        }
        if !self.one_depth_done {
            return false;
        }
        // Abort a runaway depth well past the node limit.
        let too_many_nodes = self.nodes >= self.node_limit.saturating_mul(HARD_NODE_FACTOR);
        self.stopped = self.stopped || self.elapsed() >= self.limits.hard || too_many_nodes;
        self.stopped
    }

    /// Milliseconds since the search started.
    fn elapsed(&self) -> u32 {
        self.host.now_ms().wrapping_sub(self.start)
    }

    /// Reward a quiet cutoff move and penalise the quiet moves tried before it.
    fn update_quiet(&mut self, pos: &Position, m: Move, depth: i32, ply: usize, tried: &[Move]) {
        self.bump(pos, m, history_bonus(depth), ply);
        for &q in tried {
            self.bump(pos, q, -history_bonus(depth), ply);
        }
        self.learned.cont.update(pos, ply, m, tried, depth);
    }

    /// Nudge a quiet move's history towards the bonus sign.
    fn bump(&mut self, pos: &Position, m: Move, bonus: i32, ply: usize) {
        if !on(QuietHistory) {
            return;
        }
        let (from, to, _) = decode(m);
        let quiet = &mut self.learned.quiet[danger(self.threats[ply], from, to)];
        nudge(&mut quiet[pos.player as usize][pos.piece_on(from)][to], bonus);
    }

    /// Nudge a capture's history towards the bonus sign.
    fn bump_capture(&mut self, pos: &Position, m: Move, bonus: i32) {
        if !on(CaptureHistory) {
            return;
        }
        let (from, to, _) = decode(m);
        nudge(&mut self.learned.captures[pos.piece_on(from)][to][victim(pos, m)], bonus);
    }

    /// Finds and remembers the squares the opponent attacks.
    fn find_threats(&mut self, pos: &Position, ply: usize) -> BitBoard {
        self.threats[ply] = match pos.player {
            Player::White => pos.attacks_by::<Black>(pos.occ),
            Player::Black => pos.attacks_by::<White>(pos.occ),
        };
        self.threats[ply]
    }

    /// History score of a quiet move.
    fn hist(&self, pos: &Position, m: Move, ply: usize) -> i32 {
        let (from, to, _) = decode(m);
        self.learned.quiet[danger(self.threats[ply], from, to)][pos.player as usize][pos.piece_on(from)][to] as i32
    }

    /// Static eval for the side to move, smaller as pieces come off and the fifty-move rule gets closer, and corrected by earlier searches.
    fn eval(&mut self, pos: &Position, accs: &Accs) -> i32 {
        let eval = self.full_eval(pos, accs);
        let eval = eval * (FIFTY_SCALE - when(FiftyMoveScale, pos.halfmove as i32)) / FIFTY_SCALE;
        let eval = eval * (132 - when(MaterialScale, 32 - pos.occ.count_ones() as i32)) / 132;
        let pieces = (pos.occ & !pos.pieces[PAWN]).count_ones() as i32;
        let style = self.style[pos.player as usize] * pieces / 16;
        eval + when(CorrectionHistory, self.learned.correction.get(pos)) + style
    }

    /// The stored score of a position when its bound says it is closer to the truth than the eval.
    fn refine(&self, hash: Hash, eval: i32) -> i32 {
        if !on(HashEval) {
            return eval;
        }
        match self.tt.probe(hash).map(|e| (e.score as i32, e.bound)) {
            Some((score, _)) if is_mate(score) => eval,
            Some((score, EXACT)) => score,
            Some((score, LOWER)) => eval.max(score),
            Some((score, _)) => eval.min(score),
            None => eval,
        }
    }

    /// Remembers how far the eval was off, unless the score is a mate.
    fn learn_correction(&mut self, pos: &Position, ply: usize, score: i32, depth: i32) {
        if !is_mate(score) {
            self.learned.correction.update(pos, score - self.evals[ply], depth);
        }
    }

    /// Network score of a position, from the hash table if it was stored before.
    fn full_eval(&mut self, pos: &Position, accs: &Accs) -> i32 {
        if let Some(eval) = self.tt.probe_eval(pos.hash) {
            return eval;
        }
        let eval = evaluate(pos, accs, &mut self.cache);
        self.tt.store_eval(pos.hash, eval);
        eval
    }

    /// Evaluate the best few captures until none are left.
    fn quiesce(&mut self, pos: &Position, accs: &Accs, mut alpha: i32, beta: i32) -> i32 {
        if self.stopped || (self.nodes % H::CHECK_INTERVAL == 0 && self.check_stop()) {
            return 0;
        }
        let eval = self.eval(pos, accs);
        let stand_pat = self.refine(pos.hash, eval);
        if stand_pat >= beta || self.host.stack_low() {
            return stand_pat;
        } else if stand_pat > alpha {
            alpha = stand_pat;
        }
        let mut best = stand_pat;
        let mut picker = MovePicker::captures();
        for _ in 0..if on(FewCaptures) { QUIESCE_MAX_CAPTURES } else { usize::MAX } {
            let Some(cap) = picker.next(pos, self.learned, [None; 2]) else { break };
            let mut child = *pos;
            make_move_dyn(&mut child, cap);
            self.tt.prefetch(child.hash);
            let next = child_accs(pos, cap, accs);
            self.nodes += 1;
            let score = -self.quiesce(&child, &next, -beta, -alpha);
            if score >= beta {
                return score;
            }
            best = best.max(score);
            alpha = alpha.max(score);
        }

        best
    }

    /// Stored move for this position, and the stored score if it settles the node.
    fn probe_tt(&self, hash: Hash, depth: i32, alpha: i32, beta: i32, ply: i32) -> (Option<Move>, Option<i32>) {
        let Some(e) = self.tt.probe(hash) else {
            return (None, None);
        };
        let score = from_tt(e.score as i32, ply);
        let usable = on(HashCut)
            && e.depth as i32 >= depth
            && match e.bound {
                EXACT => true,
                LOWER => score >= beta,
                UPPER => score <= alpha,
                _ => false,
            };
        (Some(e.mv), usable.then_some(score))
    }

    /// Zero window search of a later move, re-searched at full depth and then full window if it beats alpha.
    fn pvs(&mut self, child: &Position, accs: &Accs, depth: i32, r: i32, window: (i32, i32), ply: i32) -> i32 {
        let (alpha, beta) = window;
        let p = ply as usize;
        let mut depth = depth - 1;
        self.cut[p + 1] = r > 0 || !self.cut[p];
        self.reductions[p + 1] = r;
        let mut score = -self.negamax(child, accs, depth - r, -alpha - 1, -alpha, ply + 1);
        self.reductions[p + 1] = 0;
        if r > 0 && score > alpha {
            // One depth more for a move that did much better than expected.
            depth += (on(DeeperResearch) && r >= 2 && score > alpha + DEEPER_MARGIN) as i32;
            self.cut[p + 1] = !self.cut[p];
            score = -self.negamax(child, accs, depth, -alpha - 1, -alpha, ply + 1);
        }
        if score > alpha && score < beta {
            self.cut[p + 1] = false;
            score = -self.negamax(child, accs, depth, -beta, -alpha, ply + 1);
        }
        score
    }

    /// Learns from a move that beat beta and from the moves before it that did not.
    fn learn_cutoff(&mut self, n: &Node, m: Move, score: i32, quiets: &[Move], captures: &[Move]) {
        let p = n.ply as usize;
        if n.excluded == 0 && is_quiet(m) && !n.in_check && score > n.eval {
            self.learn_correction(n.pos, p, score, n.depth);
        }
        if m & CAPTURE == 0 {
            self.update_quiet(n.pos, m, n.depth, p, quiets);
        } else {
            self.bump_capture(n.pos, m, history_bonus(n.depth));
        }
        for &c in captures {
            self.bump_capture(n.pos, c, -history_bonus(n.depth));
        }
    }

    /// Negamax with alpha beta pruning.
    fn negamax(&mut self, pos: &Position, accs: &Accs, depth: i32, alpha: i32, beta: i32, ply: i32) -> i32 {
        self.nodes += 1;

        // Guards.
        if ply >= MAX_PLY - 1 || self.host.stack_low() {
            return self.eval(pos, accs);
        }
        if self.stopped || (self.nodes % H::CHECK_INTERVAL == 0 && self.check_stop()) {
            return 0;
        }
        if pos.halfmove >= 100 || self.history.is_repetition(pos.hash, pos.halfmove) {
            return 0;
        }
        let alpha = self.repetition_draw(pos, alpha);
        if alpha >= beta {
            return alpha;
        }
        let in_check = pos.in_check();
        // Quiescence only looks at captures, so it can't start in check.
        let depth = if in_check { depth.max(1) } else { depth };
        if depth <= 0 {
            return self.quiesce(pos, accs, alpha, beta);
        }

        let p = ply as usize;
        let (pv, excluded) = (beta - alpha > 1, self.excluded[p]);
        let (hash_move, hash_score) = self.probe_tt(pos.hash, depth, alpha, beta, ply);
        if let (Some(score), 0, false) = (hash_score, excluded, pv) {
            return score;
        }

        let eval = if in_check { -INF } else { self.eval(pos, accs) };
        self.evals[p] = eval;
        let before = if ply >= 2 { self.evals[p - 2] } else { -INF };
        let improving = on(Improving) && !in_check && (before != -INF && eval > before || eval >= beta);
        let mut n = Node { pos, accs, depth, alpha, beta, ply, pv, in_check, excluded, eval, improving };

        n.depth -= internal_reduction(&n, hash_move);
        n.depth += self.eval_swing(&n);

        // Ideas that skip the whole position.
        let skipped = self
            .reverse_futility(&n)
            .or_else(|| self.razoring(&n))
            .or_else(|| self.null_move(&n))
            .or_else(|| self.near_hash_cut(&n));
        if let Some(score) = skipped {
            return score;
        }
        let hash_move = hash_move.filter(|&m| is_legal_dyn(pos, m));
        let extension = match self.extension(&n, hash_move) {
            Ok(extension) => extension,
            Err(score) => return score,
        };

        // Move loop.
        let threats = self.find_threats(pos, p);
        let mut picker = MovePicker::new(hash_move, threats);
        let (mut best, mut best_score) = (0, -INF);
        let (mut quiets, mut captures) = ([0u16; 64], [0u16; 32]);
        let (mut nq, mut nc) = (0, 0);
        let mut checks = None;

        for i in 0usize.. {
            let Some(m) = picker.next(pos, self.learned, self.learned.cont.get(p)) else {
                if i == 0 {
                    return if in_check { -MATE + ply } else { 0 };
                }
                break;
            };
            if m == excluded {
                continue;
            }

            // Ideas that skip the move, once there is one that does not get mated.
            let quiet = is_quiet(m);
            if !in_check && best_score > -(MATE - MAX_PLY) {
                let late = late(&n, i);
                if quiet && (late || self.skip_quiet(&n, m, i, picker.score())) {
                    let checks = checks.get_or_insert_with(|| check_squares(pos));
                    let gives_check = |m| {
                        let (from, to, _) = decode(m);
                        checks[pos.piece_on(from)] >> to & 1 != 0
                    };
                    // No later quiet move can do better, so only the checks are left.
                    if late {
                        picker.keep_quiets(gives_check);
                    }
                    if !gives_check(m) {
                        continue;
                    }
                }
                if m & CAPTURE != 0 && self.skip_capture(&n, m) {
                    continue;
                }
            }

            let mut child = *pos;
            make_move_dyn(&mut child, m);
            self.tt.prefetch(child.hash);
            let next = child_accs(pos, m, accs);
            let (_, to, _) = decode(m);
            self.learned.cont.follow(p + 1, child.piece_on(to), to);
            self.history.push(pos.hash);
            let depth = if Some(m) == hash_move { n.depth + extension } else { n.depth };
            let score = if i == 0 {
                best = m;
                self.cut[p + 1] = !pv && !self.cut[p];
                self.reductions[p + 1] = 0;
                -self.negamax(&child, &next, depth - 1, -beta, -n.alpha, ply + 1)
            } else {
                let r = self.late_move_reduction(&n, m, i, &child);
                self.pvs(&child, &next, depth, r, (n.alpha, beta), ply)
            };
            self.history.pop();
            if self.stopped {
                return 0;
            }

            if score >= beta {
                if excluded == 0 {
                    self.store(pos.hash, m, score, n.depth, LOWER, ply);
                }
                self.learn_cutoff(&n, m, score, &quiets[..nq], &captures[..nc]);
                return score;
            }
            best_score = best_score.max(score);
            if score > n.alpha {
                n.alpha = score;
                best = m;
            }
            if quiet && nq < 64 {
                quiets[nq] = m;
                nq += 1;
            }
            if m & CAPTURE != 0 && nc < 32 {
                captures[nc] = m;
                nc += 1;
            }
        }

        if excluded == 0 {
            let bound = if n.alpha > alpha { EXACT } else { UPPER };
            self.store(pos.hash, best, best_score, n.depth, bound, ply);
            // Only when the score says something about the eval of a quiet position.
            if !in_check && if bound == EXACT { is_quiet(best) } else { best_score < eval } {
                self.learn_correction(pos, p, best_score, n.depth);
            }
        }
        best_score
    }

    /// Search every root move in the window, returning the best move and score, or None if none beat alpha.
    fn search_root(
        &mut self,
        pos: &Position,
        accs: &Accs,
        depth: i32,
        prev_best: Option<Move>,
        mut alpha: i32,
        beta: i32,
    ) -> Option<(Move, i32)> {
        self.root_window = beta - alpha;
        let mut ret = None;
        let in_check = pos.in_check();
        let threats = self.find_threats(pos, 0);
        let mut picker = MovePicker::new(prev_best, threats);
        for i in 0usize.. {
            let Some(m) = picker.next(pos, self.learned, [None; 2]) else { break };
            let before = self.nodes;
            let mut child = *pos;
            make_move_dyn(&mut child, m);
            self.tt.prefetch(child.hash);
            let next = child_accs(pos, m, accs);
            let (_, to, _) = decode(m);
            self.learned.cont.follow(1, child.piece_on(to), to);
            self.history.push(pos.hash);
            let score = if i == 0 {
                self.cut[1] = false;
                self.reductions[1] = 0;
                -self.negamax(&child, &next, depth - 1, -beta, -alpha, 1)
            } else {
                let reduce = can_reduce(depth, m, i) && !in_check && !child.in_check();
                let r = (self.reduction(depth, i, self.hist(pos, m, 0), true) - 1024) / 1024;
                let r = if reduce { r.clamp(0, depth - 2) } else { 0 };
                self.pvs(&child, &next, depth, r, (alpha, beta), 0)
            };
            self.history.pop();
            if self.stopped {
                return None;
            }

            if score > alpha {
                alpha = score;
                ret = Some((m, score));
                self.best_nodes = self.nodes - before;
            }
            if score >= beta {
                break;
            }
        }
        ret
    }

    /// Searches the root in a small window around the last score, widening it until the score fits.
    fn search_window(
        &mut self,
        pos: &Position,
        accs: &Accs,
        depth: i32,
        last: Option<(Move, i32)>,
    ) -> Option<(Move, i32)> {
        let (mut lo, mut hi, mut delta) = (-INF, INF, ASPIRATION_DELTA);
        if let (Some((_, score)), true) = (last, on(AspirationWindows) && depth >= ASPIRATION_MIN_DEPTH) {
            (lo, hi) = (score - delta, score + delta);
        }
        let mut first = last.map(|(m, _)| m);
        loop {
            let result = self.search_root(pos, accs, depth, first, lo, hi);
            delta = if delta > 200 { INF } else { delta * 3 };
            match result {
                _ if self.stopped => return None,
                Some((m, score)) if score >= hi => (first, hi) = (Some(m), (score + delta).min(INF)),
                None if lo > -INF => lo = (lo - delta).max(-INF),
                _ => return result,
            }
        }
    }

    /// Print the UCI info line for a finished depth.
    fn report(&mut self, depth: i32, m: Move, score: i32) {
        let nodes = self.nodes;
        let time = self.elapsed();
        let nps = nodes * 1000 / time.max(1) as u64;
        let (kind, value) = uci_score(score);
        let mv_str: MoveName = move_to_string(m);
        let _ = writeln!(
            self.host,
            "info depth {depth} score {kind} {value} nodes {nodes} nps {nps} time {time} pv {mv_str}"
        );
    }

    /// Entry search function, returns best move.
    pub fn search(&mut self, pos: &Position, max_depth: Option<u32>) -> (Option<(Move, i32)>, bool) {
        self.start = self.host.now_ms();
        let accs = root_accs(pos);

        let (mut best, mut stable): (Option<(Move, i32)>, u32) = (None, 0);
        for depth in 1..=(max_depth.unwrap_or(64).max(1) as i32) {
            let (last, before) = (best, self.nodes);
            self.root_depth = depth;
            let result = self.search_window(pos, &accs, depth, best);
            if self.stopped {
                break;
            }
            let Some((m, s)) = result else {
                break;
            };
            stable = if last.is_some_and(|(l, _)| l == m) { stable + 1 } else { 0 };
            best = result;
            self.report(depth, m, s);
            self.one_depth_done = true;
            if self.nodes >= self.node_limit {
                break;
            }
            let share = self.best_nodes * 100 / (self.nodes - before).max(1);
            let drop = last.map_or(0, |(_, l)| l - s);
            let soft = self.limits.soft;
            let soft = if on(TimeManagement) { scaled_soft(soft, stable, share as u32, drop) } else { soft };
            if self.elapsed() > soft.min(self.limits.hard) {
                break;
            }
        }
        self.wait_for_ponder_end();
        (best, self.quit)
    }
}
