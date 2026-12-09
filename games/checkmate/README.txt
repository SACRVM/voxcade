Checkmate
=========

Chess puzzles in voxels: mate the other side in two to eight moves, as the
puzzles in the papers asked. Each puzzle begins with the other side's
move; then it is yours. Every move you make is played, and the other
side defends as well as it can: only the puzzle's line mates in time.
A try that has not mated when its moves are spent counts as a miss, and
the puzzle begins again.

The puzzles
-----------

The 240 puzzles in puzzles.txt come from the Lichess puzzle database
(https://database.lichess.org/#puzzles), which lichess.org releases into
the public domain under CC0. Thank you, Lichess. Each line keeps the
puzzle's id: lichess.org/training/ID shows it there.

They were chosen from the database's mates in two, three, four and five
(Lichess's "mate in five" is five moves or more: some take up to eight)
with at most 12 pieces on the board, popular and played often, in three
groups of 80 by their rating: easy, medium and hard. A run plays 30 of
them, 10 of each group drawn at random, easy first.

The pieces come from tools/gen_checkmate.py, the song from
music/candlelight_study.compose.toml.
