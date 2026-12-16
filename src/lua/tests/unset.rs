//! A global read but never set (`HAERTS` for `HEARTS`): Lua reads it as
//! nil and says nothing, the engine says it once for each name and place,
//! with the name nearly meant (`sandbox::Unset`). Only a hint: the run is
//! the same with it or without it.

use super::*;

/// The read is said with its file and line and the name the game set
/// nearly so, once however often it runs; a set name, the API's and Lua's
/// are said nothing of.
#[test]
fn a_global_read_but_never_set_is_said_once_with_the_name_meant() {
    let main = r#"
HEARTS = 3
SPEED = 2
function on_tick()
  local h = HAERTS or HEARTS
  local s = SPEED + math.floor(1.5)
  local w = world.tick
  local i = input
  local o = os
  world.state.h = h
end

function on_draw(frame)
  local i = input
  local p = player
end
"#;
    let mut g = game("unset-once", main);
    steps(&mut g, 5);
    assert_eq!(halted(&g), "");
    let warned = g.warnings();
    assert_eq!(warned, ["main.lua:5: HAERTS is read but never set; did you mean HEARTS?"]);
    steps(&mut g, 5);
    assert!(g.warnings().is_empty(), "said once");
}

/// A name read while the game starts before it is set (`if not CACHE`)
/// is said nothing of; one the start reads and never sets is said as the
/// globals freeze. Case aside the name meant is found; a name near none is
/// said plainly.
#[test]
fn a_name_set_later_in_the_start_is_no_mistake() {
    let main = r#"
if not CACHE then CACHE = {} end
local limit = Lives or 3

function on_world_start()
  local d = DEBUG
end

LIVES = 3
"#;
    let mut g = game("unset-start", main);
    steps(&mut g, 1);
    assert_eq!(halted(&g), "");
    let mut warned = g.warnings();
    warned.sort();
    assert_eq!(warned, ["main.lua:3: Lives is read but never set; did you mean LIVES?", "main.lua:6: DEBUG is read but never set (it is always nil)"]);
}

/// The name meant may be a local of the code (a beginner's `local
/// HEARTS = 3`, then `HAERTS`), never a field's.
#[test]
fn the_name_meant_may_be_a_local() {
    let main = "local HEARTS = 3\nfunction on_tick()\n  local t = {}\n  t.knd = 1\n  world.state.h = (HAERTS or HEARTS) + t.knd + (kind or 0)\nend\n";
    let mut g = game("unset-local", main);
    steps(&mut g, 2);
    assert_eq!(g.warnings(), ["main.lua:5: HAERTS is read but never set; did you mean HEARTS?", "main.lua:5: kind is read but never set (it is always nil)"]);
}

/// A console line and a scenario read through the same globals: said
/// at their place.
#[test]
fn a_console_line_is_said_at_its_place() {
    let mut g = game("unset-console", "SCORE = 1\nfunction on_tick() end\n");
    steps(&mut g, 1);
    assert_eq!(said(&mut g, "SCOER"), "nil");
    assert_eq!(g.warnings(), ["console:1: SCOER is read but never set; did you mean SCORE?"]);
    assert_eq!(said(&mut g, "SCORE"), "1");
    assert!(g.warnings().is_empty());
}

/// The hint changes nothing of the run: the state every tick is the same
/// as the game's whose code reads no such name.
#[test]
fn a_read_never_set_changes_no_run() {
    let main = |read: &str| format!("HEARTS = 3\nfunction on_tick()\n  world.state.h = ({read} or 0) + math.random(1, 6) + (world.state.h or 0)\nend\n");
    let mut with = game("unset-run-with", &main("HAERTS"));
    let mut without = game("unset-run-without", &main("nil"));
    for _ in 0..30 {
        with.step(&Input::default());
        without.step(&Input::default());
        assert_eq!(with.game.state_hash(), without.game.state_hash());
    }
    assert_eq!(with.warnings().len(), 1);
    assert!(without.warnings().is_empty());
}
