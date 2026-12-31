#![no_std]
#![no_main]

use core::{arch::asm, cell::RefCell, fmt, mem::MaybeUninit};
use cortex_m::interrupt::{Mutex, free};
use cortex_m::peripheral::{NVIC, syst::SystClkSource};
use cortex_m_rt::{entry, exception, interrupt};
use sunsnake_embedded::{Board, Slot, receive, run, tick};
use teensy4_bsp::usbd::{BusAdapter, EndpointMemory, EndpointState, Speed};
use teensy4_bsp::{Interrupt, board, interrupt};
use teensy4_panic as _;
use usb_device::{bus::UsbBusAllocator, prelude::*};
use usbd_serial::{SerialPort, USB_CLASS_CDC};

/// Hash table of 128 KB.
static TABLE: [Slot; 16384] = [const { Slot::new() }; 16384];

/// Static evals of 64 KB, in the slower part of the RAM.
#[unsafe(link_section = ".uninit.evals")]
static mut EVALS: MaybeUninit<[Slot; 8192]> = MaybeUninit::uninit();

/// Memory for USB packets.
static PACKETS: EndpointMemory<1024> = EndpointMemory::new();
static ENDPOINTS: EndpointState = EndpointState::max_endpoints();

unsafe extern "C" {
    /// Lowest address of the stack, set by the linker script.
    static __estack: u32;
}

struct Usb {
    device: UsbDevice<'static, BusAdapter>,
    serial: SerialPort<'static, BusAdapter>,
    ready: bool,
}

static USB: Mutex<RefCell<Option<Usb>>> = Mutex::new(RefCell::new(None));

#[interrupt]
fn USB_OTG1() {
    free(|cs| {
        let mut usb = USB.borrow(cs).borrow_mut();
        let Some(Usb { device, serial, ready }) = usb.as_mut() else { return };
        let active = device.poll(&mut [serial]);
        // The driver has to be told each time the PC has set up the device.
        let configured = device.state() == UsbDeviceState::Configured;
        if configured && !*ready {
            device.bus().configure();
        }
        *ready = configured;
        if active && configured {
            let mut buf = [0; 64];
            while let Ok(n) = serial.read(&mut buf) {
                buf[..n].iter().for_each(|&b| receive(b));
            }
            // Opening the port at 134 baud starts the loader, so that the button isn't needed.
            if serial.line_coding().data_rate() == 134 {
                start_loader();
            }
        }
    });
}

/// Hands the board to the loader chip, after the PC has had its answer.
fn start_loader() -> ! {
    cortex_m::asm::delay(board::ARM_FREQUENCY / 50);
    // SAFETY: the loader chip resets the processor at this instruction.
    unsafe { asm!("bkpt #251") };
    loop {
        cortex_m::asm::nop();
    }
}

#[exception]
fn SysTick() {
    tick();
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

#[entry]
fn main() -> ! {
    let board::Resources { pins, mut gpio2, usb, .. } = board::t40(board::instances());
    let mut cp = cortex_m::Peripherals::take().unwrap();

    // The light shows that the program runs.
    board::led(&mut gpio2, pins.p13).set();

    // The network is in the slower part of the RAM.
    cp.SCB.enable_icache();
    cp.SCB.enable_dcache(&mut cp.CPUID);

    let bus = BusAdapter::with_speed(usb, &PACKETS, &ENDPOINTS, Speed::LowFull);
    bus.set_interrupts(true);
    let bus = cortex_m::singleton!(: UsbBusAllocator<BusAdapter> = UsbBusAllocator::new(bus)).unwrap();

    // Flashing tools know a Teensy by these numbers.
    let id = UsbVidPid(0x16c0, 0x0483);
    let serial = SerialPort::new(bus);
    let device = UsbDeviceBuilder::new(bus, id).device_release(0x0279).device_class(USB_CLASS_CDC).build();

    free(|cs| USB.borrow(cs).replace(Some(Usb { device, serial, ready: false })));
    // SAFETY: the interrupt handler only uses the port behind the mutex.
    unsafe { NVIC::unmask(Interrupt::USB_OTG1) };

    // Millisecond tick.
    let mut syst = cp.SYST;
    syst.set_clock_source(SystClkSource::Core);
    syst.set_reload(board::ARM_FREQUENCY / 1000 - 1);
    syst.clear_current();
    syst.enable_interrupt();
    syst.enable_counter();

    // SAFETY: nothing else uses the table, and slots of zeros are empty.
    let evals = unsafe {
        let evals = &raw mut EVALS;
        evals.write_bytes(0, 1);
        (*evals).assume_init_ref()
    };

    run(Board {
        serial: Output,
        table: &TABLE,
        evals,
        stack_end: &raw const __estack as usize,
        sleep: cortex_m::asm::wfi,
    })
}
