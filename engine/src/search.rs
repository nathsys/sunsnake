use crate::Host;
#[cfg(not(feature = "nnue"))]
use crate::eval;
use crate::history::History;
use crate::learned::{Learned, nudge};
#[cfg(feature = "nnue")]
use crate::nnue::{self, Accumulator, NET, RefreshCache};
use crate::params::*;
use crate::picker::{MovePicker, danger, victim};
use crate::see::see_ge;
use crate::tt::{EXACT, Entry, LOWER, Tt, UPPER};
use core::sync::atomic::{AtomicBool, Ordering::Relaxed};
#[cfg(feature = "nnue")]
use core::{
    cell::{Cell, UnsafeCell},
    mem::MaybeUninit,
};
use sunsnake_core::*;

pub const INF: i32 = 32_000;
pub const MATE: i32 = 30_000;
pub(crate) const MAX_PLY: i32 = 256;

/// Accumulators of both sides, computed from the parent when first needed, or nothing without NNUE.
#[cfg(feature = "nnue")]
struct Accs<'p> {
    parent: Option<(&'p Position, Move, &'p Accs<'p>)>,
    ready: Cell<bool>,
    vals: UnsafeCell<[MaybeUninit<Accumulator>; 2]>,
}
#[cfg(not(feature = "nnue"))]
struct Accs;

#[cfg(feature = "nnue")]
impl Accs<'_> {
    fn get(&self, cache: &mut RefreshCache) -> &[Accumulator; 2] {
        if let (false, Some((pos, m, accs))) = (self.ready.get(), self.parent) {
            let from = accs.get(cache);
            // SAFETY: nothing else refers to the values until they are ready, and Accs is never shared between threads.
            nnue::after_move(&NET, pos, m, from, cache, unsafe { &mut *self.vals.get() });
            self.ready.set(true);
        }
        // SAFETY: the values are written, by after_move or by root_accs, which is the only place without a parent.
        unsafe { &*(self.vals.get() as *const [Accumulator; 2]) }
    }
}

/// Returns the accumulators of the root position.
#[cfg(feature = "nnue")]
fn root_accs(pos: &Position) -> Accs<'static> {
    let vals = [0, 1].map(|p| MaybeUninit::new(Accumulator::refresh(&NET, pos, p)));
    Accs { parent: None, ready: Cell::new(true), vals: vals.into() }
}

/// Returns the accumulators of a child position.
#[cfg(feature = "nnue")]
#[inline(always)]
fn child_accs<'p>(parent: &'p Position, m: Move, accs: &'p Accs<'p>) -> Accs<'p> {
    Accs { parent: Some((parent, m, accs)), ready: Cell::new(false), vals: [const { MaybeUninit::uninit() }; 2].into() }
}

/// Returns the network evaluation for the side to move.
#[cfg(feature = "nnue")]
fn evaluate(pos: &Position, accs: &Accs, cache: &mut RefreshCache) -> i32 {
    let (us, accs) = (pos.player as usize, accs.get(cache));
    nnue::evaluate(&NET, &accs[us], &accs[us ^ 1], pos.occ.count_ones())
}

#[cfg(not(feature = "nnue"))]
struct RefreshCache;

#[cfg(not(feature = "nnue"))]
fn root_accs(_: &Position) -> Accs {
    Accs
}

#[cfg(not(feature = "nnue"))]
fn child_accs(_: &Position, _: Move, _: &Accs) -> Accs {
    Accs
}

/// Returns the handcrafted evaluation for the side to move.
#[cfg(not(feature = "nnue"))]
fn evaluate(pos: &Position, _: &Accs, _: &mut RefreshCache) -> i32 {
    eval::evaluate(pos)
}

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

/// Squares from which each type of piece attacks the enemy king.
fn check_squares(pos: &Position) -> [BitBoard; 6] {
    let king = pos.pieces_of(pos.player as usize ^ 1)[KING];
    let k = king.trailing_zeros() as Square;
    let pawns = if pos.player == Player::White { pawn_attacks::<Black>(king) } else { pawn_attacks::<White>(king) };
    let (bishop, rook) = (bishop_attacks(k, pos.occ), rook_attacks(k, pos.occ));
    [pawns, knight_attacks(k), bishop, rook, bishop | rook, 0]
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
        let (from, to, _) = decode(m);
        let quiet = &mut self.learned.quiet[danger(self.threats[ply], from, to)];
        nudge(&mut quiet[pos.player as usize][pos.piece_on(from)][to], bonus);
    }

    /// Nudge a capture's history towards the bonus sign.
    fn bump_capture(&mut self, pos: &Position, m: Move, bonus: i32) {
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
        let eval = self.full_eval(pos, accs) * (FIFTY_SCALE - pos.halfmove as i32) / FIFTY_SCALE;
        let pieces = (pos.occ & !pos.pieces[PAWN]).count_ones() as i32;
        let style = self.style[pos.player as usize] * pieces / 16;
        eval * (100 + pos.occ.count_ones() as i32) / 132 + self.learned.correction.get(pos) + style
    }

    /// The stored score of a position when its bound says it is closer to the truth than the eval.
    fn refine(&self, hash: Hash, eval: i32) -> i32 {
        match self.tt.probe(hash).map(|e| (e.score as i32, e.bound)) {
            Some((score, _)) if score.abs() >= MATE - MAX_PLY => eval,
            Some((score, EXACT)) => score,
            Some((score, LOWER)) => eval.max(score),
            Some((score, _)) => eval.min(score),
            None => eval,
        }
    }

    /// Remembers how far the eval was off, unless the score is a mate.
    fn learn_correction(&mut self, pos: &Position, ply: usize, score: i32, depth: i32) {
        if score.abs() < MATE - MAX_PLY {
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
        for _ in 0..QUIESCE_MAX_CAPTURES {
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
        let usable = e.depth as i32 >= depth
            && match e.bound {
                EXACT => true,
                LOWER => score >= beta,
                UPPER => score <= alpha,
                _ => false,
            };
        (Some(e.mv), usable.then_some(score))
    }

    /// A score a bit above beta when a slightly shallower stored search beat beta by a lot.
    fn stored_cut(&self, hash: Hash, depth: i32, beta: i32) -> Option<i32> {
        let e = self.tt.probe(hash)?;
        let (score, cut) = (e.score as i32, beta + STORED_CUT_MARGIN);
        let mate = beta.abs().max(score) >= MATE - MAX_PLY;
        (!mate && e.bound != UPPER && e.depth as i32 >= depth - 4 && score >= cut).then_some(cut)
    }

    /// Whether passing the turn still fails high, so the node can be pruned.
    #[allow(clippy::too_many_arguments)]
    fn null_move_cuts(&mut self, pos: &Position, accs: &Accs, depth: i32, beta: i32, ply: i32, eval: i32) -> bool {
        let us = pos.player as usize;
        if eval < beta || depth < NULL_MIN_DEPTH || !pos.pieces_of(us)[KNIGHT..=QUEEN].iter().any(|&b| b != 0) {
            return false;
        }
        let mut child = *pos;
        make_null_move(&mut child);
        child.halfmove = 0;
        self.learned.cont.follow(ply as usize + 1, NONE, 0);
        self.reductions[ply as usize + 1] = 0;
        self.cut[ply as usize + 1] = !self.cut[ply as usize];
        let depth = depth - 1 - null_reduction(depth, eval - beta);
        -self.negamax(&child, accs, depth, -beta, -beta + 1, ply + 1) >= beta
    }

    /// Extra depth for a TT move that is the only good move and less for one of many, or an error with the score when the others beat beta too.
    #[allow(clippy::too_many_arguments)]
    fn extension(
        &mut self,
        pos: &Position,
        accs: &Accs,
        depth: i32,
        ply: i32,
        tt_move: Option<Move>,
        pv: bool,
        beta: i32,
    ) -> Result<i32, i32> {
        let p = ply as usize;
        let (Some(m), Some(e)) = (tt_move, self.tt.probe(pos.hash)) else {
            return Ok(0);
        };
        let tt_score = from_tt(e.score as i32, ply);
        if depth < SINGULAR_MIN_DEPTH
            || self.excluded[p] != 0
            || e.mv != m
            || (e.depth as i32) < depth - 3
            || e.bound == UPPER
            || tt_score.abs() >= MATE - MAX_PLY
        {
            return Ok(0);
        }
        let s_beta = tt_score - 7 * depth / 4;
        self.excluded[p] = m;
        let score = self.negamax(pos, accs, (depth - 1) / 2, s_beta - 1, s_beta, ply);
        self.excluded[p] = 0;
        // Two extra depths when the other moves are far worse, or three for a quiet move, but not forever.
        let double = !pv && score < s_beta - DOUBLE_MARGIN && ply < 2 * self.root_depth;
        let triple = double && m & (CAPTURE | PROMOTION) == 0 && score < s_beta - TRIPLE_MARGIN;
        if score < s_beta {
            Ok(1 + double as i32 + triple as i32)
        } else if !pv && score >= beta && score.abs() < MATE - MAX_PLY {
            Err(score)
        } else {
            Ok(if tt_score >= beta || self.cut[p] { -2 } else { 0 })
        }
    }

    /// Late move reduction for a quiet move in 1024ths, smaller for good history and larger when the eval isn't improving.
    fn reduction(&self, depth: i32, i: usize, history: i32, improving: bool) -> i32 {
        lmr_reduction(depth, i) - history * 1024 / LMR_HISTORY_DIV + !improving as i32 * LMR_WORSENING
    }

    /// Whether a later quiet move is so unlikely to raise alpha at its reduced depth that it is not searched.
    #[allow(clippy::too_many_arguments)]
    fn skip_quiet(
        &self,
        pos: &Position,
        m: Move,
        i: usize,
        history: i32,
        depth: i32,
        eval: i32,
        alpha: i32,
        improving: bool,
    ) -> bool {
        let depth = (depth - 1 - self.reduction(depth, i, history, improving) / 1024).max(0);
        (depth <= FUTILITY_MAX_DEPTH && eval + futility_margin(depth) <= alpha)
            || !see_ge(pos, m, see_quiet_margin(depth))
    }

    /// Whether a later capture is so unlikely to raise alpha that it is not searched.
    fn skip_capture(&self, pos: &Position, m: Move, depth: i32, eval: i32, alpha: i32) -> bool {
        let hopeless = m & PROMOTION == 0 && eval + capture_margin(depth) + SEE_VALUE[victim(pos, m)] <= alpha;
        (depth <= CAPTURE_MAX_DEPTH && hopeless)
            || (depth <= SEE_PRUNE_MAX_DEPTH && !see_ge(pos, m, see_prune_margin(depth)))
    }

    /// Zero window search of a later move, re-searched at full depth and then full window if it beats alpha.
    #[allow(clippy::too_many_arguments)]
    fn pvs(&mut self, child: &Position, accs: &Accs, depth: i32, r: i32, alpha: i32, beta: i32, ply: i32) -> i32 {
        let p = ply as usize;
        let mut depth = depth - 1;
        self.cut[p + 1] = r > 0 || !self.cut[p];
        self.reductions[p + 1] = r;
        let mut score = -self.negamax(child, accs, depth - r, -alpha - 1, -alpha, ply + 1);
        self.reductions[p + 1] = 0;
        if r > 0 && score > alpha {
            // One depth more for a move that did much better than expected.
            depth += (r >= 2 && score > alpha + DEEPER_MARGIN) as i32;
            self.cut[p + 1] = !self.cut[p];
            score = -self.negamax(child, accs, depth, -alpha - 1, -alpha, ply + 1);
        }
        if score > alpha && score < beta {
            self.cut[p + 1] = false;
            score = -self.negamax(child, accs, depth, -beta, -alpha, ply + 1);
        }
        score
    }

    /// Negamax with alpha beta pruning.
    fn negamax(&mut self, pos: &Position, accs: &Accs, depth: i32, mut alpha: i32, beta: i32, ply: i32) -> i32 {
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
        // Going back to an earlier position is at least a draw.
        if cfg!(feature = "cont-history") && alpha < 0 && self.history.can_repeat(pos) {
            alpha = 0;
            if alpha >= beta {
                return alpha;
            }
        }
        let in_check = pos.in_check();
        // Quiescence only looks at captures, so it can't start in check.
        let depth = if in_check { depth.max(1) } else { depth };
        if depth <= 0 {
            return self.quiesce(pos, accs, alpha, beta);
        }

        // Transposition table pruning.
        let alpha_orig = alpha;
        let excluded = self.excluded[ply as usize];
        let (tt_move, tt_score) = self.probe_tt(pos.hash, depth, alpha, beta, ply);
        let pv = beta - alpha > 1;
        if let (Some(score), 0, false) = (tt_score, excluded, pv) {
            return score;
        }

        // Without a stored move to try first, search one depth less.
        let reduce = tt_move.is_none() && depth >= IIR_MIN_DEPTH && excluded == 0 && !in_check;
        let mut depth = depth - reduce as i32;

        // Whether the eval went up since our last move, or is good enough already.
        let p = ply as usize;
        let eval = if in_check { -INF } else { self.eval(pos, accs) };
        self.evals[p] = eval;
        let before = if ply >= 2 { self.evals[p - 2] } else { -INF };
        let improving = !in_check && (before != -INF && eval > before || eval >= beta);

        // Correct the depth when the last move was reduced and the eval shows that was too much or too little.
        if ply >= 2 && !in_check && excluded == 0 && self.evals[p - 1] != -INF {
            let swing = eval + self.evals[p - 1];
            match self.reductions[p] {
                3.. if swing <= 0 => depth += 1,
                2.. if swing > SWING_MARGIN && depth >= 2 => depth -= 1,
                _ => {}
            }
        }

        // Reverse futility pruning. Only low depth, not in check, non-mate scores.
        let margin = rfp_margin(depth, improving);
        let prune = depth <= RFP_MAX_DEPTH && !in_check && !pv && excluded == 0 && beta < MATE - MAX_PLY;
        if prune && eval - margin >= beta {
            return (eval + beta) / 2;
        }

        // Razoring drops into quiescence when the eval is far below alpha.
        if depth <= RAZOR_MAX_DEPTH && !in_check && !pv && eval + razor_margin(depth) < alpha {
            let score = self.quiesce(pos, accs, alpha, beta);
            if score <= alpha {
                return score;
            }
        }

        // Null-move pruning, only outside PV nodes.
        if !in_check && excluded == 0 && !pv && self.null_move_cuts(pos, accs, depth, beta, ply, eval) {
            return beta;
        }

        if let (Some(score), 0, false) = (self.stored_cut(pos.hash, depth, beta), excluded, pv) {
            return score;
        }

        // Move loop.
        let tt_move = tt_move.filter(|&m| is_legal_dyn(pos, m));
        let extension = match self.extension(pos, accs, depth, ply, tt_move, pv, beta) {
            Ok(extension) => extension,
            Err(score) => return score,
        };
        let threats = self.find_threats(pos, p);
        let mut picker = MovePicker::new(tt_move, threats);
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
            // Singular extension of the TT move.
            let depth_m = if Some(m) == tt_move { depth + extension } else { depth };
            // Pruning of unlikely moves, once there is one that does not get mated.
            let may_skip = !in_check && best_score > -(MATE - MAX_PLY);
            let quiet = m & (CAPTURE | PROMOTION) == 0;
            let late = depth <= LMP_MAX_DEPTH && i >= lmp_limit(depth, improving);
            if may_skip && quiet && (late || self.skip_quiet(pos, m, i, picker.score(), depth, eval, alpha, improving))
            {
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
            if may_skip && m & CAPTURE != 0 && self.skip_capture(pos, m, depth, eval, alpha) {
                continue;
            }

            let mut child = *pos;
            make_move_dyn(&mut child, m);
            self.tt.prefetch(child.hash);
            let next = child_accs(pos, m, accs);
            let (_, to, _) = decode(m);
            self.learned.cont.follow(p + 1, child.piece_on(to), to);
            self.history.push(pos.hash);
            let score = if i == 0 {
                best = m;
                self.cut[p + 1] = !pv && !self.cut[p];
                self.reductions[p + 1] = 0;
                -self.negamax(&child, &next, depth_m - 1, -beta, -alpha, ply + 1)
            } else {
                let reduce = i >= LMR_MIN_MOVE && depth >= LMR_MIN_DEPTH && quiet && !in_check;
                let r = if reduce {
                    // Less for checks and at PV nodes, more at expected cut nodes and when alpha came close to beta.
                    let narrow = pv && (beta - alpha) * 2 < self.root_window;
                    let extra = narrow as i32 + self.cut[p] as i32 - pv as i32 - child.in_check() as i32;
                    let r = self.reduction(depth, i, self.hist(pos, m, p), improving);
                    ((r + extra * 1024) / 1024).clamp(0, depth - 2)
                } else {
                    0
                };
                self.pvs(&child, &next, depth_m, r, alpha, beta, ply)
            };
            self.history.pop();
            if self.stopped {
                return 0;
            }

            if score >= beta {
                if excluded == 0 {
                    self.store(pos.hash, m, score, depth, LOWER, ply);
                    if quiet && !in_check && score > self.evals[p] {
                        self.learn_correction(pos, p, score, depth);
                    }
                }
                if m & CAPTURE == 0 {
                    self.update_quiet(pos, m, depth, p, &quiets[..nq]);
                } else {
                    self.bump_capture(pos, m, history_bonus(depth));
                }
                for &c in &captures[..nc] {
                    self.bump_capture(pos, c, -history_bonus(depth));
                }
                return score;
            }
            best_score = best_score.max(score);
            if score > alpha {
                alpha = score;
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
            let bound = if alpha > alpha_orig { EXACT } else { UPPER };
            self.store(pos.hash, best, best_score, depth, bound, ply);
            // Only when the score says something about the eval of a quiet position.
            let quiet = best & (CAPTURE | PROMOTION) == 0;
            if !in_check && if bound == EXACT { quiet } else { best_score < self.evals[p] } {
                self.learn_correction(pos, p, best_score, depth);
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
                let quiet = m & (CAPTURE | PROMOTION) == 0;
                let reduce = i >= LMR_MIN_MOVE && depth >= LMR_MIN_DEPTH && quiet && !in_check && !child.in_check();
                let r = (self.reduction(depth, i, self.hist(pos, m, 0), true) - 1024) / 1024;
                let r = if reduce { r.clamp(0, depth - 2) } else { 0 };
                self.pvs(&child, &next, depth, r, alpha, beta, 0)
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
        if let (Some((_, score)), true) = (last, depth >= ASPIRATION_MIN_DEPTH) {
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
            if self.elapsed() > scaled_soft(self.limits.soft, stable, share as u32, drop).min(self.limits.hard) {
                break;
            }
        }
        self.wait_for_ponder_end();
        (best, self.quit)
    }
}
