-- The last puzzle, a mate in five, the ones before it open to play.
return {
  about = "The last puzzle, a mate in five",
  setup = function()
    world.state.puzzle = 30
    world.state.best = 29
    world:restart()
  end,
}
