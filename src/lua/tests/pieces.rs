//! Levels of pieces: models set down, lights, areas, solid pieces, poses.

use super::*;

/// A piece is a thing of the kind "piece" that stays exactly where the
/// level's file puts it (in the air too), found by its name, facing its
/// way, as tall as its model; a level file saved while playing sets them
/// down again where it says.
#[test]
fn pieces_stay_put_and_are_found_by_name() {
    let dir = pieces_folder("put", "", ROOM, "function on_tick() player:walk(input.dir, 40) end\n");
    let mut g = game_in(&dir);
    steps(&mut g, 60);
    assert_eq!(halted(&g), "");
    assert_eq!(said(&mut g, "level:thing('lamp').z == 12 and level:thing('lamp').x == 40.5 and level:thing('lamp').y == 30.5"), "true", "where its pivot stands, in the air");
    assert_eq!(said(&mut g, "level:thing('stove').kind"), "\"piece\"");
    assert_eq!(said(&mut g, "level:thing('stove').facing.x"), "1", "facing east");
    assert_eq!(said(&mut g, "level:thing('moon').name"), "\"moon\"");
    assert_eq!(said(&mut g, "#level:things('piece')"), "3", "every piece, the light alone too");
    assert!(said(&mut g, "level:spawn('piece', 4, 4)").contains("spawn a kind of c.things"));
    let inspect = g.game.inspect();
    let lamp = inspect["things"].as_array().unwrap().iter().find(|t| t["name"] == "lamp").unwrap().clone();
    assert_eq!((lamp["kind"].as_str(), lamp["model"].as_str(), lamp["state"]["light"].as_f64()), (Some("piece"), Some("box.vvx"), Some(1.0)), "{lamp}");
    // Saved anew while playing: the lamp hangs higher.
    std::fs::write(dir.join("levels/room.toml"), ROOM.replace("at = [40, 30, 12]", "at = [40, 30, 20]")).unwrap();
    g.reload(&dir.join("levels/room.toml")).unwrap();
    steps(&mut g, 2);
    assert_eq!(said(&mut g, "level:thing('lamp').z"), "20.0");
}

/// The lights the picture has near a point (within half a voxel).
fn lights_at(frame: &crate::render::FrameData, at: glam::Vec3) -> Vec<[f32; 3]> {
    frame.lights.iter().filter(|l| l.pos.distance(at) < 0.6).map(|l| l.color).collect()
}

/// `thing.state.light` is how bright a piece's light shines (1 at first,
/// 0 off): the picture's light follows it, a number out of 0 to 1 is a
/// mistake, and it is kept by a snapshot and by a save.
#[test]
fn a_pieces_light_follows_its_state() {
    let mut g = game_in(&pieces_folder("light", "", ROOM, ""));
    let frame = |g: &Session<LuaGame>| g.compose(0.0, 16.0 / 9.0, Scene::Play, None);
    // The lamp's light 3 voxels over its pivot, the middle of the voxel.
    let at = glam::Vec3::new(40.5, 30.5, 15.5);
    assert_eq!(lights_at(&frame(&g), at), [[1.0, 128.0 / 255.0, 0.0]]);
    assert_eq!(said(&mut g, "level:thing('lamp').state.light"), "1.0");
    let hash = g.game.state_hash();
    said(&mut g, "level:thing('lamp').state.light = 0.5");
    assert_ne!(g.game.state_hash(), hash, "the light is part of the game");
    assert_eq!(lights_at(&frame(&g), at), [[0.5, 64.0 / 255.0, 0.0]]);
    let kept = g.snapshot().unwrap();
    said(&mut g, "level:thing('lamp').state.light = 0");
    assert!(lights_at(&frame(&g), at).is_empty(), "off");
    assert!(said(&mut g, "level:thing('lamp').state.light = 2").contains("0 (off) to 1, not 2"));
    assert!(said(&mut g, "level:thing('lamp').state.light = 'on'").contains("not a string"));
    g.restore(&kept);
    assert_eq!(said(&mut g, "level:thing('lamp').state.light"), "0.5", "a snapshot keeps it");
    said(&mut g, "world:save(1)");
    said(&mut g, "level:thing('lamp').state.light = 1");
    said(&mut g, "world:load(1)");
    assert_eq!(halted(&g), "");
    assert_eq!(said(&mut g, "level:thing('lamp').state.light"), "0.5", "a save keeps it");
    assert_eq!(said(&mut g, "level:thing('stove').state.light"), "nil", "a piece without a light has none");
}

/// An area holds a thing standing in it (where its feet are) or a point,
/// a point without z at any height; it is only to read.
#[test]
fn an_area_holds_a_thing_or_a_point() {
    let mut g = game_in(&pieces_folder("area", "", ROOM, ""));
    for (line, says) in [
        ("level.areas.corner:holds(player)", "false"),
        ("level.areas.corner:holds({ x = 15.9, y = 0, z = 19 })", "true"),
        ("level.areas.corner:holds({ x = 16, y = 0, z = 0 })", "false"),
        ("level.areas.corner:holds({ x = 5, y = 5 })", "true"),
        ("level.areas.corner:holds({ x = 5, y = 5, z = 20 })", "false"),
        ("level.areas.corner:holds(level:thing('moon'))", "false"),
        ("level.areas.corner.size.x + level.areas.corner.x", "16.0"),
        ("level.areas.nowhere", "nil"),
    ] {
        assert_eq!(said(&mut g, line), says, "{line}");
    }
    said(&mut g, "player:place(8, 8)");
    assert_eq!(said(&mut g, "level.areas.corner:holds(player)"), "true");
    assert!(said(&mut g, "level.areas.corner = 1").contains("only to read"), "{}", said(&mut g, "level.areas.corner = 1"));
}

/// A level of blocks holds pieces as well, set down from the grid's low
/// corner like its things; the ready-made rules' games have them too.
#[test]
fn a_level_of_blocks_holds_pieces_too() {
    let dir = platformer_levels("blocks-pieces", "", "", &[]);
    std::fs::write(dir.join("box.vvx"), BOX).unwrap();
    let path = dir.join("levels/a.toml");
    let text = std::fs::read_to_string(&path).unwrap() + "\n[[thing]]\nname = \"sign\"\nmodel = \"box.vvx\"\nat = [9, 2, 10]\nlight = { radius = 20 }\n";
    std::fs::write(&path, text).unwrap();
    let mut g = game_in(&dir);
    steps(&mut g, 30);
    assert_eq!(halted(&g), "");
    assert_eq!(said(&mut g, "level:thing('sign').z == 10 and level:thing('sign').kind == 'piece'"), "true", "it stays in the air");
    assert_eq!(said(&mut g, "level:thing('sign').state.light"), "1.0");
    assert_eq!(said(&mut g, "#level:things('hero')"), "0", "the hero's marker is the player still");
}

/// Lights past the 16 the scene's shader takes (`render::FORWARD_LIGHTS`)
/// are all in the picture, the nearest the middle of the view first (the
/// lamps' pass draws them).
#[test]
fn more_than_sixteen_lights_are_all_in_the_picture() {
    let mut level = ROOM.to_string();
    for i in 0..20 {
        level += &format!("\n[[thing]]\nat = [{}, 10, 2]\nlight = {{ radius = 10 }}\n", 2 + i * 3);
    }
    let g = game_in(&pieces_folder("many-lights", "", &level, ""));
    let frame = g.compose(0.0, 16.0 / 9.0, Scene::Play, None);
    let at = |x: f32| frame.lights.iter().position(|l| (l.pos.x - x).abs() < 0.6 && l.pos.y == 10.5);
    assert!(at(2.5).is_some() && at(59.5).is_some() && at(32.5).is_some(), "every one: {:?}", frame.lights.iter().map(|l| l.pos).collect::<Vec<_>>());
    assert!(at(32.5) < at(2.5), "the nearest the middle first");
}

/// A piece turned off the quarter turns (`rotation = 30`) is the game's
/// choice: in a game on the grid the level does not load, and the mistake
/// names the things and both ways out; with `c.camera.rotates = "free"` it
/// faces its bearing. A quarter turn written as degrees is on the grid.
#[test]
fn free_turns_are_the_games_choice() {
    let turned = ROOM.replace("facing = \"east\"", "rotation = 30");
    let e = start_error(&pieces_folder("turned", "", &turned, ""));
    assert!(e.contains("'stove' (line 5)") && e.contains("sets things on the grid") && e.contains("c.camera.rotates = \"free\"") && e.contains("editor"), "{e}");
    let mut g = game_in(&pieces_folder("turned-free", "  c.camera.rotates = \"free\"\n", &turned, ""));
    assert_eq!(halted(&g), "");
    assert_eq!(said(&mut g, "level:thing('stove').facing.y"), "1", "its nearest way, north");
    let quarter = ROOM.replace("facing = \"east\"", "rotation = 90");
    let mut g = game_in(&pieces_folder("turned-quarter", "", &quarter, ""));
    assert_eq!(said(&mut g, "level:thing('stove').facing.x"), "1", "90 is east, on the grid");
}

/// A piece's model is the game's file: one missing stops the game as it
/// loads, naming the level's file and the line; a game's own kind may not
/// be called piece.
#[test]
fn a_pieces_model_is_checked_at_load() {
    let e = start_error(&pieces_folder("no-model", "", &ROOM.replace("model = \"box.vvx\"\nat = [40", "model = \"lamp.vvx\"\nat = [40"), ""));
    assert!(e.contains("room.toml") && e.contains("line 11") && e.contains("lamp.vvx"), "{e}");
    let e = start_error(&pieces_folder("own-piece", "  c.things.piece = {}\n", ROOM, ""));
    assert!(e.contains("c.things.piece") && e.contains("engine's own kind"), "{e}");
}

/// A game that begins in a room of pieces has a scenario there (the lamp
/// off, the player by the corner), and a run begun from it, the lamp
/// switched on and off with a key, plays back the same.
#[test]
fn a_run_in_a_room_of_pieces_plays_back_the_same() {
    let main = "function on_tick()\n  player:walk(input.dir, 40)\n  local lamp = level:thing('lamp')\n  if input:pressed('jump') then lamp.state.light = lamp.state.light > 0 and 0 or 0.75 end\n  if level.areas.corner:holds(player) then world.state.cornered = true end\nend\n";
    let dir = pieces_folder("replay", "  c.actions = { \"jump\" }\n", ROOM, main);
    std::fs::create_dir_all(dir.join("scenarios")).unwrap();
    std::fs::write(dir.join("scenarios/lamp_off.lua"), "return {\n  about = \"the lamp off, the player by the corner\",\n  setup = function()\n    level:thing('lamp').state.light = 0\n    player:place(20, 20)\n  end,\n}\n").unwrap();
    let mut g = game_in(&dir);
    g.start_scenario("lamp_off").unwrap();
    let mut recorder = crate::replay::Recorder::default();
    for tick in 0..240 {
        let mut input = Input { left: (20..60).contains(&tick), down: (20..50).contains(&tick), ..Input::default() };
        input.hold(0, tick == 100 || tick == 160 || tick == 200);
        g.step(&input);
        g.look();
        recorder.record(&g);
    }
    assert_eq!(halted(&g), "");
    assert_eq!(state(&mut g, "cornered"), format!("{:?}", crate::lua::Value::Bool(true)), "the player walked into the area");
    assert_eq!(said(&mut g, "level:thing('lamp').state.light"), "0.75");
    let replay = recorder.replay(&g).unwrap();
    assert!(replay.scenario.as_deref() == Some("lamp_off"));
    assert!(matches!(crate::replay::play_through::<LuaGame>(&dir, &replay).unwrap(), crate::replay::Verdict::Same));
}

/// A slab 20 across, 20 deep and 4 high, its pivot in the middle of its
/// floor (cells -10 to 9 across and deep).
const SLAB: &str = "format = \"voxcade voxel 1\"\nsize = [20, 20, 4]\n\n[palette]\na = { color = \"#806040\" }\n\n[[frame]]\nlayers = \"\"\"\naaaaaaaaaaaaaaaaaaaa *20\n*4\n\"\"\"\n";

/// A piece with two lights (a flame and its glow) shines with both, each
/// from its own place, turning with the piece; `thing.state.light` dims
/// them together.
#[test]
fn a_pieces_lights_dim_together() {
    let level = ROOM.replace("light = { at = [0, 0, 3], radius = 30, color = \"#ff8000\" }", "lights = [\n  { at = [0, 0, 3], radius = 10, color = \"#ff8000\" },\n  { at = [1, 0, 3], radius = 30, color = \"#ffffff\" },\n]");
    let mut g = game_in(&pieces_folder("two-lights", "", &level, ""));
    assert_eq!(halted(&g), "");
    let frame = |g: &Session<LuaGame>| g.compose(0.0, 16.0 / 9.0, Scene::Play, None);
    let (flame, glow) = (glam::Vec3::new(40.5, 30.5, 15.5), glam::Vec3::new(39.5, 30.5, 15.5));
    assert_eq!((lights_at(&frame(&g), flame), lights_at(&frame(&g), glow)), (vec![[1.0, 128.0 / 255.0, 0.0]], vec![[1.0; 3]]), "facing south, the model's +x is the camera's left");
    said(&mut g, "level:thing('lamp').state.light = 0.5");
    assert_eq!((lights_at(&frame(&g), flame), lights_at(&frame(&g), glow)), (vec![[0.5, 64.0 / 255.0, 0.0]], vec![[0.5; 3]]));
    assert_eq!(frame(&g).lights.len(), 3, "the lamp's two and the moon");
}

/// A solid piece holds a body up (in the air too) and stops it, exactly
/// where its model is drawn; taken away (`thing:remove`), its voxels let
/// everything through at the tick's end; a snapshot brings it back; the
/// world's own voxels stay empty there and it is no part of a blast.
#[test]
fn a_solid_piece_holds_bodies_up_and_stops_them() {
    let level = "format = \"voxcade level 1\"\nsize = [64, 64, 40]\n\n[[thing]]\nname = \"table\"\nmodel = \"slab.vvx\"\nat = [32, 32, 10]\nsolid = true\n\n[[thing]]\nname = \"wall\"\nmodel = \"slab.vvx\"\nat = [32, 10, 0]\nsolid = true\n\n[[place]]\nname = \"start\"\nat = [30, 30, 30]\n";
    let dir = pieces_folder("solid", "", level, "function on_tick() player:walk(input.dir, 40) end\n");
    std::fs::write(dir.join("slab.vvx"), SLAB).unwrap();
    let mut g = game_in(&dir);
    steps(&mut g, 90);
    assert_eq!(halted(&g), "");
    assert_eq!(said(&mut g, "player.z"), "14.0", "standing on the table's top");
    assert_eq!(said(&mut g, "level:solid(32, 32, 13)"), "true");
    assert_eq!(said(&mut g, "level:voxel(32, 32, 13)"), "0", "no voxel of the world: the model draws it");
    // Facing south (as a piece does unless its file says), an even size
    // flipped: cells -9 to 10 from the pivot, as it is drawn.
    assert_eq!(said(&mut g, "level:solid(22, 32, 13)") + &said(&mut g, "level:solid(23, 32, 13)") + &said(&mut g, "level:solid(42, 32, 13)") + &said(&mut g, "level:solid(43, 32, 13)"), "falsetruetruefalse");
    let kept = g.snapshot().unwrap();
    let hash = g.game.state_hash();
    said(&mut g, "level:explode({ x = 32, y = 32, z = 14 }, 6)");
    assert_eq!(said(&mut g, "level:solid(32, 32, 13)"), "true", "a blast leaves it");
    said(&mut g, "level:thing('table'):remove()");
    assert_eq!(said(&mut g, "level:solid(32, 32, 13)"), "false", "gone at the tick's end");
    assert_ne!(g.game.state_hash(), hash);
    steps(&mut g, 90);
    assert_eq!(said(&mut g, "player.z + 0"), "0.0", "fallen to the floor");
    g.restore(&kept);
    assert_eq!(said(&mut g, "level:solid(32, 32, 13)"), "true", "a snapshot brings it back");
    // Walking into the wall's side: stopped at its face (y 10 + 10).
    said(&mut g, "player:place(32, 40, 0)");
    for _ in 0..90 {
        g.step(&Input { down: true, ..Input::default() });
    }
    let y: f32 = said(&mut g, "player.y").parse().unwrap();
    assert!((21.0..24.0).contains(&y), "stopped by the wall at y {y}");
}

/// A solid piece turned off the quarter turns does not load, in a game
/// that turns things freely too: the mistake names it and the way out.
#[test]
fn a_solid_piece_keeps_to_the_quarter_turns() {
    let level = ROOM.replace("facing = \"east\"", "rotation = 30\nsolid = true");
    let e = start_error(&pieces_folder("solid-turned", "  c.camera.rotates = \"free\"\n", &level, ""));
    assert!(e.contains("'stove' (line 5)") && e.contains("solid but turned 30 degrees") && e.contains("quarter turns"), "{e}");
    let quarter = ROOM.replace("facing = \"east\"", "rotation = 90\nsolid = true");
    let mut g = game_in(&pieces_folder("solid-quarter", "  c.camera.rotates = \"free\"\n", &quarter, ""));
    assert_eq!(halted(&g), "");
    assert_eq!(said(&mut g, "level:solid(10, 20, 3)"), "true");
}

/// The jump & run's hero stands on a solid piece's top and is stopped by
/// its side.
#[test]
fn the_hero_stands_on_a_solid_piece() {
    let dir = crate::scratch::Scratch::new("pieces-solid-hero");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("levels")).unwrap();
    std::fs::write(dir.join("conf.lua"), "function conf(c)\n  c.kit = \"platformer\"\n  c.state.player = { hp = 3 }\n  c.things.hero = { behavior = \"hero\", height = 6 }\nend\n").unwrap();
    std::fs::write(dir.join("slab.vvx"), SLAB).unwrap();
    let wall = "format = \"voxcade voxel 1\"\nsize = [4, 20, 20]\n\n[palette]\na = { color = \"#806040\" }\n\n[[frame]]\nlayers = \"\"\"\naaaa *20\n*20\n\"\"\"\n";
    std::fs::write(dir.join("wall.vvx"), wall).unwrap();
    let floor = "format = \"voxcade voxel 1\"\nsize = [128, 16, 2]\n\n[palette]\na = { color = \"#605040\" }\n\n[[frame]]\nlayers = \"\"\"\n".to_string() + &"a".repeat(128) + " *16\n*2\n\"\"\"\n";
    std::fs::write(dir.join("floor.vvx"), floor).unwrap();
    // A floor of a piece too: the hero walks on it (the world below the
    // level would be falling out of it).
    let level = "format = \"voxcade level 1\"\nsize = [128, 16, 60]\n\n[[thing]]\nkind = \"hero\"\nat = [48, 8, 30]\n\n[[thing]]\nname = \"floor\"\nmodel = \"floor.vvx\"\nat = [64, 8, 0]\nfacing = \"north\"\nsolid = true\n\n[[thing]]\nname = \"table\"\nmodel = \"slab.vvx\"\nat = [48, 8, 10]\nsolid = true\n\n[[thing]]\nname = \"wall\"\nmodel = \"wall.vvx\"\nat = [100, 8, 2]\nfacing = \"north\"\nsolid = true\n";
    std::fs::write(dir.join("levels/room.toml"), level).unwrap();
    std::fs::write(dir.join("main.lua"), "").unwrap();
    let mut g = game_in(&dir);
    assert_eq!(halted(&g), "");
    steps(&mut g, 90);
    assert_eq!(said(&mut g, "player.z"), "14.0", "on the table's top");
    // On the floor, running right into the wall (x 98 to 101).
    said(&mut g, "player:place(80, 8, 2)");
    for _ in 0..120 {
        g.step(&Input { right: true, ..Input::default() });
    }
    let (x, z): (f32, f32) = (said(&mut g, "player.x").parse().unwrap(), said(&mut g, "player.z").parse().unwrap());
    assert!(x < 98.0 && x > 90.0 && z == 2.0, "stopped by the wall at {x}, {z}");
}

/// A level of a terrain and pieces: the hero lands on the land where its
/// column's height says (`level:ground` too), and on a solid piece set on
/// it; the land is loaded the same every time.
#[test]
fn the_hero_stands_on_a_terrain() {
    let dir = crate::scratch::Scratch::new("terrain-hero");
    std::fs::create_dir_all(dir.join("levels")).unwrap();
    std::fs::write(dir.join("conf.lua"), "function conf(c)\n  c.kit = \"platformer\"\n  c.state.player = { hp = 3 }\n  c.things.hero = { behavior = \"hero\", height = 6 }\nend\n").unwrap();
    std::fs::write(dir.join("slab.vvx"), SLAB).unwrap();
    let level = "format = \"voxcade level 1\"\nsize = [128, 64, 80]\n\n[terrain]\nspacing = 16\nheights = \"\"\"\n 4  6 10 20 30 30 20 10\n 4  8 14 24 36 40 20 10\n 4  6 10 20 30 30 20 10\n 2  2  2  2  2  2  2  2\n\"\"\"\nshapes = \"\"\"\n. . . . # # . .\n. . . . # # . .\n. . . . # # . .\n. . . . . . . .\n\"\"\"\n\n[[terrain.material]]\ncolor = \"#7d7468\"\nsteeper = 45\n\n[[terrain.material]]\ncolor = \"#5c8a3a\"\ngrain = 0.3\n\n[[thing]]\nkind = \"hero\"\nat = [24, 40, 60]\n\n[[thing]]\nname = \"slab\"\nmodel = \"slab.vvx\"\nat = [72, 40, 36]\nsolid = true\n";
    std::fs::write(dir.join("levels/hills.toml"), level).unwrap();
    std::fs::write(dir.join("main.lua"), "").unwrap();
    let mut g = game_in(&dir);
    assert_eq!(halted(&g), "");
    let ground = said(&mut g, "level:ground(24, 40)");
    let t = crate::grid::GridLevel::from_text(level).unwrap().terrain.unwrap();
    assert_eq!(ground, t.surface().at(glam::IVec2::new(24, 40)).unwrap().to_string(), "the ground is the land's height there");
    steps(&mut g, 90);
    assert_eq!(said(&mut g, "player.z"), format!("{ground}.0"), "the hero on the land");
    // On the slab set on the terraced land (STEP): its top at 40.
    said(&mut g, "player:place(72, 40, 50)");
    steps(&mut g, 90);
    assert_eq!(said(&mut g, "player.z"), "40.0", "on the slab on the plateau");
    let again = game_in(&dir);
    assert_eq!(g.game.sim().world.content_hash(), again.game.sim().world.content_hash(), "the same voxels every time");
}

/// A thing of a kind its level's file turns (`facing`, `rotation`) starts
/// facing so, as `level:spawn`'s facing turns it: the nearest of the four
/// ways for a kind on the grid, the bearing exactly for one that turns
/// freely; a kind with a behavior turned in a file does not load.
#[test]
fn a_thing_of_a_kind_faces_as_its_file_turns_it() {
    let main = r#"
function on_level_start(how)
  local door, wisp, plain = level:thing("door"), level:thing("wisp"), level:thing("plain")
  world.state.door = door.facing.x * 10 + door.facing.y
  world.state.slant = door.facing.x
  world.state.wisp_x = math.floor(wisp.facing.x * 1000 + 0.5)
  world.state.wisp_y = math.floor(wisp.facing.y * 1000 + 0.5)
  world.state.plain = plain.facing.x * 10 + plain.facing.y
end
"#;
    let dir = levels_folder("kind-facing", main, &[("a", &[])]);
    std::fs::write(dir.join("conf.lua"), "function conf(c)\n  c.world.blocks = { file = \"level.toml\" }\n  c.player.spawn = { 2, 2 }\n  c.things.box = {}\n  c.things.wisp = { rotates = \"free\" }\nend\n").unwrap();
    let path = dir.join("levels/a.toml");
    let things = "\n[[thing]]\nname = \"door\"\nkind = \"box\"\nat = [8, 2, 4]\nrotation = 100\n\n[[thing]]\nname = \"plain\"\nkind = \"box\"\nat = [4, 2, 4]\n\n[[thing]]\nname = \"wisp\"\nkind = \"wisp\"\nat = [12, 2, 4]\nrotation = 30\n";
    std::fs::write(&path, std::fs::read_to_string(&path).unwrap() + things).unwrap();
    // The file reads and writes it as it says.
    let level = crate::grid::GridLevel::read(&path).unwrap();
    assert_eq!(level.things.iter().map(|t| t.facing.map(crate::grid::Facing::bearing)).collect::<Vec<_>>(), [Some(100.0), None, Some(30.0)]);
    assert_eq!(crate::grid::GridLevel::from_text(&level.to_text()).unwrap(), level, "round trip");
    let mut g = game_in(&dir);
    steps(&mut g, 1);
    assert_eq!(halted(&g), "");
    let state = &g.game.inspect()["state"];
    assert_eq!(state["door"], 10, "rotation 100 on the grid: east, {state}");
    assert_eq!(state["plain"], -1, "unturned: as a script's thing stands, {state}");
    assert_eq!((state["wisp_x"].as_i64(), state["wisp_y"].as_i64()), (Some(0), Some(1000)), "its way among the four: north, {state}");
    // Drawn facing exactly 30 degrees (`rotates = "free"` draws by it).
    let wisp = g.game.stage.named("wisp").unwrap();
    let facing = g.game.stage.host.get(crate::sim::things::Id::from_raw(wisp)).unwrap().body.facing;
    assert!((facing.x - 0.5).abs() < 1e-4 && (facing.y - 0.866).abs() < 1e-3, "turned freely: {facing}");
    // A kind with a behavior turns by its rules: refused as the game loads.
    std::fs::write(dir.join("conf.lua"), "function conf(c)\n  c.kit = \"platformer\"\n  c.world.blocks = { file = \"level.toml\" }\n  c.player.spawn = { 2, 2 }\n  c.things.box = { behavior = \"pickup\" }\n  c.things.wisp = { rotates = \"free\" }\nend\n").unwrap();
    let e = start_error(&dir);
    assert!(e.contains("ready-made rules"), "{e}");
}

/// A level file saved while the game runs that turns a thing of a kind
/// with a behavior is refused as at the load: the game keeps the level it
/// plays.
#[test]
fn a_level_read_anew_refuses_a_ruled_kind_turned() {
    let dir = levels_folder("kind-facing-reload", "", &[("a", &[])]);
    std::fs::write(dir.join("conf.lua"), "function conf(c)\n  c.kit = \"platformer\"\n  c.world.blocks = { file = \"level.toml\" }\n  c.player.spawn = { 2, 2 }\n  c.things.box = { behavior = \"pickup\" }\nend\n").unwrap();
    let path = dir.join("levels/a.toml");
    let text = std::fs::read_to_string(&path).unwrap();
    std::fs::write(&path, text.clone() + "\n[[thing]]\nkind = \"box\"\nat = [8, 2, 4]\n").unwrap();
    let mut g = game_in(&dir);
    steps(&mut g, 1);
    assert_eq!(halted(&g), "");
    std::fs::write(&path, text + "\n[[thing]]\nkind = \"box\"\nat = [8, 2, 4]\nfacing = \"east\"\n").unwrap();
    let e = format!("{:#}", g.reload(&path).unwrap_err());
    assert!(e.contains("ready-made rules"), "{e}");
}

/// A door of three parts: its frame (the root), its leaf hung on the
/// frame's left post (a joint set by hand at the hinge) and a handle on
/// the leaf, in front of it.
const DOOR: &str = r##"format = "voxcade voxel 1"
size = [9, 3, 12]

[palette]
p = "#6a4a30"
l = "#a07040"
h = "#d0b040"

[[part]]
name = "frame"
at = [-4, 0, 0]
layers = """
p.......p
*11

ppppppppp
"""

[[part]]
name = "leaf"
at = [-3, 0, 0]
parent = "frame"
joint = [-3, 0.5, 5.5]
layers = """
lllllll
*11
"""

[[part]]
name = "handle"
at = [2, -1, 5]
parent = "leaf"
layers = """
h
"""
"##;

/// A level of a door, a box (no figure) and a light alone.
const DOORWAY: &str = r##"format = "voxcade level 1"
size = [64, 64, 32]

[[thing]]
name = "door"
model = "door.vvx"
at = [32, 32, 0]

[[thing]]
name = "box"
model = "box.vvx"
at = [10, 50, 0]

[[thing]]
name = "lamp"
at = [5, 5, 20]
light = { radius = 30 }

[[place]]
name = "start"
at = [32, 10, 0]
"##;

/// A game in `DOORWAY` with this `main.lua`.
fn doorway(name: &str, main: &str) -> Session<LuaGame> {
    let dir = pieces_folder(name, "", DOORWAY, main);
    std::fs::write(dir.join("door.vvx"), DOOR).unwrap();
    game_in(&dir)
}

/// The door's draws in a picture (the box's last: the pieces in the order
/// the level sets them down, the script's after them).
fn door_draws(g: &Session<LuaGame>) -> Vec<crate::render::ModelDraw> {
    g.compose(0.0, 16.0 / 9.0, Scene::Play, None).models
}

/// `thing.state.parts` poses a piece whose model is a figure of parts, as
/// `frame:model`'s pose would: the same draws as `frame:model` of its
/// model with that pose where it stands, a part turned about its joint
/// with what hangs on it; nil or an empty table draws it at rest exactly as
/// before. It is the thing's state: in its hash (only while it is set),
/// in a snapshot, in `inspect`; only to look at in `on_draw`.
#[test]
fn a_pieces_parts_are_posed_by_its_state() {
    let pose = "{ leaf = { rotation = -90 }, handle = { roll = 20 } }";
    let mut g = doorway("parts", "");
    assert_eq!(halted(&g), "");
    let rest = door_draws(&g);
    assert_eq!(rest.len(), 4, "a draw a part of the door, and the box");
    assert!(rest.iter().all(|m| m.rot == glam::Quat::IDENTITY), "at rest");
    let hash = g.game.state_hash();
    said(&mut g, &format!("level:thing('door').state.parts = {pose}"));
    assert_eq!(halted(&g), "");
    let posed = door_draws(&g);
    assert_eq!(posed.len(), 4);
    assert_eq!(posed[0], rest[0], "the frame stays");
    assert_eq!(posed[3], rest[3], "the box is no part of it");
    assert!(posed[1].rot != glam::Quat::IDENTITY && posed[2].rot != posed[1].rot, "the leaf turned, the handle further");
    assert_ne!(g.game.state_hash(), hash, "the pose is part of the game");
    let inspect = g.game.inspect();
    let door = inspect["things"].as_array().unwrap().iter().find(|t| t["name"] == "door").unwrap().clone();
    assert_eq!(door["state"]["parts"]["leaf"]["rotation"].as_i64(), Some(-90), "{door}");
    assert_eq!(said(&mut g, "level:thing('door').state.parts.handle.roll"), "20");

    // As frame:model of the same model and pose on the same thing draws it,
    // after the piece at rest.
    let drawn = doorway("parts-frame", &format!("function on_draw(frame)\n  frame:model('door.vvx', level:thing('door'), nil, nil, {pose})\nend\n"));
    assert_eq!(halted(&drawn), "");
    let both = door_draws(&drawn);
    assert_eq!(&both[..4], &rest[..], "the piece at rest");
    assert_eq!(&both[4..], &posed[..3], "frame:model's pose is the piece's");

    // A snapshot keeps it.
    let kept = g.snapshot().unwrap();
    said(&mut g, "level:thing('door').state.parts = nil");
    assert_eq!(door_draws(&g), rest, "nil: at rest");
    assert_eq!(g.game.state_hash(), hash, "unset, the hash is as before");
    said(&mut g, "level:thing('door').state.parts = {}");
    assert_eq!(door_draws(&g), rest, "an empty pose: at rest");
    g.restore(&kept);
    assert_eq!(door_draws(&g), posed, "a snapshot keeps the pose");

    // Changed in on_tick a part at a time, read in on_draw (only to look).
    let mut g = doorway("parts-tick", "function on_tick()\n  local door = level:thing('door')\n  door.state.parts = door.state.parts or { leaf = { rotation = 0 } }\n  door.state.parts.leaf.rotation = door.state.parts.leaf.rotation - 3\nend\nfunction on_draw(frame)\n  frame:text(tostring(level:thing('door').state.parts.leaf.rotation), 4, 4)\nend\n");
    steps(&mut g, 30);
    assert_eq!(halted(&g), "");
    assert_eq!(said(&mut g, "level:thing('door').state.parts.leaf.rotation"), "-90");
    assert_eq!(door_draws(&g)[1], posed[1], "the leaf as posed by the console");
    assert_eq!(first_text(&g), "-90");
    let g = doorway("parts-draw", "function on_draw(frame)\n  level:thing('door').state.parts = { leaf = { rotation = 10 } }\nend\n");
    let _ = door_draws(&g);
    assert!(halted(&g).contains("only to look at here (parts)"), "{}", halted(&g));
}

/// A piece is drawn on its pivot's cell whether the camera snaps or not:
/// it stands at the cell's middle, and a camera that does not snap drew it
/// there, half a voxel off its lights and its solid cells.
#[test]
fn a_piece_is_drawn_on_its_cell_when_the_camera_does_not_snap() {
    for conf in ["", "  c.camera.snap = false\n"] {
        let dir = pieces_folder("unsnapped", conf, DOORWAY, "");
        std::fs::write(dir.join("door.vvx"), DOOR).unwrap();
        let g = game_in(&dir);
        assert_eq!(halted(&g), "");
        let origins: Vec<glam::Vec3> = door_draws(&g).iter().map(|m| m.origin).collect();
        assert_eq!(origins, [glam::Vec3::new(32.0, 32.0, 0.0); 3].into_iter().chain([glam::Vec3::new(10.0, 50.0, 0.0)]).collect::<Vec<_>>(), "{conf}");
    }
}

/// `thing:part` as a line of text: its middle, low, high and joint.
const SHOW_PART: &str = "function show(p)\n  local function v(q) return q.x .. ',' .. q.y .. ',' .. q.z end\n  return v(p) .. ' ' .. v(p.low) .. ' ' .. v(p.high) .. ' ' .. v(p.joint)\nend\n";

/// What `thing:part` answers for part `part` of piece `piece`.
fn part_said(g: &mut Session<LuaGame>, piece: &str, part: &str) -> String {
    said(g, &format!("show(level:thing('{piece}'):part('{part}'))")).trim_matches('"').to_string()
}

/// `thing:part` says where a part of a level's piece is: the middle of its
/// own box, the box round it along the level's axes and its joint, at rest
/// and posed by its state (a part and what hangs on it), the door standing
/// on its cell facing south; nothing of the answer kept or hashed.
#[test]
fn a_part_is_where_its_state_poses_it() {
    let mut g = doorway("part", SHOW_PART);
    assert_eq!(halted(&g), "");
    assert_eq!(part_said(&mut g, "door", "leaf"), "32.5,32.5,5.5 29.0,32.0,0.0 36.0,33.0,11.0 36.0,32.5,5.5");
    assert_eq!(part_said(&mut g, "door", "frame"), "32.5,32.5,6.0 28.0,32.0,0.0 37.0,33.0,12.0 32.5,32.5,7.2419352531433", "the root turns about its voxels' middle as the rig works it out (pinned: the tick reads it)");
    let hash = g.game.state_hash();
    said(&mut g, "level:thing('door').state.parts = { leaf = { rotation = -90 } }");
    assert_eq!(part_said(&mut g, "door", "leaf"), "36.0,29.0,5.5 35.5,25.5,0.0 36.5,32.5,11.0 36.0,32.5,5.5", "open about its hinge");
    assert_eq!(part_said(&mut g, "door", "handle"), "35.0,27.0,5.5 34.5,26.5,5.0 35.5,27.5,6.0 35.5,27.0,5.5", "carried by the leaf, its joint where it meets the leaf");
    said(&mut g, "level:thing('door').state.parts = { leaf = { rotation = -90 }, handle = { offset = { 0, 0, 2 } } }");
    assert_eq!(part_said(&mut g, "door", "handle"), "35.0,27.0,7.5 34.5,26.5,7.0 35.5,27.5,8.0 35.5,27.0,7.5", "moved by its offset, its joint along");
    said(&mut g, "level:thing('door').state.parts = nil");
    assert_eq!(g.game.state_hash(), hash);
    // Asked every tick or never: the same run.
    let mut asking = doorway("part-asked", &format!("{SHOW_PART}function on_tick()\n  level:thing('door').state.parts = {{ leaf = {{ rotation = world.tick }} }}\n  show(level:thing('door'):part('handle'))\nend\n"));
    let mut quiet = doorway("part-quiet", "function on_tick()\n  level:thing('door').state.parts = { leaf = { rotation = world.tick } }\nend\n");
    steps(&mut asking, 30);
    steps(&mut quiet, 30);
    assert_eq!(halted(&asking), "");
    assert_eq!(asking.game.state_hash(), quiet.game.state_hash(), "asking changes nothing");
    assert_eq!(asking.game.inspect()["things"], quiet.game.inspect()["things"]);
}

/// A piece's `thing.state.parts` may name a pose its figure keeps
/// (`[pose.NAME]`): drawn and answered by `thing:part` as the same pose
/// written out; a name it does not keep is a mistake naming those it does.
#[test]
fn a_piece_takes_a_pose_its_figure_keeps_by_name() {
    let kept = format!("{DOOR}\n[pose.open]\nleaf = {{ rotation = -90 }}\nhandle = {{ offset = [0, 0, 2] }}\n");
    let dir = pieces_folder("part-named", "", DOORWAY, SHOW_PART);
    std::fs::write(dir.join("door.vvx"), &kept).unwrap();
    let mut g = game_in(&dir);
    assert_eq!(halted(&g), "");
    said(&mut g, "level:thing('door').state.parts = 'open'");
    assert_eq!(part_said(&mut g, "door", "handle"), "35.0,27.0,7.5 34.5,26.5,7.0 35.5,27.5,8.0 35.5,27.0,7.5", "as the pose written out");
    let named = door_draws(&g);
    said(&mut g, "level:thing('door').state.parts = { leaf = { rotation = -90 }, handle = { offset = { 0, 0, 2 } } }");
    let written: Vec<_> = door_draws(&g);
    assert_eq!(named.iter().map(|d| (d.rot, d.shift)).collect::<Vec<_>>(), written.iter().map(|d| (d.rot, d.shift)).collect::<Vec<_>>(), "drawn the same");
    let answer = said(&mut g, "level:thing('door').state.parts = 'shut'");
    steps(&mut g, 1);
    assert!(format!("{answer}{}", halted(&g)).contains("thing.state.parts of 'door': door.vvx keeps no pose called \"shut\" (its poses: open)"), "{answer} {}", halted(&g));
}

/// On the quarter turns every answer is exact: a door facing each of the
/// four ways (one tipped over too) gives wholes and halves, never 9.9999995;
/// turned freely, its joint lies where the turn takes it.
#[test]
fn a_part_on_the_quarter_turns_is_exact() {
    let ways = [("north", ""), ("east", "pitch = 90\n"), ("south", ""), ("west", "")];
    let doors: String = ways.iter().enumerate().map(|(i, (way, more))| format!("\n[[thing]]\nname = \"{way}\"\nmodel = \"door.vvx\"\nat = [{}, 32, 0]\nfacing = \"{way}\"\n{more}", 8 + 14 * i)).collect();
    let dir = pieces_folder("part-quarters", "", &(DOORWAY.to_string() + &doors), SHOW_PART);
    std::fs::write(dir.join("door.vvx"), DOOR).unwrap();
    let mut g = game_in(&dir);
    assert_eq!(halted(&g), "");
    let joints: Vec<String> = ways.iter().map(|(way, _)| part_said(&mut g, way, "leaf").rsplit(' ').next().unwrap().to_string()).collect();
    assert_eq!(joints, ["5.0,32.5,5.5", "23.5,36.0,6.5", "40.0,32.5,5.5", "50.5,29.0,5.5"]);
    assert_eq!(part_said(&mut g, "east", "leaf"), "23.5,32.5,6.5 18.0,29.0,6.0 29.0,36.0,7.0 23.5,36.0,6.5", "tipped over");
    let free = DOORWAY.replace("at = [32, 32, 0]\n", "at = [32, 32, 0]\nrotation = 30\n");
    let dir = pieces_folder("part-free", "  c.camera.rotates = \"free\"\n", &free, SHOW_PART);
    std::fs::write(dir.join("door.vvx"), DOOR).unwrap();
    let mut g = game_in(&dir);
    assert_eq!(halted(&g), "");
    let joint: Vec<f32> = said(&mut g, "level:thing('door'):part('leaf').joint.x .. ',' .. level:thing('door'):part('leaf').joint.y").trim_matches('"').split(',').map(|n| n.parse().unwrap()).collect();
    let (s, c) = (0.5f32, 0.75f32.sqrt());
    assert!((joint[0] - (32.5 - 3.5 * c)).abs() < 1e-4 && (joint[1] - (32.5 + 3.5 * s)).abs() < 1e-4, "{joint:?}");
}

/// `thing:part` answers the same in `on_tick` and in `on_draw`: the state's
/// pose where the piece stands this tick, nothing of `frame:pose`, which
/// moves the drawn part all the same.
#[test]
fn a_part_is_the_same_in_the_tick_and_the_picture() {
    let main = format!("{SHOW_PART}function on_tick()\n  local door = level:thing('door')\n  door.state.parts = {{ leaf = {{ rotation = -3 * world.tick, offset = {{ 0.1, 0, 0 }} }}, handle = {{ pitch = world.tick }} }}\n  world.state.seen = show(door:part('handle'))\nend\nfunction on_draw(frame)\n  local door = level:thing('door')\n  if world.state.moved then frame:pose(door, {{ leaf = {{ rotation = 40 }}, handle = {{ offset = {{ 0, 3, 0 }} }} }}) end\n  frame:text(show(door:part('handle')), 4, 4)\nend\n");
    let mut g = doorway("part-picture", &main);
    steps(&mut g, 7);
    let still = door_draws(&g);
    assert_eq!(halted(&g), "");
    let seen = said(&mut g, "world.state.seen").trim_matches('"').to_string();
    assert_eq!(first_text(&g), seen, "on_draw as on_tick");
    said(&mut g, "world.state.moved = true");
    let moved = door_draws(&g);
    assert_ne!(moved[2], still[2], "frame:pose moves the drawn handle");
    assert_eq!(first_text(&g), seen, "and not the answer");
}

/// What `thing:part` cannot answer is a mistake at the line that asks: a
/// thing of a kind (only a level's piece answers for now), a light alone, a
/// model that is no figure, a part the model lacks (the parts named, many
/// shortened), a pose its state holds that is wrong, a thing gone.
#[test]
fn what_thing_part_cannot_answer_is_a_mistake() {
    let main = format!("{SHOW_PART}function on_level_start()\n  level.state.hero = level:spawn('hero', 40, 10)\nend\n");
    let mut g = doorway("part-wrong", &main);
    for (line, says) in [
        ("level.state.hero:part('arm')", "thing:part: only a level's piece (a [[thing]] of its file with a model) answers where its parts are for now, not a thing of the kind 'hero'"),
        ("level:thing('lamp'):part('leaf')", "thing:part: 'lamp' has no model (a light alone)"),
        ("level:thing('box'):part('lid')", "thing:part: box.vvx is no figure of parts"),
        ("level:thing('door'):part('leef')", "thing:part: door.vvx has no part 'leef'; did you mean 'leaf'? (its parts: frame, leaf, handle)"),
        ("level:thing('door'):part()", "name should be a string, not nil"),
    ] {
        let e = said(&mut g, line);
        assert!(e.contains(says), "{line}: {e}");
    }
    // (Its pose put right before the mistake is passed on, or the tick's
    // end would halt the game for the pose itself.)
    let mut g = doorway("part-wrong-pose", "function on_tick()\n  local door = level:thing('door')\n  door.state.parts = { leaf = { rotation = 9 } }\n  door.state.parts.leaf.pitch = 'up'\n  local ok, e = pcall(door.part, door, 'handle')\n  door.state.parts = nil\n  error(e, 0)\nend\n");
    steps(&mut g, 1);
    assert!(halted(&g).contains("thing.state.parts of 'door', part 'leaf': the rotation's pitch is a number of degrees") && halted(&g).contains("main.lua:5"), "{}", halted(&g));
    let mut g = doorway("part-gone", "");
    said(&mut g, "level.state.door = level:thing('door')");
    said(&mut g, "level.state.door:remove()");
    steps(&mut g, 2);
    let e = said(&mut g, "level.state.door:part('leaf')");
    let x = said(&mut g, "level.state.door.x");
    assert!(e.contains("thing 1 is gone") && x.contains("thing 1 is gone"), "as any other call on a thing gone: {e} / {x}");
    // A figure of many parts: the nearest and the first few named.
    let tower: String = (1..=20).map(|i| format!("\n[[part]]\nname = \"seg_{i}\"\nat = [0, 0, {}]\n{}layers = \"\"\"\ns\n\"\"\"\n", i - 1, if i > 1 { format!("parent = \"seg_{}\"\n", i - 1) } else { String::new() })).collect();
    let dir = pieces_folder("part-many", "", DOORWAY, "");
    std::fs::write(dir.join("door.vvx"), DOOR).unwrap();
    std::fs::write(dir.join("box.vvx"), format!("format = \"voxcade voxel 1\"\nsize = [1, 1, 20]\n\n[palette]\ns = \"#808080\"\n{tower}")).unwrap();
    let mut g = game_in(&dir);
    assert_eq!(halted(&g), "");
    let e = said(&mut g, "level:thing('box'):part('seg_99')");
    assert!(e.contains("box.vvx has no part 'seg_99'; did you mean 'seg_9'? (its parts: seg_1, seg_2, seg_3, seg_4, seg_5, seg_6, seg_7, seg_8, … 20 in all)"), "{e}");
}

/// A piece's model saved anew while the game runs: its rig is read again
/// with it, and `thing:part` answers the part where the file now has it
/// from the next call; a part the file no longer has is a mistake naming
/// those it has (and a pose naming it halts at the tick's end, as ever).
#[test]
fn a_part_follows_its_model_saved_anew() {
    let dir = pieces_folder("part-reload", "", DOORWAY, SHOW_PART);
    std::fs::write(dir.join("door.vvx"), DOOR).unwrap();
    let mut g = game_in(&dir);
    steps(&mut g, 2);
    assert_eq!(part_said(&mut g, "door", "handle"), "30.5,33.5,5.5 30.0,33.0,5.0 31.0,34.0,6.0 30.5,33.0,5.5");
    std::fs::write(dir.join("door.vvx"), DOOR.replace("at = [2, -1, 5]", "at = [2, -1, 8]")).unwrap();
    g.reload(&dir.join("door.vvx")).unwrap();
    assert_eq!(part_said(&mut g, "door", "handle"), "30.5,33.5,8.5 30.0,33.0,8.0 31.0,34.0,9.0 30.5,33.0,8.5", "where the file has it now");
    let handle = "\n[[part]]\nname = \"handle\"\nat = [2, -1, 5]\nparent = \"leaf\"\nlayers = \"\"\"\nh\n\"\"\"\n";
    std::fs::write(dir.join("door.vvx"), DOOR.replace(handle, "")).unwrap();
    g.reload(&dir.join("door.vvx")).unwrap();
    assert!(said(&mut g, "level:thing('door'):part('handle')").contains("door.vvx has no part 'handle' (its parts: frame, leaf)"));
}

/// A piece only casting a shadow (`shadow_only = true`): its draws are the
/// same as without the key, marked to go into the sun's shadow map alone
/// (the renderer leaves them out of the scene and the outline); it is a
/// thing by its name as any piece, its parts posed by its state still move
/// what casts, `thing:remove` takes its shadow away, and nothing of it is
/// in the game's state; solid too, it blocks as a solid piece does.
#[test]
fn a_piece_only_casting_a_shadow_is_not_drawn() {
    let casting = DOORWAY.replace("at = [32, 32, 0]\n", "at = [32, 32, 0]\nshadow_only = true\n");
    let dir = pieces_folder("shadow-only", "", &casting, "");
    std::fs::write(dir.join("door.vvx"), DOOR).unwrap();
    let mut g = game_in(&dir);
    assert_eq!(halted(&g), "");
    let plain = doorway("shadow-only-plain", "");
    let (drawn, as_drawn) = (door_draws(&g), door_draws(&plain));
    assert_eq!(drawn.len(), 4, "the door's three parts and the box");
    assert!(drawn[..3].iter().all(|m| m.shadow_only) && !drawn[3].shadow_only, "only the door's draws cast alone");
    let unmarked: Vec<_> = drawn.iter().cloned().map(|m| crate::render::ModelDraw { shadow_only: false, ..m }).collect();
    assert_eq!(unmarked, as_drawn, "in the shadow map as the same piece without the key");
    assert_eq!(g.game.state_hash(), plain.game.state_hash(), "nothing of it in the game's state");
    assert_eq!(said(&mut g, "level:thing('door').kind"), "\"piece\"");
    // Posed: what casts moves.
    said(&mut g, "level:thing('door').state.parts = { leaf = { rotation = -90 } }");
    let posed = door_draws(&g);
    assert!(posed[1].shadow_only && posed[1].rot != glam::Quat::IDENTITY, "the leaf turned in the shadow map");
    // Taken away: no shadow.
    said(&mut g, "level:thing('door'):remove()");
    steps(&mut g, 1);
    let left = door_draws(&g);
    assert!(left.len() == 1 && !left[0].shadow_only, "only the box: {left:?}");
    // Solid as well: it blocks where it would be drawn.
    let solid = DOORWAY.replace("name = \"box\"\nmodel = \"box.vvx\"\nat = [10, 50, 0]\n", "name = \"box\"\nmodel = \"box.vvx\"\nat = [10, 50, 0]\nsolid = true\nshadow_only = true\n");
    let dir = pieces_folder("shadow-only-solid", "", &solid, "");
    std::fs::write(dir.join("door.vvx"), DOOR).unwrap();
    let mut g = game_in(&dir);
    assert_eq!(halted(&g), "");
    assert_eq!(said(&mut g, "level:solid(10, 50, 1)"), "true");
    assert!(door_draws(&g).last().is_some_and(|m| m.shadow_only));
}

/// A pose a piece cannot take is a mistake that names the piece and the
/// part: set in a handler, with the line that set it; changed inside it, at
/// the tick's end. A part the figure lacks, a model that is no figure, a
/// light alone, a rotation that is no number, the old word `turn`, a pose
/// that is no table.
#[test]
fn a_pieces_pose_is_checked() {
    for (line, says) in [
        ("level:thing('door').state.parts = { leef = { rotation = 9 } }", "thing.state.parts of 'door': door.vvx has no part 'leef' (its parts: frame, leaf, handle)"),
        ("level:thing('box').state.parts = { lid = { pitch = 9 } }", "thing.state.parts of 'box': box.vvx is no figure of parts"),
        ("level:thing('lamp').state.parts = { leaf = { pitch = 9 } }", "thing.state.parts of 'lamp': it has no model to pose"),
        ("level:thing('door').state.parts = { leaf = { rotation = 'open' } }", "thing.state.parts of 'door', part 'leaf': the rotation's rotation is a number of degrees"),
        ("level:thing('door').state.parts = { leaf = { turn = 90 } }", "thing.state.parts of 'door', part 'leaf': 'turn' is called 'rotation' now"),
        ("level:thing('door').state.parts = { leaf = 90 }", "thing.state.parts of 'door': a pose is parts by name, each a rotation"),
        ("level:thing('door').state.parts = 'open'", "thing.state.parts of 'door': door.vvx keeps no pose called \"open\" (it keeps none: [pose.NAME] in its file)"),
        ("level:thing('door').state.parts = true", "thing.state.parts of 'door': a pose is parts by name, each a rotation ({ leaf = { rotation = 90 } }), the name of a pose its figure keeps (\"open\"), or nil for at rest, not a boolean"),
    ] {
        let mut g = doorway("pose-wrong", &format!("function on_tick()\n  {line}\nend\n"));
        steps(&mut g, 1);
        assert!(halted(&g).contains(says) && halted(&g).contains("main.lua:2"), "{line}: {}", halted(&g));
    }
    let mut g = doorway("pose-inside", "function on_tick()\n  local door = level:thing('door')\n  door.state.parts = { leaf = { rotation = 9 } }\n  door.state.parts.leaf.pitch = 'up'\nend\n");
    steps(&mut g, 1);
    assert!(halted(&g).contains("thing.state.parts of 'door', part 'leaf': the rotation's pitch is a number of degrees") && halted(&g).contains("at the end of tick"), "{}", halted(&g));
    // Nil or an empty pose: at rest, for any piece.
    let mut g = doorway("pose-none", "");
    said(&mut g, "level:thing('box').state.parts = {}");
    said(&mut g, "level:thing('lamp').state.parts = nil");
    assert_eq!(said(&mut g, "level:thing('box').state.parts ~= nil"), "true");
    steps(&mut g, 1);
    assert_eq!(halted(&g), "");
}

/// `glow` in a pose entry (a piece's state, `frame:model`'s, `frame:pose`'s)
/// makes every voxel of a part shine in its own colors, 0 to 1, in place of
/// the file's: carried by the part's draw alone (the bank's cubes take it
/// too), it moves nothing (the draws as at rest, no depth taken nearer). A
/// glow out of 0 to 1 or no number is a mistake.
#[test]
fn a_glow_in_a_pose_lights_a_part_and_moves_nothing() {
    let mut g = doorway("glow", "");
    let rest = door_draws(&g);
    assert!(rest.iter().all(|m| m.glow.is_none()), "unset: the file's own");
    said(&mut g, "level:thing('door').state.parts = { leaf = { glow = 1 }, handle = { glow = 0 } }");
    assert_eq!(halted(&g), "");
    let lit = door_draws(&g);
    assert_eq!((lit[0].glow, lit[1].glow, lit[2].glow, lit[3].glow), (None, Some(1.0), Some(0.0), None), "the leaf lit, the handle out");
    let unlit: Vec<_> = lit.iter().cloned().map(|m| crate::render::ModelDraw { glow: None, ..m }).collect();
    assert_eq!(unlit, rest, "a glow alone moves nothing");
    let f = g.compose(0.0, 16.0 / 9.0, Scene::Play, None);
    assert!(f.bank.cubes(&f.models[1]).all(|c| c.fx[crate::render::FX_GLOW] == 255), "the bank's cubes as the shader draws them");
    let drawn = doorway("glow-model", "function on_draw(frame)\n  frame:model('door.vvx', level:thing('door'), nil, nil, { handle = { glow = 0.5 } })\nend\n");
    assert_eq!(door_draws(&drawn)[4..].iter().map(|m| m.glow).collect::<Vec<_>>(), [None, None, Some(0.5)], "frame:model's pose takes it too");
    for (pose, says) in [("{ leaf = { glow = 2 } }", "part 'leaf': glow is how much the part shines, a number from 0 (not at all) to 1, not 2"), ("{ leaf = { glow = 'on' } }", "glow is how much the part shines, a number from 0 (not at all) to 1, not a string")] {
        let e = said(&mut g, &format!("level:thing('door').state.parts = {pose}"));
        assert!(e.contains(says), "{pose}: {e}");
    }
}

/// `frame:pose` poses a level's piece for one picture over its state's
/// pose: a rotation turned on top, an offset added, a glow in place of the
/// state's; two calls on one thing lay per part and key (what one leaves
/// out the other's, a key both give the later's). Nothing of it reaches
/// the game: the state hash and `inspect` are those of the same run never
/// drawn. A thing of a kind, a light alone, a model with no parts and a
/// part the model lacks are mistakes.
#[test]
fn frame_pose_poses_a_piece_for_the_picture_alone() {
    let tick = "function on_tick()\n  level:thing('door').state.parts = { leaf = { rotation = -90, glow = 1 } }\nend\n";
    let main = format!("{tick}function on_draw(frame)\n  local door = level:thing('door')\n  frame:pose(door, {{ leaf = {{ rotation = 10 }}, handle = {{ offset = {{ 0, 1, 0 }} }} }})\n  frame:pose(door, {{ leaf = {{ glow = 0 }}, handle = {{ offset = {{ 0, 2, 0 }} }} }})\nend\n");
    let mut g = doorway("picture-pose", &main);
    let mut plain = doorway("picture-pose-plain", tick);
    let mut same = doorway("picture-pose-same", "function on_tick()\n  level:thing('door').state.parts = { leaf = { rotation = -80, glow = 0 }, handle = { offset = { 0, 2, 0 } } }\nend\n");
    for _ in 0..3 {
        steps(&mut g, 1);
        let _ = door_draws(&g);
    }
    steps(&mut plain, 3);
    steps(&mut same, 3);
    assert_eq!(halted(&g), "");
    let (drawn, want) = (door_draws(&g), door_draws(&same));
    assert_eq!(drawn.len(), want.len());
    for (a, b) in drawn.iter().zip(&want) {
        assert!(a.rot.abs_diff_eq(b.rot, 1e-5) && a.shift.abs_diff_eq(b.shift, 1e-4), "{a:?} against {b:?}");
        assert_eq!((&a.voxels, a.origin, a.glow, a.nearer), (&b.voxels, b.origin, b.glow, b.nearer));
    }
    assert_eq!(g.game.state_hash(), plain.game.state_hash(), "the run as never drawn");
    assert_eq!(g.game.inspect()["things"], plain.game.inspect()["things"]);
    for (call, says) in [
        ("frame:pose(level.state.hero, { arm = { pitch = 9 } })", "frame:pose: a thing of the kind 'hero' has no model to pose"),
        ("frame:pose(level:thing('lamp'), { leaf = { glow = 1 } })", "frame:pose: 'lamp' has no model to pose (a light alone)"),
        ("frame:pose(level:thing('box'), { lid = { glow = 1 } })", "frame:pose: box.vvx is no figure of parts"),
        ("frame:pose(level:thing('door'), { leef = { glow = 1 } })", "frame:pose: door.vvx has no part 'leef' (its parts: frame, leaf, handle)"),
        ("frame:pose(level:thing('door'), { leaf = { glow = 1, shine = 1 } })", "frame:pose, part 'leaf': a pose entry has rotation, pitch and roll in degrees, an offset in voxels and a glow from 0 to 1"),
    ] {
        let g = doorway("picture-pose-wrong", &format!("function on_draw(frame)\n  {call}\nend\nfunction on_level_start()\n  level.state.hero = level:spawn('hero', 40, 10)\nend\n"));
        let _ = door_draws(&g);
        assert!(halted(&g).contains(says) && halted(&g).contains("main.lua:2"), "{call}: {}", halted(&g));
    }
}

/// The pointer meets a part where this picture's `frame:pose` drew it: the
/// handle moved out in front of the door by its picture's pose is met
/// there, and without that pose, nothing of the door is.
#[test]
fn the_pointer_meets_a_part_where_frame_pose_drew_it() {
    let moved = "function on_draw(frame)\n  frame:pose(level:thing('door'), { handle = { offset = { 0, 6, 0 } } })\nend\n";
    let (g, rest) = (doorway("pose-pointer", moved), doorway("pose-pointer-rest", "function on_draw(frame) end\n"));
    let aspect = 16.0 / 9.0;
    let f = g.compose(0.0, aspect, Scene::Play, None);
    let handle = f.bank.cubes(&f.models[2]).next().expect("the handle's voxel");
    let top = glam::Vec3::from_slice(&handle.pos_size[..3]) + glam::Vec3::new(0.0, 0.0, 0.4);
    g.look();
    rest.look();
    let [x, y] = g.to_hud(top, aspect).expect("in view");
    let met = |g: &Session<LuaGame>| g.point(x, y, aspect).level.and_then(|m| m.part);
    assert_eq!(met(&g).as_deref(), Some("handle"), "met where the picture drew it");
    assert_ne!(met(&rest).as_deref(), Some("handle"), "at rest it is elsewhere");
}

/// On the GPU, in a dark room: a part posed `glow = 1` shows brighter than
/// posed `glow = 0`, a big one drawn from its faces (`vs_face`) and a
/// voxel alone from its cubes (`vs_model`); `glow = 0` on a part whose
/// colors glow nowhere in the file is the picture unposed, byte for byte.
#[test]
fn a_part_posed_to_glow_shows_brighter_on_the_gpu() {
    let dark = "  c.light.ambient = 0.05\n  c.light.sun_color = \"#0d0d0d\"\n";
    let dir = pieces_folder("glow-gpu", dark, DOORWAY, "function on_draw(frame)\n  if world.state.pose then frame:pose(level:thing('door'), world.state.pose) end\nend\n");
    std::fs::write(dir.join("door.vvx"), DOOR).unwrap();
    let mut g = game_in(&dir);
    assert_eq!(halted(&g), "");
    let mut canvas = crate::headless::Canvas::new(320, 180, false).expect("a GPU");
    canvas.mesh_world(g.world_mut(), &[true; 6]);
    let mut picture = |g: &mut Session<LuaGame>, pose: &str| {
        said(g, &format!("world.state.pose = {pose}"));
        let f = g.compose(1.0, 16.0 / 9.0, Scene::Play, None);
        let pixels = canvas.draw(&f).expect("the picture drawn");
        (f, pixels)
    };
    let brightness = |p: &[u8]| p.chunks(4).map(|c| c[0] as u64 + c[1] as u64 + c[2] as u64).sum::<u64>();
    let (f, unposed) = picture(&mut g, "nil");
    assert!(f.bank.drawn_from_faces(&f.models[1].voxels) && !f.bank.drawn_from_faces(&f.models[2].voxels), "the leaf from its faces, the handle from its cubes");
    let (_, out) = picture(&mut g, "{ leaf = { glow = 0 }, handle = { glow = 0 } }");
    assert!(out == unposed, "glow 0 on colors that do not glow: the picture unposed");
    // (The handle is on the leaf's far side: moved out before it, to be seen.)
    for (part, moved) in [("leaf", ""), ("handle", "offset = { 0, 3, 0 }, ")] {
        let pose = |glow: i32| format!("{{ {part} = {{ {moved}glow = {glow} }} }}");
        let ((_, out), (_, lit)) = (picture(&mut g, &pose(0)), picture(&mut g, &pose(1)));
        assert!(brightness(&lit) > brightness(&out) + 200, "{part} lit: {} against {}", brightness(&lit), brightness(&out));
    }
}

/// A part turned at rest in its file shows wherever the figure is drawn,
/// as the unturned figure posed so: `voxcade sheet`'s pictures
/// (`Session::still`) and a level's piece.
#[test]
fn a_part_turned_at_rest_shows_in_the_sheet_and_the_level() {
    let mut plain = doorway("rest-plain", "");
    let dir = pieces_folder("rest-turned", "", DOORWAY, "");
    std::fs::write(dir.join("door.vvx"), DOOR.replace("joint = [-3, 0.5, 5.5]\n", "joint = [-3, 0.5, 5.5]\nrotation = -60\n")).unwrap();
    let rested = game_in(&dir);
    let leaf = crate::session::turning(-60.0, 0.0, 0.0);
    let posed = |part: &str| if part == "leaf" { leaf } else { glam::Quat::IDENTITY };
    let sheet = |g: &Session<LuaGame>, pose: &dyn Fn(&str) -> glam::Quat| g.still("door.vvx", 0, glam::IVec2::NEG_Y, glam::Quat::IDENTITY, &|p| crate::session::PartPose::turned(pose(p)), 40.0, 1.0).unwrap().models;
    assert_eq!(sheet(&rested, &|_| glam::Quat::IDENTITY), sheet(&plain, &posed), "the sheet");
    assert_ne!(sheet(&rested, &|_| glam::Quat::IDENTITY), sheet(&plain, &|_| glam::Quat::IDENTITY));
    said(&mut plain, "level:thing('door').state.parts = { leaf = { rotation = -60 } }");
    assert_eq!(door_draws(&rested), door_draws(&plain), "the level's piece");
}

/// A level's light takes the lamps' words (0.7): read, in the picture as
/// they say (a light alone's way as written, a piece's turned with it),
/// written back as the file had them; each wrong one a plain mistake naming
/// the file's line and what it wants. Unset, a light is round, falls off
/// as before 0.7 and walls stop it.
#[test]
fn a_lights_words_are_read_and_wrong_ones_are_plain_mistakes() {
    let words = "light = { radius = 40, falloff = 1, cone = 50, blend = 0.3, rotation = 90, pitch = -45, shadows = \"none\", fog = 2.5 }";
    let level = ROOM.replace("light = { radius = 40 }", words);
    let g = game_in(&pieces_folder("light-words", "", &level, ""));
    let frame = g.compose(0.0, 16.0 / 9.0, Scene::Play, None);
    let moon = frame.lights.iter().find(|l| l.radius == 40.0).expect("the moon");
    assert_eq!((moon.falloff, moon.shadows, moon.fog), (1.0, Some(crate::render::LampShadows::None), 2.5));
    let spot = moon.spot.expect("a spot");
    assert!(spot.way.distance(glam::Vec3::new(1.0, 0.0, -1.0).normalize()) < 1e-3, "east and down: {:?}", spot.way);
    assert!((spot.outer - 25f32.to_radians().cos()).abs() < 1e-5 && spot.inner > spot.outer, "{spot:?}");
    let lamp = frame.lights.iter().find(|l| l.radius == 30.0).expect("the lamp");
    assert_eq!((lamp.falloff, lamp.spot, lamp.shadows, lamp.fog), (2.0, None, Some(crate::render::LampShadows::Static), 1.0), "unset: round, as before, the game's word (static) laid over it, as bright in fog as it lights");
    let read = crate::grid::GridLevel::from_text(&level).unwrap();
    let light = &read.things[2].lights[0];
    assert_eq!((light.falloff, light.cone, light.blend, light.rotation, light.pitch, light.shadows, light.fog), (Some(1.0), Some(50.0), Some(0.3), Some(90.0), Some(-45.0), Some(crate::render::LampShadows::None), Some(2.5)));
    assert!(read.to_text().contains(&words.replace("light = ", "")), "written back as written: {}", read.to_text());
    // The moon's light is on the file's line 19.
    for (bad, says) in [
        ("cone = 500", "a light's cone must be a number from 1 to 360"),
        ("falloff = -1", "a light's falloff must be a number from 0 to 16"),
        ("pitch = 100", "a light's pitch must be a number from -90 to 90"),
        ("fog = 20", "a light's fog must be a number from 0 to 10"),
        ("shadows = 1", "a light's shadows must be one of \"none\", \"static\""),
        ("shadow = false", "shadow"),
    ] {
        let level = ROOM.replace("light = { radius = 40 }", &format!("light = {{ radius = 40, {bad} }}"));
        let e = start_error(&pieces_folder("light-wrong", "", &level, ""));
        assert!(e.contains(says) && e.contains("19"), "{bad}: {e}");
    }
}

/// `frame:light` takes the same words as a table, `at` and `radius`
/// needed; its old form stays (a lamp walls stop, round, as before).
/// A wrong word is a mistake at the script's line naming what it wants, or
/// the word meant.
#[test]
fn frame_light_takes_the_lamps_words() {
    let draw = |name: &str, call: &str| {
        let mut g = game_in(&pieces_folder(name, "", ROOM, &format!("function on_draw(frame)\n  {call}\nend\n")));
        let frame = g.compose(0.0, 16.0 / 9.0, Scene::Play, None);
        steps(&mut g, 1);
        (frame.lights.into_iter().find(|l| l.pos == glam::Vec3::new(1.0, 2.0, 3.0)), halted(&g))
    };
    let (old, e) = draw("light-old", "frame:light({ x = 1, y = 2, z = 3 }, 20, { 255, 0, 0 })");
    let old = old.unwrap_or_else(|| panic!("{e}"));
    assert_eq!((old.radius, old.color, old.falloff, old.spot, old.shadows), (20.0, [1.0, 0.0, 0.0], 2.0, None, Some(crate::render::LampShadows::Static)));
    let (spot, e) = draw("light-table", "frame:light{ at = { x = 1, y = 2, z = 3 }, radius = 20, cone = 90, pitch = -90, falloff = 3, shadows = \"none\" }");
    let spot = spot.unwrap_or_else(|| panic!("{e}"));
    assert_eq!((spot.falloff, spot.shadows), (3.0, Some(crate::render::LampShadows::None)));
    assert!(spot.spot.is_some_and(|s| s.way.distance(glam::Vec3::NEG_Z) < 1e-5), "straight down: {spot:?}");
    for (call, says) in [
        ("frame:light{ at = { x = 1, y = 2, z = 3 }, radius = 20, falloff = 20 }", "frame:light: falloff is a number from 0 to 16"),
        ("frame:light{ at = { x = 1, y = 2, z = 3 }, radius = 20, shadow = \"none\" }", "did you mean `shadows`?"),
        ("frame:light{ at = { x = 1, y = 2, z = 3 } }", "frame:light: radius is missing"),
        ("frame:light{ radius = 20, cone = 0 }", "frame:light: cone is a number from 1 to 360"),
    ] {
        let g = game_in(&pieces_folder("light-bad", "", ROOM, &format!("function on_draw(frame)\n  {call}\nend\n")));
        let _ = g.compose(0.0, 16.0 / 9.0, Scene::Play, None);
        assert!(halted(&g).contains(says) && halted(&g).contains("main.lua:2"), "{call}: {}", halted(&g));
    }
}

/// Plays `ticks` ticks of `g`, its picture composed and drawn on the GPU
/// after each, as a window draws it: the last picture and what drawing it
/// counted.
fn play_drawn(g: &mut Session<LuaGame>, ticks: usize) -> (crate::render::FrameData, crate::render::Stats) {
    let mut canvas = crate::headless::Canvas::new(320, 180, false).expect("a GPU");
    canvas.mesh_world(g.world_mut(), &[true; 6]);
    let mut last = None;
    for _ in 0..ticks {
        steps(g, 1);
        let f = g.compose(1.0, 16.0 / 9.0, Scene::Play, None);
        canvas.draw(&f).expect("the picture drawn");
        last = Some(f);
    }
    (last.expect("a tick played"), canvas.stats())
}

/// Lamps are the picture's alone: `c.light.lamp_shadows` changes neither
/// the fingerprint nor a step of the run, drawn every tick with walls
/// stopping its lamps, or not, or never drawn; off, no picture has walls
/// stop a lamp (no level's picture given to the renderer for it).
#[test]
fn lamps_change_no_run() {
    let main = "function on_tick()\n  world.state.n = (world.state.n or 0) + 1\nend\nfunction on_draw(frame)\n  frame:light(level:thing('lamp'), 30)\nend\n";
    let (on_dir, off_dir) = (pieces_folder("lamps-on", "", ROOM, main), pieces_folder("lamps-off", "  c.light.lamp_shadows = \"none\"\n", ROOM, main));
    let (mut on, mut off, mut undrawn) = (game_in(&on_dir), game_in(&off_dir), game_in(&on_dir));
    assert_eq!(on.fingerprint().unwrap(), off.fingerprint().unwrap(), "the setting is no part of the fingerprint");
    let (a, drawn) = play_drawn(&mut on, 30);
    let (b, plain) = play_drawn(&mut off, 30);
    steps(&mut undrawn, 30);
    assert!(drawn.lamps > 0 && drawn.walls, "the lamps' pass drew, walls stopping its lamps");
    assert!(!plain.walls, "off: no walls");
    let hash = undrawn.game.state_hash();
    assert_eq!((on.game.state_hash(), off.game.state_hash()), (hash, hash), "the run as never drawn");
    assert!(a.lamp_world.is_some() && a.lights.iter().any(|l| l.stopped()), "walls stop the lamps");
    assert!(b.lamp_world.is_none() && b.lights.iter().all(|l| !l.stopped()), "off: none");
    assert!(!a.lamp_pieces.is_empty() && b.lamp_pieces.is_empty(), "the pieces that stop them, when they do");
}

/// A light's `shadows` and `c.light.lamp_shadows` take words: `true` and
/// `false` are refused saying which word to write, an unknown word names
/// the words there are and what each means, in a level's file (at its
/// line), `frame:light` (at the script's line) and `conf.lua`.
#[test]
fn shadows_take_words_and_booleans_and_unknown_words_are_mistakes() {
    for (bad, says) in [
        ("shadows = true", "write \"static\" for true"),
        ("shadows = false", "write \"none\" for false"),
        ("shadows = \"every\"", "\"every\" is none of \"none\", \"static\", \"all\" (\"none\": it shines through walls, \"static\": the level's voxels and pieces stop it, \"all\": moving things too)"),
    ] {
        let level = ROOM.replace("light = { radius = 40 }", &format!("light = {{ radius = 40, {bad} }}"));
        let e = start_error(&pieces_folder("shadows-level", "", &level, ""));
        assert!(e.contains(says) && e.contains("19"), "{bad}: {e}");
        let call = format!("frame:light{{ at = {{ x = 1, y = 2, z = 3 }}, radius = 20, {bad} }}");
        let g = game_in(&pieces_folder("shadows-frame", "", ROOM, &format!("function on_draw(frame)\n  {call}\nend\n")));
        let _ = g.compose(0.0, 16.0 / 9.0, Scene::Play, None);
        assert!(halted(&g).contains(says) && halted(&g).contains("main.lua:2"), "{call}: {}", halted(&g));
        let conf = bad.replace("shadows", "c.light.lamp_shadows");
        let e = start_error(&pieces_folder("shadows-conf", &format!("  {conf}\n"), ROOM, ""));
        assert!(e.contains("c.light.lamp_shadows") && e.contains(says), "{conf}: {e}");
    }
}

/// The game's `c.light.lamp_shadows` is the word of every light that
/// states none; a light that states one has its own, whatever the game
/// says. Game none + a light's "static": walls stop that light. The lamps'
/// volume is built only when some light is stopped; "all" stops it too,
/// and what moves as well.
#[test]
fn the_games_word_is_the_default_and_a_lights_own_word_beats_it() {
    let level = |word: &str| ROOM.replace("light = { radius = 40 }", &format!("light = {{ radius = 40{word} }}"));
    for (game, own, stopped) in [
        ("none", "", false),
        ("none", ", shadows = \"none\"", false),
        ("none", ", shadows = \"static\"", true),
        ("static", "", true),
        ("static", ", shadows = \"none\"", false),
        ("static", ", shadows = \"static\"", true),
        ("static", ", shadows = \"all\"", true),
        ("all", "", true),
        ("all", ", shadows = \"static\"", true),
        ("all", ", shadows = \"none\"", false),
    ] {
        let dir = pieces_folder("lamp-default", &format!("  c.light.lamp_shadows = \"{game}\"\n"), &level(own), "function on_draw(frame)\n  frame:light(level:thing('lamp'), 30)\nend\n");
        let g = game_in(&dir);
        let f = g.compose(0.0, 16.0 / 9.0, Scene::Play, None);
        let moon = f.lights.iter().find(|l| l.radius == 40.0).expect("the level's light");
        assert_eq!(moon.stopped(), stopped, "game {game}, light {own:?}");
        let all = own.contains("all") || (game == "all" && own.is_empty());
        assert_eq!(moon.stopped_by_movers(), all, "game {game}, light {own:?}: what moves stops it");
        // The lamp of frame:light says nothing itself: the game's word.
        let lamp = f.lights.iter().find(|l| l.radius == 30.0).expect("frame:light's lamp");
        assert_eq!(lamp.stopped(), game != "none", "game {game}, frame:light unset");
        assert_eq!(lamp.stopped_by_movers(), game == "all", "game {game}, frame:light unset");
        let any = f.lights.iter().any(|l| l.stopped());
        assert_eq!(f.lamp_world.is_some(), any, "the lamps' volume only when some light is stopped (game {game}, light {own:?})");
    }
}

/// What moves stops a lamp whose shadows are "all" in view or not: a
/// thing far out of the picture (its model left out of the drawn ones) is
/// among the lamp's moving things while the lamp reaches it, so its shadow
/// stays when it leaves the screen; one out of every such lamp's reach is
/// not, and with no such lamp there are none.
#[test]
fn what_moves_out_of_view_still_stops_a_lamp_whose_shadows_are_all() {
    let level = ROOM.replace("size = [64, 48, 40]", "size = [600, 48, 40]");
    let main = |word: &str| {
        format!(
            "function on_level_start()\n  level:spawn('crate', 300, 24)\n  level:spawn('crate', 500, 24)\nend\nfunction on_draw(frame)\n  for _, th in ipairs(level:things()) do\n    if th.kind == 'crate' then frame:model('box.vvx', th) end\n  end\n  frame:light{{ at = {{ x = 290, y = 24, z = 10 }}, radius = 30, shadows = \"{word}\" }}\nend\n"
        )
    };
    let conf = "  c.things.crate = { model = \"box.vvx\" }\n";
    let g = game_in(&pieces_folder("movers-out-of-view", conf, &level, &main("all")));
    let f = g.compose(0.0, 16.0 / 9.0, Scene::Play, None);
    let far = |x: f32| (x - 300.0).abs() < 4.0;
    assert!(!f.models.iter().any(|m| far(m.origin.x)), "the crate at x 300 is out of the picture");
    let groups: Vec<f32> = f.lamp_movers.iter().map(|(_, d)| d[0].origin.x).collect();
    assert!(groups.len() == 1 && far(groups[0]), "the crate the lamp reaches, and only it: {groups:?}");
    let g = game_in(&pieces_folder("movers-static", conf, &level, &main("static")));
    assert!(g.compose(0.0, 16.0 / 9.0, Scene::Play, None).lamp_movers.is_empty(), "no lamp whose shadows are \"all\": none");
}

/// Fog is the picture's alone: `c.light.fog_density` changes neither the
/// fingerprint nor a step of the run, drawn every tick with fog or
/// without, or never drawn. Unset, a picture has none; a density of 0 is
/// none too.
#[test]
fn fog_changes_no_run() {
    let main = "function on_tick()\n  world.state.n = (world.state.n or 0) + 1\nend\nfunction on_draw(frame)\n  frame:light(level:thing('lamp'), 30)\nend\n";
    let (plain_dir, fog_dir) = (pieces_folder("fog-off", "", ROOM, main), pieces_folder("fog-on", "  c.light.fog_density = 0.02\n", ROOM, main));
    let (mut plain, mut fog, mut undrawn) = (game_in(&plain_dir), game_in(&fog_dir), game_in(&fog_dir));
    assert_eq!(plain.fingerprint().unwrap(), fog.fingerprint().unwrap(), "the settings are no part of the fingerprint");
    let (_, clear) = play_drawn(&mut plain, 30);
    let (_, fogged) = play_drawn(&mut fog, 30);
    steps(&mut undrawn, 30);
    assert!(fogged.fog && !clear.fog, "the picture with fog drew it, the other none");
    let hash = undrawn.game.state_hash();
    assert_eq!((plain.game.state_hash(), fog.game.state_hash()), (hash, hash), "the run as never drawn");
    let (a, b) = (plain.compose(0.0, 16.0 / 9.0, Scene::Play, None), fog.compose(0.0, 16.0 / 9.0, Scene::Play, None));
    assert_eq!(a.fog, None, "unset: no fog");
    let f = b.fog.expect("c.light's fog");
    assert_eq!((f.density, f.lo, f.scale), (0.02, glam::Vec3::ZERO, 2), "the beams at half size: the default FOG, HIGH");
    assert_eq!(f.hi, fog.game.sim().world.size.as_vec3(), "the level's box");
    let off = game_in(&pieces_folder("fog-zero", "  c.light.fog_density = 0.02\n", ROOM, "function on_draw(frame)\n  frame:fog{ density = 0 }\nend\n"));
    assert_eq!(off.compose(0.0, 16.0 / 9.0, Scene::Play, None).fog, None, "frame:fog's density 0: none");
    fog.options.fog = crate::settings::Fog::Off;
    assert_eq!(fog.compose(0.0, 16.0 / 9.0, Scene::Play, None).fog, None, "the player's FOG off: none drawn");
    fog.options.fog = crate::settings::Fog::Low;
    assert_eq!(fog.compose(0.0, 16.0 / 9.0, Scene::Play, None).fog.map(|f| f.scale), Some(4), "LOW: the beams at a quarter");
}

/// `frame:fog` sets this picture's fog, what it leaves out c.light's; a
/// light's `fog` says how strongly it shows. A wrong word is a mistake at
/// the script's line naming what it wants, or the word meant.
#[test]
fn frame_fog_takes_its_words() {
    let draw = |name: &str, conf: &str, call: &str| {
        let mut g = game_in(&pieces_folder(name, conf, ROOM, &format!("function on_draw(frame)\n  {call}\nend\n")));
        let frame = g.compose(0.0, 16.0 / 9.0, Scene::Play, None);
        steps(&mut g, 1);
        (frame, halted(&g))
    };
    let (frame, e) = draw("fog-words", "  c.light.fog_color = { 127.5, 127.5, 127.5 }\n  c.light.fog_glow = 3\n", "frame:fog{ density = 0.05, anisotropy = 0.5 }");
    let f = frame.fog.unwrap_or_else(|| panic!("{e}"));
    assert_eq!((f.density, f.anisotropy, f.color, f.glow), (0.05, 0.5, [0.5; 3], 3.0), "the color and the glow c.light's");
    let (frame, e) = draw("fog-glow", "", "frame:fog{ density = 0.01, glow = 4 }");
    assert_eq!(frame.fog.map(|f| f.glow), Some(4.0), "{e}");
    let (frame, e) = draw("fog-glow-unset", "", "frame:fog{ density = 0.01 }");
    assert_eq!(frame.fog.map(|f| f.glow), Some(1.0), "unset: 1, as the air would: {e}");
    let (frame, e) = draw("fog-light", "", "frame:fog{ density = 0.01, color = { 255, 0, 0 } }\n  frame:light{ at = { x = 1, y = 2, z = 3 }, radius = 20, fog = 4 }");
    assert_eq!(frame.fog.map(|f| f.color), Some([1.0, 0.0, 0.0]), "{e}");
    assert_eq!(frame.lights.iter().find(|l| l.pos == glam::Vec3::new(1.0, 2.0, 3.0)).map(|l| l.fog), Some(4.0));
    for (call, says) in [
        ("frame:fog{ density = 2 }", "frame:fog: density is a number from 0 to 1"),
        ("frame:fog{ densty = 0.1 }", "did you mean `density`?"),
        ("frame:fog{ anisotropy = 1 }", "frame:fog: anisotropy is a number from -0.9 to 0.9"),
        ("frame:fog{ glow = 21 }", "frame:fog: glow is a number from 0 to 20"),
        ("frame:fog(0.1)", "frame:fog: a table of what it sets"),
        ("frame:light{ at = { x = 1, y = 2, z = 3 }, radius = 20, fog = 20 }", "frame:light: fog is a number from 0 to 10"),
    ] {
        let (_, e) = draw("fog-bad", "", call);
        assert!(e.contains(says) && e.contains("main.lua:2"), "{call}: {e}");
    }
}

/// A color of a light, the fog or the daylight on the wrong scale says the
/// call, the key, the form and the range wanted; a fourth argument of
/// `frame:light(at, radius, color)` is refused naming the table form; a
/// wrong word of `shadows` says what each word means; a level's light with
/// a word one letter off names the one meant.
#[test]
fn the_lights_mistakes_say_what_is_wanted() {
    for (call, says) in [
        ("frame:light{ at = { x = 1, y = 2, z = 3 }, radius = 20, color = { 1, 0.5, 0.2 } }", "frame:light: color: { 1, 0.5, 0.2 } reads as numbers from 0 to 1, but a color's are from 0 to 255: write { 255, 127.5, 51 } or \"#ff8033\""),
        ("frame:light{ at = { x = 1, y = 2, z = 3 }, radius = 20, color = { 600, 0, 0 } }", "frame:light: color: { 600, 0, 0 }: each number is from 0 to 255, not 600"),
        ("frame:light({ x = 1, y = 2, z = 3 }, 20, { 0.5, 0.5, 0.5 })", "frame:light: color: { 0.5, 0.5, 0.5 } reads as numbers from 0 to 1"),
        ("frame:fog{ density = 0.01, color = { 0.1, 0.1, 0.2 } }", "frame:fog: color: { 0.1, 0.1, 0.2 } reads as numbers from 0 to 1"),
        ("frame:daylight{ sky = { 0.1, 0.2, 0.9 } }", "frame:daylight: sky: { 0.1, 0.2, 0.9 } reads as numbers from 0 to 1"),
        ("frame:daylight{ sun_color = { 300, 0, 0 } }", "frame:daylight: sun_color: { 300, 0, 0 }: each number is from 0 to 255, not 300"),
        ("frame:light(player, 30, { 255, 200, 100 }, { cone = 30 })", "frame:light: a fourth argument is not taken; the rest of a light's words go in a table: frame:light{ at = player, radius = 30, color = { 255, 200, 120 }, cone = 30 }"),
        ("frame:light{ at = { x = 1, y = 2, z = 3 }, radius = 20, shadows = \"dynamic\" }", "frame:light: shadows: \"dynamic\" is none of \"none\", \"static\", \"all\" (\"none\": it shines through walls, \"static\": the level's voxels and pieces stop it, \"all\": moving things too)"),
        // A radius the short form gave unchecked, and one past a float.
        ("frame:light(player, 0 / 0)", "frame:light: radius is a number above 0 (how far it reaches, voxels)"),
        ("frame:light(player, math.huge)", "frame:light: radius is a number above 0 (how far it reaches, voxels)"),
        ("frame:light{ at = { x = 1, y = 2, z = 3 }, radius = 1e39 }", "frame:light: radius is a number above 0 (how far it reaches, voxels)"),
    ] {
        let g = game_in(&pieces_folder("light-says", "", ROOM, &format!("function on_draw(frame)\n  {call}\nend\n")));
        let _ = g.compose(0.0, 16.0 / 9.0, Scene::Play, None);
        assert!(halted(&g).contains(says) && halted(&g).contains("main.lua:2"), "{call}: {}", halted(&g));
    }
    // Whole numbers on the right scale, and no fourth argument, still draw;
    // a light faded to a radius of 0 or less lights nothing, as before.
    let g = game_in(&pieces_folder("light-fine", "", ROOM, "function on_draw(frame)\n  frame:light({ x = 1, y = 2, z = 3 }, 20, { 255, 128, 0 })\n  frame:light({ x = 4, y = 5, z = 6 }, 0)\n  frame:light({ x = 4, y = 5, z = 6 }, -5, { 255, 128, 0 })\n  frame:fog{ density = 0.01, color = { 10, 20, 30 } }\nend\n"));
    let f = g.compose(0.0, 16.0 / 9.0, Scene::Play, None);
    assert_eq!(halted(&g), "", "a color on its scale is fine");
    assert!(!f.lights.iter().any(|l| l.pos == glam::Vec3::new(4.0, 5.0, 6.0)), "faded out: no light");
    let level = ROOM.replace("light = { radius = 40 }", "light = { radius = 40, fallof = 2 }");
    let e = start_error(&pieces_folder("light-near", "", &level, ""));
    assert!(e.contains("'fallof' is no field of a light, did you mean 'falloff'?"), "{e}");
    let e = start_error(&pieces_folder("light-far", "", &ROOM.replace("light = { radius = 40 }", "light = { radius = 1e39 }"), ""));
    assert!(e.contains("a light's radius must be a number above 0 (voxels)"), "a radius past a float: {e}");
}
