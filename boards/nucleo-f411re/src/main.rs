#![no_std]
#![no_main]

use core::cell::RefCell;
use cortex_m::interrupt::Mutex;
use cortex_m::peripheral::syst::SystClkSource;
use cortex_m_rt::{entry, exception, heap_start};
use panic_halt as _;
use stm32f4xx_hal::{
    interrupt,
    pac::{self, USART2},
    prelude::*,
    rcc,
    serial::{Config, Rx},
};
use sunsnake_embedded::{Board, Slot, receive, run, tick};

const CLOCK_MHZ: u32 = 100;
const BAUD: u32 = 115_200;

/// Hash table of 16 KB.
static TABLE: [Slot; 2048] = [const { Slot::new() }; 2048];

/// Serial receiver, used by the interrupt.
static RX: Mutex<RefCell<Option<Rx<USART2>>>> = Mutex::new(RefCell::new(None));

#[exception]
fn SysTick() {
    tick();
}

#[interrupt]
fn USART2() {
    cortex_m::interrupt::free(|cs| {
        if let Some(Ok(byte)) = RX.borrow(cs).borrow_mut().as_mut().map(|rx| rx.read()) {
            receive(byte);
        }
    });
}

#[entry]
fn main() -> ! {
    let dp = pac::Peripherals::take().unwrap();
    let cp = cortex_m::Peripherals::take().unwrap();

    // The ST-LINK drives the HSE pin with 8 MHz.
    let clocks = rcc::Config::hse(8.MHz()).bypass_hse_oscillator().sysclk(CLOCK_MHZ.MHz());
    let mut rcc = dp.RCC.freeze(clocks);

    // The ST-LINK shows USART2 as a serial port on the PC.
    let gpioa = dp.GPIOA.split(&mut rcc);
    let config = Config::default().baudrate(BAUD.bps());
    let (tx, mut rx) = dp.USART2.serial((gpioa.pa2, gpioa.pa3), config, &mut rcc).unwrap().split();
    rx.listen();
    cortex_m::interrupt::free(|cs| RX.borrow(cs).replace(Some(rx)));
    // SAFETY: the interrupt handler only uses the receiver behind the mutex.
    unsafe { pac::NVIC::unmask(pac::Interrupt::USART2) };

    // Millisecond tick.
    let mut syst = cp.SYST;
    syst.set_clock_source(SystClkSource::Core);
    syst.set_reload(CLOCK_MHZ * 1000 - 1);
    syst.clear_current();
    syst.enable_interrupt();
    syst.enable_counter();

    run(Board { serial: tx, table: &TABLE, evals: &[], stack_end: heap_start() as usize, sleep: cortex_m::asm::wfi })
}
