use core::mem::MaybeUninit;
use sunsnake_core::*;

use crate::ideas::{Idea::ThreatHistory, on};
use crate::learned::Learned;
use crate::see::see_ge;

/// Quiet move scores by danger, side, piece and target square.
pub type QuietHistory = [[[[i16; 64]; 6]; 2]; 4];
/// Capture scores by piece, target square and victim.
pub type CaptureHistory = [[[i16; 6]; 64]; 6];
pub type ContHistory = [[i16; 64]; 6];
/// Up to two more tables that score the quiet moves of a position.
pub type ContTables<'a> = [Option<&'a ContHistory>; 2];

/// What a victim adds to the history of its capture, so that only close captures trade places.
const VICTIM_SCORE: [i32; 6] = [2000, 7800, 8250, 12700, 25000, 0];

const TT: u8 = 0;
const GENERATE: u8 = 1;
const GOOD_NOISY: u8 = 2;
const SCORE_QUIETS: u8 = 3;
const QUIETS: u8 = 4;
const BAD_NOISY: u8 = 5;
const DONE: u8 = 6;

/// Index for whether a move leaves and enters an attacked square.
#[inline(always)]
pub fn danger(threats: BitBoard, from: Square, to: Square) -> usize {
    if !on(ThreatHistory) {
        return 0;
    }
    (threats >> from & 1) as usize * 2 + (threats >> to & 1) as usize
}

/// Score of a move, smaller without the continuation history to save stack on microcontrollers.
#[cfg(feature = "cont-history")]
type Score = i32;
#[cfg(not(feature = "cont-history"))]
type Score = i16;

/// Hands out moves in stages, generating and scoring each group only when it is reached.
pub struct MovePicker {
    moves: MoveList,
    scores: [MaybeUninit<Score>; MAX_MOVES],
    stage: u8,
    tt_move: Move,
    threats: BitBoard,
    captures_only: bool,
    next: usize,
    good_end: usize,
    noisy_end: usize,
    len: usize,
}

impl MovePicker {
    /// Picker for all moves, with a TT move that must already be legal and the squares the opponent attacks.
    #[inline(always)]
    pub fn new(tt_move: Option<Move>, threats: BitBoard) -> Self {
        let tt_move = tt_move.unwrap_or(0);
        Self {
            moves: MoveList::default(),
            scores: [const { MaybeUninit::uninit() }; MAX_MOVES],
            stage: if tt_move != 0 { TT } else { GENERATE },
            tt_move,
            threats,
            captures_only: false,
            next: 0,
            good_end: 0,
            noisy_end: 0,
            len: 0,
        }
    }

    /// Picker for good captures and promotions only.
    #[inline(always)]
    pub fn captures() -> Self {
        let mut picker = Self::new(None, 0);
        picker.captures_only = true;
        picker
    }

    /// Index of the best scored move in a range.
    #[allow(clippy::unnecessary_cast)]
    fn best(&self, start: usize, end: usize) -> usize {
        // The place in the low bits lets one maximum give both, with the first move winning a tie.
        // SAFETY: each stage writes the scores of its moves before asking for the best one.
        let score = |s: &MaybeUninit<Score>| unsafe { s.assume_init() } as i32;
        let keys = self.scores[start..end].iter().zip(0..).map(|(s, i)| score(s) << 8 | (255 - i));
        start + 255 - (keys.max().unwrap_or(255) & 255) as usize
    }

    /// Moves the move at i to the front of the remaining range and returns it.
    fn take(&mut self, i: usize) -> Move {
        self.moves.swap(self.next, i);
        self.scores.swap(self.next, i);
        self.next += 1;
        self.moves[self.next - 1]
    }

    /// Score of the last move that take returned.
    #[allow(clippy::unnecessary_cast)]
    pub fn score(&self) -> i32 {
        // SAFETY: only moves with a score are taken.
        unsafe { self.scores[self.next - 1].assume_init() as i32 }
    }

    /// Drops the quiet moves that are left and don't pass the test.
    pub fn keep_quiets(&mut self, keep: impl Fn(Move) -> bool) {
        let mut len = self.next;
        for i in self.next..self.len {
            if keep(self.moves[i]) {
                self.moves.swap(i, len);
                self.scores.swap(i, len);
                len += 1;
            }
        }
        self.len = len;
    }

    /// Generates the moves, putting captures and promotions in front, without the TT move.
    fn generate(&mut self, pos: &Position, his: &CaptureHistory) {
        generate_into(pos, &mut self.moves, self.captures_only);
        let mut len = self.moves.len();
        let mut noisy = 0;
        let mut i = 0;
        while i < len {
            let m = self.moves[i];
            if m == self.tt_move {
                len -= 1;
                self.moves.swap(i, len);
            } else if m & (CAPTURE | PROMOTION) != 0 {
                self.moves.swap(i, noisy);
                self.scores[noisy].write(noisy_score(pos, m, his) as Score);
                noisy += 1;
                i += 1;
            } else {
                i += 1;
            }
        }
        (self.good_end, self.noisy_end, self.len) = (noisy, noisy, len);
    }

    /// Returns the next move, or None when every move has been handed out.
    pub fn next(&mut self, pos: &Position, his: &Learned, cont: ContTables) -> Option<Move> {
        loop {
            match self.stage {
                TT => {
                    self.stage = GENERATE;
                    return Some(self.tt_move);
                }
                GENERATE => {
                    self.generate(pos, &his.captures);
                    self.stage = GOOD_NOISY;
                }
                GOOD_NOISY => {
                    if self.next == self.good_end {
                        self.stage = if self.captures_only { DONE } else { SCORE_QUIETS };
                        self.next = self.noisy_end;
                        continue;
                    }
                    let i = self.best(self.next, self.good_end);
                    let m = self.moves[i];
                    if m & CAPTURE != 0 && !see_ge(pos, m, 0) {
                        self.good_end -= 1;
                        self.moves.swap(i, self.good_end);
                        self.scores.swap(i, self.good_end);
                        continue;
                    }
                    return Some(self.take(i));
                }
                SCORE_QUIETS => {
                    for i in self.next..self.len {
                        let (from, to, _) = decode(self.moves[i]);
                        let piece = pos.piece_on(from);
                        let c: i32 = cont.iter().flatten().map(|c| c[piece][to] as i32).sum();
                        let h = his.quiet[danger(self.threats, from, to)][pos.player as usize][piece][to] as i32;
                        self.scores[i].write((h + c) as Score);
                    }
                    self.stage = QUIETS;
                }
                QUIETS => {
                    if self.next == self.len {
                        self.stage = BAD_NOISY;
                        self.next = self.good_end;
                        continue;
                    }
                    let i = self.best(self.next, self.len);
                    return Some(self.take(i));
                }
                BAD_NOISY => {
                    if self.next == self.noisy_end {
                        self.stage = DONE;
                        continue;
                    }
                    let i = self.best(self.next, self.noisy_end);
                    return Some(self.take(i));
                }
                _ => return None,
            }
        }
    }
}

/// Piece that a capture takes.
pub fn victim(pos: &Position, m: Move) -> usize {
    let (_, to, flag) = decode(m);
    if flag == EP_CAPTURE { PAWN } else { pos.piece_on(to) }
}

/// Orders captures by victim and history, and promotions by piece.
#[inline(always)]
fn noisy_score(pos: &Position, m: Move, his: &CaptureHistory) -> i32 {
    let (from, to, flag) = decode(m);
    if flag & CAPTURE == 0 {
        return (flag - PROMOTION) as i32;
    }
    let victim = victim(pos, m);
    (VICTIM_SCORE[victim] + his[pos.piece_on(from)][to][victim] as i32) / 2
}
