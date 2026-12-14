-- My game: take every gem, and the door opens. Go through it to win.
-- The kit (c.kit in conf.lua) runs, jumps and climbs the hero and walks
-- the slime. This file says what happens when things meet.

-- How many hearts the hero has.
local HEARTS = 3

-- How high the hero bounces off a slime, in voxels.
local BOUNCE = 50

-- When a room begins: full hearts, no gems yet, and the song.
function on_level_start(how)
  player.state.hp = HEARTS
  level.state.gems = 0
  music:play("under_the_dunes")
end

-- When two things touch: a touched b. where is the side of b it met
-- ("top" when a came down on b).
function on_touch(a, b, where)
  -- Only what the hero touches counts.
  if a ~= player then return end

  -- A gem: it counts, and it goes.
  if b.kind == "gem" then
    level.state.gems = level.state.gems + 1
    b:remove()
  end

  -- A slime: landed on from above, it is beaten and the hero bounces.
  -- From the side it hurts the hero.
  if b.kind == "slime" then
    if where == "top" then
      b:hurt(1, player)
      player:bounce(BOUNCE)
    else
      player:hurt(1, b)
    end
  end

  -- The open door: the hero goes through it.
  if b.kind == "door" and level.state.open then
    world:win()
  end
end

-- 60 times a second.
function on_tick()
  -- No gem left: the door opens.
  if not level.state.open and level:count("gem") == 0 then
    level.state.open = true
    for _, door in ipairs(level:things("door")) do
      door.state.pose = "open"
      level:sound("door", door)
    end
  end

  -- Spikes hurt the hero, from any side.
  if player:in_block("hazard") then
    player:hurt(1)
  end
end

-- No hearts left: the room starts again.
function on_death(thing)
  if thing == player then
    world:restart()
  end
end

-- Fallen out of the room: it starts again.
function on_fall_out(thing)
  if thing == player then
    world:restart()
  end
end

-- What is drawn over the game: the hearts, and the gems taken.
function on_draw(frame)
  for i = 1, HEARTS do
    local icon = "empty_heart"
    if i <= player.state.hp then icon = "heart" end
    frame:icon(icon, 3 + 9 * (i - 1), 4)
  end
  local gems = "GEMS " .. level.state.gems
  frame:text(gems, frame.width - 3 - frame:text_width(gems), 4)
end
