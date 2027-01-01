# Sunsnake on microcontrollers

[Back to the README](../README.md)

The desktop and the microcontrollers run almost the same search, with a different network:

<div align="center">

|                                          | Desktop                   | NUCLEO-F411RE      | Raspberry Pi Pico   | Teensy 4.0         |
| ---------------------------------------- | ------------------------- | ------------------ | ------------------- | ------------------ |
| Processor                                | Ryzen 9 7900X, one thread | Cortex-M4, 100 MHz | Cortex-M0+, 200 MHz | Cortex-M7, 600 MHz |
| Hash table                               | 256 MB                    | 16 KB              | 64 KB               | 128 KB             |
| Network                                  | 3.1 MB                    | 393 KB             | 393 KB              | 393 KB             |
| Positions per second                     | 2.9 million               | 9,900              | 10,500              | 115,000            |
| Depth after 5 seconds, starting position | 25                        | 10                 | 10                  | 19                 |

</div>

## The boards

<p align="center">
  <img alt="The Nucleo on a wooden chess board" src="nucleo.jpg" width="270">
  <img alt="A Raspberry Pi Pico next to a pen, in front of a screen with the output of its search" src="pico.jpg" width="270">
  <img alt="A Teensy 4.0 between a twenty-sided die and a wooden knight, with its light on" src="teensy.jpg" width="270"><br>
  <em>The NUCLEO-F411RE, the Raspberry Pi Pico and the Teensy 4.0</em>
</p>

The example board is the NUCLEO-F411RE from ST. It has 512 KB of flash, and the engine fills 489 KB of it. Most of that is the network. The hash table gets 16 KB of RAM, and most of the rest is stack for the search.

It speaks UCI over the USB cable, so a chess program on the PC can use the board like any other engine.

The search keeps an eye on the stack and stops going deeper when it is almost full.

The board also played 20 games at 3+2 against Stockfish limited to 2600 Elo. It won 17, drew 2 and lost 1. Its rating is about 2900 on Stockfish's scale, which is not the same as a Lichess rating. This is an estimate from 300 games at 3+2 against Stockfish limited to 2800 Elo, played on a PC that was held to the speed and the memory of the board.

### Raspberry Pi Pico

The Pico has a simpler processor, but twice as much RAM. Its rating is also about 2900 on Stockfish's scale. This comes from 379 games played in the same way, against Stockfish limited to 2800 and 3000 Elo.

The flash is what makes it slow. The first version looked at only 500 positions per second, because the processor was waiting for code and weights most of the time. Four changes made it 20 times faster:

- The flash is read over four wires instead of one.
- The code that runs for every position is copied to RAM at the start.
- The 128 rows of weights that were used last stay in RAM. A search moves the same pieces between the same squares all the time, so about nine out of ten rows are already there. The others are read from flash in one transfer.
- The processor runs at 200 MHz instead of 125.

### Teensy 4.0

The Teensy is by far the fastest of the three. Its Cortex-M7 runs at 600 MHz, and the code, the hash table and the stack all fit in its fastest RAM. Its rating is about 3100 on Stockfish's scale, from 300 games played in the same way, against Stockfish limited to 3000 and 3190 Elo.

The network is in a slower part of the RAM. A second table there remembers the scores of 8,192 positions, so the network doesn't have to look at those again.

### Assembly

After every move, the engine adds one row of 256 weights to its values and subtracts one or two others. The Cortex-M4 can add two 16-bit numbers in one instruction, but the compiler doesn't use that by itself. So these loops are written in assembly. This is the part that adds eight weights:

```asm
ldmia  r1!, {r4-r7}    @ load eight values
ldmia  r2!, {r8-r11}   @ load eight weights
sadd16 r4, r4, r8      @ two additions at once
sadd16 r5, r5, r9
sadd16 r6, r6, r10
sadd16 r7, r7, r11
```

This made the engine 1.9 times faster. The code is in [`engine/src/dsp.rs`](../engine/src/dsp.rs) and depends only on the type of processor, not on the chip. Any board with a Cortex-M4 or M7 can turn it on with the `dsp` feature, and other boards use the same loops in Rust.

The Cortex-M7 in the Teensy can also run two instructions at the same time, but not every pair. It can load a value during a multiplication, for example, but it can't do two multiplications at once. The assembly is written in an order that has as many good pairs as possible, which more than halved the time it takes to add up the output of the network. Together with the table of scores, this made the Teensy 1.4 times faster.

The Cortex-M0+ in the Pico doesn't have the instruction for two additions. There, two weights are stored as one 32-bit number in such a way that a normal addition adds both. That code is in [`engine/src/m0.rs`](../engine/src/m0.rs).

## Using another microcontroller

The [embedded](../embedded) crate has everything that is the same on every chip. The code for the Nucleo is 68 lines, and yours will look a lot like it. The Pico needs 167 and the Teensy 151, because they also do the USB connection. The engine compiles for the Cortex-M3 too, but it hasn't run on one yet.

This is roughly what a chip needs:

<div align="center">

|                                 | With the network | Without it |
| ------------------------------- | ---------------- | ---------- |
| Flash                           | 489 KB           | 97 KB      |
| RAM, with a hash table of 16 KB | 96 KB            | 64 KB      |

</div>

The flash sizes are from the Nucleo, and the RAM was tested in an emulator. With less RAM the engine still runs, but it has to stop most lines early. Leaving out the network makes it a lot weaker. To do that, put `default-features = false` in the place of the `dsp` feature in `Cargo.toml`.

To add a board, copy `boards/nucleo-f411re` to a new folder in `boards` and change the four files below. For a chip with a Cortex-M0+ or slow flash, `boards/pico` is the better start.

1. `memory.x` has the size of the flash and the RAM.
2. `.cargo/config.toml` has the Rust target and the name of the chip for [probe-rs](https://probe.rs).
3. `Cargo.toml` has the hardware library for the chip. Keep the `dsp` feature for a Cortex-M4 or M7, which turns on the assembly. A Cortex-M0+ can use `m0` instead, which needs 64 KB more RAM and a function that copies from flash. Leave both out for anything else.
4. `src/main.rs` sets up the hardware and starts the engine.

This is what `main.rs` comes down to. `setup` and `read_byte` are the parts you write for your chip:

```rust
/// Hash table of 16 KB.
static TABLE: [Slot; 2048] = [const { Slot::new() }; 2048];

#[interrupt]
fn USART2() {
    receive(read_byte());
}

#[exception]
fn SysTick() {
    tick();
}

#[entry]
fn main() -> ! {
    let serial = setup();
    run(Board { serial, table: &TABLE, evals: &[], stack_end: heap_start() as usize, sleep: cortex_m::asm::wfi })
}
```

- `receive` takes every byte that comes in over the serial port.
- `tick` has to be called every millisecond. The engine uses it as its clock.
- `run` plays until the power goes off. It writes its answers to `serial`, which can be anything that implements `core::fmt::Write`.
- `evals` is an optional second table that remembers the scores of the network. It only helps when you have RAM to spare.
- `stack_end` is the lowest address the stack may reach, and `sleep` waits for the next interrupt.

`cargo run --release` in the new folder puts it on the board. Send `uci` over the serial port, and it should answer with `uciok`.

The engine doesn't care where the commands come from. A chess computer with buttons or a sensor board can pass its moves to `receive` as UCI text and get the answer through `serial`. `run` never returns, so that code has to run in an interrupt.
