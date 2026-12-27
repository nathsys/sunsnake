#[cfg(feature = "cont-history")]
use sunsnake::learned::Learned;
use sunsnake::learned::nudge;
#[cfg(feature = "cont-history")]
use sunsnake_core::Position;

#[test]
fn history_scores_stay_within_the_limit() {
    let mut h = 0;
    for _ in 0..1000 {
        nudge(&mut h, 2000);
    }
    assert!(h > 15_000 && h <= 16_384, "got {h}");
    nudge(&mut h, -2000);
    assert!(h < 15_000, "got {h}");
}

#[cfg(feature = "cont-history")]
#[test]
fn correction_follows_the_error_for_the_same_pieces() {
    let fen = |f| Position::from_fen(f).unwrap();
    let pos = fen("4k3/pp6/8/8/8/2N5/PP6/4K3 w - - 0 1");
    let mut learned = Box::new(Learned::new());
    for _ in 0..100 {
        learned.correction.update(&pos, 50, 8);
    }
    let up = learned.correction.get(&pos);
    assert!(up > 0 && up <= 35, "got {up}");
    // Pawns do not matter, the side to move and the knight do.
    assert_eq!(learned.correction.get(&fen("4k3/8/8/8/8/2N5/PP6/4K3 w - - 0 1")), up);
    assert_eq!(learned.correction.get(&fen("4k3/pp6/8/8/8/2N5/PP6/4K3 b - - 0 1")), 0);
    assert_eq!(learned.correction.get(&fen("4k3/pp6/8/8/8/5N2/PP6/4K3 w - - 0 1")), 0);
}
