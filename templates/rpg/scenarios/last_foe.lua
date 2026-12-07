-- One foe left in the ruins, close to the camp: strike it down and the
-- run is won.
return {
  about = "One mossback left, close to the hero, before the ruins are clear",
  setup = function()
    for _, foe in ipairs(level:things("foes")) do foe:remove() end
    level:spawn("mossback", 125, 75)
  end,
}
