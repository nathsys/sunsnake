#![no_std]
#![no_main]

use core::{cell::RefCell, fmt};
use cortex_m::interrupt::{Mutex, free};
use cortex_m::peripheral::syst::SystClkSource;
use cortex_m_rt::{exception, heap_start};
use hal::pac::{self, interrupt, vreg_and_chip_reset::vreg::VSEL_A};
use hal::pll::{PLLConfig, common_configs::PLL_USB_48MHZ, setup_pll_blocking};
use hal::{dma::DMAExt, fugit::RateExtU32, usb::UsbBus};
use panic_halt as _;
use rp2040_hal as hal;
use sunsnake_embedded::{Board, Slot, receive, run, tick};
use usb_device::{class_prelude::UsbBusAllocator, prelude::*};
use usbd_serial::{SerialPort, USB_CLASS_CDC};

#[used]
#[unsafe(link_section = ".boot2")]
static BOOT2: [u8; 256] = rp2040_boot2::BOOT_LOADER_W25Q080;

const CRYSTAL_FREQ: u32 = 12_000_000;

const CLOCK_MHZ: u32 = 200;

/// Bit of the LED, which is on pin 25.
const LED: u32 = 1 << 25;

const BLINK_MS: u32 = 100;

/// Hash table of 64 KB.
static TABLE: [Slot; 8192] = [const { Slot::new() }; 8192];

struct Usb {
    device: UsbDevice<'static, UsbBus>,
    serial: SerialPort<'static, UsbBus>,
}

static USB: Mutex<RefCell<Option<Usb>>> = Mutex::new(RefCell::new(None));

#[interrupt]
fn USBCTRL_IRQ() {
    free(|cs| {
        let mut usb = USB.borrow(cs).borrow_mut();
        let Some(Usb { device, serial }) = usb.as_mut() else { return };
        if device.poll(&mut [serial]) {
            let mut buf = [0; 64];
            if let Ok(n) = serial.read(&mut buf) {
                buf[..n].iter().for_each(|&b| receive(b));
            }
            // Closing the port at 1200 baud starts the loader, so that the button isn't needed.
            if serial.line_coding().data_rate() == 1200 && !serial.dtr() {
                hal::rom_data::reset_to_usb_boot(0, 0);
            }
        }
    });
}

#[exception]
fn SysTick() {
    static mut MS: u32 = 0;
    tick();
    *MS += 1;
    if MS.is_multiple_of(BLINK_MS) {
        // SAFETY: writing this register changes only the LED.
        unsafe { (*pac::SIO::PTR).gpio_out_xor().write(|w| w.bits(LED)) };
    }
}

/// Waits for an interrupt with the LED off, so that it only blinks while the engine is thinking.
fn sleep() {
    // SAFETY: writing this register changes only the LED.
    unsafe { (*pac::SIO::PTR).gpio_out_clr().write(|w| w.bits(LED)) };
    cortex_m::asm::wfi();
}

/// Sends text to the PC.
struct Output;

impl fmt::Write for Output {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        let mut left = s.as_bytes();
        while !left.is_empty() {
            let sent = free(|cs| {
                let mut usb = USB.borrow(cs).borrow_mut();
                let serial = &mut usb.as_mut()?.serial;
                // Without a program listening on the PC the text is dropped.
                if !serial.dtr() {
                    return None;
                }
                let n = serial.write(left).unwrap_or(0);
                let _ = serial.flush();
                Some(n)
            });
            let Some(n) = sent else { break };
            left = &left[n..];
        }
        Ok(())
    }
}

/// Copies the search code to RAM, because the flash is slow.
fn copy_code() {
    unsafe extern "C" {
        static mut __code_start: u32;
        static mut __code_end: u32;
        static __code_flash: u32;
    }
    // SAFETY: the linker script reserves this RAM for the code, and none of it has run yet.
    unsafe {
        let words = (&raw const __code_end).offset_from_unsigned(&raw const __code_start);
        (&raw mut __code_start).copy_from_nonoverlapping(&raw const __code_flash, words);
    }
}

/// Copies words from flash in one transfer, which is three times as fast as reading them one by one.
#[inline(never)]
#[unsafe(no_mangle)]
#[unsafe(link_section = ".data.copy_flash")]
unsafe extern "C" fn copy_flash(from: *const u32, to: *mut u32, words: usize) {
    // SAFETY: nothing else uses this DMA channel, and all code that runs before the flash is back is in RAM.
    free(|_| unsafe {
        let ssi = &*pac::XIP_SSI::PTR;
        let dma = (*pac::DMA::PTR).ch(0);
        ssi.ssienr().write(|w| w.ssi_en().clear_bit());
        ssi.ctrlr1().write(|w| w.ndf().bits(words as u16 - 1));
        ssi.dmacr().write(|w| w.tdmae().set_bit().rdmae().set_bit());
        ssi.ssienr().write(|w| w.ssi_en().set_bit());
        dma.ch_read_addr().write(|w| w.bits(ssi.dr0().as_ptr() as u32));
        dma.ch_write_addr().write(|w| w.bits(to as u32));
        dma.ch_trans_count().write(|w| w.bits(words as u32));
        dma.ch_ctrl_trig().write(|w| {
            w.data_size().size_word().incr_write().set_bit().bswap().set_bit();
            w.treq_sel().xip_ssirx().irq_quiet().set_bit().en().set_bit()
        });
        // Address in flash, and the mode bits that the boot loader uses for every read.
        ssi.dr0().write(|w| w.bits((from as u32) << 8 | 0xa0));
        while dma.ch_ctrl_trig().read().busy().bit_is_set() {}
        ssi.ssienr().write(|w| w.ssi_en().clear_bit());
        ssi.ctrlr1().reset();
        ssi.dmacr().reset();
        ssi.ssienr().write(|w| w.ssi_en().set_bit());
    });
}

#[hal::entry]
fn main() -> ! {
    copy_code();
    let mut dp = hal::pac::Peripherals::take().unwrap();
    dp.DMA.split(&mut dp.RESETS);

    // 200 MHz needs a slightly higher voltage.
    hal::vreg::set_voltage(&mut dp.VREG_AND_CHIP_RESET, VSEL_A::VOLTAGE1_15);
    let xosc = hal::xosc::setup_xosc_blocking(dp.XOSC, CRYSTAL_FREQ.Hz()).unwrap();
    let mut clocks = hal::clocks::ClocksManager::new(dp.CLOCKS);
    let config = PLLConfig { vco_freq: (6 * CLOCK_MHZ).MHz(), refdiv: 1, post_div1: 6, post_div2: 1 };
    let sys = setup_pll_blocking(dp.PLL_SYS, CRYSTAL_FREQ.Hz(), config, &mut clocks, &mut dp.RESETS).unwrap();
    let usb = setup_pll_blocking(dp.PLL_USB, CRYSTAL_FREQ.Hz(), PLL_USB_48MHZ, &mut clocks, &mut dp.RESETS).unwrap();
    clocks.init_default(&xosc, &sys, &usb).unwrap();

    let sio = hal::Sio::new(dp.SIO);
    let pins = hal::gpio::Pins::new(dp.IO_BANK0, dp.PADS_BANK0, sio.gpio_bank0, &mut dp.RESETS);
    let _led = pins.gpio25.into_push_pull_output();

    let bus = hal::usb::UsbBus::new(dp.USBCTRL_REGS, dp.USBCTRL_DPRAM, clocks.usb_clock, true, &mut dp.RESETS);
    let bus = cortex_m::singleton!(: UsbBusAllocator<UsbBus> = UsbBusAllocator::new(bus)).unwrap();

    let serial = SerialPort::new(bus);
    let device = UsbDeviceBuilder::new(bus, UsbVidPid(0x16c0, 0x27dd)).device_class(USB_CLASS_CDC).build();

    free(|cs| USB.borrow(cs).replace(Some(Usb { device, serial })));
    // SAFETY: the interrupt handler only uses the port behind the mutex.
    unsafe { pac::NVIC::unmask(pac::Interrupt::USBCTRL_IRQ) };

    // Millisecond tick.
    let mut syst = pac::CorePeripherals::take().unwrap().SYST;
    syst.set_clock_source(SystClkSource::Core);
    syst.set_reload(CLOCK_MHZ * 1000 - 1);
    syst.clear_current();
    syst.enable_interrupt();
    syst.enable_counter();

    run(Board { serial: Output, table: &TABLE, stack_end: heap_start() as usize, sleep })
}
