<div align="center">

# Sunsnake: a chess engine for microcontrollers and PC

**Written in Rust, with a neural network that was trained entirely on its own games**

[![Checks](https://img.shields.io/github/actions/workflow/status/nathsys/sunsnake/ci.yml?branch=main&event=push&style=for-the-badge&label=checks)](https://github.com/nathsys/sunsnake/actions)
[![Release](https://img.shields.io/github/v/release/nathsys/sunsnake?style=for-the-badge&label=release&color=257de0)](https://github.com/nathsys/sunsnake/releases/latest)
[![License](https://img.shields.io/github/license/nathsys/sunsnake?style=for-the-badge&color=257de0)](LICENSE)

## Play against it

| In your browser | PC | Raspberry Pi Pico | Teensy 4.0 |
| :---: | :---: | :---: | :---: |
| Your own processor | Intel i5-6500T | Cortex-M0+, 200 MHz | Cortex-M7, 600 MHz |
| [![Play in your browser](https://img.shields.io/badge/Play-now-257de0?style=for-the-badge)](https://nathsys.dev/sunsnake/) | [![Play on lichess](https://img.shields.io/badge/Play_on-lichess-257de0?style=for-the-badge&logo=lichess&logoColor=white)](https://lichess.org/@/sunsnake-engine) | [![Play the Pico on lichess](https://img.shields.io/badge/Play_on-lichess-c51a4a?style=for-the-badge&logo=raspberrypi&logoColor=white)](https://lichess.org/@/sunsnake-pico) | [![Play the Teensy on lichess](https://img.shields.io/badge/Play_on-lichess-2e8b57?style=for-the-badge)](https://lichess.org/@/sunsnake-teensy) |
| Strength depends on your device | [![Blitz rating](https://img.shields.io/badge/dynamic/json?url=https%3A%2F%2Fnathsys.dev%2Fsunsnake%2Fratings.json&query=%24.engine&style=for-the-badge&label=blitz%20rating&color=257de0)](https://lichess.org/@/sunsnake-engine/perf/blitz) | [![Blitz rating of the Pico](https://img.shields.io/badge/dynamic/json?url=https%3A%2F%2Fnathsys.dev%2Fsunsnake%2Fratings.json&query=%24.pico&style=for-the-badge&label=blitz%20rating&color=c51a4a)](https://lichess.org/@/sunsnake-pico/perf/blitz) | [![Blitz rating of the Teensy](https://img.shields.io/badge/dynamic/json?url=https%3A%2F%2Fnathsys.dev%2Fsunsnake%2Fratings.json&query=%24.teensy&style=for-the-badge&label=blitz%20rating&color=2e8b57)](https://lichess.org/@/sunsnake-teensy/perf/blitz) |

</div>

The browser version needs no installation. The engine runs on your own computer or phone, not on a server, so a faster processor makes it play better. It uses the small network that also runs on the microcontrollers.

The other three play on Lichess from their own accounts, and their ratings are updated every hour.

<p align="center">
  <img alt="A Raspberry Pi Pico next to a pen, in front of a screen where the output of its search scrolls by" src="docs/pico.webp" height="380">
  <img alt="Replay of a game, which ends in checkmate" src="docs/replay.gif" height="380"><br>
  <em>A Raspberry Pi Pico thinking during a game, and the PC version winning with white on move 48</em>
</p>

## What makes it special

- **It fits on tiny chips.** The engine doesn't use the standard library, never allocates memory and has no dependencies. The smallest board has 128 KB of RAM.
- **It taught itself.** The network learned from games the engine played against itself, with its own scores.
- **Every change is tested.** A change to how it plays only goes in after winning a match against the version before it, which can take thousands of games.
- **You can build on it.** The code that is the same on every chip is separate, so a new board needs as little as 68 lines.

<p align="center">
  <img alt="The Nucleo on a wooden chess board" src="docs/nucleo.jpg" width="250">
  <img alt="A Raspberry Pi Pico next to a pen, in front of a screen with the output of its search" src="docs/pico.jpg" width="250">
  <img alt="A Teensy 4.0 between a twenty-sided die and a wooden knight, with its light on" src="docs/teensy.jpg" width="250"><br>
  <em>The NUCLEO-F411RE, the Raspberry Pi Pico and the Teensy 4.0</em>
</p>

## Its best games

The highest rated bot it has beaten is [Disrespect_Fish](https://lichess.org/9z5zcBLM), rated 3026 in bullet. In [this game](https://lichess.org/1ty2dJFv) against a bot rated 2738, Sunsnake is more than a rook behind by move 24, but the black king never gets to safety. The replay is at the top of this page.

## Read more

- [How it works](docs/how-it-works.md): the search, the network, the training, and the ideas that did and didn't work
- [Microcontrollers](docs/microcontrollers.md): how each board was made fast, and how to add your own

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

## Credits

The networks are trained with [bullet](https://github.com/jw1912/bullet) by Jamie Whiting, and the code that runs them follows the layout of its examples.

Several ideas in the search were inspired by [Stockfish](https://github.com/official-stockfish/Stockfish). The code is our own, and every idea had to win its place in matches.

The piece-square tables in `engine/src/pst.rs` are from PeSTO by Ronald Friederich, as published on the [Chess Programming Wiki](https://www.chessprogramming.org/PeSTO%27s_Evaluation_Function).

The chess pieces in the browser version and the network picture are from [chess-art](https://github.com/maurimo/chess-art) by Maurizio Monge.

The replay is made from the animation that Lichess exports for every game.

Sunsnake is designed and supervised by a human. AI was used to accelerate experimentation and to help develop parts of the code.

## License

MIT, see [LICENSE](LICENSE).
