# How Sunsnake works

[Back to the README](../README.md)

## Search

The engine looks one move ahead, then two, then three, until its time runs out. Each round starts with the best move of the round before, which makes it much easier to skip bad moves.

Most of the search code is there to avoid work. Moves that are unlikely to be good get a shallower search, and only get a full one if they turn out better than expected. Near the end of a line, quiet moves that are unlikely to change the result are skipped completely.

How long it thinks depends on the position. If the best move keeps changing or the score drops it takes more time, and if the choice is clear it moves early.

The engine also remembers which moves worked well earlier in the game, so it doesn't have to find that out again on every move.

## Network

<p align="center">
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="network-dark.svg">
  <img alt="The desktop network, from position to score" src="network-light.svg">
</picture><br>
  <em>Diagram made with <a href="https://github.com/cduck/drawsvg">drawsvg</a>, chess pieces by <a href="https://github.com/maurimo/chess-art">Maurizio Monge</a></em>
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

## Training

<p align="center">
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="training-dark.svg">
  <img alt="The training loop" src="training-light.svg">
</picture><br>
  <em>Diagram made with <a href="https://github.com/cduck/drawsvg">drawsvg</a></em>
</p>

The engine plays against itself and saves the positions with its own score and the result of the game. The games start from random openings or from positions in its own games on Lichess. The network learns to predict a mix of the two. A better network plays better games, and those are the training data for the next one.

The desktop network was trained on 2 billion positions and the one for microcontrollers on 1.5 billion, with [bullet](https://github.com/jw1912/bullet).

## Results

Changes that affect how it plays only go in after winning a match against the current version. The matches are sequential tests (SPRT), which stop as soon as the result is clear. That took between 166 and 6,048 games for the changes below.

<p align="center">
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="gains-dark.svg">
  <img alt="Elo gained by each change against the version before it" src="gains-light.svg">
</picture><br>
  <em>Diagram made with <a href="https://github.com/cduck/drawsvg">drawsvg</a></em>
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

## Features

Everything the engine does, in chess programming terms.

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
