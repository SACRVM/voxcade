//! The RPG kit's rules, each tried in a small world built in code.

use glam::IVec3;

use super::*;
use crate::sim::tests::flat_world;

/// The kit's weapons and kinds, at its scale, a hero 16 voxels tall and
/// `things` besides.
fn config(things: &[(&str, &str)]) -> GameConfig {
    let table: toml::Table = toml::from_str(kinds::KIT).unwrap();
    let mut cfg = GameConfig { kit: Some("rpg".into()), ..GameConfig::default() };
    cfg.physics.body_width = 6.0;
    cfg.state.player = toml::from_str("hp = 100").unwrap();
    cfg.actions = vec!["dodge".into()];
    for (name, t) in table["things"].as_table().unwrap() {
        let mut t = t.as_table().unwrap().clone();
        t.insert("height".into(), toml::Value::Float(16.0));
        cfg.things.insert(name.clone(), t);
    }
    cfg.game.insert("weapons".into(), table["weapons"].clone());
    for (name, text) in things {
        cfg.things.insert(name.to_string(), toml::from_str(text).unwrap());
    }
    cfg
}

/// A game in `world` with things of these kinds at these cells.
fn game(world: World, cfg: &GameConfig, things: &[(&str, IVec3)]) -> Rpg {
    let rules = Rules::from_game(cfg, |_| None).unwrap();
    let markers: Vec<Marker> = things.iter().map(|&(kind, cell)| Marker { kind: rules.find(kind).unwrap(), cell }).collect();
    Rpg::new(world, cfg, rules, &markers)
}

fn floor() -> World {
    flat_world(IVec3::new(160, 160, 24))
}

fn body(g: &Rpg, id: Id) -> &Body {
    &g.things.get(id).unwrap().body
}

/// The first thing of `kind`.
fn first(g: &Rpg, kind: &str) -> Id {
    let k = g.rules.find(kind).unwrap();
    g.things.iter().find(|t| t.kind == k).unwrap().id
}

/// The keys with `action` held (and a direction).
fn press(g: &Rpg, action: &str) -> Input {
    let mut input = Input::default();
    input.hold(g.rules.action(action).unwrap(), true);
    input
}

fn run(g: &mut Rpg, input: &Input, ticks: usize) {
    for _ in 0..ticks {
        g.run(input);
    }
}

/// Keys and the stick walk the hero, the keys turning with the camera;
/// it turns to its way at its rotation speed, not at once.
#[test]
fn the_hero_walks_and_turns_at_its_speed() {
    let cfg = config(&[]);
    let mut g = game(floor(), &cfg, &[("hero", IVec3::new(80, 80, 1))]);
    let hero = g.hero.unwrap();
    let start = body(&g, hero).pos;
    run(&mut g, &Input { right: true, ..Input::default() }, 60);
    let moved = body(&g, hero).pos - start;
    assert!((moved.x - 60.0).abs() < 6.0 && moved.y.abs() < 0.5, "a second east at 60: {moved}");
    // The stick at half lean walks at half speed.
    let start = body(&g, hero).pos;
    run(&mut g, &Input { moves: [0, 63], ..Input::default() }, 60);
    let moved = body(&g, hero).pos - start;
    assert!((moved.y - 30.0).abs() < 4.0, "half lean north: {moved}");
    // From facing north it turns south at 720 degrees a second: 180 in 15 ticks.
    run(&mut g, &Input { down: true, ..Input::default() }, 7);
    assert!(body(&g, hero).facing.y > -0.9, "not round yet: {}", body(&g, hero).facing);
    run(&mut g, &Input { down: true, ..Input::default() }, 10);
    assert!(body(&g, hero).facing.y < -0.99, "round: {}", body(&g, hero).facing);
}

/// A sword's blow: a wind-up, then the strike hits the fighter in front
/// once, armor off its damage, thrown back, white, staggered; the phases
/// are what `thing.phase` says.
#[test]
fn a_blow_winds_up_strikes_once_and_recovers() {
    let cfg = config(&[("dummy", "behavior = \"fighter\"\nhp = 100\nteam = \"enemies\"\narmor = 20\nsight = 0\nheight = 16")]);
    let mut g = game(floor(), &cfg, &[("hero", IVec3::new(80, 80, 1)), ("dummy", IVec3::new(80, 88, 1))]);
    let (hero, dummy) = (g.hero.unwrap(), first(&g, "dummy"));
    // Facing north (the dummy) first.
    run(&mut g, &Input { up: true, ..Input::default() }, 2);
    run(&mut g, &Input::default(), 20);
    g.run(&press(&g, "attack"));
    assert_eq!(doing(&g, hero).map(|d| d.1), Some("windup"));
    run(&mut g, &Input::default(), 4);
    assert_eq!(doing(&g, hero).map(|d| (d.0.unwrap(), d.1)), Some(("sword".to_string(), "strike")));
    let hp = g.things.get(dummy).unwrap().hp;
    assert_eq!(hp, 100 - taken(10, 20), "10 less a fifth: {hp}");
    assert!(g.things.get(dummy).unwrap().flash > 0 && doing(&g, dummy).map(|d| d.1) == Some("stagger"));
    run(&mut g, &Input::default(), 3);
    assert_eq!(g.things.get(dummy).unwrap().hp, hp, "once a blow");
    assert!(body(&g, dummy).pos.y > 88.5, "thrown back: {}", body(&g, dummy).pos);
    run(&mut g, &Input::default(), 2);
    assert_eq!(doing(&g, hero).map(|d| d.1), Some("recovery"));
    run(&mut g, &Input::default(), 12);
    assert_eq!(doing(&g, hero), None, "over");
}

/// The same action pressed during a blow gives the next of its chain,
/// waiting for no cooldown; the chain ends at its last.
#[test]
fn a_combo_chains_by_the_same_action() {
    let cfg = config(&[]);
    let mut g = game(floor(), &cfg, &[("hero", IVec3::new(80, 80, 1))]);
    let hero = g.hero.unwrap();
    let (attack, none) = (press(&g, "attack"), Input::default());
    let mut seen = Vec::new();
    for i in 0..120 {
        // Pressed again and again, a tick down and a tick up.
        g.run(if i % 2 == 0 { &attack } else { &none });
        if let Some((Some(w), _, _)) = doing(&g, hero)
            && seen.last() != Some(&w)
        {
            seen.push(w);
        }
    }
    assert_eq!(&seen[..3], ["sword", "sword_2", "sword_3"], "{seen:?}");
}

/// A dodge goes fast its way and nothing hurts the hero meanwhile; after
/// it, a hit counts again.
#[test]
fn nothing_hurts_a_dodge() {
    let cfg = config(&[]);
    let mut g = game(floor(), &cfg, &[("hero", IVec3::new(80, 80, 1))]);
    let hero = g.hero.unwrap();
    let start = body(&g, hero).pos;
    let mut dodge = press(&g, "dodge");
    dodge.right = true;
    g.run(&dodge);
    assert_eq!(doing(&g, hero).map(|d| d.1), Some("dodge"));
    g.hit_by(hero, 50, [0.0, 0.0], 0, None, None, start);
    assert_eq!(g.status.hp, 100, "nothing hurts a dodge");
    run(&mut g, &Input::default(), 30);
    assert!(body(&g, hero).pos.x - start.x > 30.0, "it went its way: {}", body(&g, hero).pos);
    g.hit_by(hero, 50, [0.0, 0.0], 0, None, None, start);
    assert_eq!(g.status.hp, 50);
}

/// A fighter wakes on a foe in sight, never through a wall; awake, it
/// finds its way round the wall to the hero and strikes.
#[test]
fn a_fighter_sees_no_one_through_a_wall_and_goes_round_it() {
    let mut world = floor();
    // A wall from the west edge to x 110, the hero north of it.
    for x in 0..110 {
        for y in 76..80 {
            for z in 1..20 {
                world.set_raw(IVec3::new(x, y, z), 1);
            }
        }
    }
    let cfg = config(&[("brute", "like = \"fighter\"\nsight = 60\nlose_sight = 300")]);
    let mut g = game(world, &cfg, &[("hero", IVec3::new(60, 100, 1)), ("brute", IVec3::new(60, 50, 1))]);
    let brute = first(&g, "brute");
    run(&mut g, &Input::default(), 60);
    assert!((body(&g, brute).pos - Vec3::new(60.5, 50.5, 1.0)).truncate().length() < 1.0, "it saw nobody through the wall");
    // Woken by the hero coming round the wall's end and back again.
    let hero = g.hero.unwrap();
    g.things.get_mut(hero).unwrap().body.pos = Vec3::new(100.0, 55.0, 1.0);
    run(&mut g, &Input::default(), 10);
    g.things.get_mut(hero).unwrap().body.pos = Vec3::new(60.0, 100.0, 1.0);
    let mut hit = false;
    for _ in 0..900 {
        g.run(&Input::default());
        hit |= g.status.hp < 100;
    }
    assert!(hit, "it came round the wall and struck: it stands at {}", body(&g, brute).pos);
}

/// A foe staggered by a hit is not staggered again until it has acted
/// itself: blows as fast as one may never hold it for ever.
#[test]
fn no_stun_lock() {
    let cfg = config(&[("dummy", "behavior = \"fighter\"\nhp = 1000\nteam = \"enemies\"\nweapon = \"club\"\nsight = 100\nheight = 16")]);
    let mut g = game(floor(), &cfg, &[("hero", IVec3::new(80, 80, 1)), ("dummy", IVec3::new(80, 88, 1))]);
    let dummy = first(&g, "dummy");
    let mut struck = false;
    for _ in 0..300 {
        let hero = g.hero.unwrap();
        // The hero strikes it again the moment the last stagger ends.
        g.hit_by(dummy, 1, [0.0, 0.0], 12, None, Some(hero), body(&g, hero).pos);
        g.run(&Input::default());
        struck |= g.status.hp < 100;
    }
    assert!(struck, "it struck back for all the blows");
}

/// Ten fighters on one hero stand apart, never in each other.
#[test]
fn fighters_stand_apart() {
    let cfg = config(&[]);
    let mut things = vec![("hero", IVec3::new(80, 80, 1))];
    for i in 0..10 {
        things.push(("fighter", IVec3::new(60 + i * 4, 40, 1)));
    }
    let mut g = game(floor(), &cfg, &things);
    run(&mut g, &Input::default(), 240);
    let k = g.rules.find("fighter").unwrap();
    let at: Vec<Vec3> = g.things.iter().filter(|t| t.kind == k).map(|t| t.body.pos).collect();
    for (i, a) in at.iter().enumerate() {
        for b in &at[i + 1..] {
            assert!((*a - *b).truncate().length() > 3.0, "{a} and {b} stand in each other");
        }
    }
}

/// An arrow flies its way, hits the first foe in it and is gone; one that
/// meets a wall stops there.
#[test]
fn an_arrow_hits_the_first_foe_and_stops_at_a_wall() {
    let mut world = floor();
    for y in 0..160 {
        for z in 1..20 {
            world.set_raw(IVec3::new(150, y, z), 1);
        }
    }
    let cfg = config(&[("dummy", "behavior = \"fighter\"\nhp = 100\nteam = \"enemies\"\nsight = 0\nheight = 16")]);
    let mut g = game(world, &cfg, &[("hero", IVec3::new(40, 80, 1)), ("dummy", IVec3::new(100, 80, 1))]);
    let dummy = first(&g, "dummy");
    g.status.stock[0].insert("bow".into(), 30);
    run(&mut g, &Input { right: true, ..Input::default() }, 2);
    run(&mut g, &Input::default(), 20);
    g.run(&press(&g, "shoot"));
    run(&mut g, &Input::default(), 60);
    assert_eq!(g.things.get(dummy).unwrap().hp, 92, "one arrow, 8");
    assert_eq!(g.status.stock[0]["bow"], 29, "one arrow spent");
    let arrow = g.rules.find("arrow").unwrap();
    assert!(g.things.iter().all(|t| t.kind != arrow), "the arrow is gone");
    // Without the dummy, the next one stops at the wall.
    g.things.remove(dummy);
    run(&mut g, &Input::default(), 30);
    g.run(&press(&g, "shoot"));
    run(&mut g, &Input::default(), 8);
    let flying: Vec<Vec3> = g.things.iter().filter(|t| t.kind == arrow).map(|t| t.body.pos).collect();
    assert_eq!(flying.len(), 1);
    run(&mut g, &Input::default(), 40);
    assert!(g.things.iter().all(|t| t.kind != arrow), "stopped at the wall");
}

/// A hero down is left alone: the fighters go home.
#[test]
fn fighters_leave_the_downed_alone() {
    let cfg = config(&[]);
    let mut g = game(floor(), &cfg, &[("hero", IVec3::new(80, 80, 1)), ("fighter", IVec3::new(80, 120, 1))]);
    let fighter = first(&g, "fighter");
    run(&mut g, &Input::default(), 120);
    assert!(body(&g, fighter).pos.y < 110.0, "it came for the hero");
    g.status.hp = 0;
    run(&mut g, &Input::default(), 600);
    assert!(body(&g, fighter).pos.y > 115.0, "home again: {}", body(&g, fighter).pos);
}

/// Armor takes whole percent off a hit's damage, at least 1 left.
#[test]
fn armor_takes_whole_percent_off() {
    assert_eq!((taken(10, 0), taken(10, 25), taken(5, 30), taken(1, 90), taken(2, 25)), (10, 8, 4, 1, 2));
}

/// The same run twice is the same to the bit: no clock, no order of a
/// hash, every random draw from the game's own.
#[test]
fn a_fight_plays_the_same_twice() {
    let cfg = config(&[]);
    let things = [("hero", IVec3::new(80, 80, 1)), ("fighter", IVec3::new(80, 110, 1)), ("archer", IVec3::new(120, 90, 1)), ("grave", IVec3::new(40, 120, 1))];
    let play = || {
        let mut g = game(floor(), &cfg, &things);
        let mut hashes = Vec::new();
        for i in 0..600 {
            let mut input = press(&g, if i % 40 < 3 { "attack" } else { "dodge" });
            if i % 40 >= 3 && i % 40 != 20 {
                input = Input { moves: [(i % 127) as i8, 40], ..Input::default() };
            }
            g.run(&input);
            hashes.push(g.state_hash());
        }
        hashes
    };
    assert_eq!(play(), play());
}

/// A figure with the rig's hands, 32 tall, and a weapon's model.
const HANDS: &str = "format = \"voxcade voxel 1\"\nsize = [2, 2, 2]\n\n[palette]\na = \"#808080\"\n\n[[part]]\nname = \"body\"\nlayers = \"\"\"\naa\naa\n\naa\naa\n\"\"\"\n\n[[part]]\nname = \"hand_right\"\nparent = \"body\"\njoint = [1, 0, 1]\n";

/// The hero's figure holds the first weapon of its first attack between
/// blows, the blow's own while it attacks with one that has a model, in
/// the hand the weapon names.
#[test]
fn a_hero_holds_its_blows_weapon_and_else_its_first() {
    let mut cfg = config(&[]);
    let hero = cfg.things.get_mut("hero").unwrap();
    hero.insert("model".into(), "hero.vvx".into());
    hero.insert("rig".into(), "humanoid".into());
    let weapons = cfg.game.get_mut("weapons").unwrap().as_table_mut().unwrap();
    weapons["sword"].as_table_mut().unwrap().insert("model".into(), "sword.vvx".into());
    let bow = weapons["bow"].as_table_mut().unwrap();
    bow.insert("model".into(), "bow.vvx".into());
    bow.insert("hand".into(), "left".into());
    let rules = Rules::from_game(&cfg, |_| Some(IVec3::new(2, 2, 2))).unwrap();
    let markers = [Marker { kind: rules.find("hero").unwrap(), cell: IVec3::new(40, 40, 1) }];
    let mut g = Rpg::new(floor(), &cfg, rules, &markers);
    let hero = first(&g, "hero");
    assert_eq!(g.held(g.things.get(hero).unwrap()), Some(("sword.vvx", "hand_right")), "between blows its first attack's");
    g.status.stock[0].insert("bow".into(), 30);
    let shoot = press(&g, "shoot");
    run(&mut g, &shoot, 2);
    assert_eq!(g.held(g.things.get(hero).unwrap()), Some(("bow.vvx", "hand_left")), "shooting, the bow in its left hand");
    // The figure lacks the left hand that holds the bow.
    let models: BTreeMap<&str, crate::vox::VoxModel> = [("hero.vvx", crate::vvx::read(HANDS).unwrap()), ("sword.vvx", crate::vvx::read(HANDS).unwrap()), ("bow.vvx", crate::vvx::read(HANDS).unwrap())].into();
    let e = format!("{:#}", check_held(&g.rules, |f| models.get(f)).unwrap_err());
    assert_eq!(e, "c.things.hero: its model hero.vvx has no part hand_left to hold bow.vvx (c.weapons.bow.model); an empty part hand_left at the hand holds it");
    let none: BTreeMap<&str, crate::vox::VoxModel> = [("hero.vvx", crate::vvx::read(HANDS).unwrap())].into();
    let e = format!("{:#}", check_held(&g.rules, |f| none.get(f)).unwrap_err());
    assert!(e.starts_with("c.weapons.bow.model = \"bow.vvx\": no model of the game"), "{e}");
}

/// A hero pressing diagonally into a wall slides along it, at the speed
/// the stick's lean across the wall leaves it (the camera across a corner
/// makes every press of an arrow a diagonal on the grid's walls).
#[test]
fn a_hero_pressing_into_a_wall_slides_along_it() {
    let mut world = floor();
    for x in 0..160 {
        for z in 1..20 {
            world.set_raw(IVec3::new(x, 90, z), 1);
        }
    }
    let cfg = config(&[]);
    let mut g = game(world, &cfg, &[("hero", IVec3::new(40, 80, 1))]);
    let hero = first(&g, "hero");
    let into = Input { right: true, up: true, ..Input::default() };
    run(&mut g, &into, 60);
    let at = body(&g, hero).pos;
    assert!(at.y < 90.0 && at.y > 85.0, "against the wall: {at}");
    let was = at.x;
    run(&mut g, &into, 60);
    let gone = body(&g, hero).pos.x - was;
    assert!(gone > 20.0, "it slides along the wall: {gone} voxels in a second");
}

/// Each weapon waits on its own cooldown: the sword's holds back the next
/// blow, not the bow; `thing:cooldown`'s answer by action or weapon.
#[test]
fn each_weapon_waits_on_its_own_cooldown() {
    let mut cfg = config(&[]);
    let weapons = cfg.game.get_mut("weapons").unwrap().as_table_mut().unwrap();
    let sword = weapons["sword"].as_table_mut().unwrap();
    sword.insert("cooldown".into(), toml::Value::Integer(60));
    sword.insert("combo".into(), toml::Value::String(String::new()));
    let mut g = game(floor(), &cfg, &[("hero", IVec3::new(80, 80, 1))]);
    g.status.stock[0].insert("bow".into(), 30);
    let hero = g.hero.unwrap();
    use crate::lua::host::Host;
    assert_eq!(g.cooldown(hero, "attack"), Ok((0, 60)), "none running: the weapon's");
    let attack = press(&g, "attack");
    g.run(&attack);
    run(&mut g, &Input::default(), 40);
    assert_eq!(doing(&g, hero), None, "the blow is over");
    let (left, whole) = g.cooldown(hero, "sword").unwrap();
    assert!(left > 0 && whole == 60, "the sword waits: {left} of {whole}");
    g.run(&attack);
    assert_eq!(doing(&g, hero), None, "no blow while the sword waits");
    let shoot = press(&g, "shoot");
    g.run(&shoot);
    assert_eq!(doing(&g, hero).and_then(|d| d.0), Some("bow".to_string()), "the bow does not wait for the sword");
    assert!(g.cooldown(hero, "kick").unwrap_err().contains("no action or weapon called 'kick'"));
}

/// A thing's own scales: twice the damage, attacks twice as quick, half
/// the walking speed; its most hit points hold its hp down.
#[test]
fn a_things_own_scales_change_its_damage_speed_and_most_hp() {
    use crate::lua::host::{Host, Kept};
    let cfg = config(&[("dummy", "behavior = \"fighter\"\nhp = 100\nteam = \"enemies\"\nsight = 0\nheight = 16")]);
    let mut g = game(floor(), &cfg, &[("hero", IVec3::new(80, 80, 1)), ("dummy", IVec3::new(80, 88, 1))]);
    let (hero, dummy) = (g.hero.unwrap(), first(&g, "dummy"));
    g.set_player_kept("damage_scale", Kept::Number(200)).unwrap();
    g.set_player_kept("attack_speed_scale", Kept::Number(200)).unwrap();
    assert!(g.set_player_kept("attack_speed_scale", Kept::Number(500)).unwrap_err().contains("25 to 400"));
    run(&mut g, &Input { up: true, ..Input::default() }, 2);
    run(&mut g, &Input::default(), 20);
    g.run(&press(&g, "attack"));
    run(&mut g, &Input::default(), 2);
    assert_eq!(doing(&g, hero).map(|d| d.1), Some("strike"), "a wind-up of 4 ticks in 2");
    assert_eq!(g.things.get(dummy).unwrap().hp, 80, "twice the sword's 10");
    // Half the walking speed.
    g.set_player_kept("move_speed_scale", Kept::Number(50)).unwrap();
    run(&mut g, &Input::default(), 30);
    let start = body(&g, hero).pos;
    run(&mut g, &Input { right: true, ..Input::default() }, 60);
    let moved = (body(&g, hero).pos - start).x;
    assert!((moved - 30.0).abs() < 4.0, "half of 60: {moved}");
    // Its most hit points.
    assert_eq!(g.player_kept("max_hp"), Some(Kept::Number(100)), "its kind's");
    g.set_player_kept("max_hp", Kept::Number(40)).unwrap();
    assert_eq!(g.status.hp, 40, "held down");
    assert!(g.set_player_number("hp", 90));
    assert_eq!(g.status.hp, 40, "never above it");
}

/// A hero looks the way it walks while a mouse points elsewhere (the
/// window gives `aim` from the mouse whenever the game has a pointer), and
/// a blow begun by a key goes that way too, not where the pointer rests;
/// a stick held to aim, with no mouse, turns it as before.
#[test]
fn a_hero_looks_and_strikes_where_it_walks_whatever_the_mouse() {
    let cfg = config(&[]);
    let mut g = game(floor(), &cfg, &[("hero", IVec3::new(80, 80, 1))]);
    let hero = g.hero.unwrap();
    let mouse = || Some(Box::new(crate::input::Pointer::default()));
    // Walking east, the pointer resting to the west.
    let walk = Input { right: true, aim: [-127, 0], pointer: mouse(), ..Input::default() };
    run(&mut g, &walk, 40);
    assert!(body(&g, hero).facing.x > 0.99, "it looks where it walks: {}", body(&g, hero).facing);
    // A blow begun by a key while walking east goes east.
    let mut blow = press(&g, "attack");
    (blow.right, blow.aim, blow.pointer) = (true, [-127, 0], mouse());
    g.run(&blow);
    let way = g.things.get(hero).unwrap().brain.fight().unwrap().way;
    assert!(way.x > 0.99, "the blow goes the way it walks: {way}");
    run(&mut g, &walk, 30);
    assert!(body(&g, hero).facing.x > 0.99, "and it still looks east: {}", body(&g, hero).facing);
    run(&mut g, &Input::default(), 40);
    // A stick held to aim, no mouse: it looks that way while it walks.
    let stick = Input { right: true, aim: [0, 127], ..Input::default() };
    run(&mut g, &stick, 40);
    assert!(body(&g, hero).facing.y > 0.99, "the stick aims: {}", body(&g, hero).facing);
}

/// A game played with the mouse: `click` walks, `back` shoots.
fn mouse_config() -> GameConfig {
    let mut cfg = config(&[("dummy", "behavior = \"fighter\"\nhp = 100\nteam = \"enemies\"\nsight = 0\nheight = 16")]);
    cfg.actions = vec!["dodge".into(), "click".into(), "back".into()];
    cfg.pointer = toml::Value::String("system".into()).try_into().ok();
    let hero = cfg.things.get_mut("hero").unwrap();
    hero.insert("pointer_walk".into(), "click".into());
    hero.insert("pointer_attack".into(), "attack".into());
    hero.insert("pointer_aims".into(), toml::from_str("back = \"shoot\"").unwrap());
    cfg
}

/// The pointer on the level at `at`, on the thing `thing` if any.
fn pointing(at: Vec3, thing: Option<Id>) -> Option<Box<crate::input::Pointer>> {
    let met = crate::input::Met { thing: thing.map(|t| t.raw()), at: Some(([(at.x * 16.0) as i32, (at.y * 16.0) as i32, (at.z * 16.0) as i32], 4)), ..Default::default() };
    Some(Box::new(crate::input::Pointer { level: Some(met), ..Default::default() }))
}

/// Played with the mouse: the walk action held walks the hero to the
/// pointer and stops it there; let go, it stands; the keys come first.
#[test]
fn the_pointer_walks_the_hero_to_where_it_points() {
    let cfg = mouse_config();
    let mut g = game(floor(), &cfg, &[("hero", IVec3::new(40, 80, 1))]);
    let hero = g.hero.unwrap();
    let spot = Vec3::new(100.0, 80.0, 1.0);
    let mut hold = press(&g, "click");
    hold.pointer = pointing(spot, None);
    run(&mut g, &hold, 120);
    let at = body(&g, hero).pos;
    assert!((at.x - 100.0).abs() < 3.0 && (at.y - 80.5).abs() < 3.0, "it stands where the pointer is: {at}");
    assert!(body(&g, hero).facing.x > 0.9, "looking the way it came: {}", body(&g, hero).facing);
    // Not held, the pointer walks nobody.
    let rest = Input { pointer: pointing(Vec3::new(40.0, 80.0, 1.0), None), ..Input::default() };
    run(&mut g, &rest, 60);
    assert!((body(&g, hero).pos.x - at.x).abs() < 1.0, "let go, it stands");
    // The keys before the pointer.
    let mut both = press(&g, "click");
    (both.up, both.pointer) = (true, pointing(Vec3::new(40.0, 80.0, 1.0), None));
    run(&mut g, &both, 30);
    assert!(body(&g, hero).pos.y > at.y + 10.0, "the keys walk it: {}", body(&g, hero).pos);
}

/// Held on a foe, it walks into its weapon's reach and strikes it, again
/// while held; a foe out of reach is not struck from afar.
#[test]
fn the_pointer_held_on_a_foe_walks_in_and_strikes() {
    let cfg = mouse_config();
    let mut g = game(floor(), &cfg, &[("hero", IVec3::new(40, 80, 1)), ("dummy", IVec3::new(110, 80, 1))]);
    let (hero, dummy) = (g.hero.unwrap(), first(&g, "dummy"));
    let on_foe = |g: &Rpg| {
        let mut i = press(g, "click");
        i.pointer = pointing(body(g, dummy).pos, Some(dummy));
        i
    };
    for _ in 0..20 {
        let i = on_foe(&g);
        g.run(&i);
    }
    assert_eq!(g.things.get(dummy).unwrap().hp, 100, "not from afar");
    assert!(body(&g, hero).pos.x > 50.0, "it walks to it: {}", body(&g, hero).pos);
    for _ in 0..160 {
        let i = on_foe(&g);
        g.run(&i);
    }
    let hp = g.things.get(dummy).unwrap().hp;
    assert!(hp <= 80, "struck more than once while held: {hp}");
}

/// An action of `pointer_aims` begins its attack towards the pointer,
/// whatever way the hero faces; the attack's own action goes the way it
/// faces, the pointer resting elsewhere.
#[test]
fn an_aimed_action_attacks_towards_the_pointer() {
    let cfg = mouse_config();
    let mut g = game(floor(), &cfg, &[("hero", IVec3::new(80, 80, 1))]);
    let hero = g.hero.unwrap();
    g.status.stock[0].insert("bow".into(), 30);
    run(&mut g, &Input { right: true, ..Input::default() }, 30);
    let north = body(&g, hero).pos + Vec3::new(0.0, 60.0, 0.0);
    let mut aim = press(&g, "back");
    aim.pointer = pointing(north, None);
    g.run(&aim);
    let f = g.things.get(hero).unwrap().brain.fight().unwrap();
    assert_eq!(f.act.as_ref().map(|a| g.rules.weapon_names[a.weapon].as_str()), Some("bow"), "the right button shoots");
    assert!(f.way.y > 0.99, "towards the pointer: {}", f.way);
    run(&mut g, &Input::default(), 60);
    // Shoot's own key: the way it faces, the pointer resting north.
    run(&mut g, &Input { right: true, pointer: pointing(north, None), ..Input::default() }, 30);
    let mut key = press(&g, "shoot");
    key.pointer = pointing(north, None);
    g.run(&key);
    let way = g.things.get(hero).unwrap().brain.fight().unwrap().way;
    assert!(way.x > 0.99, "its own key shoots the way it faces: {way}");
}

/// The pointer's keys name actions of the game and attacks of the hero.
#[test]
fn the_pointers_keys_are_checked_as_the_game_loads() {
    let mut cfg = mouse_config();
    cfg.things.get_mut("hero").unwrap().insert("pointer_walk".into(), "klick".into());
    let e = format!("{:#}", Rules::from_game(&cfg, |_| None).unwrap_err());
    assert!(e.contains("c.things.hero.pointer_walk: \"klick\" is no action of the game"), "{e}");
    let mut cfg = mouse_config();
    cfg.things.get_mut("hero").unwrap().insert("pointer_attack".into(), "bash".into());
    let e = format!("{:#}", Rules::from_game(&cfg, |_| None).unwrap_err());
    assert!(e.contains("c.things.hero.pointer_attack: \"bash\" is no attack"), "{e}");
    let mut cfg = mouse_config();
    cfg.pointer = None;
    let e = format!("{:#}", Rules::from_game(&cfg, |_| None).unwrap_err());
    assert!(e.contains("need a pointer in the game"), "{e}");
}

/// Walking down a step of a voxel (a path trodden under the lawn) is
/// walking still: the figure does not take the pose of the air for the
/// ticks it has no ground under it, and its steps go on.
#[test]
fn a_step_down_of_a_voxel_is_no_jump_to_the_figure() {
    let mut world = floor();
    for x in 0..60 {
        for y in 0..160 {
            world.set_raw(IVec3::new(x, y, 1), 1);        // a lawn a voxel over the path east of it
        }
    }
    let cfg = config(&[]);
    let mut g = game(world, &cfg, &[("hero", IVec3::new(30, 80, 2))]);
    let hero = g.hero.unwrap();
    let east = Input { right: true, ..Input::default() };
    run(&mut g, &east, 20);
    let mut walked = body(&g, hero).walked;
    for tick in 0..60 {
        g.run(&east);
        let b = body(&g, hero);
        assert_eq!(b.motion().0, crate::sim::Motion::Walking, "tick {tick} at {}: on the ground {}", b.pos, b.on_ground);
        assert!(b.walked >= walked, "its steps are not begun anew at tick {tick}: {} after {walked}", b.walked);
        walked = b.walked;
    }
    assert!(body(&g, hero).pos.z < 1.5 && body(&g, hero).pos.x > 60.0, "down on the path: {}", body(&g, hero).pos);
}

/// With the camera across a corner a hero's keys walk along the level's
/// axes where its kind says `key_ways = "level"`: up east (up and to the
/// right on the screen), right south; the stick leans as the screen
/// shows. Without the word, up walks up the screen: north-east.
#[test]
fn the_keys_walk_along_the_levels_axes_where_the_kind_says() {
    let mut cfg = config(&[]);
    cfg.camera.yaw = 45.0;
    let walked = |cfg: &GameConfig, input: Input| {
        let mut g = game(floor(), cfg, &[("hero", IVec3::new(80, 80, 1))]);
        let hero = g.hero.unwrap();
        let from = body(&g, hero).pos;
        run(&mut g, &input, 30);
        (body(&g, hero).pos - from).truncate()
    };
    let up = walked(&cfg, Input { up: true, ..Input::default() });
    assert!(up.x > 10.0 && up.y > 10.0, "up the screen is north-east: {up}");
    cfg.things.get_mut("hero").unwrap().insert("key_ways".into(), "level".into());
    let up = walked(&cfg, Input { up: true, ..Input::default() });
    assert!(up.x > 15.0 && up.y.abs() < 0.5, "up walks east, along the level: {up}");
    let right = walked(&cfg, Input { right: true, ..Input::default() });
    assert!(right.y < -15.0 && right.x.abs() < 0.5, "right walks south: {right}");
    let stick = walked(&cfg, Input { moves: [0, 127], ..Input::default() });
    assert!(stick.x > 10.0 && stick.y > 10.0, "the stick leans as the screen shows: {stick}");
}

/// One click sends the hero: it walks to the point by itself, the button
/// let go, as such games are played; the keys take it over; a wall in the
/// way and it gives up instead of leaning on it for good.
#[test]
fn a_click_sends_the_hero_and_it_walks_there_by_itself() {
    let cfg = mouse_config();
    let mut g = game(floor(), &cfg, &[("hero", IVec3::new(40, 80, 1))]);
    let hero = g.hero.unwrap();
    let click = |g: &Rpg, at: Vec3| {
        let mut i = press(g, "click");
        i.pointer = pointing(at, None);
        i
    };
    let i = click(&g, Vec3::new(110.0, 80.0, 1.0));
    g.run(&i);
    // The pointer wanders off, no button held: it goes where it was sent.
    let idle = Input { pointer: pointing(Vec3::new(20.0, 20.0, 1.0), None), ..Input::default() };
    run(&mut g, &idle, 150);
    let at = body(&g, hero).pos;
    assert!((at.x - 110.0).abs() < 3.0 && (at.y - 80.5).abs() < 3.0, "one click walked it there: {at}");
    // Sent again, the keys take it over and the goal is forgotten.
    let i = click(&g, Vec3::new(40.0, 80.0, 1.0));
    g.run(&i);
    run(&mut g, &Input { up: true, ..Input::default() }, 20);
    let taken = body(&g, hero).pos;
    run(&mut g, &Input::default(), 60);
    assert!((body(&g, hero).pos - taken).length() < 4.0, "the keys took it over: it stands where they left it");
    // A wall between it and where it is sent: it stops trying.
    let mut world = floor();
    for y in 0..160 {
        for z in 1..20 {
            world.set_raw(IVec3::new(70, y, z), 1);
        }
    }
    let mut g = game(world, &cfg, &[("hero", IVec3::new(40, 80, 1))]);
    let hero = g.hero.unwrap();
    let i = click(&g, Vec3::new(110.0, 80.0, 1.0));
    g.run(&i);
    run(&mut g, &Input::default(), 200);
    let Brain::Hero(h) = &g.things.get(hero).unwrap().brain else { panic!() };
    assert!(h.goal.is_none() && body(&g, hero).pos.x < 70.0, "it gave up at the wall: {}", body(&g, hero).pos);
}

/// A click on a foe sends the hero into reach for one blow; held, it
/// strikes on (`the_pointer_held_on_a_foe_walks_in_and_strikes`).
#[test]
fn a_click_on_a_foe_walks_in_and_strikes_once() {
    let cfg = mouse_config();
    let mut g = game(floor(), &cfg, &[("hero", IVec3::new(40, 80, 1)), ("dummy", IVec3::new(110, 80, 1))]);
    let dummy = first(&g, "dummy");
    let mut i = press(&g, "click");
    i.pointer = pointing(body(&g, dummy).pos, Some(dummy));
    g.run(&i);
    run(&mut g, &Input::default(), 300);
    assert_eq!(g.things.get(dummy).unwrap().hp, 90, "one blow of the sword, no more");
}
