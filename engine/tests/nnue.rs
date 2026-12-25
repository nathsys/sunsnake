#![cfg(feature = "nnue")]
use std::mem::MaybeUninit;
use sunsnake::nnue::{Accumulator, NET, Network, RefreshCache, after_move, evaluate, feature};
use sunsnake_core::*;

const KIWIPETE: &str = "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1";
const KIWIPETE_FLIPPED: &str = "r3k2r/pppbbppp/2n2q1P/1P2p3/3pn3/BN2PNP1/P1PPQPB1/R3K2R b KQkq - 0 1";
const PROMOTIONS: &str = "n1n5/PPPk4/8/8/8/8/4Kppp/5N1N b - - 0 1";
const EN_PASSANT: &str = "8/8/8/2k5/2pP4/8/B7/4K3 b - d3 0 3";

/// Returns a network filled with small pseudo-random weights.
fn random_net() -> Box<Network> {
    let layout = std::alloc::Layout::new::<Network>();
    let mut net: Box<Network> = unsafe { Box::from_raw(std::alloc::alloc_zeroed(layout) as *mut Network) };
    let len = size_of::<Network>() / 2;
    let words = unsafe { core::slice::from_raw_parts_mut(&mut *net as *mut Network as *mut i16, len) };
    let mut x: u64 = 0x9E37_79B9_7F4A_7C15;
    for w in words {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        *w = (x % 101) as i16 - 50;
    }
    net
}

fn eval(net: &Network, pos: &Position) -> i32 {
    let us = pos.player as usize;
    let pieces = pos.occ.count_ones();
    evaluate(net, &Accumulator::refresh(net, pos, us), &Accumulator::refresh(net, pos, 1 - us), pieces)
}

/// Checks incremental updates against a refresh for every move two plies deep.
fn check_updates(net: &Network, pos: &Position, cache: &mut RefreshCache, depth: u32) {
    if depth == 0 {
        return;
    }
    let parent = [Accumulator::refresh(net, pos, 0), Accumulator::refresh(net, pos, 1)];
    for &m in generate_moves_dyn(pos).iter() {
        let mut child = *pos;
        make_move_dyn(&mut child, m);
        let mut accs = [const { MaybeUninit::uninit() }; 2];
        after_move(net, pos, m, &parent, cache, &mut accs);
        for (side, acc) in accs.iter().enumerate() {
            let acc = unsafe { acc.assume_init_ref() };
            assert_eq!(*acc, Accumulator::refresh(net, &child, side), "move {m} side {side}");
        }
        check_updates(net, &child, cache, depth - 1);
    }
}

#[test]
fn feature_mirrors_for_black() {
    let (a2, a7) = (15, 55);
    assert_eq!(feature(0, 0, PAWN, a2), 8);
    assert_eq!(feature(1, 1, PAWN, a7), 8);
    assert_eq!(feature(1, 0, PAWN, a2), 384 + 48);
    assert_eq!(feature(0, 1, KING, A1 + 56), 384 + 64 * KING + 56);
}

#[test]
fn features_are_unique() {
    let mut seen = [false; 768];
    for color in 0..2 {
        for piece in 0..6 {
            for s in 0..64 {
                let f = feature(0, color, piece, s);
                assert!(!seen[f]);
                seen[f] = true;
            }
        }
    }
}

#[test]
fn empty_accumulator_is_bias() {
    let net = random_net();
    let mut acc = Accumulator::new(&net);
    let bias = acc;
    acc.add(&net, 123);
    assert_ne!(acc, bias);
    acc.sub(&net, 123);
    assert_eq!(acc, bias);
}

#[test]
fn updates_match_refresh() {
    let net = random_net();
    let mut cache = RefreshCache::new(&net);
    for fen in [START_FEN, KIWIPETE, PROMOTIONS, EN_PASSANT] {
        check_updates(&net, &Position::from_fen(fen).unwrap(), &mut cache, 2);
    }
}

#[test]
fn eval_is_symmetric() {
    let pos = Position::from_fen(KIWIPETE).unwrap();
    let flipped = Position::from_fen(KIWIPETE_FLIPPED).unwrap();
    assert_eq!(eval(&NET, &pos), eval(&NET, &flipped));
}

#[test]
fn eval_changes_with_position() {
    let a = eval(&NET, &Position::default());
    let b = eval(&NET, &Position::from_fen(KIWIPETE).unwrap());
    assert_ne!(a, b);
}
