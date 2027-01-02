#![no_std]
#[cfg(feature = "nnue")]
mod buckets;
mod continuation;
mod correction;
#[cfg(feature = "dsp")]
mod dsp;
pub mod eval;
pub mod history;
pub mod ideas;
#[cfg(feature = "big-net")]
mod layers;
pub mod learned;
#[cfg(feature = "m0")]
mod m0;
#[cfg(feature = "nnue")]
pub mod nnue;
pub mod params;
pub mod picker;
pub mod pst;
pub mod search;
pub mod see;
pub mod tt;
pub mod uci;

pub trait Host: core::fmt::Write {
    /// Positions searched between two checks of the input and the time.
    const CHECK_INTERVAL: u64 = 2048;

    /// Next input line if one is waiting, without blocking.
    fn read_line(&mut self, buf: &mut [u8]) -> Option<usize>;
    /// Next input line, waiting for it, or None when the input is closed.
    fn wait_line(&mut self, buf: &mut [u8]) -> Option<usize>;
    fn now_ms(&self) -> u32;
    /// Whether the stack is almost full, so the search must not go deeper.
    fn stack_low(&self) -> bool {
        false
    }
    /// Runs helper(i) for each i in 1..threads on other threads while main runs on this one.
    fn parallel(&mut self, threads: usize, helper: &(dyn Fn(usize) + Sync), main: &mut dyn FnMut(&mut Self))
    where
        Self: Sized,
    {
        let _ = (threads, helper);
        main(self);
    }
}
