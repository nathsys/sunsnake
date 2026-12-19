use sunsnake_core::*;

use crate::see::see_ge;

pub type QuietHistory = [[[i16; 64]; 6]; 2];

pub struct MovePicker {
    moves: MoveList,
    scores: [i32; MAX_MOVES],
    next: usize,
    min_score: i32,
}

impl MovePicker {
    /// Scores every move once, with the TT move first.
    pub fn new(
        moves: MoveList,
        pos: &Position,
        tt_move: Option<Move>,
        killers: Option<&[Move; 2]>,
        his: &QuietHistory,
    ) -> Self {
        let mut scores = [0; MAX_MOVES];
        for (i, &m) in moves.iter().enumerate() {
            scores[i] = if Some(m) == tt_move { i32::MAX } else { move_score(pos, m, killers, his) };
        }
        Self { moves, scores, next: 0, min_score: i32::MIN }
    }

    /// Stops before the first losing capture.
    pub fn skip_bad_captures(mut self) -> Self {
        self.min_score = 0;
        self
    }

    pub fn is_empty(&self) -> bool {
        self.moves.is_empty()
    }
}

impl Iterator for MovePicker {
    type Item = Move;

    fn next(&mut self) -> Option<Move> {
        if self.next == self.moves.len() {
            return None;
        }
        let mut best = self.next;
        for i in self.next + 1..self.moves.len() {
            if self.scores[i] > self.scores[best] {
                best = i;
            }
        }
        if self.scores[best] < self.min_score {
            return None;
        }
        self.moves.swap(self.next, best);
        self.scores.swap(self.next, best);
        self.next += 1;
        Some(self.moves[self.next - 1])
    }
}

/// Scores a move, used to sort a move list on which moves are more likely to be good moves.
#[inline(always)]
pub fn move_score(pos: &Position, m: Move, killers: Option<&[Move; 2]>, his: &QuietHistory) -> i32 {
    let (from, to, flag) = decode(m);
    if flag & CAPTURE == 0 {
        if flag & PROMOTION != 0 {
            return 100_000 + (flag - PROMOTION) as i32;
        }
        // Killer moves.
        if let Some(k) = killers {
            if m == k[0] {
                return 90_000;
            }
            if m == k[1] {
                return 80_000;
            }
        }
        // Between 0 and ~32k.
        return his[pos.player as usize][pos.piece_on(from)][to] as i32;
    }
    let to_piece = if flag == EP_CAPTURE { PAWN } else { pos.piece_on(to) };
    let mvv_lva = (to_piece * 8) as i32 - pos.piece_on(from) as i32;
    if see_ge(pos, m, 0) { 100_000 + mvv_lva } else { -100_000 + mvv_lva }
}
