<div align="center">

# Sunsnake: a chess engine for microcontrollers and PC

**Written in Rust, with a neural network that was trained entirely on its own games**

This repository has the engine and the firmware for a collection of microcontrollers:<br>
the [Raspberry Pi Pico](boards/pico), the [Teensy 4.0](boards/teensy40) and the [NUCLEO-F411RE](boards/nucleo-f411re), with [a guide](#using-another-microcontroller) for adding your own

[![Play in your browser](https://img.shields.io/badge/Play_in-your_browser-257de0?style=for-the-badge)](https://nathsys.dev/sunsnake/)

[![Checks](https://img.shields.io/github/actions/workflow/status/nathsys/sunsnake/ci.yml?branch=main&event=push&style=for-the-badge&label=checks)](https://github.com/nathsys/sunsnake/actions)
[![Release](https://img.shields.io/github/v/release/nathsys/sunsnake?style=for-the-badge&label=release&color=257de0)](https://github.com/nathsys/sunsnake/releases/latest)
[![License](https://img.shields.io/github/license/nathsys/sunsnake?style=for-the-badge&color=257de0)](LICENSE)

**On a PC (Intel i5-6500T)**

[![Play on lichess](https://img.shields.io/badge/Play_on-lichess-257de0?style=for-the-badge&logo=lichess&logoColor=white)](https://lichess.org/@/sunsnake-engine)
[![Blitz rating](https://img.shields.io/badge/dynamic/json?url=https%3A%2F%2Fnathsys.dev%2Fsunsnake%2Fratings.json&query=%24.engine&style=for-the-badge&label=blitz%20rating&color=257de0)](https://lichess.org/@/sunsnake-engine/perf/blitz)

**On a Raspberry Pi Pico**

[![Play the Pico on lichess](https://img.shields.io/badge/Play_on-lichess-c51a4a?style=for-the-badge&logo=raspberrypi&logoColor=white)](https://lichess.org/@/sunsnake-pico)
[![Blitz rating of the Pico](https://img.shields.io/badge/dynamic/json?url=https%3A%2F%2Fnathsys.dev%2Fsunsnake%2Fratings.json&query=%24.pico&style=for-the-badge&label=blitz%20rating&color=c51a4a)](https://lichess.org/@/sunsnake-pico/perf/blitz)

**On a Teensy 4.0**

[![Play the Teensy on lichess](https://img.shields.io/badge/Play_on-lichess-2e8b57?style=for-the-badge)](https://lichess.org/@/sunsnake-teensy)
[![Blitz rating of the Teensy](https://img.shields.io/badge/dynamic/json?url=https%3A%2F%2Fnathsys.dev%2Fsunsnake%2Fratings.json&query=%24.teensy&style=for-the-badge&label=blitz%20rating&color=2e8b57)](https://lichess.org/@/sunsnake-teensy/perf/blitz)

[Strength](#how-strong-is-it) | [On a microcontroller](#on-a-microcontroller) | [Add your own board](#using-another-microcontroller) | [How it works](#how-it-works) | [Results](#results) | [Download](#download) | [Building](#building) | [Features](#features)

</div>

<p align="center">
  <img alt="A Raspberry Pi Pico next to a pen, in front of a screen where the output of its search scrolls by" src="docs/pico.webp" width="380"><br>
  <em>A Raspberry Pi Pico thinking during a game against Stockfish</em>
</p>

Sunsnake judges positions with a neural network that was trained only on its own data: games the engine played against itself, with its own scores.

On a PC Sunsnake works in any chess program that supports UCI. You can also [play against it in your browser](https://nathsys.dev/sunsnake/) or challenge it on Lichess, with the buttons at the top. A Raspberry Pi Pico and a Teensy 4.0 play there too, from their own accounts.

For embedded devices it is a framework that you can build your own chess computer on. The search, the network, the UCI commands and the time control are all there and don't depend on a chip. You only write the code for the clock, the serial port and a timer. The firmware for each board is a small project in [`boards`](boards), which you can use as an example for your own.

The engine doesn't use the standard library, never allocates memory and has no dependencies.

## How strong is it?

Ratings of the Lichess bot on 28 December 2026. It runs on an Intel i5-6500T with four cores.

<div align="center">

|        | Rating | Games |
| ------ | ------ | ----- |
| Blitz  | 2771   | 937   |
| Rapid  | 2676   | 78    |
| Bullet | 2478   | 214   |

</div>

The highest rated bot it has beaten is [Disrespect_Fish](https://lichess.org/9z5zcBLM), rated 3026 in bullet, which had lost only 13 of its 5,438 games. It made one mistake on move 17, and Sunsnake turned that into checkmate on move 54.

The nicest win so far is [this game](https://lichess.org/1ty2dJFv) against a bot rated 2738. Sunsnake, with the white pieces, gives up so much that it is more than a rook behind by move 24. But the black king never gets to safety, and on move 48 it is checkmate.

<p align="center">
  <img alt="Replay of the game, which ends in checkmate" src="docs/replay.gif" width="360"><br>
  <em>Sunsnake plays white and wins on move 48</em>
</p>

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

## On a microcontroller

<p align="center">
  <img alt="The Nucleo on a wooden chess board" src="docs/nucleo.jpg" width="270">
  <img alt="A Raspberry Pi Pico next to a pen, in front of a screen with the output of its search" src="docs/pico.jpg" width="270">
  <img alt="A Teensy 4.0 between a twenty-sided die and a wooden knight, with its light on" src="docs/teensy.jpg" width="270"><br>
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

This made the engine 1.9 times faster. The code is in [`engine/src/dsp.rs`](engine/src/dsp.rs) and depends only on the type of processor, not on the chip. Any board with a Cortex-M4 or M7 can turn it on with the `dsp` feature, and other boards use the same loops in Rust.

The Cortex-M7 in the Teensy can also run two instructions at the same time, but not every pair. It can load a value during a multiplication, for example, but it can't do two multiplications at once. The assembly is written in an order that has as many good pairs as possible, which more than halved the time it takes to add up the output of the network. Together with the table of scores, this made the Teensy 1.4 times faster.

The Cortex-M0+ in the Pico doesn't have the instruction for two additions. There, two weights are stored as one 32-bit number in such a way that a normal addition adds both. That code is in [`engine/src/m0.rs`](engine/src/m0.rs).

## Using another microcontroller

The [embedded](embedded) crate has everything that is the same on every chip. The code for the Nucleo is 68 lines, and yours will look a lot like it. The Pico needs 167 and the Teensy 151, because they also do the USB connection. The engine compiles for the Cortex-M3 too, but it hasn't run on one yet.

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

## How it works

### Search

The engine looks one move ahead, then two, then three, until its time runs out. Each round starts with the best move of the round before, which makes it much easier to skip bad moves.

Most of the search code is there to avoid work. Moves that are unlikely to be good get a shallower search, and only get a full one if they turn out better than expected. Near the end of a line, quiet moves that are unlikely to change the result are skipped completely.

How long it thinks depends on the position. If the best move keeps changing or the score drops it takes more time, and if the choice is clear it moves early.

The engine also remembers which moves worked well earlier in the game, so it doesn't have to find that out again on every move.

### Network

<p align="center">
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/network-dark.svg">
  <img alt="The desktop network, from position to score" src="docs/network-light.svg">
</picture>
</p>

The picture shows the desktop network after 1. e4 e5 2. Nf3 Nc6, from left to right:

1. The network looks at the position twice, once for each side.
2. Each side has 768 inputs, one for every kind of piece on every square. An input is 1 if that piece is there and 0 if not.
3. The first layer turns the inputs into 512 values per side. During training, the network found out by itself what they should stand for.
4. Two small layers compare the values of both sides.
5. The result is a score in pawns, for the player who is to move.

Nearly all of the weights are in step 3, and calculating it again for every position would be slow. But a move changes only two to four inputs. The engine keeps the 512 values of the last position and only adds and subtracts what changed.

A few things are not in the picture. Step 3 has four sets of weights, and the position of your own king decides which one is used, because a knight on f5 means something different when the king is still at home than when it is in the middle of the board. Step 4 has eight sets, from endgames with a few pieces to full boards. Before step 4 the 512 values are also multiplied in pairs. Most of the results are zero, and the engine skips those.

The network for microcontrollers is simpler. It has 256 values per side and one set of weights in step 3, and goes straight from there to the score with one of eight sets. Both networks mirror the board when your own king is on the right half, so they only have to learn every pattern once.

### Training

<p align="center">
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/training-dark.svg">
  <img alt="The training loop" src="docs/training-light.svg">
</picture>
</p>

The engine plays against itself and saves the positions with its own score and the result of the game. The games start from random openings or from positions in its own games on Lichess. The network learns to predict a mix of the two. A better network plays better games, and those are the training data for the next one.

Both networks were trained on 1.5 billion positions, with [bullet](https://github.com/jw1912/bullet).

## Results

Changes that affect how it plays only go in after winning a match against the current version. The matches are sequential tests (SPRT), which stop as soon as the result is clear. That took between 166 and 6,048 games for the changes below.

<p align="center">
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/gains-dark.svg">
  <img alt="Elo gained by each change against the version before it" src="docs/gains-light.svg">
</picture>
</p>

Each bar is the gain over the version before it, in order, with the 95% error. These are games against itself, which exaggerate differences, so the numbers don't add up to a rating.

Plenty of ideas didn't make it:

| Idea                                          | Elo&nbsp;gained      | What happened                                                                                         |
| --------------------------------------------- | -------------------- | ----------------------------------------------------------------------------------------------------- |
| 1024 neurons instead of 512                   | -38&nbsp;+/-&nbsp;30 | Judges positions better, but is a quarter slower                                                      |
| A second network that orders the moves        | -38&nbsp;+/-&nbsp;27 | Gained 29 when both sides searched the same number of positions, but lost with a clock                |
| Training on data from Leela Chess Zero        | -2&nbsp;+/-&nbsp;9   | No better than training longer on its own games                                                       |
| Showing the network which pieces are attacked | +7&nbsp;+/-&nbsp;12  | Measured with the same number of positions, where it needed at least 15 to make up for the lost speed |
| Correcting the score by pawn structure        | -28&nbsp;+/-&nbsp;16 | Won its first match, then lost when combined with another change                                      |

## Download

The [latest release](https://github.com/nathsys/sunsnake/releases/latest) has ready-made files:

- **Windows, Linux and macOS:** add the file as a UCI engine in your chess program. On Linux and macOS, make it executable first with `chmod +x`. Windows and Linux need a processor with AVX2, which most have had since about 2015. The macOS file is for Apple chips.
- **Raspberry Pi Pico:** hold the BOOTSEL button while you connect the board, and copy the `.uf2` file to the drive that appears.
- **Teensy 4.0:** open the `.hex` file in the [Teensy Loader](https://www.pjrc.com/teensy/loader.html) and press the button on the board.
- **NUCLEO-F411RE:** copy the `.bin` file to the drive of the board.

The boards then speak UCI over their serial port.

## Building

```bash
cargo build --release                         # desktop engine
cargo build --release -p sunsnake             # engine library with the network for microcontrollers
cargo build --release --no-default-features   # evaluation without a network
```

The desktop engine ends up in `target/release/sunsnake` and works in any chess program that supports UCI. It has two options, `Hash` in MB and `Threads`.

To run it on a board, connect it and use `cargo run --release` in its folder. The Nucleo needs [probe-rs](https://probe.rs) for this, the Pico needs [picotool](https://github.com/raspberrypi/picotool) and the Teensy needs [TyTools](https://github.com/Koromix/tytools). Hold the BOOTSEL button while you connect the Pico for the first time.

The [browser version](https://nathsys.dev/sunsnake/) is the same engine as WebAssembly, with the network for microcontrollers. To run it yourself you need the Rust target `wasm32-unknown-unknown` and any web server:

```bash
cd web
cargo build --release
cp target/wasm32-unknown-unknown/release/sunsnake_web.wasm sunsnake.wasm
python3 -m http.server
```

`sunsnake datagen <threads> <games per thread> <output dir>` generates training data.

<div align="center">

| Folder     | Contents                                                |
| ---------- | ------------------------------------------------------- |
| `core`     | Board, move generation and hashing                      |
| `engine`   | Search, evaluation, networks and UCI                    |
| `desktop`  | Program for the PC, with threads and data generation    |
| `embedded` | Everything a microcontroller needs, except the hardware |
| `boards`   | One small project per board                             |
| `web`      | The page to play against it in the browser              |

</div>

## Features

<details>
<summary>Everything the engine does, in chess programming terms</summary>

Search:

- Negamax alpha-beta with iterative deepening, principal variation search and aspiration windows
- Quiescence search over the best three captures
- Transposition table with depth-preferred replacement, also used for static evals on the desktop and the Teensy
- Null-move pruning, reverse futility pruning and razoring
- Late move pruning, and futility and SEE pruning by the depth a move would be reduced to, stricter when the eval is not improving
- Late move reductions, adjusted by history, checks and expected node type
- Internal iterative reduction, singular extension up to three depths, and multi-cut
- Depth adjusted by how the eval changed after a reduced move, and by how far a move beat expectations
- Repetitions seen one move early on the desktop
- Lazy SMP with a lock-free hash table
- Pondering

Move ordering:

- Hash move, captures by victim, history and SEE, then quiet moves by history
- History split by whether a move leaves or enters an attacked square
- Continuation history over the last two moves on the desktop
- Histories are kept between the moves of a game
- Moves are generated and scored in stages, only when they are needed

Evaluation:

- Desktop network: (768x4 -> 512)x2 -> (16 -> 32 -> 1)x8, with mirrored king buckets
- Microcontroller network: (768 -> 256)x2 -> 1x8, with mirrored inputs
- Correction by the minor pieces on the board and by the pieces of each side, learned during the game, on the desktop
- Optional evaluation without a network: PeSTO piece-square tables with tuned terms for pawns, mobility, rooks and king safety

</details>

## Credits

The networks are trained with [bullet](https://github.com/jw1912/bullet) by Jamie Whiting, and the code that runs them follows the layout of its examples.

Several ideas in the search were inspired by [Stockfish](https://github.com/official-stockfish/Stockfish). The code is our own, and every idea had to win its place in matches.

The piece-square tables in `engine/src/pst.rs` are from PeSTO by Ronald Friederich, as published on the [Chess Programming Wiki](https://www.chessprogramming.org/PeSTO%27s_Evaluation_Function).

The chess pieces in the browser version and the network picture are from [chess-art](https://github.com/maurimo/chess-art) by Maurizio Monge.

The replay is made from the animation that Lichess exports for every game.

Sunsnake is designed and supervised by a human. AI was used to accelerate experimentation and to help develop parts of the code.

## License

MIT, see [LICENSE](LICENSE).
