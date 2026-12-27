use crate::continuation::Continuation;
use crate::correction::Correction;
use crate::params::HISTORY_MAX;
use crate::picker::QuietHistory;

/// What the search learns about moves and evals, kept between the moves of a game.
pub struct Learned {
    pub quiet: QuietHistory,
    pub cont: Continuation,
    pub correction: Correction,
}

impl Learned {
    pub const fn new() -> Self {
        Self { quiet: [[[[0; 64]; 6]; 2]; 4], cont: Continuation::new(), correction: Correction::new() }
    }
}

impl Default for Learned {
    fn default() -> Self {
        Self::new()
    }
}

/// Nudge a history score towards the bonus sign, saturating at the history limit.
pub fn nudge(h: &mut i16, bonus: i32) {
    let v = *h as i32;
    *h = (v + bonus - v * bonus.abs() / HISTORY_MAX) as i16;
}
