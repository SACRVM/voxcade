-- A scenario: a run begun later than the start, to try what happens there
-- without playing to it. PLAY SCENARIO above the file plays the game from
-- here; voxcade shot, inspect and run take --scenario spikes. setup runs
-- once, before the first tick: set the states and things as late in the
-- game.
return {
  about = "The hero on the floor just left of the spikes",
  setup = function()
    player:place(66, 5, 10)   -- on the floor; the spikes lie from x 80 to 99
  end,
}
