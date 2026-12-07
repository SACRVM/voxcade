-- The first mate in four (puzzle 21), the ones before it open to play.
return {
  about = "The first mate in four (puzzle 21)",
  setup = function()
    world.state.puzzle = 21
    world.state.best = 20
    world:restart()
  end,
}
