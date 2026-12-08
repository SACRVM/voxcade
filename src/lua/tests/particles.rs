//! `level:particles`: voxels a game's code sends flying.

use super::*;

const FLOOR: &str = "function on_level_start()\n  level:fill(0, 0, 0, 63, 63, 0, \"#808080\")\nend\n";

fn motes(g: &Session<LuaGame>) -> Vec<crate::sim::Particle> {
    g.game.stage.host.sim().particles.clone()
}

/// As many voxels as asked for fly from the point in the colors given in
/// turn, rise, live about their life and are gone; a default call sends
/// eight white ones.
#[test]
fn particles_fly_from_a_point_and_are_gone_after_their_life() {
    let main = format!("{FLOOR}function on_tick()\n  if world.tick == 1 then\n    level:particles({{ 32, 32, 4 }}, {{ count = 12, colors = {{ \"#ff0000\", \"#00ff00\" }}, speed = 10, rise = 30, gravity = 0, life = 1, glow = 1 }})\n  end\n  if world.tick == 200 then level:particles({{ 32, 32, 4 }}) end\nend\n");
    let mut g = game("particles", &main);
    steps(&mut g, 3);
    assert_eq!(halted(&g), "");
    let flying = motes(&g);
    assert_eq!(flying.len(), 12);
    assert_eq!(flying.iter().filter(|p| p.color == [255, 0, 0, 255]).count(), 6, "the colors in turn");
    assert!(flying.iter().all(|p| p.look().1 == 1.0), "glowing as asked");
    steps(&mut g, 20);
    assert!(motes(&g).iter().all(|p| p.pos.z > 8.0), "they rise: {:?}", motes(&g).iter().map(|p| p.pos.z).collect::<Vec<_>>());
    steps(&mut g, 90);
    assert!(motes(&g).is_empty(), "gone after their life (a second, a third more at most)");
    steps(&mut g, 90);
    assert_eq!(motes(&g).len(), 8, "eight unless said");
    assert!(motes(&g).iter().all(|p| p.color == [255; 4]));
}

/// They take none of the game's random numbers: a run with sparks rolls
/// what it rolls without them.
#[test]
fn particles_take_none_of_the_games_random_numbers() {
    let roll = "  if world.tick == 30 then world.state.rolled = math.random(1000000) end\n";
    let with = format!("{FLOOR}function on_tick()\n  level:particles({{ 32, 32, 4 }}, {{ count = 3 }})\n{roll}end\n");
    let without = format!("{FLOOR}function on_tick()\n{roll}end\n");
    let (mut a, mut b) = (game("particles-roll", &with), game("particles-plain", &without));
    steps(&mut a, 40);
    steps(&mut b, 40);
    assert_eq!(halted(&a), "");
    assert!(!state(&mut a, "rolled").is_empty());
    assert_eq!(state(&mut a, "rolled"), state(&mut b, "rolled"));
}

/// A word it does not know and a number out of its range are mistakes
/// that say what it takes.
#[test]
fn what_particles_cannot_take_is_a_mistake() {
    for (options, says) in [
        ("{ amount = 3 }", "level:particles: no 'amount' (it takes count, color, colors, speed, rise, spread, gravity, life, glow, fade)"),
        ("{ count = 0 }", "level:particles: count is from 1 to 200, not 0"),
        ("{ life = 60 }", "level:particles: life is from 0.05 to 10, not 60"),
        ("{ fade = 1 }", "level:particles: fade is true or false"),
        ("{ colors = {} }", "level:particles: colors is a list of one color at least"),
    ] {
        let main = format!("{FLOOR}function on_tick()\n  level:particles({{ 32, 32, 4 }}, {options})\nend\n");
        let mut g = game("particles-mistake", &main);
        steps(&mut g, 2);
        assert!(halted(&g).contains(says), "{options}: {}", halted(&g));
    }
}
