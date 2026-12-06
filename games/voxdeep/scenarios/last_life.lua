-- The last life and little health: going down ends the run.
return {
  about = "The last life, ten hit points left",
  setup = function()
    player.state.lives = 1
    player.state.hp = 10
  end,
}
