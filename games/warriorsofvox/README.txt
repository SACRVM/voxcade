Warriors of Vox
=======

An action RPG seen from above across a corner, for one to four players,
made with Voxcade's RPG kit. The heroes set out from their camp in the
hills: the merchant there sells gear for gold, and two gates lead to the
missions. The crypt under the hill and the ruin over lava are laid anew
from their rooms every time the heroes go in (rooms/crypt, rooms/ruin);
each ends with its lord, the warden or the ember lord, and when the lord
falls a waygate opens home. Bring both lords down to win the run.

Gear to find, wear, enchant and sell: weapons, bows, armour and
artifacts in three rarities, enchantments of three slots of three,
raised with the points each level up gives.

Keys
  Arrows / left stick    walk
  Z / J, pad west        strike (press again in time: the next blow)
  X / K, right trigger   shoot (arrows from the bag)
  Space / L, pad south   dodge
  E / O, pad east        open a chest, talk to the merchant,
                         raise a friend (hold beside them)
  Q / U, pad north       drink a potion
  1 2 3, the shoulders   use an artifact
  Tab / I, pad back      the bag and the character sheet
  Return / START         a second, third or fourth player joins

Made with
  The figures (tools/gen_warriorsofvox_figures.py), the blocks
  (tools/gen_warriorsofvox_blocks.py), the camp and the rooms
  (tools/gen_warriorsofvox_levels.py) and the decor (tools/gen_warriorsofvox_decor.py)
  were first made by those generators, in Voxcade's source, and are placeholders to reshape in
  the editors. The gear's models (items/, weapons/ but the generator's),
  the merchant, his stall, the camp fire, the glint and the ember, and
  the library of gear, loot, enchanting, the screens and the HUD
  (items.lua, loot.lua, enchant.lua, gear.lua, screens.lua, hud.lua) come
  from Voxcade's action RPG template.
  The song is Night Patrol from Voxcade's library, made with
  tools/compose.py (in Voxcade's source) from free-midi-chords' progressions (Ludovic Drolez,
  MIT licence).
