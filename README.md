# Sunsnake

[![Play on lichess](https://img.shields.io/badge/Play_on-lichess-000000?style=for-the-badge&logo=lichess&logoColor=white)](https://lichess.org/@/sunsnake-engine)

A small UCI chess engine in Rust with its own bitboard move generator. The engine is `no_std` and allocation-free. This engine is currently in development but can be played using the link above.

## Features

Search:
- Negamax alpha-beta with iterative deepening
- Principal variation search with aspiration windows at the root
- Quiescence search
- Transposition table with depth-preferred replacement and mate score handling
- Null-move pruning with a reduction that depends on depth and eval, outside PV nodes
- Logarithmic late move reductions, also at the root, adjusted by history, checks and expected node type
- Internal iterative reduction without a hash move
- Late move, futility, history and SEE pruning of quiet moves
- Reverse futility pruning
- SEE pruning of losing captures
- Check extension
- Singular extension of the hash move
- Draw detection by repetition and the 50-move rule

Move ordering:
- Hash move first, tried before any moves are generated
- MVV-LVA for captures, with losing captures by static exchange evaluation (SEE) ordered last and skipped in quiescence search
- Killer moves
- History heuristic with gravity and malus, split by whether a move leaves or enters an attacked square
- Continuation history from the previous move, on the desktop build
- Staged move picker that generates and scores each group of moves only when it is reached

Evaluation:
- NNUE, (768x4 -> 512)x2 -> (16 -> 32 -> 1)x8 on the desktop and (768 -> 256)x2 -> 1 for microcontrollers, trained with [bullet](https://github.com/jw1912/bullet) on self-play data
- Mirrored king buckets and output layers chosen by piece count on the desktop, skipping inputs that are zero
- Quantized i16 weights embedded in the binary, with accumulators updated from the move itself, only touching the pieces that moved
- Accumulators updated only when a position is evaluated, and refreshed from a cache when the king changes bucket
- Static evals kept in part of the hash table on the desktop
- Evaluation that shrinks towards a draw as the 50-move counter rises
- Optional hand-crafted evaluation: tapered PeSTO piece-square tables plus Texel-tuned bishop pair, pawn structure, mobility, rook file and pawn shield terms

Training data:
- Multithreaded self-play generator with random openings and node-limited search, writing positions with their search score and game result

Engine:
- `no_std` and allocation-free, with all I/O and timing behind a host trait
- UCI protocol with mate scores
- Pondering on the opponent's time, with the expected reply taken from the hash table
- Time management with soft and hard limits, scaled by best-move stability
- Hash size set with the UCI `Hash` option, allocated by the host so the engine stays allocation-free
- Lazy SMP: helper threads share a lock-free hash table with each entry packed into one atomic word

## Building

```bash
cargo build --release                         # NNUE evaluation, 512 hidden neurons
cargo build --release -p sunsnake             # engine library with the 256 network for microcontrollers
cargo build --release --no-default-features   # hand-crafted evaluation, no network file needed
```

The engine also runs on microcontrollers. [embedded/README.md](embedded/README.md) explains how to add a board, with [boards/nucleo-f411re](boards/nucleo-f411re) as an example.

Generate training data with `sunsnake datagen <threads> <games per thread> <output dir>`.

## Currently in development

- Real-time firmware for the STM32 NUCLEO-F411RE with deadline-monotonic scheduling and response-time analysis
- Portable firmware core with per-board memory limits (TT size, history length, search depth) for boards with 16 KB of RAM or more
- Raspberry Pi Pico (RP2040) port

## Credits

The network is trained with [bullet](https://github.com/jw1912/bullet) by Jamie Whiting, and the inference follows the layout of its simple and multi-layer examples.

The piece-square tables and piece values in `engine/src/pst.rs` are from PeSTO by Ronald Friederich, as published on the [Chess Programming Wiki](https://www.chessprogramming.org/PeSTO%27s_Evaluation_Function).

## License

MIT, see [LICENSE](LICENSE).
