-- The first mate in five (puzzle 27), the ones before it open to play.
return {
  about = "The first mate in five (puzzle 27)",
  setup = function()
    world.state.puzzle = 27
    world.state.best = 26
    world:restart()
  end,
}
