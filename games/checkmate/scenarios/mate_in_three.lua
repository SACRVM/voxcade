-- The first mate in three (puzzle 11), the ones before it open to play.
return {
  about = "The first mate in three (puzzle 11)",
  setup = function()
    world.state.puzzle = 11
    world.state.best = 10
    world:restart()
  end,
}
