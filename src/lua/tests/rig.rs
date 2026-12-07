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

[[part]]
name = "hand_right"
at = [1, -1, 0]
parent = "leg_right"
joint = [1.5, -0.5, 0.5]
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
    assert_eq!(still.len(), 3, "a draw a part (the hand empty)");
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

const HOLD: &str = "function on_level_start()\n  level:fill(0, 0, 0, 63, 63, 0, 1)\n  level.state.man = level:spawn('man', 10, 30)\nend\n\
function on_tick()\n  if world.state.go then level.state.man:walk({ x = 1, y = 0 }, 30) end\nend\n\
function on_draw(frame)\n  frame:model('box.vvx', level.state.man, { on = 'hand_right' })\n  frame:model('man.vvx', level.state.man)\nend\n";

/// A model held on a part (`frame:model`'s `on`) is drawn turned as the
/// part is, wherever the script asks for it among the figure's draws; the
/// run is the same as one never drawn.
#[test]
fn a_model_held_on_a_part_turns_with_it() {
    let dir = code_world("rig-hold", HOLD, &[("conf.lua", &conf("man.vvx")), ("man.vvx", MAN), ("box.vvx", BOX)]);
    let mut g = game_in(&dir);
    let mut plain = game_in(&dir);
    said(&mut g, "world.state.go = true");
    said(&mut plain, "world.state.go = true");
    steps(&mut g, 30);
    steps(&mut plain, 30);
    assert_eq!(halted(&g), "");
    let drawn = legs(&g);
    assert_eq!(drawn.len(), 4, "the figure's three parts and the box held");
    let (leg, held) = (drawn[2], drawn[3]);
    assert!(leg.dot(glam::Quat::IDENTITY).abs() < 0.9999, "the leg swings: {leg}");
    assert!(leg.dot(held).abs() > 0.9999, "the box turns as the leg it hangs on: {leg} {held}");
    assert_eq!(g.game.state_hash(), plain.game.state_hash(), "only the picture");
}

/// A part the figure lacks, or a pose for what is held, is a mistake.
#[test]
fn a_model_held_on_a_part_the_figure_lacks_is_a_mistake() {
    let tail = code_world("rig-tail", &HOLD.replace("hand_right", "tail"), &[("conf.lua", &conf("man.vvx")), ("man.vvx", MAN), ("box.vvx", BOX)]);
    let mut g = game_in(&tail);
    steps(&mut g, 2);
    let _ = legs(&g);
    let e = halted(&g);
    assert!(e.contains("frame:model: man.vvx has no part \"tail\" (its parts: body, leg_left, leg_right, hand_right)"), "{e}");
    let posed = code_world("rig-posed", &HOLD.replace("{ on = 'hand_right' }", "{ on = 'hand_right' }, nil, { body = { pitch = 10 } }"), &[("conf.lua", &conf("man.vvx")), ("man.vvx", MAN), ("box.vvx", BOX)]);
    let mut g = game_in(&posed);
    steps(&mut g, 2);
    let _ = legs(&g);
    assert!(halted(&g).contains("frame:model: a model held on a part is drawn as it stands; no pose"), "{}", halted(&g));
    let key = code_world("rig-key", &HOLD.replace("{ on = 'hand_right' }", "{ at = 'hand_right' }"), &[("conf.lua", &conf("man.vvx")), ("man.vvx", MAN), ("box.vvx", BOX)]);
    let mut g = game_in(&key);
    steps(&mut g, 2);
    let _ = legs(&g);
    assert!(halted(&g).contains("frame:model: the third is a frame or { on = part, frame = n }; no key at"), "{}", halted(&g));
}

/// The figure with two kept poses.
fn posed_man() -> String {
    format!("{MAN}\n[pose.kick]\nleg_left = {{ pitch = 40 }}\n\n[pose.back]\nleg_left = {{ pitch = -40 }}\n")
}

fn conf_frames(frames: &str) -> String {
    format!("function conf(c)\n  c.world.size = {{ 64, 64, 8 }}\n  c.things.man = {{ model = \"man.vvx\", rig = \"humanoid\", frames = {frames} }}\nend\n")
}

/// A kind's frames may name the poses its figure keeps: standing, its
/// idle pose in place of the rig's for the parts it names; walking, a set
/// of two goes from one to the other by the distance walked.
#[test]
fn a_kinds_frames_name_the_poses_its_figure_keeps() {
    let dir = code_world("rig-poses", MAIN, &[("conf.lua", &conf_frames("{ idle = 'kick', walk = { poses = { 'kick', 'back' }, stride = 4 } }")), ("man.vvx", &posed_man())]);
    let mut g = game_in(&dir);
    steps(&mut g, 20);
    assert_eq!(halted(&g), "");
    let still = legs(&g);
    // (Seen facing the camera: the kick's turn about the leg's x as the
    // world sees it.)
    let (axis, angle) = still[1].to_axis_angle();
    assert!((angle.to_degrees() - 40.0).abs() < 0.01 && axis.x.abs() > 0.9999, "standing, the kick: {axis} {}", angle.to_degrees());
    said(&mut g, "world.state.go = true");
    let mut seen = Vec::new();
    for _ in 0..12 {
        steps(&mut g, 1);
        seen.push(legs(&g)[1]);
    }
    // (Facing east now: how far it is turned, either way.)
    let angles: Vec<f32> = seen.iter().map(|q| q.to_axis_angle().1.to_degrees()).collect();
    let (kicks, between) = (angles.iter().filter(|a| (**a - 40.0).abs() < 1.0).count(), angles.iter().filter(|a| **a < 30.0).count());
    assert!(kicks > 0 && between > 0, "walking, from the kick to the back and on through what lies between: {angles:?}");
}

/// A set naming a pose the figure does not keep, or a pose for a model of
/// frames, is a mistake as the game loads.
#[test]
fn a_set_of_poses_the_figure_lacks_is_a_mistake() {
    let dir = code_world("rig-pose-none", MAIN, &[("conf.lua", &conf_frames("{ idle = 'wave' }")), ("man.vvx", &posed_man())]);
    let e = start_error(&dir);
    assert!(e.contains("c.things.man.frames.idle: its model man.vvx keeps no pose called \"wave\" (its poses: kick, back)"), "{e}");
    let frames = "function conf(c)\n  c.world.size = { 64, 64, 8 }\n  c.things.man = { model = \"box.vvx\", frames = { idle = 'wave' } }\nend\n".to_string();
    let dir = code_world("rig-pose-frames", MAIN, &[("conf.lua", &frames), ("box.vvx", BOX)]);
    let e = start_error(&dir);
    assert!(e.contains("c.things.man.frames.idle: \"wave\" names a pose, which a figure of parts keeps"), "{e}");
}

/// On the HUD a model is held on a part of the figure drawn whole before
/// it (`frame:draw`'s `on`), turned as the part is; a part the figure lacks
/// is a mistake.
#[test]
fn a_figure_on_the_hud_holds_a_model() {
    let draw = |held: &str| format!("function on_draw(frame)\n  frame:draw('man.vvx', 10, 10, {{ pose = {{ leg_right = {{ pitch = 40 }} }} }})\n  frame:draw('box.vvx', nil, nil, {{ on = '{held}' }})\nend\n");
    let dir = code_world("hud-hold", &draw("hand_right"), &[("conf.lua", &conf("man.vvx")), ("man.vvx", MAN), ("box.vvx", BOX)]);
    let mut g = game_in(&dir);
    steps(&mut g, 2);
    let hud = |g: &Session<LuaGame>| g.compose(0.0, 16.0 / 9.0, Scene::Play, None).hud_models.iter().map(|m| m.rot).collect::<Vec<_>>();
    let _ = hud(&g);
    let drawn = hud(&g);
    assert_eq!(halted(&g), "");
    assert_eq!(drawn.len(), 4, "three parts and the box: {}", drawn.len());
    assert!(drawn[2].dot(drawn[3]).abs() > 0.9999, "the box turns as the leg: {} {}", drawn[2], drawn[3]);
    let wrong = code_world("hud-hold-tail", &draw("tail"), &[("conf.lua", &conf("man.vvx")), ("man.vvx", MAN), ("box.vvx", BOX)]);
    let mut g = game_in(&wrong);
    steps(&mut g, 2);
    let _ = hud(&g);
    assert!(halted(&g).contains("frame:draw: man.vvx has no part \"tail\" to hold box.vvx"), "{}", halted(&g));
}
