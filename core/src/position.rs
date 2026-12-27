use crate::*;

pub(crate) const WHITE_KINGSIDE: u8 = 1;
pub(crate) const WHITE_QUEENSIDE: u8 = 2;
const BLACK_KINGSIDE: u8 = 4;
const BLACK_QUEENSIDE: u8 = 8;
const CASTLING: u8 = 15;
const EP_SHIFT: u32 = 4;

/// Lookup table for castle rights. When a piece is moved, its square is used to update castling rights.
const CASTLE_RIGHTS: [u8; 64] = {
    let mut t = [CASTLING; 64];
    let (h8, e8, a8) = (H1 + RANK_8_OFFSET, E1 + RANK_8_OFFSET, A1 + RANK_8_OFFSET);
    (t[H1], t[E1], t[A1]) =
        (CASTLING ^ WHITE_KINGSIDE, CASTLING ^ (WHITE_KINGSIDE | WHITE_QUEENSIDE), CASTLING ^ WHITE_QUEENSIDE);
    (t[h8], t[e8], t[a8]) =
        (CASTLING ^ BLACK_KINGSIDE, CASTLING ^ (BLACK_KINGSIDE | BLACK_QUEENSIDE), CASTLING ^ BLACK_QUEENSIDE);
    t
};

const fn piece_key(c: usize, piece: usize, s: Square) -> Hash {
    key((c * 6 + piece) * 64 + s)
}

/// How a move of a piece to an empty square changes the hash.
pub(crate) const fn move_change(c: usize, piece: usize, from: Square, to: Square) -> Hash {
    piece_key(c, piece, from) ^ piece_key(c, piece, to) ^ BLACK_KEY
}

fn data_key(data: u8) -> Hash {
    key(2 * 6 * 64 + data as usize)
}

const BLACK_KEY: Hash = key(2 * 6 * 64 + 256);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Position {
    pub pieces: [BitBoard; 6],
    pub color: [BitBoard; 2],
    pub occ: BitBoard,
    pub data: u8,
    pub player: Player,
    pub hash: Hash,
    pub halfmove: u8,
    /// Piece on every square.
    board: [u8; 64],
}

impl Default for Position {
    fn default() -> Self {
        Self::from_fen(START_FEN).unwrap()
    }
}

/// Writes the position as a FEN, with the fullmove number always 1.
impl core::fmt::Display for Position {
    fn fmt(&self, f: &mut core::fmt::Formatter) -> core::fmt::Result {
        use core::fmt::Write;
        for rank in (0..8).rev() {
            let mut empty = 0;
            for s in (8 * rank..8 * rank + 8).rev() {
                let t = self.piece_on(s);
                if t == NONE {
                    empty += 1;
                    continue;
                }
                if empty > 0 {
                    write!(f, "{empty}")?;
                    empty = 0;
                }
                let c = b"pnbrqk"[t] as char;
                f.write_char(if self.color[0] >> s & 1 != 0 { c.to_ascii_uppercase() } else { c })?;
            }
            if empty > 0 {
                write!(f, "{empty}")?;
            }
            if rank > 0 {
                f.write_char('/')?;
            }
        }
        f.write_str(if self.player == Player::White { " w " } else { " b " })?;
        if self.data & CASTLING == 0 {
            f.write_char('-')?;
        }
        for (i, c) in "KQkq".chars().enumerate() {
            if self.data >> i & 1 != 0 {
                f.write_char(c)?;
            }
        }
        match self.ep_square() {
            Some(s) => write!(f, " {}{}", (b'h' - (s % 8) as u8) as char, s / 8 + 1)?,
            None => f.write_str(" -")?,
        }
        write!(f, " {} 1", self.halfmove)
    }
}

impl Position {
    pub fn reset(&mut self) {
        *self = Self::from_fen(START_FEN).unwrap();
    }

    /// Builds up the position from FEN string.
    pub fn from_fen(fen: &str) -> Option<Self> {
        let (mut f, mut s) = (fen.split_whitespace(), 64usize);
        let mut p = Position {
            pieces: [0; 6],
            color: [0; 2],
            occ: 0,
            data: 0,
            player: Player::White,
            hash: 0,
            halfmove: 0,
            board: [NONE as u8; 64],
        };
        for c in f.next()?.chars().filter(|&c| c != '/') {
            s = s.checked_sub(c.to_digit(9).unwrap_or(1) as usize)?;
            if !c.is_ascii_digit() {
                let piece = "pnbrqk".find(c.to_ascii_lowercase())?;
                p.toggle(c.is_ascii_lowercase() as usize, piece, s);
                p.board[s] = piece as u8;
            }
        }
        p.player = match f.next()? {
            "w" => Player::White,
            "b" => Player::Black,
            _ => return None,
        };
        p.data = f.next()?.bytes().fold(0, |c, x| c | b"KQkq".iter().position(|&y| y == x).map_or(0, |i| 1 << i));
        let ep = f.next()?.bytes().next().filter(|x| (b'a'..=b'h').contains(x)).map_or(0, |x| b'h' - x + 1);
        p.data |= ep << EP_SHIFT;
        p.halfmove = f.next().and_then(|v| v.parse::<u32>().ok()).unwrap_or(0).min(255) as u8;
        let us = p.player as usize;
        let capturers = |t: Square| [pawn_attacks::<Black>(1 << t), pawn_attacks::<White>(1 << t)][us];
        if !p.ep_square().is_some_and(|t| capturers(t) & p.pieces_of(us)[PAWN] != 0) {
            p.data &= CASTLING;
        }
        p.hash = p.compute_hash();
        (s == 0 && p.pieces_of(0)[KING].count_ones() == 1 && p.pieces_of(1)[KING].count_ones() == 1).then_some(p)
    }

    /// Helper function for computing the EP square.
    #[inline(always)]
    pub fn ep_square(&self) -> Option<Square> {
        let file = (self.data >> EP_SHIFT) as Square;
        let rank = if self.player == Player::White { 5 } else { 2 };
        (file != 0).then(|| 8 * rank + file - 1)
    }

    /// Returns boards for given color.
    #[inline(always)]
    pub fn pieces_of(&self, c: usize) -> [BitBoard; 6] {
        self.pieces.map(|b| b & self.color[c])
    }

    /// Returns piece type on given square s.
    #[inline(always)]
    pub fn piece_on(&self, s: Square) -> usize {
        self.board[s & 63] as usize
    }

    /// Computes the hash for the current state.
    pub fn compute_hash(&self) -> Hash {
        let side = if self.player == Player::Black { BLACK_KEY } else { 0 };
        bits(self.occ).fold(data_key(self.data) ^ side, |h, s| {
            h ^ piece_key((self.color[1] >> s & 1) as usize, self.piece_on(s), s)
        })
    }

    /// Toggles a bit on the state boards and returns the hash.
    #[inline(always)]
    fn toggle(&mut self, c: usize, piece: usize, s: Square) -> Hash {
        self.pieces[piece] ^= 1 << s;
        self.color[c] ^= 1 << s;
        self.occ ^= 1 << s;
        piece_key(c, piece, s)
    }

    /// Returns whether square is under attack.
    #[inline(always)]
    pub fn attacked<P: Side>(&self, s: Square, occ: BitBoard) -> bool {
        let e = &self.pieces_of(P::C ^ 1);
        pawn_attacks::<P>(1 << s) & e[PAWN]
            | knight_attacks(s) & e[KNIGHT]
            | king_attacks(s) & e[KING]
            | slider_attackers(s, occ, e)
            != 0
    }

    /// Returns all pieces of both colours attacking a square.
    #[inline(always)]
    pub fn attackers_to(&self, s: Square, occ: BitBoard) -> BitBoard {
        let p = &self.pieces;
        (pawn_attacks::<Black>(1 << s) & p[PAWN] & self.color[0]
            | pawn_attacks::<White>(1 << s) & p[PAWN] & self.color[1]
            | knight_attacks(s) & p[KNIGHT]
            | king_attacks(s) & p[KING]
            | slider_attackers(s, occ, p))
            & occ
    }

    /// Returns attack board for given player.
    #[inline(always)]
    pub fn attacks_by<P: Side>(&self, occ: BitBoard) -> BitBoard {
        let b = &self.pieces_of(P::C);
        let mut a = pawn_attacks::<P>(b[PAWN]) | king_attacks(b[KING].trailing_zeros() as Square);
        bits(b[KNIGHT]).for_each(|s| a |= knight_attacks(s));
        bits(b[BISHOP] | b[QUEEN]).for_each(|s| a |= bishop_attacks(s, occ));
        bits(b[ROOK] | b[QUEEN]).for_each(|s| a |= rook_attacks(s, occ));
        a
    }

    /// Checks if king square is attacked.
    pub fn in_check(&self) -> bool {
        let k = self.pieces_of(self.player as usize)[KING].trailing_zeros() as Square;
        match self.player {
            Player::White => self.attacked::<White>(k, self.occ),
            Player::Black => self.attacked::<Black>(k, self.occ),
        }
    }
}

/// Internal function that applies a given move on a given position.
/// Moves moving piece, handles captures if needed, and updates castling rights and other state.
#[inline(always)]
pub fn make_move<P: Side>(p: &mut Position, m: Move) {
    let (from, to, flag) = decode(m);
    let captured_on = if flag == EP_CAPTURE { (to as isize - P::UP) as Square } else { to };
    let (moved, captured) = (p.piece_on(from), p.piece_on(captured_on));
    p.halfmove = if moved == PAWN || captured != NONE { 0 } else { p.halfmove.saturating_add(1) };
    let placed = if flag & PROMOTION != 0 { KNIGHT + (flag & 3) as usize } else { moved };
    p.hash ^= p.toggle(P::C, moved, from) ^ p.toggle(P::C, placed, to) ^ data_key(p.data) ^ BLACK_KEY;
    p.board[captured_on & 63] = NONE as u8;
    p.board[from & 63] = NONE as u8;
    p.board[to & 63] = placed as u8;
    if captured != NONE {
        p.hash ^= p.toggle(P::C ^ 1, captured, captured_on);
    }
    if flag == CASTLE_K || flag == CASTLE_Q {
        let (rook_from, rook_to) = if flag == CASTLE_K { (H1, F1) } else { (A1, D1) };
        let back = RANK_8_OFFSET * P::C;
        p.hash ^= p.toggle(P::C, ROOK, back + rook_from) ^ p.toggle(P::C, ROOK, back + rook_to);
        p.board[back + rook_from] = NONE as u8;
        p.board[back + rook_to] = ROOK as u8;
    }
    p.data &= CASTLE_RIGHTS[from] & CASTLE_RIGHTS[to];
    if flag == DOUBLE_PUSH && pawn_attacks::<P>(1 << ((from + to) / 2)) & p.pieces_of(P::C ^ 1)[PAWN] != 0 {
        p.data |= ((to % 8 + 1) as u8) << EP_SHIFT;
    }
    p.hash ^= data_key(p.data);
    p.player = <P::Opp as Side>::PLAYER;
}

/// Apply null move on position.
pub fn make_null_move(p: &mut Position) {
    p.hash ^= data_key(p.data) ^ data_key(p.data & CASTLING) ^ BLACK_KEY;
    (p.data, p.player) = (p.data & CASTLING, [Player::Black, Player::White][p.player as usize]);
}

/// Make given move on given position.
pub fn make_move_dyn(p: &mut Position, m: Move) {
    if p.player == Player::White { make_move::<White>(p, m) } else { make_move::<Black>(p, m) }
}
