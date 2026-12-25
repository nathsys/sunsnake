use sunsnake::tt::*;

const H1: u64 = 0x1234_5678_9abc_def0;

fn entry(mv: u16) -> Entry {
    Entry::new(mv, -1234, 7, LOWER)
}

fn table(n: usize) -> Vec<Slot> {
    (0..n).map(|_| Slot::default()).collect()
}

#[test]
fn probe_returns_stored_entry() {
    let buf = table(16);
    let tt = Tt::new(&buf);
    tt.store(H1, entry(123));
    assert_eq!(tt.probe(H1), Some(entry(123)));
}

#[test]
fn negative_scores_and_depths_survive_packing() {
    let buf = table(16);
    let tt = Tt::new(&buf);
    let e = Entry::new(0xffff, i16::MIN, -3, UPPER);
    tt.store(H1, e);
    assert_eq!(tt.probe(H1), Some(e));
}

#[test]
fn probe_misses_unknown_hash() {
    let buf = table(16);
    let tt = Tt::new(&buf);
    assert!(tt.probe(H1).is_none());
    tt.store(H1, entry(123));
    assert!(tt.probe(H1 ^ (1 << 56)).is_none());
}

#[test]
fn same_slot_different_key_replaces() {
    let buf = table(13);
    let tt = Tt::new(&buf);
    let h2 = H1 + ((buf.len() as u64) << 48);
    tt.store(H1, entry(1));
    tt.store(h2, entry(2));
    assert!(tt.probe(H1).is_none());
    assert_eq!(tt.probe(h2).map(|e| e.mv), Some(2));
}

#[test]
fn deeper_entry_of_this_search_is_kept() {
    let buf = table(13);
    let tt = Tt::new(&buf);
    let h2 = H1 + ((buf.len() as u64) << 48);
    tt.store(H1, Entry::new(1, 0, 9, EXACT));
    tt.store(h2, Entry::new(2, 0, 3, EXACT));
    assert_eq!(tt.probe(H1).map(|e| e.mv), Some(1));
    tt.new_search();
    tt.store(h2, Entry::new(2, 0, 3, EXACT));
    assert_eq!(tt.probe(h2).map(|e| e.mv), Some(2), "older entries should be replaced");
}

#[test]
fn different_slots_do_not_interfere() {
    let buf = table(16);
    let tt = Tt::new(&buf);
    tt.store(H1, entry(1));
    tt.store(H1 + 1, entry(2));
    assert_eq!(tt.probe(H1).map(|e| e.mv), Some(1));
    assert_eq!(tt.probe(H1 + 1).map(|e| e.mv), Some(2));
}

#[test]
fn hash_with_zero_upper_bits_misses_empty_slot() {
    let buf = table(16);
    let tt = Tt::new(&buf);
    assert!(tt.probe(5).is_none());
}

#[test]
fn empty_table_does_nothing() {
    let tt = Tt::default();
    tt.store(H1, entry(123));
    assert!(tt.probe(H1).is_none());
    tt.clear();
}

#[test]
fn clear_removes_entries() {
    let buf = table(16);
    let tt = Tt::new(&buf);
    tt.store(H1, entry(123));
    tt.clear();
    assert!(tt.probe(H1).is_none());
}

#[test]
fn slot_is_eight_bytes() {
    assert_eq!(core::mem::size_of::<Slot>(), 8);
}

/// Threads writing the same slots never leave a mix of two entries behind.
#[test]
fn shared_entries_are_never_torn() {
    let buf = table(64);
    let tt = Tt::new(&buf);
    std::thread::scope(|s| {
        for t in 1..=4u16 {
            let tt = &tt;
            s.spawn(move || {
                for i in 0..20_000u64 {
                    let h = H1 + (i % 64);
                    tt.store(h, Entry::new(t, t as i16 * 100, t as i8, EXACT));
                    if let Some(e) = tt.probe(h) {
                        assert_eq!((e.score, e.depth), (e.mv as i16 * 100, e.mv as i8), "torn entry {e:?}");
                    }
                }
            });
        }
    });
}

#[test]
fn stored_evals_are_found_by_hash() {
    let buf = table(1024);
    let tt = Tt::with_evals(&buf);
    assert_eq!(tt.probe_eval(H1), None);
    tt.store_eval(H1, -321);
    assert_eq!(tt.probe_eval(H1), Some(-321));
    assert_eq!(tt.probe_eval(H1 ^ (1 << 56)), None);
}

#[test]
fn evals_and_entries_do_not_overlap() {
    let buf = table(1024);
    let tt = Tt::with_evals(&buf);
    for h in 0..2048 {
        tt.store_eval(H1 + h, 7);
    }
    assert!((0..2048).all(|h| tt.probe(H1 + h).is_none()));
}

#[test]
fn table_without_evals_stores_none() {
    let buf = table(16);
    let tt = Tt::new(&buf);
    tt.store_eval(H1, 5);
    assert_eq!(tt.probe_eval(H1), None);
}
