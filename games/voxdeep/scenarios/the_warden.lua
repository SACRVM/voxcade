-- The last room, the warden waiting, without the three before it.
return {
  about = "The warden's chamber, a full bag",
  level = "04_warden",
  setup = function()
    player.state.inventory.bow = 40
    player.state.inventory.potion = 3
  end,
}
