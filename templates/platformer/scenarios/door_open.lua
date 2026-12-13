-- A scenario: a run begun later than the start, to try what happens there
-- without playing to it. PLAY SCENARIO above the file plays the game from
-- here; voxcade shot, inspect and run take --scenario door_open. setup runs
-- once, before the first tick: set the states and things as late in the
-- game.
return {
  about = "Every gem taken: the door open",
  setup = function()
    for _, gem in ipairs(level:things("gem")) do
      player.state.score = player.state.score + gem.props.worth
      player.state.taken = player.state.taken + 1
      gem:remove()
    end
  end,
}
