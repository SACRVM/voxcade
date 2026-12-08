-- The last puzzle (30, hard), the ones before it open to play.
return {
  about = "The last puzzle (30, hard)",
  setup = function()
    world.state.puzzle = 30
    world.state.best = 29
    world:restart()
  end,
}
