use crate::*;

const SLOTS: usize = 1 << 13;

/// Hash change and squares of every move that can be taken back, in one of two slots each.
static CYCLES: [(Hash, u8, u8); SLOTS] = cycles();

const fn slots(change: Hash) -> [usize; 2] {
    [change as usize % SLOTS, (change >> 16) as usize % SLOTS]
}

/// Whether a piece can go between two squares on an empty board.
const fn reaches(piece: usize, a: Square, b: Square) -> bool {
    let (x, y) = ((a % 8).abs_diff(b % 8), (a / 8).abs_diff(b / 8));
    let (straight, diagonal) = (x == 0 || y == 0, x == y);
    match piece {
        KNIGHT => x * y == 2,
        BISHOP => diagonal,
        ROOK => straight,
        QUEEN => straight || diagonal,
        KING => x < 2 && y < 2,
        _ => false,
    }
}

/// Cuckoo hashing, where a new move pushes the old one to its other slot.
#[allow(long_running_const_eval)]
const fn cycles() -> [(Hash, u8, u8); SLOTS] {
    let mut table = [(0, 0, 0); SLOTS];
    // Counts through side, piece and both squares, as const functions have no for loops.
    let mut n = 0;
    while n < 2 * 6 * 64 * 64 {
        let (side, piece, a, b) = (n / (6 * 64 * 64), n / (64 * 64) % 6, n / 64 % 64, n % 64);
        n += 1;
        if a >= b || !reaches(piece, a, b) {
            continue;
        }
        let mut entry = (move_change(side, piece, a, b), a as u8, b as u8);
        let mut i = slots(entry.0)[0];
        while entry.0 != 0 {
            core::mem::swap(&mut table[i], &mut entry);
            let [s, t] = slots(entry.0);
            i = if i == s { t } else { s };
        }
    }
    table
}

/// Whether the side to move has a move that changes the hash by this much.
pub fn has_move(pos: &Position, change: Hash) -> bool {
    let Some(&(_, a, b)) = slots(change).iter().map(|&i| &CYCLES[i]).find(|c| c.0 == change && change != 0) else {
        return false;
    };
    let ours = pos.color[pos.player as usize];
    let (from, to) = if ours >> a & 1 != 0 { (a as Square, b as Square) } else { (b as Square, a as Square) };
    if ours >> from & 1 == 0 || pos.occ >> to & 1 != 0 {
        return false;
    }
    let reach = match pos.piece_on(from) {
        BISHOP => bishop_attacks(from, pos.occ),
        ROOK => rook_attacks(from, pos.occ),
        QUEEN => bishop_attacks(from, pos.occ) | rook_attacks(from, pos.occ),
        _ => return true,
    };
    reach >> to & 1 != 0
}
