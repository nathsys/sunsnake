pub type BitBoard = u64;
pub type Square = usize;
pub type Hash = u64;
pub type Move = u16;

pub const PAWN: usize = 0;
pub const KNIGHT: usize = 1;
pub const BISHOP: usize = 2;
pub const ROOK: usize = 3;
pub const QUEEN: usize = 4;
pub const KING: usize = 5;
pub const NONE: usize = 6;

pub const QUIET: u16 = 0;
pub const DOUBLE_PUSH: u16 = 1;
pub const CASTLE_K: u16 = 2;
pub const CASTLE_Q: u16 = 3;
pub const CAPTURE: u16 = 4;
pub const EP_CAPTURE: u16 = 5;
pub const PROMOTION: u16 = 8;

pub const START_FEN: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";

pub const H1: Square = 0;
pub const G1: Square = 1;
pub const F1: Square = 2;
pub const E1: Square = 3;
pub const D1: Square = 4;
pub const C1: Square = 5;
pub const B1: Square = 6;
pub const A1: Square = 7;
pub const RANK_8_OFFSET: Square = 56;
pub const FILE_H: BitBoard = 0x0101010101010101;
pub const FILE_A: BitBoard = FILE_H << 7;
pub const RANK_1: BitBoard = 0xFF;

/// Returns bitboard of rank that takes side into account.
#[inline(always)]
pub(crate) fn relative_rank<P: Side>(r: usize) -> BitBoard {
    RANK_1 << (8 * if P::C == 0 { r } else { 7 - r })
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Player {
    #[default]
    White,
    Black,
}

pub trait Side {
    const PLAYER: Player;
    const C: usize = Self::PLAYER as usize;
    const UP: isize = if Self::C == 0 { 8 } else { -8 };
    type Opp: Side<Opp = Self>;
}

pub struct White;
pub struct Black;

impl Side for White {
    const PLAYER: Player = Player::White;
    type Opp = Black;
}

impl Side for Black {
    const PLAYER: Player = Player::Black;
    type Opp = White;
}

/// Helper function for computing attack boards.
/// Marks every square reached by walking from s in each direction in dirs.
const fn ray(s: Square, dirs: &[(i32, i32)], steps: i32) -> BitBoard {
    let (mut attacks, mut i) = (0, 0);
    while i < dirs.len() {
        let (dr, df) = dirs[i];
        let (mut r, mut f, mut n) = ((s / 8) as i32 + dr, (s % 8) as i32 + df, 0);
        while ((r | f) as u32) < 8 && n < steps {
            attacks |= 1 << (r * 8 + f);
            (r, f, n) = (r + dr, f + df, n + 1);
        }
        i += 1;
    }
    attacks
}

/// Helper function for computing attack boards.
/// computes ray for all 64 squares.
const fn leaper(dirs: &[(i32, i32)]) -> [BitBoard; 64] {
    let (mut t, mut s) = ([0; 64], 0);
    while s < 64 {
        t[s] = ray(s, dirs, 1);
        s += 1;
    }
    t
}

/// King moving directions.
const KING_DIRS: [(i32, i32); 8] = [(1, 1), (-1, -1), (1, -1), (-1, 1), (0, 1), (0, -1), (1, 0), (-1, 0)];

/// Lookup table for king attacks.
static KING_ATTACKS: [BitBoard; 64] = leaper(&KING_DIRS);

/// Lookup table for knight attacks.
static KNIGHT_ATTACKS: [BitBoard; 64] =
    leaper(&[(1, 2), (2, 1), (-1, 2), (-2, 1), (1, -2), (2, -1), (-1, -2), (-2, -1)]);

/// The diagonals and orthogonals for each square.
static LINES: [[BitBoard; 4]; 64] = {
    let (mut t, mut i) = ([[0; 4]; 64], 0);
    while i < 256 {
        t[i / 4][i % 4] = ray(i / 4, KING_DIRS.split_at(i % 4 * 2).1.split_at(2).0, 8);
        i += 1;
    }
    t
};

/// Returns the ith Zobrish hash key.
pub(crate) const fn key(i: usize) -> Hash {
    let z = 0x5EED5EED5EED5EEDu64.wrapping_add((i as u64 + 1).wrapping_mul(0x9E3779B97F4A7C15));
    let z = (z ^ z >> 30).wrapping_mul(0xBF58476D1CE4E5B9);
    let z = (z ^ z >> 27).wrapping_mul(0x94D049BB133111EB);
    z ^ z >> 31
}

/// Build the attack board for a slider.
#[inline(always)]
fn slide(l: usize, s: Square, occ: BitBoard) -> BitBoard {
    let line = LINES[s][l];
    let (lower, upper) = (line & occ & ((1 << s) - 1), line & occ & (!1 << s));
    line & (upper ^ upper.wrapping_sub(1 << 63 >> (lower | 1).leading_zeros()))
}

/// Knight attack board.
#[inline(always)]
pub fn knight_attacks(s: Square) -> BitBoard {
    KNIGHT_ATTACKS[s]
}

/// King attack board.
#[inline(always)]
pub fn king_attacks(s: Square) -> BitBoard {
    KING_ATTACKS[s]
}

/// Bishop attack board.
#[inline(always)]
pub fn bishop_attacks(s: Square, occ: BitBoard) -> BitBoard {
    slide(0, s, occ) | slide(1, s, occ)
}

/// Rook attack board.
#[inline(always)]
pub fn rook_attacks(s: Square, occ: BitBoard) -> BitBoard {
    slide(2, s, occ) | slide(3, s, occ)
}

/// Returns the attack board for sliders that attack square s.
#[inline(always)]
pub(crate) fn slider_attackers(s: Square, occ: BitBoard, e: &[BitBoard; 6]) -> BitBoard {
    bishop_attacks(s, occ) & (e[BISHOP] | e[QUEEN]) | rook_attacks(s, occ) & (e[ROOK] | e[QUEEN])
}

/// Returns the line that contains both squares, returns 0 if there are none.
#[inline(always)]
pub(crate) fn line(a: Square, b: Square) -> BitBoard {
    LINES[a].into_iter().fold(0, |line, m| if m >> b & 1 != 0 { m } else { line })
}

/// Returns a plain move board for pawns.
#[inline(always)]
pub(crate) fn forward<P: Side>(b: BitBoard) -> BitBoard {
    if P::C == 0 { b << 8 } else { b >> 8 }
}

/// Returns an attack board for a pawn's attack squares.
#[inline(always)]
pub fn pawn_attacks<P: Side>(b: BitBoard) -> BitBoard {
    forward::<P>((b & !FILE_A) << 1 | (b & !FILE_H) >> 1)
}

/// Returns an iterator over all squares where bit = 1.
#[inline(always)]
pub fn bits(mut b: BitBoard) -> impl Iterator<Item = Square> {
    core::iter::from_fn(move || {
        (b != 0).then(|| {
            let s = b.trailing_zeros() as Square;
            b &= b - 1;
            s
        })
    })
}

/// Encode move info into u16.
#[inline(always)]
pub fn encode(from: Square, to: Square, flag: u16) -> Move {
    (from << 10 | to << 4) as u16 | flag
}

/// Decode a move into squares and move flag.
#[inline(always)]
pub fn decode(m: Move) -> (Square, Square, u16) {
    ((m >> 10) as Square, (m >> 4 & 0x3F) as Square, m & 0xF)
}
