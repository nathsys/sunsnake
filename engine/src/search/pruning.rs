//! Ideas that skip a whole position or a single move.

use super::*;

impl<H: Host> Search<'_, '_, H> {
    /// Repetition draw: going back to an earlier position is at least a draw, which raises alpha.
    pub(super) fn repetition_draw(&self, pos: &Position, alpha: i32) -> i32 {
        let desktop = cfg!(feature = "cont-history");
        if on(RepetitionDraw) && desktop && alpha < 0 && self.history.can_repeat(pos) { 0 } else { alpha }
    }

    /// Near hash cut: a slightly shallower stored search beat beta by a lot.
    pub(super) fn near_hash_cut(&self, n: &Node) -> Option<i32> {
        if !on(NearHashCut) || n.pv || n.excluded != 0 {
            return None;
        }
        let e = self.tt.probe(n.pos.hash)?;
        let (score, cut) = (e.score as i32, n.beta + STORED_CUT_MARGIN);
        let usable = e.bound != UPPER && e.depth as i32 >= n.depth - 4 && !is_mate(n.beta.abs().max(score));
        (usable && score >= cut).then_some(cut)
    }

    /// Reverse futility pruning: the eval is so far above beta that a shallow search won't change it.
    pub(super) fn reverse_futility(&self, n: &Node) -> Option<i32> {
        let allowed = !n.pv && !n.in_check && n.excluded == 0 && n.depth <= RFP_MAX_DEPTH && n.beta < MATE - MAX_PLY;
        let prune = allowed && n.eval - rfp_margin(n.depth, n.improving) >= n.beta;
        (on(ReverseFutility) && prune).then_some((n.eval + n.beta) / 2)
    }

    /// Razoring: the eval is so far below alpha that only a capture can help.
    pub(super) fn razoring(&mut self, n: &Node) -> Option<i32> {
        let allowed = !n.pv && !n.in_check && n.depth <= RAZOR_MAX_DEPTH;
        if !on(Razoring) || !allowed || n.eval + razor_margin(n.depth) >= n.alpha {
            return None;
        }
        let score = self.quiesce(n.pos, n.accs, n.alpha, n.beta);
        (score <= n.alpha).then_some(score)
    }

    /// Null-move pruning: passing the turn still beats beta, unless there are only pawns left.
    pub(super) fn null_move(&mut self, n: &Node) -> Option<i32> {
        let allowed = !n.pv && !n.in_check && n.excluded == 0 && n.depth >= NULL_MIN_DEPTH && n.eval >= n.beta;
        let has_piece = || n.pos.pieces_of(n.pos.player as usize)[KNIGHT..=QUEEN].iter().any(|&b| b != 0);
        if !on(NullMove) || !allowed || !has_piece() {
            return None;
        }
        let mut child = *n.pos;
        make_null_move(&mut child);
        child.halfmove = 0;
        let next = n.ply as usize + 1;
        self.learned.cont.follow(next, NONE, 0);
        self.reductions[next] = 0;
        self.cut[next] = !self.cut[next - 1];
        let depth = n.depth - 1 - null_reduction(n.depth, n.eval - n.beta);
        let score = -self.negamax(&child, n.accs, depth, -n.beta, -n.beta + 1, n.ply + 1);
        (score >= n.beta).then_some(n.beta)
    }

    /// Futility and SEE pruning: a later quiet move won't raise alpha at the depth it would be reduced to.
    pub(super) fn skip_quiet(&self, n: &Node, m: Move, i: usize, history: i32) -> bool {
        let depth = (n.depth - 1 - self.reduction(n.depth, i, history, n.improving) / 1024).max(0);
        let futile = depth <= FUTILITY_MAX_DEPTH && n.eval + futility_margin(depth) <= n.alpha;
        on(Futility) && futile || on(QuietSee) && !see_ge(n.pos, m, see_quiet_margin(depth))
    }

    /// Futility and SEE pruning of a later capture.
    pub(super) fn skip_capture(&self, n: &Node, m: Move) -> bool {
        let best_case = n.eval + capture_margin(n.depth) + SEE_VALUE[victim(n.pos, m)];
        let futile = n.depth <= CAPTURE_MAX_DEPTH && m & PROMOTION == 0 && best_case <= n.alpha;
        let losing = || n.depth <= SEE_PRUNE_MAX_DEPTH && !see_ge(n.pos, m, see_prune_margin(n.depth));
        on(CaptureFutility) && futile || on(CaptureSee) && losing()
    }
}

/// Late move pruning: no quiet move after the first few is worth a search.
pub(super) fn late(n: &Node, i: usize) -> bool {
    on(LateMovePruning) && n.depth <= LMP_MAX_DEPTH && i >= lmp_limit(n.depth, n.improving)
}

/// Squares from which each type of piece attacks the enemy king, for the quiet moves that are never skipped.
pub(super) fn check_squares(pos: &Position) -> [BitBoard; 6] {
    if !on(KeepChecks) {
        return [0; 6];
    }
    let king = pos.pieces_of(pos.player as usize ^ 1)[KING];
    let k = king.trailing_zeros() as Square;
    let pawns = if pos.player == Player::White { pawn_attacks::<Black>(king) } else { pawn_attacks::<White>(king) };
    let (bishop, rook) = (bishop_attacks(k, pos.occ), rook_attacks(k, pos.occ));
    [pawns, knight_attacks(k), bishop, rook, bishop | rook, 0]
}
