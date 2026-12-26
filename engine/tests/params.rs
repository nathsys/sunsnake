use sunsnake::params::{history_bonus, lmr_reduction};

#[test]
fn lmr_never_drops_below_depth_one() {
    for depth in 3..80 {
        for i in 3..100 {
            let r = lmr_reduction(depth, i);
            assert!(r >= 0 && depth - 1 - r >= 1, "depth {depth} move {i} reduced by {r}");
        }
    }
}

#[test]
fn lmr_grows_with_depth_and_move_index() {
    assert!(lmr_reduction(12, 30) > lmr_reduction(3, 3));
    for depth in 3..63 {
        for i in 3..63 {
            assert!(lmr_reduction(depth, i + 1) >= lmr_reduction(depth, i));
            assert!(lmr_reduction(depth + 1, i) >= lmr_reduction(depth, i));
        }
    }
}

#[test]
fn history_bonus_is_capped() {
    assert_eq!(history_bonus(4), 950);
    assert_eq!(history_bonus(60), history_bonus(35));
}
