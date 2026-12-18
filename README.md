# Sunsnake

[![Play on lichess](https://img.shields.io/badge/Play_on-lichess-000000?style=for-the-badge&logo=lichess&logoColor=white)](https://lichess.org/@/sunsnake-engine)

A small UCI chess engine in Rust with its own bitboard move generator. The engine is `no_std` and allocation-free. This engine is currently in development but can be played using the link above.

## Features

Search:
- Negamax alpha-beta with iterative deepening
- Principal variation search
- Quiescence search
- Transposition table with depth-preferred replacement and mate score handling
- Null-move pruning with depth-adaptive reduction
- Late move reductions
- Reverse futility pruning
- Check extension
- Draw detection by repetition and the 50-move rule

Move ordering:
- Hash move first
- MVV-LVA for captures
- Killer moves
- History heuristic
- Lazy move picker that scores each move once

Evaluation:
- Tapered piece-square tables from PeSTO
- Bishop pair bonus

Engine:
- `no_std` and allocation-free, with all I/O and timing behind a host trait
- UCI protocol with mate scores
- Time management with soft and hard limits, scaled by best-move stability

## Currently in development

- Real-time firmware for the STM32 NUCLEO-F411RE with deadline-monotonic scheduling and response-time analysis
- Portable firmware core with per-board memory limits (TT size, history length, search depth) for boards with 16 KB of RAM or more
- Raspberry Pi Pico (RP2040) port

## Credits

The piece-square tables and piece values in `engine/src/pst.rs` are from PeSTO by Ronald Friederich, as published on the [Chess Programming Wiki](https://www.chessprogramming.org/PeSTO%27s_Evaluation_Function).

## License

MIT, see [LICENSE](LICENSE).
