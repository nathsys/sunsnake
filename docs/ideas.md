# The ideas in the search

[Back to the README](../README.md)

Most of a chess engine's strength comes from many small ideas that decide what to search and what to skip. In many engines they are hard to tell apart. Here you can read each of the 38 ideas on its own, turn it off, and see what it is worth.

**Building your own engine?** Feel free to take any idea from this project. You don't have to ask or give credit for an idea. If you copy code, just keep the [MIT license](../LICENSE) notice with it.

## Turning an idea off

A normal build uses every idea. With `--features switches` you get the same engine, but each idea is also a UCI option:

```
$ cargo run --release --features switches
setoption name NullMove value false
position startpos
go depth 14
```

To see what an idea is worth, let the engine play against itself without it, for example with [fastchess](https://github.com/Disservin/fastchess). You need a file with opening positions.

```bash
cargo build --release --features switches
fastchess -engine cmd=target/release/sunsnake name=off option.NullMove=false \
          -engine cmd=target/release/sunsnake name=on \
          -each tc=10+0.1 -openings file=book.epd format=epd -rounds 500 -repeat -concurrency 8
```

The switches cost nothing in a normal build, because the compiler removes them.

## Finding your way

| File | Contents |
| --- | --- |
| [`ideas.rs`](../engine/src/ideas.rs) | The list of ideas and their switches, the best place to start |
| [`search.rs`](../engine/src/search.rs) | The search itself, where `negamax` calls the ideas in order |
| [`search/pruning.rs`](../engine/src/search/pruning.rs) | Ideas that skip a position or a move |
| [`search/depth.rs`](../engine/src/search/depth.rs) | Ideas that search deeper or less deep |
| [`picker.rs`](../engine/src/picker.rs) | The order in which moves are tried |
| [`params.rs`](../engine/src/params.rs) | The numbers that the ideas use |

For every position, `negamax` goes through these steps:

1. Return early for a draw, or if the hash table already has a good enough score.
2. Evaluate the position and adjust the depth.
3. Try to skip the whole position.
4. Decide if the move from the hash table deserves a deeper search.
5. Go through the moves, skip the unlikely ones and search the later ones less deep.
6. Store the result and learn from it.

## Adding your own

1. Add a name and a description to the list in `ideas.rs`. The UCI option appears by itself.
2. Write the idea as a small function, or as one term in a formula.
3. Check its switch with `on(YourIdea)`, or with `when(YourIdea, value)` for a term, which is 0 when the idea is off.

## What each idea is worth

Each idea was turned off for 1,000 games against the complete engine, with the desktop network and 50,000 positions per move for both sides. The numbers show the Elo gained or lost without it, with an error of about 14.

- **Close to 0 doesn't mean useless.** The idea may be worth a few Elo, or only help with more time. Turning off `MultiCut`, `ReduceNarrow`, `ReduceWorsening` and `DeeperResearch` together scored -5 +/- 7 in 4,000 games.
- **The numbers don't add up.** Ideas can do each other's work, so losing one often costs less than it gained when it was added.
- **All settings were tuned with every idea on**, so an engine that never had an idea could do better than this one does without it.

`RepetitionDraw`, `ContinuationHistory` and `CorrectionHistory` are only in the desktop version.

### Skipping a position

Code: [`search/pruning.rs`](../engine/src/search/pruning.rs)

| Switch | What it does | Elo without it |
| --- | --- | --- |
| `HashCut` | Returns the score in the hash table if it was searched deep enough | -93 |
| `ReverseFutility` | Returns early if the eval is far above beta | -58 |
| `NearHashCut` | Returns a bit more than beta if a slightly shallower search in the hash table beat it by a lot | -14 |
| `Razoring` | Only looks at captures if the eval is far below alpha | -8 |
| `NullMove` | Returns beta if the player is still better after skipping a turn | 0 |
| `RepetitionDraw` | Counts a position as a draw or better when the player can go back to an earlier one | +2 |

### Skipping a move

Code: [`search/pruning.rs`](../engine/src/search/pruning.rs)

| Switch | What it does | Elo without it |
| --- | --- | --- |
| `LateMovePruning` | Skips the quiet moves after the first few | -61 |
| `KeepChecks` | Never skips a quiet move that gives check | -36 |
| `Futility` | Skips quiet moves if the eval is too far below alpha | -21 |
| `CaptureSee` | Skips captures that lose material | -21 |
| `QuietSee` | Skips quiet moves that lose material | -10 |
| `CaptureFutility` | Skips captures if the eval is too far below alpha, even with the captured piece | 0 |

### Searching less deep

Code: [`search/depth.rs`](../engine/src/search/depth.rs)

| Switch | What it does | Elo without it |
| --- | --- | --- |
| `LateMoveReductions` | Searches later quiet moves less deep | -99 |
| `ReduceByHistory` | Reduces moves with a good history less | -13 |
| `EvalSwing` | Corrects the depth if the eval shows that the last move was reduced too much or too little | -11 |
| `InternalReduction` | One depth less without a move from the hash table | -10 |
| `ReducePvLess` | Reduces less in the main line | -10 |
| `ReduceChecksLess` | Reduces checks less | -3 |
| `ReduceCutNodes` | Reduces more where a cutoff is expected | -1 |
| `ReduceWorsening` | Reduces more if the eval is not improving | +4 |
| `ReduceNarrow` | Reduces more if alpha is already close to beta | +8 |

### Searching deeper

Code: [`search/depth.rs`](../engine/src/search/depth.rs)

| Switch | What it does | Elo without it |
| --- | --- | --- |
| `SingularExtension` | One depth more for the hash move if all other moves are worse | -55 |
| `DoubleExtension` | Two or three depths more if they are far worse | -25 |
| `NegativeExtension` | Two depths less if the hash move is one of many good moves | -23 |
| `DeeperResearch` | One depth more for a reduced move that did much better than expected | +2 |
| `MultiCut` | Returns early if another move beats beta too | +7 |

### Ordering moves

Code: [`picker.rs`](../engine/src/picker.rs)

| Switch | What it does | Elo without it |
| --- | --- | --- |
| `QuietHistory` | Scores quiet moves by how often they worked before | -72 |
| `ContinuationHistory` | Scores quiet moves by the one or two moves before them | -30 |
| `CaptureHistory` | Scores captures by how often they worked before | -6 |
| `ThreatHistory` | Keeps separate scores for moves from and to attacked squares | -3 |

### Judging a position

Code: [`search.rs`](../engine/src/search.rs)

| Switch | What it does | Elo without it |
| --- | --- | --- |
| `Improving` | Prunes and reduces less if the eval went up since the last move | -47 |
| `HashEval` | Uses the score in the hash table as a better eval among captures | -22 |
| `CorrectionHistory` | Corrects the eval by how far it was off in similar positions | -20 |
| `MaterialScale` | Lowers the eval as pieces come off | -3 |
| `FiftyMoveScale` | Lowers the eval as the fifty-move rule gets closer | 0 |

### The rest

Code: [`search.rs`](../engine/src/search.rs)

| Switch | What it does | Elo without it |
| --- | --- | --- |
| `AspirationWindows` | Starts with a small window around the last score | -64 |
| `FewCaptures` | Only looks at the best three captures at the end of a line | -9 |
| `TimeManagement` | Thinks longer if the best move or the score changes | needs a clock |
