//! Ideas that search a position or a move deeper or less deep.

use super::*;

impl<H: Host> Search<'_, '_, H> {
    /// Eval swing: the eval shows that the last move was reduced too much or too little.
    pub(super) fn eval_swing(&self, n: &Node) -> i32 {
        let p = n.ply as usize;
        if !on(EvalSwing) || p < 2 || n.in_check || n.excluded != 0 || self.evals[p - 1] == -INF {
            return 0;
        }
        let swing = n.eval + self.evals[p - 1];
        match self.reductions[p] {
            3.. if swing <= 0 => 1,
            2.. if swing > SWING_MARGIN && n.depth >= 2 => -1,
            _ => 0,
        }
    }

    /// Singular extension: extra depth for a hash move that is the only good move and less for one of many, or an error with the score when the others beat beta too.
    pub(super) fn extension(&mut self, n: &Node, hash_move: Option<Move>) -> Result<i32, i32> {
        let p = n.ply as usize;
        let (Some(m), Some(e)) = (hash_move, self.tt.probe(n.pos.hash)) else { return Ok(0) };
        let hash_score = from_tt(e.score as i32, n.ply);
        let deep = n.depth >= SINGULAR_MIN_DEPTH && e.depth as i32 >= n.depth - 3;
        let usable = e.mv == m && e.bound != UPPER && !is_mate(hash_score);
        if !on(SingularExtension) || n.excluded != 0 || !deep || !usable {
            return Ok(0);
        }
        let s_beta = hash_score - 7 * n.depth / 4;
        self.excluded[p] = m;
        let score = self.negamax(n.pos, n.accs, (n.depth - 1) / 2, s_beta - 1, s_beta, n.ply);
        self.excluded[p] = 0;
        if score < s_beta {
            // Two extra depths when the other moves are far worse, or three for a quiet move, but not forever.
            let double = !n.pv && score < s_beta - DOUBLE_MARGIN && n.ply < 2 * self.root_depth;
            let triple = double && is_quiet(m) && score < s_beta - TRIPLE_MARGIN;
            return Ok(1 + when(DoubleExtension, double as i32 + triple as i32));
        }
        if on(MultiCut) && !n.pv && score >= n.beta && !is_mate(score) {
            return Err(score);
        }
        Ok(if hash_score >= n.beta || self.cut[p] { when(NegativeExtension, -2) } else { 0 })
    }

    /// Late move reduction in 1024ths, before what depends on the position.
    pub(super) fn reduction(&self, depth: i32, i: usize, history: i32, improving: bool) -> i32 {
        lmr_reduction(depth, i) - when(ReduceByHistory, history * 1024 / LMR_HISTORY_DIV)
            + when(ReduceWorsening, !improving as i32 * LMR_WORSENING)
    }

    /// Late move reduction: how much less deep a later move is searched.
    pub(super) fn late_move_reduction(&self, n: &Node, m: Move, i: usize, child: &Position) -> i32 {
        if !can_reduce(n.depth, m, i) || n.in_check {
            return 0;
        }
        let p = n.ply as usize;
        let narrow = n.pv && (n.beta - n.alpha) * 2 < self.root_window;
        let extra = when(ReduceNarrow, narrow as i32) + when(ReduceCutNodes, self.cut[p] as i32)
            - when(ReducePvLess, n.pv as i32)
            - when(ReduceChecksLess, child.in_check() as i32);
        let r = self.reduction(n.depth, i, self.hist(n.pos, m, p), n.improving);
        ((r + extra * 1024) / 1024).clamp(0, n.depth - 2)
    }
}

/// Internal iterative reduction: one depth less without a stored move to try first.
pub(super) fn internal_reduction(n: &Node, hash_move: Option<Move>) -> i32 {
    let reduce = hash_move.is_none() && n.depth >= IIR_MIN_DEPTH && n.excluded == 0 && !n.in_check;
    when(InternalReduction, reduce as i32)
}

/// Whether a move is late and quiet enough to be reduced.
pub(super) fn can_reduce(depth: i32, m: Move, i: usize) -> bool {
    on(LateMoveReductions) && i >= LMR_MIN_MOVE && depth >= LMR_MIN_DEPTH && is_quiet(m)
}
