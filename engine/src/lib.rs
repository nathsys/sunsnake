#![no_std]
pub mod eval;
pub mod history;
pub mod pst;
pub mod search;
pub mod tt;
pub mod uci;

pub trait Host: core::fmt::Write {
    fn read_line(&mut self, buf: &mut [u8]) -> Option<usize>;
    fn now_ms(&self) -> u32;
}
