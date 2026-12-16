use sunsnake::pst::*;
use sunsnake_core::*;

const WHITE: usize = 0;
const BLACK: usize = 1;

/// Square from algebraic notation.
fn sq(name: &str) -> Square {
    let b = name.as_bytes();
    (b[1] - b'1') as usize * 8 + (b'h' - b[0]) as usize
}

#[test]
fn corners_match_the_source_tables() {
    for piece in PAWN..=KING {
        assert_eq!(PST_MG[WHITE][piece][sq("a8")], MG_VALUE[piece] + MG_TABLE[piece][0]);
        assert_eq!(PST_MG[WHITE][piece][sq("h8")], MG_VALUE[piece] + MG_TABLE[piece][7]);
        assert_eq!(PST_MG[WHITE][piece][sq("a1")], MG_VALUE[piece] + MG_TABLE[piece][56]);
        assert_eq!(PST_MG[WHITE][piece][sq("h1")], MG_VALUE[piece] + MG_TABLE[piece][63]);
    }
}

#[test]
fn colours_are_mirrored() {
    for piece in PAWN..=KING {
        for file in "abcdefgh".chars() {
            for rank in 1..=8 {
                let (w, b) = (format!("{file}{rank}"), format!("{file}{}", 9 - rank));
                assert_eq!(PST_MG[WHITE][piece][sq(&w)], PST_MG[BLACK][piece][sq(&b)], "mg {piece} {w}");
                assert_eq!(PST_EG[WHITE][piece][sq(&w)], PST_EG[BLACK][piece][sq(&b)], "eg {piece} {w}");
            }
        }
    }
}

#[test]
fn known_entries() {
    assert_eq!(PST_MG[WHITE][PAWN][sq("e2")], 82 - 15);
    assert_eq!(PST_EG[WHITE][PAWN][sq("e7")], 94 + 147);
    assert_eq!(PST_EG[BLACK][PAWN][sq("e2")], 94 + 147);
    assert_eq!(PST_MG[WHITE][KNIGHT][sq("f3")], PST_MG[BLACK][KNIGHT][sq("f6")]);
    assert!(PST_MG[WHITE][KNIGHT][sq("d4")] > PST_MG[WHITE][KNIGHT][sq("a1")]);
}
