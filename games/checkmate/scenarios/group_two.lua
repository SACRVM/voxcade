-- The first of the medium puzzles (puzzle 11), the easy ones before it open to play.
return {
  about = "The first medium puzzle (puzzle 11)",
  setup = function()
    world.state.puzzle = 11
    world.state.best = 10
    world:restart()
  end,
}
