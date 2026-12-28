use crate::*;
use core::{
    fmt,
    mem::MaybeUninit,
    ops::{Deref, DerefMut},
    slice,
};

pub const MAX_MOVES: usize = 256;

/// Array of fixed length instead of vector since we use no_std.
pub struct MoveList {
    moves: [MaybeUninit<Move>; MAX_MOVES],
    len: usize,
}

impl Deref for MoveList {
    type Target = [Move];
    fn deref(&self) -> &[Move] {
        // SAFETY: the first len moves are written.
        unsafe { slice::from_raw_parts(self.moves.as_ptr().cast(), self.len) }
    }
}

impl DerefMut for MoveList {
    fn deref_mut(&mut self) -> &mut [Move] {
        // SAFETY: the first len moves are written.
        unsafe { slice::from_raw_parts_mut(self.moves.as_mut_ptr().cast(), self.len) }
    }
}

trait Sink {
    fn push(&mut self, m: Move);
    fn add(&mut self, from: Square, targets: BitBoard, enemy: BitBoard);
    fn pawns(&mut self, targets: BitBoard, d: isize, flag: u16, promo: BitBoard);
}

impl Sink for MoveList {
    #[inline(always)]
    fn push(&mut self, m: Move) {
        self.moves[self.len].write(m);
        self.len += 1;
    }

    #[inline(always)]
    fn add(&mut self, from: Square, targets: BitBoard, enemy: BitBoard) {
        bits(targets).for_each(|to| self.push(encode(from, to, (enemy >> to & 1) as u16 * CAPTURE)));
    }

    #[inline(always)]
    fn pawns(&mut self, targets: BitBoard, d: isize, flag: u16, promo: BitBoard) {
        bits(targets).map(|t| (t, encode((t as isize - d) as Square, t, flag))).for_each(|(t, m)| {
            match promo >> t & 1 {
                0 => self.push(m),
                _ => (PROMOTION..PROMOTION + 4).for_each(|f| self.push(m | f)),
            }
        });
    }
}

impl Default for MoveList {
    fn default() -> Self {
        Self { moves: [const { MaybeUninit::uninit() }; MAX_MOVES], len: 0 }
    }
}

/// For when we only want to count moves (perft test).
impl Sink for usize {
    #[inline(always)]
    fn push(&mut self, _: Move) {
        *self += 1;
    }

    #[inline(always)]
    fn add(&mut self, _: Square, targets: BitBoard, _: BitBoard) {
        *self += targets.count_ones() as usize;
    }

    #[inline(always)]
    fn pawns(&mut self, targets: BitBoard, _: isize, _: u16, promo: BitBoard) {
        *self += (targets.count_ones() + 3 * (targets & promo).count_ones()) as usize;
    }
}

#[inline(always)]
fn add_pawns<P: Side>(sink: &mut impl Sink, pawns: BitBoard, mask: BitBoard, occ: BitBoard, enemy: BitBoard) {
    let (single, fwd, promo) = (forward::<P>(pawns) & !occ, P::UP, relative_rank::<P>(7));
    let double = forward::<P>(single & relative_rank::<P>(2)) & !occ;
    let left = forward::<P>((pawns & !FILE_A) << 1) & enemy;
    let right = forward::<P>((pawns & !FILE_H) >> 1) & enemy;
    sink.pawns(single & mask, fwd, QUIET, promo);
    sink.pawns(double & mask, 2 * fwd, DOUBLE_PUSH, 0);
    sink.pawns(left & mask, fwd + 1, CAPTURE, promo);
    sink.pawns(right & mask, fwd - 1, CAPTURE, promo);
}

#[inline(never)]
fn generate<P: Side>(p: &Position, sink: &mut impl Sink, quiet: BitBoard) {
    let k = p.pieces_of(P::C)[KING].trailing_zeros() as Square;
    let (check, checkers, pinned) = checks_and_pins::<P>(p, k);
    king_moves::<P>(p, sink, k, quiet);
    if checkers > 1 {
        return;
    }
    if checkers == 0 && quiet != 0 {
        castling::<P>(p, sink);
    }
    let mask = check & !p.color[P::C];
    let target = mask & (p.color[P::C ^ 1] | quiet);
    piece_moves::<P>(p, sink, k, pinned, target);
    pawn_moves::<P>(p, sink, k, pinned, target | mask & relative_rank::<P>(7));
    en_passant::<P>(p, sink, k);
}

#[inline(always)]
fn checks_and_pins<P: Side>(p: &Position, k: Square) -> (BitBoard, u32, BitBoard) {
    let (e, own) = (&p.pieces_of(P::C ^ 1), p.color[P::C]);
    let mut check = knight_attacks(k) & e[KNIGHT] | pawn_attacks::<P>(1 << k) & e[PAWN];
    let (mut checkers, mut pinned) = (check.count_ones(), 0);
    for s in bits(slider_attackers(k, p.color[P::C ^ 1], e)) {
        let between = line(k, s) & ((1 << k.max(s)) - (2 << k.min(s))) | 1 << s;
        match (between & own).count_ones() {
            0 => (check, checkers) = (check | between, checkers + 1),
            1 => pinned |= between & own,
            _ => {}
        }
    }
    (if checkers == 0 { !0 } else { check }, checkers, pinned)
}

#[inline(always)]
fn king_moves<P: Side>(p: &Position, sink: &mut impl Sink, k: Square, quiet: BitBoard) {
    let (own, enemy) = (p.color[P::C], p.color[P::C ^ 1]);
    let mut safe = 0;
    bits(king_attacks(k) & !own & (enemy | quiet))
        .filter(|&t| !p.attacked::<P>(t, p.occ ^ 1 << k))
        .for_each(|t| safe |= 1 << t);
    sink.add(k, safe, enemy);
}

#[inline(always)]
fn castling<P: Side>(p: &Position, sink: &mut impl Sink) {
    let back = RANK_8_OFFSET * P::C;
    let sides = [
        (WHITE_KINGSIDE, CASTLE_K, G1, 1 << F1 | 1 << G1, [F1, G1]),
        (WHITE_QUEENSIDE, CASTLE_Q, C1, 1 << D1 | 1 << C1 | 1 << B1, [D1, C1]),
    ];
    for (right, flag, to, between, crossed) in sides {
        if p.data & right << (2 * P::C) != 0
            && p.occ & between << back == 0
            && !crossed.iter().any(|&s| p.attacked::<P>(back + s, p.occ))
        {
            sink.push(encode(back + E1, back + to, flag));
        }
    }
}

#[inline(always)]
fn piece_moves<P: Side>(p: &Position, sink: &mut impl Sink, k: Square, pinned: BitBoard, target: BitBoard) {
    let (own, enemy) = (p.pieces_of(P::C), p.color[P::C ^ 1]);
    let pin = |s: Square| if pinned >> s & 1 != 0 { line(k, s) } else { !0 };
    bits(own[KNIGHT] & !pinned).for_each(|s| sink.add(s, knight_attacks(s) & target, enemy));
    bits(own[BISHOP] | own[QUEEN]).for_each(|s| sink.add(s, bishop_attacks(s, p.occ) & target & pin(s), enemy));
    bits(own[ROOK] | own[QUEEN]).for_each(|s| sink.add(s, rook_attacks(s, p.occ) & target & pin(s), enemy));
}

#[inline(always)]
fn pawn_moves<P: Side>(p: &Position, sink: &mut impl Sink, k: Square, pinned: BitBoard, target: BitBoard) {
    let (pawns, enemy) = (p.pieces_of(P::C)[PAWN], p.color[P::C ^ 1]);
    add_pawns::<P>(sink, pawns & !pinned, target, p.occ, enemy);
    bits(pawns & pinned).for_each(|s| add_pawns::<P>(sink, 1 << s, target & line(k, s), p.occ, enemy));
}

#[inline(always)]
fn en_passant<P: Side>(p: &Position, sink: &mut impl Sink, k: Square) {
    let Some(t) = p.ep_square() else { return };
    let (e, captured) = (&p.pieces_of(P::C ^ 1), (t as isize - P::UP) as Square);
    bits(pawn_attacks::<P::Opp>(1 << t) & p.pieces_of(P::C)[PAWN])
        .filter(|&s| slider_attackers(k, p.occ ^ 1 << s ^ 1 << t ^ 1 << captured, e) == 0)
        .for_each(|s| sink.push(encode(s, t, EP_CAPTURE)));
}

#[inline(always)]
pub fn generate_moves<P: Side>(p: &Position) -> MoveList {
    let mut list = MoveList::default();
    generate::<P>(p, &mut list, !0);
    list
}

#[inline(always)]
pub fn generate_captures<P: Side>(p: &Position) -> MoveList {
    let mut list = MoveList::default();
    generate::<P>(p, &mut list, 0);
    list
}

#[inline(always)]
pub fn generate_captures_dyn(p: &Position) -> MoveList {
    if p.player == Player::White { generate_captures::<White>(p) } else { generate_captures::<Black>(p) }
}

/// Generates moves into an existing list, only captures and promotions if asked.
pub fn generate_into(p: &Position, list: &mut MoveList, captures_only: bool) {
    list.len = 0;
    let quiet = if captures_only { 0 } else { !0 };
    if p.player == Player::White { generate::<White>(p, list, quiet) } else { generate::<Black>(p, list, quiet) }
}

/// Returns whether a move, such as one from the TT, is legal in this position.
pub fn is_legal<P: Side>(p: &Position, m: Move) -> bool {
    let (from, to, flag) = decode(m);
    let (own, enemy) = (p.color[P::C], p.color[P::C ^ 1]);
    if own >> from & 1 == 0 || own >> to & 1 != 0 || p.pieces[KING] >> to & 1 != 0 {
        return false;
    }
    let moved = p.piece_on(from);
    let capture = enemy >> to & 1 != 0;
    if flag == CASTLE_K || flag == CASTLE_Q {
        let mut list = MoveList::default();
        let k = p.pieces_of(P::C)[KING].trailing_zeros() as Square;
        if moved != KING || p.attacked::<P>(k, p.occ) {
            return false;
        }
        castling::<P>(p, &mut list);
        return list.contains(&m);
    }
    let ok = if moved == PAWN {
        let promo = relative_rank::<P>(7) >> to & 1 != 0;
        let push = (from as isize + P::UP) as Square;
        match flag {
            EP_CAPTURE => p.ep_square() == Some(to) && pawn_attacks::<P>(1 << from) >> to & 1 != 0,
            DOUBLE_PUSH => {
                relative_rank::<P>(1) >> from & 1 != 0
                    && p.occ >> push & 1 == 0
                    && to == (push as isize + P::UP) as Square
                    && p.occ >> to & 1 == 0
            }
            _ if flag & PROMOTION != 0 || flag == QUIET || flag == CAPTURE => {
                let attack = pawn_attacks::<P>(1 << from) >> to & 1 != 0 && capture;
                let step = to == push && p.occ >> to & 1 == 0;
                promo == (flag & PROMOTION != 0) && if flag & CAPTURE != 0 { attack } else { step }
            }
            _ => false,
        }
    } else {
        let reach = match moved {
            KNIGHT => knight_attacks(from),
            BISHOP => bishop_attacks(from, p.occ),
            ROOK => rook_attacks(from, p.occ),
            QUEEN => bishop_attacks(from, p.occ) | rook_attacks(from, p.occ),
            _ => king_attacks(from),
        };
        (flag == QUIET || flag == CAPTURE) && reach >> to & 1 != 0
    };
    if !ok || (flag & CAPTURE != 0 && flag != EP_CAPTURE) != capture {
        return false;
    }
    let mut child = *p;
    make_move::<P>(&mut child, m);
    let k = child.pieces_of(P::C)[KING].trailing_zeros() as Square;
    !child.attacked::<P>(k, child.occ)
}

/// Returns whether a move is legal for the side to move.
pub fn is_legal_dyn(p: &Position, m: Move) -> bool {
    if p.player == Player::White { is_legal::<White>(p, m) } else { is_legal::<Black>(p, m) }
}

/// Returns the amount of possible moves in the current position.
#[inline(always)]
pub fn count_moves<P: Side>(p: &Position) -> usize {
    let mut n = 0;
    generate::<P>(p, &mut n, !0);
    n
}

/// Generate a list of possible moves in the current position.
pub fn generate_moves_dyn(p: &Position) -> MoveList {
    if p.player == Player::White { generate_moves::<White>(p) } else { generate_moves::<Black>(p) }
}

pub struct MoveName([u8; 5], usize);

impl Deref for MoveName {
    type Target = str;
    fn deref(&self) -> &str {
        core::str::from_utf8(&self.0[..self.1]).unwrap_or_default()
    }
}

impl fmt::Display for MoveName {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(self)
    }
}

///  Encode move to string.
pub fn move_to_string(m: Move) -> MoveName {
    let (from, to, flag) = decode(m);
    let [a, b] = [from, to].map(|s| [b'h' - s as u8 % 8, b'1' + s as u8 / 8]);
    MoveName([a[0], a[1], b[0], b[1], b"nbrq"[(flag & 3) as usize]], 4 + (flag & PROMOTION != 0) as usize)
}

///Apply move from string.
pub fn parse_move(p: &Position, s: &str) -> Option<Move> {
    generate_moves_dyn(p).iter().copied().find(|&m| *move_to_string(m) == *s)
}
