//! The camera the player turns round the point it looks at
//! (`c.camera.orbit`, `world.state.camera`): the ground taken hold of stays
//! under the pointer, the keys turn it, its ranges hold, and what the
//! ready-made rules and the picture read follows it.

use super::*;
use crate::input::{Met, Pointer};

/// A field from above, the camera resting over its middle (64, 64).
const ORBIT: &str = r#"
function on_level_start()
  level:fill(0, 0, 0, 127, 127, 0, 1)
  level.camera:look_at(64, 64)
end
"#;

fn orbiting(name: &str, orbit: &str) -> crate::scratch::Scratch {
    let dir = crate::scratch::Scratch::new(&format!("orbit-{name}"));
    let conf = format!(
        "function conf(c)\n  c.world.size = {{ 128, 128, 16 }}\n  c.pointer = \"system\"\n  c.camera.pitch = 60\n  c.actions = {{ \"turn\", \"turn_left\", \"turn_right\", \"near\", \"far\" }}\n  c.keys = {{ turn = {{ \"mouse_right\" }}, turn_left = {{ \"Q\" }}, turn_right = {{ \"E\" }}, near = {{ \"wheel_up\" }}, far = {{ \"wheel_down\" }} }}\n  c.camera.orbit = {orbit}\nend\n"
    );
    std::fs::write(dir.join("conf.lua"), conf).unwrap();
    std::fs::write(dir.join("main.lua"), ORBIT).unwrap();
    dir
}

const ALL: &str = r#"{ grab = "turn", left = "turn_left", right = "turn_right", speed = 90, pitch = { 30, 80 }, zoom = { 0.5, 2 }, zoom_in = "near", zoom_out = "far" }"#;

/// The ground `bearing` degrees round the middle (counter-clockwise from
/// east, seen from above), 40 voxels out, as a picture at `seen` yaw
/// answered it; `y` where the pointer is up and down the HUD.
fn pointing(g: &Session<LuaGame>, bearing: f32, seen: f32, y: i32, held: bool) -> Input {
    let (s, c) = bearing.to_radians().sin_cos();
    let at = [((64.0 + 40.0 * c) * 16.0) as i32, ((64.0 + 40.0 * s) * 16.0) as i32, 16];
    let picture = g.point(10.0, 10.0, 16.0 / 9.0).picture;
    let met = Met { thing: None, part: None, area: 0, at: Some((at, 4)) };
    let pointer = Pointer { x: 100, y, picture, panel: None, level: Some(met), press: false, seen_yaw: Some(crate::input::yaw_hundredths(seen)) };
    Input { pointer: Some(Box::new(pointer)), actions: held as u32, ..Input::default() }
}

fn yaw(g: &mut Session<LuaGame>) -> f32 {
    let s = said(g, "return world.state.camera.yaw");
    s.parse().unwrap_or_else(|_| panic!("{s}"))
}

fn near(a: f32, b: f32) -> bool {
    ((a - b + 180.0).rem_euclid(360.0) - 180.0).abs() < 0.05
}

/// The ground taken hold of goes round with the pointer: the camera turns
/// by the angle the pointer went round the middle since the tick before,
/// on the screen (the ground's bearing and the yaw of the picture that
/// answered), so a late answer (an older picture over the network) turns
/// it no further; a reading gone astray turns it 20 degrees at most, and
/// one too near the middle none; still, it stays still; let go, it stays.
#[test]
fn the_ground_taken_hold_of_goes_round_with_the_pointer() {
    let dir = orbiting("grip", ALL);
    let mut g = game_in(&dir);
    assert_eq!(yaw(&mut g), 0.0, "the game's camera at first");
    g.step(&pointing(&g, -90.0, 0.0, 50, true));
    assert_eq!(yaw(&mut g), 0.0, "taking hold turns nothing");
    // The pointer went 10 degrees round.
    g.step(&pointing(&g, -80.0, 0.0, 50, true));
    assert!(near(yaw(&mut g), 10.0), "turned by 10: {}", yaw(&mut g));
    // The picture turned so has the held ground under the pointer again.
    g.step(&pointing(&g, -90.0, 10.0, 50, true));
    assert!(near(yaw(&mut g), 10.0), "held still: {}", yaw(&mut g));
    // An answer from an older picture says the same place: no further.
    g.step(&pointing(&g, -80.0, 0.0, 50, true));
    assert!(near(yaw(&mut g), 10.0), "a late answer: {}", yaw(&mut g));
    // A reading half round the board: no leap, 20 degrees at most.
    g.step(&pointing(&g, 80.0, 10.0, 50, true));
    assert!(near(yaw(&mut g), 30.0), "20 at most: {}", yaw(&mut g));
    // Slowly, a tenth of a degree a tick, it adds up.
    for i in 1..=30 {
        g.step(&pointing(&g, 60.0 + i as f32 * 0.1, 30.0, 50, true));
    }
    assert!(near(yaw(&mut g), 33.0), "a slow drag adds up: {}", yaw(&mut g));
    let now = yaw(&mut g);
    assert_eq!(g.camera().yaw, now, "the picture's yaw");
    // Up and down the HUD tips it, within its range.
    g.step(&pointing(&g, 60.0, 33.0, 40, true));
    assert_eq!(said(&mut g, "return world.state.camera.pitch"), "54");
    for _ in 0..10 {
        g.step(&pointing(&g, 60.0, 33.0, 0, true));
    }
    assert_eq!(said(&mut g, "return world.state.camera.pitch"), "30", "no lower than its range");
    // Let go: nothing turns, the hold is gone.
    g.step(&pointing(&g, 0.0, 33.0, 0, false));
    g.step(&pointing(&g, 10.0, 33.0, 0, true));
    assert!(near(yaw(&mut g), 33.0), "a new hold turns nothing at first: {}", yaw(&mut g));
}

/// Let go of while it goes round, the ground spins on and slows down as
/// a turntable does; held still before letting go it stops; taken hold of
/// again or turned by a key it stops at once.
#[test]
fn a_flick_spins_on_and_slows_down() {
    let dir = orbiting("flick", ALL);
    let mut g = game_in(&dir);
    // A flick: 5 degrees a tick, then let go.
    let mut seen = 0.0;
    g.step(&pointing(&g, -90.0, seen, 50, true));
    for _ in 0..6 {
        g.step(&pointing(&g, -90.0 + 5.0, seen, 50, true));
        seen = yaw(&mut g);
    }
    let held = yaw(&mut g);
    assert!((held - 30.0).abs() < 1.0, "turned by the drag: {held}");
    g.step(&pointing(&g, 0.0, seen, 50, false));
    let one = yaw(&mut g) - held;
    assert!(one > 4.0 && one <= 5.0, "spins on at the drag's speed: {one}");
    let mut last = one;
    let mut before = yaw(&mut g);
    for _ in 0..20 {
        g.step(&Input::default());
        let now = yaw(&mut g);
        let step = now - before;
        assert!(step > 0.0 && step < last, "slows down: {step} after {last}");
        (last, before) = (step, now);
    }
    for _ in 0..200 {
        g.step(&Input::default());
    }
    let rest = yaw(&mut g);
    g.step(&Input::default());
    assert_eq!(yaw(&mut g), rest, "and stops");
    assert!(rest - held > 50.0 && rest - held < 120.0, "a flick of 5 a tick goes on some 80: {}", rest - held);
    // Taken hold of again, it stops at once.
    let mut seen = rest;
    g.step(&pointing(&g, -90.0, seen, 50, true));
    for _ in 0..4 {
        g.step(&pointing(&g, -90.0 + 5.0, seen, 50, true));
        seen = yaw(&mut g);
    }
    g.step(&pointing(&g, 0.0, seen, 50, false));
    let spun = yaw(&mut g);
    g.step(&pointing(&g, -90.0, spun, 50, true));
    assert_eq!(yaw(&mut g), spun, "a hold catches the spin");
    // Held still before letting go: no spin.
    for _ in 0..12 {
        g.step(&pointing(&g, -90.0, spun, 50, true));
    }
    g.step(&pointing(&g, 0.0, spun, 50, false));
    g.step(&Input::default());
    assert_eq!(yaw(&mut g), spun, "held still, let go: still");
    // A key stops a spin.
    let mut seen = spun;
    g.step(&pointing(&g, -90.0, seen, 50, true));
    for _ in 0..4 {
        g.step(&pointing(&g, -90.0 + 5.0, seen, 50, true));
        seen = yaw(&mut g);
    }
    g.step(&pointing(&g, 0.0, seen, 50, false));
    g.step(&Input { actions: 1 << 1, ..Input::default() });
    let keyed = yaw(&mut g);
    g.step(&Input::default());
    assert_eq!(yaw(&mut g), keyed, "a key stops the spin");
}

/// The keys turn it at its speed, the zoom steps within its range, and a
/// yaw the script writes into `world.state.camera` is the camera's, the
/// ready-made rules' (`Sim::yaw`) and `level.camera.yaw`.
#[test]
fn the_keys_and_the_script_turn_it() {
    let dir = orbiting("keys", ALL);
    let mut g = game_in(&dir);
    for _ in 0..60 {
        g.step(&Input { actions: 1 << 1, ..Input::default() });
    }
    assert!(near(yaw(&mut g), 270.0), "90 degrees a second to the left: {}", yaw(&mut g));
    for _ in 0..10 {
        g.step(&Input { actions: 1 << 3, ..Input::default() });
        g.step(&Input::default());
    }
    assert_eq!(said(&mut g, "return world.state.camera.zoom"), "2", "no nearer than its range");
    assert_eq!(g.camera().view_width * 2.0, g.cfg.camera.view_width, "nearer shows less");
    said(&mut g, "world.state.camera.yaw = 135");
    g.step(&Input::default());
    assert_eq!(g.camera().yaw, 135.0);
    assert_eq!(g.game.sim().yaw(), 135.0);
    assert_eq!(said(&mut g, "return level.camera.yaw"), "135");
}

/// Kept and brought back, a hold plays on the same.
#[test]
fn a_hold_is_kept_by_a_snapshot() {
    let dir = orbiting("snapshot", ALL);
    let mut g = game_in(&dir);
    g.step(&pointing(&g, -90.0, 0.0, 50, true));
    let kept = g.snapshot().unwrap();
    let on = |g: &mut Session<LuaGame>| {
        g.step(&pointing(g, -70.0, 0.0, 50, true));
        g.step(&pointing(g, -80.0, 20.0, 45, true));
        (g.game.state_hash(), yaw(g))
    };
    let first = on(&mut g);
    g.restore(&kept);
    assert_eq!(on(&mut g), first);
}

/// A camera seen from the side cannot orbit, an action the game lacks is
/// named, and an orbit that nothing turns is a mistake.
#[test]
fn an_orbit_the_game_cannot_turn_is_a_mistake() {
    let side = orbiting("side", r#"{ left = "turn_left" }"#);
    std::fs::write(side.join("conf.lua"), std::fs::read_to_string(side.join("conf.lua")).unwrap().replace("c.camera.pitch = 60", "c.camera.pitch = 0")).unwrap();
    assert!(start_error(&side).contains("seen from above only"), "{}", start_error(&side));
    let unknown = orbiting("unknown", r#"{ grab = "trun" }"#);
    assert!(start_error(&unknown).contains("c.camera.orbit.grab = \"trun\""), "{}", start_error(&unknown));
    assert!(start_error(&unknown).contains("\"turn\""), "the one meant: {}", start_error(&unknown));
    let idle = orbiting("idle", "{ speed = 60 }");
    assert!(start_error(&idle).contains("nothing turns it"), "{}", start_error(&idle));
}

/// A game without an orbit carries no turn in its pointer and turns as
/// before.
#[test]
fn without_an_orbit_nothing_is_new() {
    let dir = folder("no-orbit", "function on_tick() end\n");
    let g = game_in(&dir);
    assert_eq!(g.point(10.0, 10.0, 16.0 / 9.0).seen_yaw, None);
    assert!(g.game.sim().orbit.is_none());
}

/// Between two ticks the picture turns the short way round, and at the
/// tick it is the tick's camera exactly.
#[test]
fn the_picture_glides_the_short_way_round() {
    use crate::sim::{Orbiting, Turned};
    let o = Orbiting { before: Turned { yaw: 350.0, pitch: 40.0, zoom: 1.0 }, now: Turned { yaw: 10.0, pitch: 50.0, zoom: 2.0 } };
    let half = o.at(0.5);
    assert!(near(half.yaw, 0.0) && half.pitch == 45.0 && half.zoom == 1.5, "{half:?}");
    assert_eq!(o.at(1.0), o.now);
}
