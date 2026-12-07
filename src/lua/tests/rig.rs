//! A kind's `rig = "humanoid"`: the engine's built-in movements move a
//! figure of parts by what its body does, only the picture.

use super::*;
use crate::session::Scene;

const MAN: &str = r##"format = "voxcade voxel 1"
size = [4, 2, 6]

[palette]
a = "#808080"

[[part]]
name = "body"
at = [-2, -1, 3]
layers = """
aaaa
aaaa

aaaa
aaaa

aaaa
aaaa
"""

[[part]]
name = "leg_left"
at = [-2, -1, 0]
layers = """
a
a

a
a

a
a
"""

[[part]]
name = "leg_right"
at = [1, -1, 0]
layers = """
a
a

a
a

a
a
"""
"##;

const BOX: &str = "format = \"voxcade voxel 1\"\nsize = [2, 2, 2]\n\n[palette]\na = \"#808080\"\n\n[[frame]]\nlayers = \"\"\"\naa\naa\n\naa\naa\n\"\"\"\n";

fn conf(model: &str) -> String {
    format!("function conf(c)\n  c.world.size = {{ 64, 64, 8 }}\n  c.things.man = {{ model = \"{model}\", rig = \"humanoid\" }}\nend\n")
}

const MAIN: &str = "function on_level_start()\n  level:fill(0, 0, 0, 63, 63, 0, 1)\n  level.state.man = level:spawn('man', 10, 30)\nend\n\
function on_tick()\n  if world.state.go then level.state.man:walk({ x = 1, y = 0 }, 30) end\nend\n\
function on_draw(frame)\n  frame:model('man.vvx', level.state.man)\nend\n";

/// The legs' turns as drawn now.
fn legs(g: &Session<LuaGame>) -> Vec<glam::Quat> {
    g.compose(0.0, 16.0 / 9.0, Scene::Play, None).models.iter().map(|m| m.rot).collect()
}

/// Standing, the figure's legs hang as they stand; walking, the rig swings
/// them apart by the distance walked, and the run is the same as one never
/// drawn.
#[test]
fn a_rigged_figure_walks_with_its_legs() {
    let dir = code_world("rig-walk", MAIN, &[("conf.lua", &conf("man.vvx")), ("man.vvx", MAN)]);
    let mut g = game_in(&dir);
    let mut plain = game_in(&dir);
    steps(&mut g, 20);
    steps(&mut plain, 20);
    assert_eq!(halted(&g), "");
    let still = legs(&g);
    assert_eq!(still.len(), 3, "a draw a part");
    said(&mut g, "world.state.go = true");
    said(&mut plain, "world.state.go = true");
    steps(&mut g, 14);
    steps(&mut plain, 14);
    let walking = legs(&g);
    let (l, r) = (walking[1], walking[2]);
    assert!(l.dot(r).abs() < 0.99, "the legs swing apart walking: {l} {r}");
    assert!(still[1].dot(still[2]).abs() > 0.9999, "and hang together standing");
    assert_eq!(g.game.state_hash(), plain.game.state_hash(), "only the picture");
}

/// A rig on a model with none of its parts is a mistake naming them.
#[test]
fn a_rig_on_a_model_without_its_parts_is_a_mistake() {
    let dir = code_world("rig-box", MAIN, &[("conf.lua", &conf("box.vvx")), ("box.vvx", BOX)]);
    let e = start_error(&dir);
    assert!(e.contains("c.things.man.rig: its model box.vvx has none of the rig's parts (body, head, arm_left") && e.contains("no figure of parts"), "{e}");
    let wrong = code_world("rig-name", MAIN, &[("conf.lua", &conf("man.vvx").replace("humanoid", "dragon")), ("man.vvx", MAN)]);
    assert!(start_error(&wrong).contains("c.things.man.rig: \"dragon\" is no rig (the engine's: humanoid)"), "{}", start_error(&wrong));
}
