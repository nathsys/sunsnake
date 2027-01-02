#[cfg(not(feature = "nnue"))]
use crate::eval;
#[cfg(feature = "nnue")]
use crate::nnue::{self, Accumulator, NET, RefreshCache};
#[cfg(feature = "nnue")]
use core::{
    cell::{Cell, UnsafeCell},
    mem::MaybeUninit,
};
use sunsnake_core::*;

/// Accumulators of both sides, computed from the parent when first needed, or nothing without NNUE.
#[cfg(feature = "nnue")]
pub struct Accs<'p> {
    parent: Option<(&'p Position, Move, &'p Accs<'p>)>,
    ready: Cell<bool>,
    vals: UnsafeCell<[MaybeUninit<Accumulator>; 2]>,
}
#[cfg(not(feature = "nnue"))]
pub struct Accs<'p>(core::marker::PhantomData<&'p ()>);

#[cfg(feature = "nnue")]
impl Accs<'_> {
    fn get(&self, cache: &mut RefreshCache) -> &[Accumulator; 2] {
        if let (false, Some((pos, m, accs))) = (self.ready.get(), self.parent) {
            let from = accs.get(cache);
            // SAFETY: nothing else refers to the values until they are ready, and Accs is never shared between threads.
            nnue::after_move(&NET, pos, m, from, cache, unsafe { &mut *self.vals.get() });
            self.ready.set(true);
        }
        // SAFETY: the values are written, by after_move or by root_accs, which is the only place without a parent.
        unsafe { &*(self.vals.get() as *const [Accumulator; 2]) }
    }
}

/// Returns the accumulators of the root position.
#[cfg(feature = "nnue")]
pub fn root_accs(pos: &Position) -> Accs<'static> {
    let vals = [0, 1].map(|p| MaybeUninit::new(Accumulator::refresh(&NET, pos, p)));
    Accs { parent: None, ready: Cell::new(true), vals: vals.into() }
}

/// Returns the accumulators of a child position.
#[cfg(feature = "nnue")]
#[inline(always)]
pub fn child_accs<'p>(parent: &'p Position, m: Move, accs: &'p Accs<'p>) -> Accs<'p> {
    Accs { parent: Some((parent, m, accs)), ready: Cell::new(false), vals: [const { MaybeUninit::uninit() }; 2].into() }
}

/// Returns the network evaluation for the side to move.
#[cfg(feature = "nnue")]
pub fn evaluate(pos: &Position, accs: &Accs, cache: &mut RefreshCache) -> i32 {
    let (us, accs) = (pos.player as usize, accs.get(cache));
    nnue::evaluate(&NET, &accs[us], &accs[us ^ 1], pos.occ.count_ones())
}

#[cfg(not(feature = "nnue"))]
pub struct RefreshCache;

#[cfg(not(feature = "nnue"))]
pub fn root_accs(_: &Position) -> Accs<'static> {
    Accs(core::marker::PhantomData)
}

#[cfg(not(feature = "nnue"))]
pub fn child_accs<'p>(_: &'p Position, _: Move, _: &'p Accs<'p>) -> Accs<'p> {
    Accs(core::marker::PhantomData)
}

/// Returns the handcrafted evaluation for the side to move.
#[cfg(not(feature = "nnue"))]
pub fn evaluate(pos: &Position, _: &Accs, _: &mut RefreshCache) -> i32 {
    eval::evaluate(pos)
}
