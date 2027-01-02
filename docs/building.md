# Building Sunsnake

[Back to the README](../README.md)

```bash
cargo build --release                         # desktop engine
cargo build --release -p sunsnake             # engine library with the network for microcontrollers
cargo build --release --no-default-features   # evaluation without a network
```

The desktop engine ends up in `target/release/sunsnake` and works in any chess program that supports UCI. It has two options, `Hash` in MB and `Threads`.

With `--features ideas` it also gets an option for every [idea in the search](../engine/src/ideas.rs), so you can turn one off and play a match against the complete engine:

```bash
cargo build --release --features ideas
fastchess -engine cmd=target/release/sunsnake name=off option.NullMove=false \
          -engine cmd=target/release/sunsnake name=on \
          -each tc=10+0.1 -openings file=book.epd format=epd -rounds 500 -repeat -concurrency 8
```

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
