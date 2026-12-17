# Sunsnake

[![Play on lichess](https://img.shields.io/badge/Play_on-lichess-000000?style=for-the-badge&logo=lichess&logoColor=white)](https://lichess.org/@/sunsnake-engine)

A small UCI chess engine in Rust with its own bitboard move generator. The engine is `no_std` and allocation-free. This engine is currently in development but can be played using the link above.

## Credits

The piece-square tables and piece values in `engine/src/pst.rs` are from PeSTO by Ronald Friederich, as published on the [Chess Programming Wiki](https://www.chessprogramming.org/PeSTO%27s_Evaluation_Function).

## License

MIT, see [LICENSE](LICENSE).
