//! `level:particles`: voxels a game's code sends flying; a kind's and a
//! level's piece's `particles`: voxels a thing sends as long as it lives.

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
        ("{ amount = 3 }", "level:particles: no 'amount' (it takes count, color, colors, speed, rise, spread, gravity, life, glow, fade, bounce, way, cone)"),
        ("{ bounce = 2 }", "level:particles: bounce is from 0 to 1, not 2"),
        ("{ way = { 0, 0, 0 } }", "level:particles: way is a way they fly, { x, y, z }, not nowhere"),
        ("{ way = 3 }", "level:particles: way is the way they fly, { x, y, z }"),
        ("{ cone = \"wide\" }", "level:particles: cone is a number"),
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

/// With `bounce` a voxel that meets the level keeps that share of its
/// speed and flies on; without, it is gone there.
#[test]
fn particles_bounce_off_the_level_or_are_gone_there() {
    let main = |bounce: &str| format!("{FLOOR}function on_tick()\n  if world.tick == 1 then\n    level:particles({{ 32, 32, 10 }}, {{ count = 10, way = {{ 0, 0, -1 }}, cone = 20, speed = 40, life = 3, fade = false{bounce} }})\n  end\nend\n");
    let (mut gone, mut hopping) = (game("particles-gone", &main("")), game("particles-bounce", &main(", bounce = 0.5")));
    steps(&mut gone, 3);
    assert_eq!(motes(&gone).len(), 10);
    steps(&mut gone, 60);
    assert!(motes(&gone).is_empty(), "gone where they met the floor");
    steps(&mut hopping, 63);
    assert_eq!(halted(&hopping), "");
    let flying = motes(&hopping);
    assert_eq!(flying.len(), 10, "all still there");
    assert!(flying.iter().all(|p| p.pos.z >= 1.0 && p.pos.z < 10.0), "over the floor: {:?}", flying.iter().map(|p| p.pos.z).collect::<Vec<_>>());
    steps(&mut hopping, 120);
    assert!(motes(&hopping).iter().all(|p| p.pos.z >= 1.0 && p.pos.z < 3.0), "come to rest on it: {:?}", motes(&hopping).iter().map(|p| p.pos.z).collect::<Vec<_>>());
}

/// With a `way` they fly that way within the cone round it, and rise only
/// if the game says so.
#[test]
fn particles_fly_a_way_within_their_cone() {
    let main = format!("{FLOOR}function on_tick()\n  if world.tick == 1 then\n    level:particles({{ 10, 32, 8 }}, {{ count = 40, way = {{ 1, 0, 0 }}, cone = 20, speed = 40, gravity = 0, life = 2 }})\n  end\nend\n");
    let mut g = game("particles-way", &main);
    steps(&mut g, 31);
    assert_eq!(halted(&g), "");
    let flying = motes(&g);
    assert_eq!(flying.len(), 40);
    for p in &flying {
        let d = p.pos - glam::Vec3::new(10.0, 32.0, 8.0);
        // Half the speed at least for half a second, within 10 degrees
        // (a little more: the air slows them across, not up or down).
        assert!(d.x > 7.0, "along the way: {d}");
        assert!(d.y.hypot(d.z) <= d.x * 0.22, "within the cone: {d}");
    }
    assert!(flying.iter().any(|p| (p.pos.y - 32.0).abs() > 0.3), "and not all on one line");
}

/// A game with a kind `torch` that sends voxels, one of them spawned.
fn torch_game(name: &str, particles: &str) -> crate::scratch::Scratch {
    let dir = folder(name, &format!("{FLOOR}function on_level_start()\n  level:fill(0, 0, 0, 63, 63, 0, \"#808080\")\n  level:spawn(\"torch\", 32.5, 32.5)\nend\n"));
    std::fs::write(dir.join("conf.lua"), CONF.replace("c.things.miner = {}", &format!("c.things.torch = {{ fixed = true, particles = {particles} }}"))).unwrap();
    dir
}

/// A kind's `particles`: every thing of it sends `rate` voxels a second
/// from `at` as long as it lives, without a line of code;
/// `thing.state.particles = false` switches one off, nil on again.
#[test]
fn a_kinds_things_send_particles_as_long_as_they_live() {
    let dir = torch_game("torch", "{ rate = 30, at = { 0, 0, 4 }, speed = 0, rise = 0, gravity = 0, life = 8, color = \"#ffb040\" }");
    let mut g = game_in(&dir);
    steps(&mut g, 61);
    assert_eq!(halted(&g), "");
    let flying = motes(&g);
    assert!((29..=31).contains(&flying.len()), "thirty a second: {}", flying.len());
    assert!(flying.iter().all(|p| p.pos.distance(glam::Vec3::new(32.5, 32.5, 5.5)) < 0.01 && p.color == [255, 176, 64, 255]), "from its place: {:?}", flying[0].pos);
    said(&mut g, "level:things('torch')[1].state.particles = false");
    steps(&mut g, 60);
    assert_eq!(motes(&g).len(), flying.len(), "switched off: no more");
    said(&mut g, "level:things('torch')[1].state.particles = nil");
    steps(&mut g, 60);
    assert!(motes(&g).len() >= flying.len() + 29, "on again: {}", motes(&g).len());
    // Gone with its thing.
    said(&mut g, "level:things('torch')[1]:remove()");
    steps(&mut g, 2);
    let after = motes(&g).len();
    steps(&mut g, 30);
    assert_eq!(motes(&g).len(), after);
}

/// Its `at` and its `way` turn round with the thing.
#[test]
fn an_emitters_place_and_way_turn_with_its_thing() {
    let dir = torch_game("torch-turned", "{ rate = 60, at = { 0, 3, 0 }, way = { 0, 1, 0 }, cone = 0, speed = 20, gravity = 0, life = 0.5 }");
    let mut g = game_in(&dir);
    said(&mut g, "level:things('torch')[1]:face({ 1, 0 })");
    steps(&mut g, 20);
    assert_eq!(halted(&g), "");
    let flying = motes(&g);
    assert!(!flying.is_empty());
    assert!(flying.iter().all(|p| p.pos.x >= 35.4 && (p.pos.y - 32.5).abs() < 0.01), "ahead of it, east: {:?}", flying.iter().map(|p| p.pos).collect::<Vec<_>>());
}

/// What a kind's `particles` cannot take is a mistake naming the kind.
#[test]
fn what_a_kinds_particles_cannot_take_is_a_mistake() {
    for (particles, says) in [
        ("{ speed = 3 }", "c.things.torch.particles: rate is missing"),
        ("{ rate = 0 }", "c.things.torch.particles: rate is how many a second, 0.1 to 600"),
        ("{ rate = 5, count = 3 }", "c.things.torch.particles: count is level:particles'"),
        ("{ rate = 5, sped = 3 }", "c.things.torch.particles: no 'sped'"),
        ("{ rate = 5, life = 99 }", "c.things.torch.particles: life is from 0.05 to 10, not 99"),
    ] {
        let dir = torch_game("torch-mistake", particles);
        assert!(start_error(&dir).contains(says), "{particles}: {}", start_error(&dir));
    }
}

/// A level's piece takes the same table in its file: it sends voxels from
/// where it stands, switched off by its state; the file's mistakes say
/// their line, and the level writes it back.
#[test]
fn a_levels_piece_sends_particles() {
    let level = ROOM.replace("light = { at = [0, 0, 3], radius = 30, color = \"#ff8000\" }", "light = { at = [0, 0, 3], radius = 30, color = \"#ff8000\" }\nparticles = { rate = 60, at = [0, 0, 3], speed = 0, rise = 0, gravity = 0, life = 5 }");
    let dir = pieces_folder("sparks", "", &level, "function on_tick() end\n");
    let mut g = game_in(&dir);
    steps(&mut g, 31);
    assert_eq!(halted(&g), "");
    let flying = motes(&g);
    assert!((29..=31).contains(&flying.len()), "sixty a second: {}", flying.len());
    assert!(flying.iter().all(|p| p.pos.distance(glam::Vec3::new(40.5, 30.5, 15.5)) < 0.01), "{:?}", flying[0].pos);
    said(&mut g, "level:thing('lamp').state.particles = false");
    steps(&mut g, 30);
    assert_eq!(motes(&g).len(), flying.len());
    // Read and written back.
    let read = crate::grid::GridLevel::from_text(&level).unwrap();
    let written = read.to_text();
    assert!(written.contains("particles = { at = [0, 0, 3], gravity = 0, life = 5, rate = 60, rise = 0, speed = 0 }"), "{written}");
    assert_eq!(crate::grid::GridLevel::from_text(&written).unwrap().things, read.things);
    for (line, says) in [
        ("particles = { rate = 5, sped = 1 }", "particles: no 'sped'"),
        ("particles = 5", "particles must be a table"),
        ("particles = { speed = 5 }", "particles: rate is missing"),
    ] {
        let wrong = ROOM.replace("light = { at = [0, 0, 3], radius = 30, color = \"#ff8000\" }", line);
        let why = format!("{:#}", crate::grid::GridLevel::from_text(&wrong).unwrap_err());
        assert!(why.contains(says) && why.contains("line 14"), "{line}: {why}");
    }
}
