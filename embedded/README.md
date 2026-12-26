# Sunsnake on a microcontroller

This crate runs the engine on any chip with a serial port and a timer. It handles the UCI input, the time and the stack limit, so the code for a board only sets up the hardware. [`boards/nucleo-f411re`](../boards/nucleo-f411re) is a complete example.

## Adding a board

Copy `boards/nucleo-f411re` to a new folder in `boards` and change these files:

1. `memory.x`: the size of the flash and RAM.
2. `.cargo/config.toml`: the Rust target and the chip name for `probe-rs`.
3. `Cargo.toml`: the hardware library of the chip. Keep the `dsp` feature only on a Cortex-M4 or M7.
4. `src/main.rs`: the clock, serial port and timer.

The code in `main.rs` has to do three things:

- Call `receive` with every byte that arrives on the serial port.
- Call `tick` every millisecond.
- Call `run` with a `Board`: the serial output, the hash table, the end of the stack and a function that waits for an interrupt.

Then flash and start it with `cargo run --release` in that folder.

With a 16 KB hash table the engine needs 476 KB of flash and about 96 KB of RAM. Without the network that is 97 KB and 64 KB.
