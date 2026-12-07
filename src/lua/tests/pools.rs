//! Random levels from a pool of rooms (`[pool]`, `grid::pool`): laid anew
//! at every visit from the run's seed, the same seed the same level.

use super::*;

/// A room of block 4 in the front view, a row of cells, its doorways.
fn room(cells: &str, tags: &str, doors: &[(i32, &str)], places: &str) -> String {
    let doorways: String = doors.iter().map(|(x, way)| format!("\n[[doorway]]\nat = [{x}, 0, 0]\nfacing = \"{way}\"\nwidth = 1\nheight = 1\n")).collect();
    format!("format = \"voxcade level 1\"\nblock = 4\nsize = [{}, 1, 1]\nview = \"front\"\ntags = [{tags}]\n\n[blocks]\nrock = \"solid\"\n\n[legend]\nr = \"rock\"\n\n[cells]\nlayers = \"\"\"\n{cells}\n\"\"\"\n{doorways}{places}", cells.len())
}

/// A game whose second level is a pool of a first room, two between and
/// a last one.
fn pool_game(name: &str, main: &str) -> crate::scratch::Scratch {
    let dir = levels_folder(name, main, &[("a", &[])]);
    let conf = std::fs::read_to_string(dir.join("conf.lua")).unwrap().replacen("function conf(c)", "function conf(c)\n  c.saves = { slots = 1 }", 1);
    std::fs::write(dir.join("conf.lua"), conf).unwrap();
    std::fs::create_dir_all(dir.join("rooms/crypt")).unwrap();
    std::fs::write(dir.join("rooms/crypt/gate.toml"), room("r.", "\"start\"", &[(1, "east")], "\n[[place]]\nname = \"start\"\nat = [2, 2, 4]\n")).unwrap();
    std::fs::write(dir.join("rooms/crypt/hall.toml"), room(".r.", "", &[(0, "west"), (2, "east")], "")).unwrap();
    std::fs::write(dir.join("rooms/crypt/well.toml"), room(".rr.", "", &[(0, "west"), (3, "east")], "")).unwrap();
    std::fs::write(dir.join("rooms/crypt/throne.toml"), room(".r", "\"boss\"", &[(0, "west")], "\n[[place]]\nname = \"throne\"\nat = [6, 2, 4]\n")).unwrap();
    std::fs::write(dir.join("levels/b.toml"), "format = \"voxcade level 1\"\nblock = 4\n\n[blocks]\nrock = \"solid\"\n\n[pool]\nrooms = \"rooms/crypt\"\nlength = [3, 5]\nfirst = \"start\"\nlast = \"boss\"\nclosed_by = \"rock\"\n").unwrap();
    dir
}

const ROOMS: &str = "local s = '' for _, r in ipairs(level.rooms) do s = s .. r.name .. '@' .. r.at.x .. ',' .. r.rotation .. ' ' end return s";

/// Entering a pool level lays its rooms: the first tagged start, the last
/// tagged boss, as many as its length says, its places the first room's
/// start and the last's; the same seed lays the same, another may lay
/// another; a save brings the layout back.
#[test]
fn a_pool_level_is_laid_from_its_rooms_by_the_seed() {
    let dir = pool_game("pool", "function on_tick() end\n");
    let mut g = game_in(&dir);
    assert_eq!(halted(&g), "");
    let laid = |g: &mut Session<LuaGame>, seed: u64| {
        g.set_seed(seed);
        g.eval("world:go_to('b')").unwrap();
        g.step(&Input::default());
        g.eval(ROOMS).unwrap()
    };
    let first = laid(&mut g, 5);
    let names: Vec<&str> = first.trim_matches('"').split_whitespace().map(|r| r.split('@').next().unwrap()).collect();
    assert!((3..=5).contains(&names.len()) && names[0] == "gate" && *names.last().unwrap() == "throne", "{first}");
    let places = g.eval("level.places.throne ~= nil, level.places.start ~= nil").unwrap();
    assert_eq!(places, "true\ttrue", "the first room's start and the last's places");
    let mut same = game_in(&dir);
    assert_eq!(laid(&mut same, 5), first, "the same seed lays the same");
    let others: Vec<String> = (1..12).map(|s| laid(&mut game_in(&dir), s * 7919)).collect();
    assert!(others.iter().any(|o| *o != first), "other seeds lay others: {others:?}");
    // A save brings the layout back.
    g.eval("world:save(1)").unwrap();
    g.step(&Input::default());
    let text = g.slots.read(1).unwrap().to_string();
    let mut back = game_in(&dir);
    back.start_from(&text).unwrap();
    assert_eq!(back.eval(ROOMS).unwrap(), first, "as saved");
}

/// A pool whose rooms lack a tag it names, or a room without a doorway,
/// is a mistake as the game loads.
#[test]
fn a_pools_mistakes_are_said_as_the_game_loads() {
    let dir = pool_game("pool-bad", "function on_tick() end\n");
    std::fs::write(dir.join("levels/b.toml"), std::fs::read_to_string(dir.join("levels/b.toml")).unwrap().replace("last = \"boss\"", "last = \"dragon\"")).unwrap();
    let e = start_error(&dir);
    assert!(e.contains("no room of rooms/crypt is tagged \"dragon\""), "{e}");
}
