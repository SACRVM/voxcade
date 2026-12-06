-- The axe in hand from the start: its two heavy blows.
return {
  about = "The gate with the axe in hand",
  setup = function()
    player.state.attacks = { attack = "axe" }
  end,
}
