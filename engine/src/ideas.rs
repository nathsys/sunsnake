//! A switch for every idea in the search, to measure what each one is worth.
//!
//! In a normal build they are all on and the compiler removes the switches.
//! With the `switches` feature each one is a UCI option, such as `setoption name NullMove value false`.

macro_rules! ideas {
    ($($(#[doc = $about:literal])+ $name:ident,)+) => {
        #[derive(Clone, Copy)]
        pub enum Idea {
            $($(#[doc = $about])+ $name,)+
        }

        /// Names of the UCI options, empty in a normal build.
        pub const NAMES: &[&str] = if cfg!(feature = "switches") { &[$(stringify!($name)),+] } else { &[] };
    };
}

ideas! {
    // Skipping a position, in search/pruning.rs.
    /// Counts a position as a draw or better when the player can go back to an earlier one.
    RepetitionDraw,
    /// Returns the score in the hash table if it was searched deep enough.
    HashCut,
    /// Returns a bit more than beta if a slightly shallower search in the hash table beat it by a lot.
    NearHashCut,
    /// Returns early if the eval is far above beta.
    ReverseFutility,
    /// Only looks at captures if the eval is far below alpha.
    Razoring,
    /// Returns beta if the player is still better after skipping a turn.
    NullMove,

    // Skipping a move, in search/pruning.rs.
    /// Skips the quiet moves after the first few.
    LateMovePruning,
    /// Skips quiet moves if the eval is too far below alpha.
    Futility,
    /// Skips quiet moves that lose material.
    QuietSee,
    /// Skips captures if the eval is too far below alpha, even with the captured piece.
    CaptureFutility,
    /// Skips captures that lose material.
    CaptureSee,
    /// Never skips a quiet move that gives check.
    KeepChecks,

    // Searching less deep, in search/depth.rs.
    /// One depth less without a move from the hash table.
    InternalReduction,
    /// Corrects the depth if the eval shows that the last move was reduced too much or too little.
    EvalSwing,
    /// Searches later quiet moves less deep.
    LateMoveReductions,
    /// Reduces moves with a good history less.
    ReduceByHistory,
    /// Reduces more if the eval is not improving.
    ReduceWorsening,
    /// Reduces more if alpha is already close to beta.
    ReduceNarrow,
    /// Reduces more where a cutoff is expected.
    ReduceCutNodes,
    /// Reduces less in the main line.
    ReducePvLess,
    /// Reduces checks less.
    ReduceChecksLess,

    // Searching deeper, in search/depth.rs.
    /// One depth more for a reduced move that did much better than expected.
    DeeperResearch,
    /// One depth more for the hash move if all other moves are worse.
    SingularExtension,
    /// Two or three depths more if they are far worse.
    DoubleExtension,
    /// Two depths less if the hash move is one of many good moves.
    NegativeExtension,
    /// Returns early if another move beats beta too.
    MultiCut,

    // Ordering moves, in picker.rs and learned.rs.
    /// Scores quiet moves by how often they worked before.
    QuietHistory,
    /// Keeps separate scores for moves from and to attacked squares.
    ThreatHistory,
    /// Scores captures by how often they worked before.
    CaptureHistory,
    /// Scores quiet moves by the one or two moves before them.
    ContinuationHistory,

    // Judging a position, in search.rs.
    /// Corrects the eval by how far it was off in similar positions.
    CorrectionHistory,
    /// Uses the score in the hash table as a better eval among captures.
    HashEval,
    /// Lowers the eval as pieces come off.
    MaterialScale,
    /// Lowers the eval as the fifty-move rule gets closer.
    FiftyMoveScale,
    /// Prunes and reduces less if the eval went up since the last move.
    Improving,

    // The rest, in search.rs.
    /// Only looks at the best three captures at the end of a line.
    FewCaptures,
    /// Starts with a small window around the last score.
    AspirationWindows,
    /// Thinks longer if the best move or the score changes.
    TimeManagement,
}

#[cfg(feature = "switches")]
static OFF: core::sync::atomic::AtomicU64 = core::sync::atomic::AtomicU64::new(0);

/// Whether an idea is used.
#[cfg(feature = "switches")]
#[inline(always)]
pub fn on(idea: Idea) -> bool {
    OFF.load(core::sync::atomic::Ordering::Relaxed) >> idea as u64 & 1 == 0
}

/// Whether an idea is used, which is always in a normal build.
#[cfg(not(feature = "switches"))]
#[inline(always)]
pub const fn on(_: Idea) -> bool {
    true
}

/// The value if the idea is used, or else 0.
#[inline(always)]
pub fn when(idea: Idea, value: i32) -> i32 {
    if on(idea) { value } else { 0 }
}

/// Turns an idea on or off by its name.
#[cfg(feature = "switches")]
pub fn set(name: &str, value: bool) {
    use core::sync::atomic::Ordering::Relaxed;
    if let Some(i) = NAMES.iter().position(|n| n.eq_ignore_ascii_case(name)) {
        if value {
            OFF.fetch_and(!(1 << i), Relaxed)
        } else {
            OFF.fetch_or(1 << i, Relaxed)
        };
    }
}

#[cfg(not(feature = "switches"))]
pub fn set(_: &str, _: bool) {}
