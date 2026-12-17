use sunsnake::tt::*;

const H1: u64 = 0x1234_5678_9abc_def0;

fn entry(mv: u16) -> Entry {
    Entry::new(mv, -1234, 7, LOWER)
}

/// Fields of an entry, for comparing.
fn fields(e: Entry) -> (u16, i16, i8, u8) {
    (e.mv, e.score, e.depth, e.bound)
}

#[test]
fn probe_returns_stored_entry() {
    let mut buf = [Entry::default(); 16];
    let mut tt = Tt::new(&mut buf);
    tt.store(H1, entry(123));
    assert_eq!(tt.probe(H1).map(fields), Some(fields(entry(123))));
}

#[test]
fn probe_misses_unknown_hash() {
    let mut buf = [Entry::default(); 16];
    let mut tt = Tt::new(&mut buf);
    assert!(tt.probe(H1).is_none());
    tt.store(H1, entry(123));
    assert!(tt.probe(H1 ^ (1 << 40)).is_none());
}

#[test]
fn same_slot_different_key_replaces() {
    let mut buf = [Entry::default(); 13];
    let len = buf.len() as u64;
    let mut tt = Tt::new(&mut buf);
    let h2 = H1 + (len << 32);
    tt.store(H1, entry(1));
    tt.store(h2, entry(2));
    assert!(tt.probe(H1).is_none());
    assert_eq!(tt.probe(h2).map(|e| e.mv), Some(2));
}

#[test]
fn different_slots_do_not_interfere() {
    let mut buf = [Entry::default(); 16];
    let mut tt = Tt::new(&mut buf);
    tt.store(H1, entry(1));
    tt.store(H1 + 1, entry(2));
    assert_eq!(tt.probe(H1).map(|e| e.mv), Some(1));
    assert_eq!(tt.probe(H1 + 1).map(|e| e.mv), Some(2));
}

#[test]
fn hash_with_zero_upper_bits_misses_empty_slot() {
    let mut buf = [Entry::default(); 16];
    let tt = Tt::new(&mut buf);
    assert!(tt.probe(5).is_none());
}

#[test]
fn empty_table_does_nothing() {
    let mut tt = Tt::default();
    tt.store(H1, entry(123));
    assert!(tt.probe(H1).is_none());
    tt.clear();
}

#[test]
fn clear_removes_entries() {
    let mut buf = [Entry::default(); 16];
    let mut tt = Tt::new(&mut buf);
    tt.store(H1, entry(123));
    tt.clear();
    assert!(tt.probe(H1).is_none());
}

#[test]
fn entry_is_twelve_bytes() {
    assert_eq!(core::mem::size_of::<Entry>(), 12);
}
