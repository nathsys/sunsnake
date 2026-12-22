use sunsnake_core::*;

fn position(moves: &[&str]) -> Position {
    let mut p = Position::default();
    for m in moves {
        let m = parse_move(&p, m).unwrap_or_else(|| panic!("illegal move {m}"));
        make_move_dyn(&mut p, m);
    }
    p
}

fn perft<P: Side>(p: &Position, depth: u32) -> usize {
    assert_eq!(p.hash, p.compute_hash(), "incremental hash differs from a full recompute");
    let count = p.pieces.iter().map(|b| b.count_ones()).sum::<u32>();
    assert_eq!((p.color[0] | p.color[1], p.color[0] & p.color[1], count), (p.occ, 0, p.occ.count_ones()), "bitboards");
    let moves = generate_moves::<P>(p);
    assert_eq!(count_moves::<P>(p), moves.len(), "count_moves differs from generate_moves");
    let noisy: Vec<Move> = moves.iter().copied().filter(|m| m & (CAPTURE | PROMOTION) != 0).collect();
    assert_eq!(*generate_captures::<P>(p), noisy[..], "generate_captures differs from the captures in generate_moves");
    if depth == 1 {
        return moves.len();
    }
    let mut null = *p;
    make_null_move(&mut null);
    assert_eq!((null.hash, null.player, null.data >> 4), (null.compute_hash(), <P::Opp as Side>::PLAYER, 0));
    let map = p.attacks_by::<P::Opp>(p.occ);
    assert!((0..64).all(|s| (map >> s & 1 != 0) == p.attacked::<P>(s, p.occ)), "attacks_by differs from attacked");
    moves.iter().fold(0, |nodes, &m| {
        let mut c = *p;
        make_move::<P>(&mut c, m);
        nodes + perft::<P::Opp>(&c, depth - 1)
    })
}

fn check(p: Position, depth: u32, expected: usize) {
    let nodes = if p.player == Player::White { perft::<White>(&p, depth) } else { perft::<Black>(&p, depth) };
    assert_eq!(nodes, expected, "depth {depth}");
}

#[test]
fn startpos_perft() {
    [(1, 20), (2, 400), (3, 8902), (4, 197281), (5, 4865609)]
        .into_iter()
        .for_each(|(d, n)| check(Position::default(), d, n));
}

#[test]
fn en_passant_castling_and_promotion_positions() {
    check(position(&["e2e4", "d7d5", "e4e5", "f7f5"]), 4, 524138);
    check(position(&["e2e4", "e7e5", "g1f3", "b8c6", "f1c4", "g8f6"]), 4, 914790);
    check(position(&["b2b4", "a7a5", "b4a5", "b7b6", "a5b6", "h7h6", "b6c7", "h6h5"]), 3, 18090);
}

#[test]
fn fen_positions() {
    [
        ("r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1", 4, 4085603),
        ("8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1", 5, 674624),
        ("r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq - 0 1", 4, 422333),
        ("rnbq1k1r/pp1Pbppp/2p5/8/2B5/8/PPP1NnPP/RNBQK2R w KQ - 1 8", 4, 2103487),
        ("r4rk1/1pp1qppp/p1np1n2/2b1p1B1/2B1P1b1/P1NP1N2/1PP1QPPP/R4RK1 w - - 0 10", 4, 3894594),
    ]
    .into_iter()
    .for_each(|(fen, depth, expected)| check(Position::from_fen(fen).expect("valid fen"), depth, expected));
    let ep = Position::from_fen("rnbqkbnr/ppp1p1pp/8/3pPp2/8/8/PPPP1PPP/RNBQKBNR w KQkq f6 0 3");
    assert_eq!(ep, Some(position(&["e2e4", "d7d5", "e4e5", "f7f5"])));
    assert!(Position::from_fen("8/8/8 w - -").is_none());
}

fn walk(s: usize, occ: u64, dirs: &[(i32, i32)]) -> u64 {
    let mut attacks = 0;
    for &(dr, df) in dirs {
        let (mut r, mut f) = (s as i32 / 8 + dr, s as i32 % 8 + df);
        while (0..8).contains(&r) && (0..8).contains(&f) {
            attacks |= 1 << (r * 8 + f);
            if occ >> (r * 8 + f) & 1 != 0 {
                break;
            }
            (r, f) = (r + dr, f + df);
        }
    }
    attacks
}

#[test]
fn slider_attacks_match_ray_walk() {
    let mut x = 0x9E3779B97F4A7C15u64;
    for _ in 0..2000 {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        for (s, occ) in
            (0..64).flat_map(|s| [(s, x), (s, x & x.rotate_left(17)), (s, x & x.rotate_left(17) & x.rotate_left(31))])
        {
            assert_eq!(bishop_attacks(s, occ), walk(s, occ, &[(1, 1), (1, -1), (-1, 1), (-1, -1)]));
            assert_eq!(rook_attacks(s, occ), walk(s, occ, &[(1, 0), (-1, 0), (0, 1), (0, -1)]));
        }
    }
}

fn check_legal(p: &Position, depth: u32) {
    let moves = generate_moves_dyn(p);
    let mut legal = [false; 1 << 16];
    moves.iter().for_each(|&m| legal[m as usize] = true);
    for m in 0..=u16::MAX {
        assert_eq!(is_legal_dyn(p, m), legal[m as usize], "{p} move {m}");
    }
    if depth > 1 {
        for &m in moves.iter() {
            let mut c = *p;
            make_move_dyn(&mut c, m);
            check_legal(&c, depth - 1);
        }
    }
}

#[test]
fn is_legal_matches_generator() {
    for fen in [
        START_FEN,
        "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
        "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1",
        "r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq - 0 1",
        "rnbq1k1r/pp1Pbppp/2p5/8/2B5/8/PPP1NnPP/RNBQK2R w KQ - 1 8",
    ] {
        check_legal(&Position::from_fen(fen).unwrap(), 2);
    }
}
