//! Network games of real sessions on the simulated network: every guest's
//! recording equals the host's byte for byte, and the host's plays back as
//! any replay.

use std::path::{Path, PathBuf};

use super::play::{Hosting, Joined, Joining, Locals};
use super::*;
use crate::game::Game as _;
use crate::hash::mix;
use crate::replay::{Replay, Script, Verdict, parse_script, parse_seat_script, play_through};

type Lua = crate::Voxcade;

/// A guest on the network: from when it joins, its player's keys.
struct Visitor {
    join: Option<Joining<Lua, usize>>,
    /// Its own copy of the game, if not the host's folder.
    dir: Option<PathBuf>,
    game: Option<crate::session::Session<Lua>>,
    locals: Locals,
    keys: Vec<crate::input::Input>,
    frames: usize,
    next_frame: u64,
    /// Bundles taken but waiting for a fade, as a window keeps them.
    held: std::collections::VecDeque<Bundle>,
    /// Where the files a sealed game's run names lie (a JAM's store).
    store: Option<crate::files::Store>,
}

struct Game {
    net: SimNet,
    now: u64,
    dir: PathBuf,
    game: crate::session::Session<Lua>,
    host: Hosting<Lua, usize>,
    keys: Script,
    owed: u64,
    last: Option<u64>,
    next_frame: u64,
    /// The host stops building ticks (as when it pauses).
    held: bool,
    guests: Vec<Visitor>,
    /// Where games ran apart, as the host found it.
    aparts: Vec<(Machine, Apart)>,
    reports: crate::scratch::Scratch,
}

/// A desync's report writes its two states on a thread of its own
/// (`play::report`), after the run that found it: the game waits for them
/// (each report's `apart.json`, its last file; a minute at most) before its
/// scratch folder goes, or a file written into a folder being removed left
/// the folder behind (seen once, on a slow machine, by `tools/check_tmp.sh`).
impl Drop for Game {
    fn drop(&mut self) {
        let until = std::time::Instant::now() + std::time::Duration::from_secs(60);
        let reports = || -> Vec<std::path::PathBuf> {
            let inside = |d: &Path| std::fs::read_dir(d).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect::<Vec<_>>();
            inside(self.reports.as_ref()).iter().flat_map(|game| inside(game)).collect()
        };
        while reports().iter().any(|r| !r.join("apart.json").exists()) && std::time::Instant::now() < until {
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
    }
}

impl Game {
    fn new(dir: &Path, seed: u64, link: Link, host_keys: &str) -> Self {
        Self::of(crate::session::Session::<Lua>::load(dir).unwrap(), seed, link, host_keys)
    }

    /// A network game of `session` (its files sealed, or its folder's).
    fn of(mut session: crate::session::Session<Lua>, seed: u64, link: Link, host_keys: &str) -> Self {
        let dir = session.dir.clone();
        session.set_clock(1_761_000_000);
        let keys = Script::new(parse_script(host_keys, session.actions()).unwrap());
        let mut host = Hosting::new(&session, mix(seed) | 1, "host").unwrap();
        let reports = crate::scratch::Scratch::new(&format!("net-reports-{seed}"));
        host.reports_to = Some(reports.to_path_buf());
        Self { net: SimNet::new(seed, link), now: 0, dir, game: session, host, keys, owed: 0, last: None, next_frame: 0, held: false, guests: Vec::new(), aparts: Vec::new(), reports }
    }

    /// A guest joining after `join_at` µs, its player holding `keys` (a
    /// seat's script) frame by frame.
    fn guest(&mut self, join_at: u64, keys: &str) {
        let actions = self.game.actions().to_vec();
        let keys = parse_seat_script(keys, &actions).unwrap().into_iter().flat_map(|(i, n)| std::iter::repeat_n(i.unwrap_or_default(), n as usize)).collect();
        self.guests.push(Visitor { join: None, dir: None, game: None, locals: Locals::new(1, false), keys, frames: 0, next_frame: join_at + 7_000 * self.guests.len() as u64, held: Default::default(), store: None });
    }

    fn to(&mut self, until: u64) {
        while self.now < until {
            self.now += 500;
            self.net.advance(self.now);
            for (from, to, bytes) in self.net.deliver() {
                if to == 0 {
                    self.host.host.receive(self.now, from, &bytes);
                } else if let Some(j) = &mut self.guests[to - 1].join {
                    j.guest.receive(self.now, from, &bytes);
                }
            }
            let now = self.now;
            if now >= self.next_frame {
                self.next_frame += 16_667;
                for notice in self.host.notices(&self.game).unwrap() {
                    if let Notice::Apart { index, apart } = notice {
                        self.aparts.push((index, apart));
                    }
                }
                let dt = self.last.map_or(0, |t| now - t);
                self.last = Some(now);
                self.game.set_clock(1_761_000_000 + now / 1_000_000);
                if !self.held {
                    self.host.read(1, self.keys.next_input());
                    self.owed += dt;
                    let mut ticks = 0;
                    while self.owed >= TICK_US && ticks < MAX_CATCH_UP {
                        self.host.tick(&mut self.game).unwrap();
                        self.owed -= TICK_US;
                        ticks += 1;
                    }
                }
                for (to, bytes) in self.host.host.outgoing(now) {
                    self.net.send(0, to, bytes);
                }
            }
            for n in 0..self.guests.len() {
                let v = &mut self.guests[n];
                if now < v.next_frame {
                    continue;
                }
                v.next_frame += 16_667;
                let dir = v.dir.clone().unwrap_or_else(|| self.dir.clone());
                let reports = self.reports.to_path_buf();
                let join = v.join.get_or_insert_with(|| {
                    let mut j = Joining::new(&dir, Guest::new(0, [n as u8 + 1; 16], mix(n as u64), "guest", "test", now));
                    j.reports_to = Some(reports);
                    j.store = v.store.clone();
                    j
                });
                if v.game.is_none() && !matches!(join.state(), Joined::Gone(_)) {
                    match join.catch_up(std::time::Duration::from_millis(50)) {
                        Ok(game) => {
                            // A guest fades as its host does (a window).
                            v.game = game.map(|mut g| {
                                g.fades = self.game.fades;
                                g
                            });
                        }
                        Err(e) => {
                            join.end(&format!("{e:#}"));
                        }
                    }
                }
                if let Some(game) = &mut v.game {
                    v.locals.settle(join, |_| true);
                    if let Some(seat) = v.locals.seat(1) {
                        join.read(seat, v.keys.get(v.frames).cloned().unwrap_or_default());
                        v.frames += 1;
                    }
                    if !matches!(join.state(), Joined::Playing) {
                        continue;
                    }
                    // A level change's fade frame by frame, the bundles
                    // waiting for it.
                    if game.fading() {
                        join.fade(game);
                        continue;
                    }
                    v.held.extend(join.ticks(now, usize::MAX));
                    while !game.fading()
                        && let Some(b) = v.held.pop_front()
                    {
                        // A script's error halts every machine alike.
                        if let Err(e) = join.play(game, &b)
                            && game.trouble().is_none()
                        {
                            panic!("guest {}: {e:#}", n + 1);
                        }
                    }
                }
                for (to, bytes) in join.guest.outgoing(now) {
                    self.net.send(n + 1, to, bytes);
                }
            }
        }
    }

    /// The host holds still for a second, so every guest has every tick;
    /// then each guest's recording must be the host's.
    fn agree(&mut self) -> Replay {
        assert!(self.aparts.is_empty(), "no false alarm: {:?}", self.aparts);
        self.held = true;
        let until = self.now + 1_000_000;
        self.to(until);
        let host = self.host.recording(&self.game).unwrap();
        let text = toml::to_string(&host).unwrap();
        for (n, v) in self.guests.iter().enumerate() {
            let join = v.join.as_ref().expect("joined");
            assert_eq!(join.state(), Joined::Playing, "guest {}", n + 1);
            let game = v.game.as_ref().unwrap();
            assert_eq!(game.game.state_hash(), self.game.game.state_hash(), "guest {}: the same state", n + 1);
            assert!(toml::to_string(&join.recording(game).unwrap()).unwrap() == text, "guest {}: its recording is the host's", n + 1);
        }
        host
    }
}

fn pulsar() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("games/pulsar")
}

/// Pulsar's two ships on two machines (the host's keys and the guest's
/// from `tests/two_ships`): the guest plays the same game, its recording
/// is the host's byte for byte, and the host's plays back as recorded.
#[test]
fn pulsar_plays_on_two_machines() {
    let replay = Replay::load(&pulsar().join("replays/tests/two_ships.toml")).unwrap();
    let mut game = Game::new(&pulsar(), 1, Link::lan(), &replay.input);
    game.guest(0, &replay.seats[0].input.replacen("away:200;", "", 1));
    game.to(25_000_000);
    let recorded = game.agree();
    assert!(recorded.ticks >= 1450 && !recorded.seats.is_empty(), "{} ticks, seats {:?}", recorded.ticks, recorded.seats.len());
    assert_eq!(game.guests[0].locals.seat(1), Some(2), "the guest sits on seat 2");
    let scratch = crate::scratch::Scratch::new("net-pulsar");
    let path = scratch.join("run.toml");
    recorded.save(&path).unwrap();
    assert_eq!(play_through::<Lua>(&pulsar(), &Replay::load(&path).unwrap()).unwrap(), Verdict::Same, "the host's recording plays back");
}

/// A guest coming eight seconds late on a bad network plays the run so
/// far through, then on with the others; its recording begins at the
/// run's start, as the host's does. Pulsar's two seats taken, it watches.
#[test]
fn a_guest_coming_late_plays_the_run_through() {
    let replay = Replay::load(&pulsar().join("replays/tests/two_ships.toml")).unwrap();
    let mut game = Game::new(&pulsar(), 2, Link::bad(), &replay.input);
    game.guest(0, &replay.seats[0].input.replacen("away:200;", "", 1));
    game.guest(8_000_000, "left:100;right+fire:100;none:600");
    game.to(16_000_000);
    let recorded = game.agree();
    assert_eq!(recorded.seats.iter().map(|s| s.seat).collect::<Vec<_>>(), [2]);
    let late = &game.guests[1];
    assert!(late.locals.seat(1).is_none(), "no seat free: it watches");
    assert!(late.game.as_ref().unwrap().game.sim().tick > 900, "and plays on");
}

/// A game for two that saves.
fn saving_game() -> crate::scratch::Scratch {
    let dir = crate::scratch::Scratch::new("net-saves");
    std::fs::write(dir.join("conf.lua"), "function conf(c)\n  c.world.size = { 64, 64, 16 }\n  c.player.spawn = { 32, 32 }\n  c.actions = { \"jump\" }\n  c.players = 2\n  c.saves = { slots = 2 }\n  c.things.hero = {}\n  c.player.kind = \"hero\"\nend\n").unwrap();
    std::fs::write(
        dir.join("main.lua"),
        "function on_world_start()\n  world.state.n = 0\nend\nfunction on_level_start()\n  level:fill(0, 0, 0, 63, 63, 0, 1)\nend\nfunction on_tick()\n  for _, p in ipairs(level:players()) do\n    p:walk(p.input.dir, 20)\n    if p.input:pressed(\"jump\") then world.state.n = world.state.n + p.seat end\n  end\nend\n",
    )
    .unwrap();
    dir
}

/// The host's SAVE travels with its time; F5 starts the run anew for
/// everyone; LOAD sends the save and starts from it for everyone at one
/// tick, the guests keeping the host's slots.
#[test]
fn f5_and_load_start_anew_for_everyone() {
    let dir = saving_game();
    let mut game = Game::new(&dir, 3, Link::lan(), "right+jump:30;left:30;jump:5;none:100;up+jump:200;down:2000");
    game.guest(0, "jump:3;right:200;jump:4;left:300;none:2000");
    game.to(3_000_000);
    game.game.save_to(1).unwrap();
    game.game.eval("world.state.n = world.state.n + 100").unwrap();
    game.to(5_000_000);
    game.agree();
    game.held = false;
    game.host.restart(&game.game).unwrap();
    game.to(7_000_000);
    let restarted = game.agree();
    assert!(restarted.ticks < 200, "a new run: {} ticks", restarted.ticks);
    game.held = false;
    game.host.load(&game.game, 1).unwrap();
    game.to(10_000_000);
    let loaded = game.agree();
    assert!(loaded.from.as_deref().is_some_and(|t| t.starts_with("when = 176100000")), "from the save, with the host's time: {:?}", loaded.from.as_deref().map(|t| &t[..30]));
    let guest = game.guests[0].game.as_ref().unwrap();
    assert_eq!(guest.slots.read(1), game.game.slots.read(1), "the host's slots");
}

/// A state changed on a guest alone (as a game that is not deterministic
/// would) is found within a few checks, named by its part, the guest told
/// (it leaves: joining again would run apart again), and both write a
/// report: the recording and the state hash by parts.
#[test]
fn a_state_run_apart_is_found_and_named() {
    let replay = Replay::load(&pulsar().join("replays/tests/two_ships.toml")).unwrap();
    let mut game = Game::new(&pulsar(), 4, Link::lan(), &replay.input);
    game.guest(0, &replay.seats[0].input.replacen("away:200;", "", 1));
    game.to(5_000_000);
    assert!(game.aparts.is_empty());
    let guest = game.guests[0].game.as_mut().unwrap();
    let tick = guest.game.sim().tick;
    guest.game.eval("world.state.only_here = true").unwrap();
    game.to(6_500_000);
    let (index, apart) = game.aparts.first().cloned().expect("found");
    assert_eq!((index, apart.part.as_str(), apart.inputs), (1, "world.state", false));
    assert!(apart.tick >= tick && apart.tick <= tick + 10 + 6, "within a check and the delay: at {} after {tick}", apart.tick);
    let join = game.guests[0].join.as_ref().unwrap();
    assert_eq!(join.state(), Joined::Apart(apart.clone()), "the guest is told");
    let at = join.report(game.guests[0].game.as_ref().unwrap(), &apart).unwrap().expect("written");
    for file in ["recording.toml", "sections.txt"] {
        assert!(at.join(file).is_file(), "{file}");
    }
    let host_report = game.host.reports.first().expect("the host's").join("sections.txt");
    let text = std::fs::read_to_string(host_report).unwrap();
    assert!(text.contains("world.state") && text.contains("the game"), "{text}");
    game.aparts.clear();
}

/// A guest that played something else than the host sent (its network
/// broke a bundle) differs in what was played: the network's fault, which
/// joining again mends.
#[test]
fn what_was_played_differing_is_the_networks() {
    let replay = Replay::load(&pulsar().join("replays/tests/two_ships.toml")).unwrap();
    let mut game = Game::new(&pulsar(), 5, Link::lan(), &replay.input);
    game.guest(0, &replay.seats[0].input.replacen("away:200;", "", 1));
    game.to(4_000_000);
    game.guests[0].join.as_mut().unwrap().break_next = true;
    game.to(5_000_000);
    let (_, apart) = game.aparts.first().cloned().expect("found");
    assert!(apart.inputs, "{apart:?}");
    game.aparts.clear();
}

/// A guest whose copy of the game differs from the host's is told which
/// file before it plays.
#[test]
fn a_guest_whose_files_differ_is_told_which() {
    let copy = crate::scratch::Scratch::new("net-copy");
    let _ = std::fs::remove_dir_all(&copy);
    copy_dir(&pulsar(), &copy);
    let main = std::fs::read_to_string(copy.join("main.lua")).unwrap();
    std::fs::write(copy.join("main.lua"), main + "\nlocal ANOTHER = 1\n").unwrap();
    let mut game = Game::new(&pulsar(), 6, Link::lan(), "fire:600");
    game.guest(0, "fire:600");
    game.guests[0].dir = Some(copy.to_path_buf());
    game.to(3_000_000);
    let state = game.guests[0].join.as_ref().unwrap().state();
    assert!(matches!(&state, Joined::Gone(why) if why.contains("main.lua differs")), "{state:?}");
}

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            copy_dir(&path, &to.join(entry.file_name()));
        } else {
            std::fs::copy(&path, to.join(entry.file_name())).unwrap();
        }
    }
}

/// A game for two that starts its level anew at ticks 300 and 600, where
/// a check of the recording falls, with a fade (`c.transition`'s, or what
/// each restart's `options` say).
fn restarting_game(options: [&str; 2]) -> crate::scratch::Scratch {
    let dir = crate::scratch::Scratch::new("net-fades");
    std::fs::write(dir.join("conf.lua"), "function conf(c)\n  c.world.size = { 64, 64, 16 }\n  c.player.spawn = { 32, 32 }\n  c.actions = { \"jump\" }\n  c.players = 2\n  c.things.hero = {}\n  c.player.kind = \"hero\"\n  c.transition.fade = 0.4\nend\n").unwrap();
    std::fs::write(
        dir.join("main.lua"),
        "function on_world_start()\n  world.state.ends = 0\nend\nfunction on_level_start()\n  level:fill(0, 0, 0, 63, 63, 0, 1)\nend\nfunction on_level_end()\n  world.state.ends = world.state.ends + 1\nend\nfunction on_tick()\n  for _, p in ipairs(level:players()) do\n    p:walk(p.input.dir, 20)\n  end\n  if world.tick == 300 then\n    world:restart({})\n  end\n  if world.tick == 600 then\n    world:restart({})\n  end\nend\n".replacen("{}", options[0], 1).replacen("{}", options[1], 1),
    )
    .unwrap();
    dir
}

/// A level change fades on every machine, the bundles waiting for it; a
/// check of the recording falling on the change is taken once it is done
/// (as a replay, which cuts, sees it), so every recording is the host's
/// and a guest coming after the changes plays the run so far through.
#[test]
fn level_changes_fade_on_every_machine_alike() {
    let dir = restarting_game(["", ""]);
    let mut game = Game::new(&dir, 7, Link::lan(), "right:60;left:60;up:60;down:600");
    game.game.fades = true;
    game.guest(0, "left:90;right:90;up+jump:30;down:900");
    game.guest(12_000_000, "right:300");
    game.to(14_000_000);
    let recorded = game.agree();
    assert!(recorded.ticks > 700, "{} ticks", recorded.ticks);
    assert_eq!(game.game.game.eval("return world.state.ends").unwrap(), "2");
}

/// A change's own fade (`{ fade = 0 }` a cut, `{ fade = 1 }`) is the same
/// on every machine: each takes it from the script it plays, so the
/// bundles wait as long and every recording is the host's.
#[test]
fn a_changes_own_fade_is_alike_on_every_machine() {
    let dir = restarting_game(["{ fade = 0 }", "{ fade = 1 }"]);
    let mut game = Game::new(&dir, 7, Link::lan(), "right:60;left:60;up:60;down:600");
    game.game.fades = true;
    game.guest(0, "left:90;right:90;up+jump:30;down:900");
    game.guest(13_000_000, "right:300");
    game.to(16_000_000);
    let recorded = game.agree();
    assert!(recorded.ticks > 700, "{} ticks", recorded.ticks);
    assert_eq!(game.game.game.eval("return world.state.ends").unwrap(), "2");
}

/// A console line `bytes` long setting `world.state.s` to a text of
/// umlauts (two bytes each) and `a`s.
fn line_of(bytes: usize) -> String {
    let head = "world.state.s = \"";
    let umlauts = (bytes - head.len() - 2) / 2;
    let line = format!("{head}{}{}\"", "ü".repeat(umlauts), "a".repeat(bytes - head.len() - 1 - 2 * umlauts));
    assert_eq!(line.len(), bytes);
    line
}

/// The host's console lines in a network game travel whole or not at all:
/// a line at the limit, umlauts to its end, runs on every machine alike;
/// a line longer is refused before it runs, its last umlaut across the
/// limit (once a panic); a second long line before the tick is refused
/// (two once ended the game), and runs once a tick went; a line too long
/// run without asking (`inspect --do`) ends the network game saying why,
/// nothing cut, nothing sent.
#[test]
fn console_lines_travel_whole_or_not_at_all() {
    let dir = saving_game();
    let mut game = Game::new(&dir, 8, Link::lan(), "right:2000");
    game.guest(0, "left:2000");
    game.to(2_000_000);
    let at_limit = line_of(play::MAX_LINE);
    game.host.takes_line(&game.game, &at_limit).expect("a line at the limit travels");
    game.game.eval(&at_limit).unwrap();
    let over = format!("{}ü\"", &at_limit[..play::MAX_LINE - 1]);
    assert!(over.len() == play::MAX_LINE + 2 && !over.is_char_boundary(play::MAX_LINE));
    let why = game.host.takes_line(&game.game, &over).expect_err("a line longer is refused");
    assert!(format!("{why}").contains("too long"), "{why}");
    let second = line_of(400);
    let why = game.host.takes_line(&game.game, &second).expect_err("no room for a second long line before the tick");
    assert!(format!("{why}").contains("no more lines"), "{why}");
    game.to(3_000_000);
    game.host.takes_line(&game.game, &second).expect("room again after a tick");
    game.game.eval(&second).unwrap();
    game.to(4_000_000);
    game.agree();
    let guest = game.guests[0].game.as_mut().unwrap();
    assert_eq!(guest.game.eval("return #world.state.s").unwrap(), (400 - 18).to_string(), "the guest ran it whole");
    // Run without asking: refused at the tick, before a byte goes out.
    game.held = false;
    let sent = game.host.host.next_tick();
    game.game.eval(&line_of(play::MAX_LINE + 50)).unwrap();
    let why = game.host.tick(&mut game.game).expect_err("too long to travel");
    assert!(format!("{why}").contains("too long"), "{why}");
    assert_eq!(game.host.host.next_tick(), sent, "no bundle built");
}

/// A game for two with a pointer: each player's clicks (mouse_left bound
/// to `click`) note the panel under the pointer, where it is and whether it
/// moved, the ticks it moved are counted, the text seat 2 types makes its
/// name.
fn pointing_game() -> crate::scratch::Scratch {
    let dir = crate::scratch::Scratch::new("net-pointer");
    std::fs::write(dir.join("conf.lua"), "function conf(c)\n  c.world.size = { 64, 64, 16 }\n  c.player.spawn = { 32, 32 }\n  c.actions = { \"click\" }\n  c.keys.click = { \"mouse_left\" }\n  c.pointer = \"system\"\n  c.players = 2\n  c.things.crate = {}\n  c.things.hero = {}\n  c.player.kind = \"hero\"\nend\n").unwrap();
    std::fs::write(
        dir.join("main.lua"),
        "function on_world_start()\n  world.state.clicks = {}\n  world.state.name = \"\"\n  world.state.moves = 0\nend\nfunction on_level_start()\n  level:fill(0, 0, 0, 63, 63, 0, 1)\n  level:spawn(\"crate\", 20, 20)\nend\nfunction on_player_join(p)\n  p.state.typing = true\nend\nfunction on_tick()\n  for _, p in ipairs(level:players()) do\n    local at = p.input.pointer\n    if at and at.moved then world.state.moves = world.state.moves + 1 end\n    if p.input:pressed(\"click\") then\n      table.insert(world.state.clicks, p.seat .. \":\" .. (at and (at.hud or at.thing and at.thing.kind) or \"none\") .. \":\" .. tostring(at and at.index) .. \":\" .. (at and (at.x .. \",\" .. at.y .. \":\" .. tostring(at.moved) .. \":\" .. tostring(at.part)) or \"\"))\n    end\n    local t = p.input.typed\n    if t then\n      world.state.name = world.state.name .. t.text\n      for _ = 1, t.erase do world.state.name = world.state.name:sub(1, -2) end\n      if t.done then p.state.typing = false end\n    end\n  end\nend\nfunction on_draw(frame)\n  frame:hud(\"door\", 10, 10, 20, 40)\nend\n",
    )
    .unwrap();
    dir
}

/// A part's name as long as the pointer carries one, 32 bytes, letters
/// past ASCII among them.
const LONG_PART: &str = "fenster_vorne_rechts_größer_al";

/// A guest's input frame by frame: nothing for `wait` frames, then a click
/// over the door (its answer and place of the moment) and the pointer
/// flicked away the very next frame, a click on the crate elsewhere (on
/// a part named `LONG_PART`), then the text typed in pieces, Backspace
/// among them.
fn clicking_and_typing(picture: u16, crate_id: u32, wait: usize) -> Vec<crate::input::Input> {
    use crate::input::{Input, Met, Panel, Pointer, Typed};
    let over = |name: &str, press: bool, [x, y]: [i32; 2]| Pointer { x, y, picture: Some(picture), panel: (!name.is_empty()).then(|| Panel { name: name.into(), index: 0, u: 250, v: 250 }), level: None, press, seen_yaw: None };
    let mut keys = vec![Input::default(); wait];
    let mut click = Input { actions: 1, ..Input::default() };
    click.pointer = Some(Box::new(over("door", true, [15, 20])));
    keys.push(click);
    let away = Input { pointer: Some(Box::new(over("", false, [60, 30]))), ..Input::default() };
    keys.extend(std::iter::repeat_n(away.clone(), 20));
    // A click on the crate, the pointer over the floor the next frame.
    let on_crate = Pointer { level: Some(Met { thing: Some(crate_id), part: Some(LONG_PART.into()), area: 0, at: Some(([320, 320, 16], 4)) }), ..over("", true, [90, 50]) };
    keys.push(Input { actions: 1, pointer: Some(Box::new(on_crate)), ..Input::default() });
    let floor = Pointer { level: Some(Met { thing: None, part: None, area: 0, at: Some(([400, 400, 16], 4)) }), ..over("", false, [95, 55]) };
    keys.extend(std::iter::repeat_n(Input { pointer: Some(Box::new(floor)), ..Input::default() }, 20));
    for piece in [Typed::text("N"), Typed::text("x"), Typed { erase: 1, ..Typed::default() }, Typed::text("ic"), Typed::text("k"), Typed { done: true, ..Typed::default() }] {
        keys.push(Input { typed: Some(Box::new(piece)), ..away.clone() });
        keys.extend(std::iter::repeat_n(away.clone(), 3));
    }
    keys.extend(std::iter::repeat_n(Input::default(), 300));
    keys
}

impl Game {
    /// A guest joining after `join_at` µs whose player holds `keys`, a
    /// frame each.
    fn guest_holding(&mut self, join_at: u64, keys: Vec<crate::input::Input>) {
        self.guests.push(Visitor { join: None, dir: None, game: None, locals: Locals::new(1, false), keys, frames: 0, next_frame: join_at + 7_000 * self.guests.len() as u64, held: Default::default(), store: None });
    }
}

/// Over a bad network (late, lost, doubled, out of order) a guest's click
/// carries what the pointer was over as the button went down (a panel, a
/// thing and its part, named in 32 bytes) and where it was, though the pointer went elsewhere the next
/// frame; the ticks it moved are the host's; its text comes once and in order,
/// a Backspace among it; every recording is the host's, and it plays back
/// and survives going back (`check --rollback`).
#[test]
fn a_click_carries_its_answer_and_text_comes_once_over_a_bad_network() {
    let dir = pointing_game();
    for (seed, link) in [(11, Link::lan()), (12, Link::bad())] {
        let mut game = Game::new(&dir, seed, link, "none:3000");
        let picture = crate::input::picture_mark(game.game.game.level_mark());
        let crate_id: u32 = game.game.eval("return level:things()[1].id").unwrap().parse().unwrap();
        game.guest_holding(0, clicking_and_typing(picture, crate_id, 120));
        game.to(5_000_000);
        let recorded = game.agree();
        assert_eq!(LONG_PART.len(), crate::input::MOST_PART_NAME);
        assert_eq!(game.game.game.eval("return table.concat(world.state.clicks, ',')").unwrap(), format!("\"2:door:nil:15,20:true:nil,2:crate:nil:90,50:true:{LONG_PART}\""), "seed {seed}");
        let moves: u32 = game.game.game.eval("return world.state.moves").unwrap().parse().unwrap();
        assert!(moves >= 5, "seed {seed}: the door, away, the crate, the floor, away again: {moves}");
        assert_eq!(game.game.game.eval("return world.state.name").unwrap(), "\"Nick\"", "seed {seed}");
        let replays = dir.join("replays");
        std::fs::create_dir_all(&replays).unwrap();
        recorded.save(&replays.join(format!("network-{seed}.toml"))).unwrap();
        assert_eq!(play_through::<Lua>(&dir, &recorded).unwrap(), Verdict::Same, "seed {seed}: plays back");
    }
    assert!(crate::replay::check_going_back::<Lua>(&dir, 7).unwrap(), "going back every 7 ticks");
}

/// A guest's pad frame by frame, its left stick moving the pointer
/// (`c.pointer_stick`) as the window glides it: nothing for `wait` frames,
/// then the stick leaning left from (40, 30) at 60 UI voxels a second over
/// the door, a button pressed at (20, 30) with its answer of that frame
/// (`press`, as the window's pad presses carry it), the stick leaning on
/// until the pointer is off the door's left edge.
fn gliding_and_pressing(picture: u16, wait: usize) -> Vec<crate::input::Input> {
    use crate::input::{Input, Panel, Pointer};
    let door = |[x, y]: [f32; 2]| (10.0..=30.0).contains(&x) && (10.0..=50.0).contains(&y);
    let answer = |at: [f32; 2], press: bool| {
        let panel = door(at).then(|| Panel { name: "door".into(), index: 0, u: ((at[0] - 10.0) * 50.0) as u16, v: ((at[1] - 10.0) * 25.0) as u16 });
        Pointer { x: at[0].round() as i32, y: at[1].round() as i32, picture: Some(picture), panel, level: None, press, seen_yaw: None }
    };
    let mut keys = vec![Input::default(); wait];
    let mut at = [40.0, 30.0];
    for _ in 0..40 {
        at = crate::input::glide(at, [-1.0, 0.0], 1.0 / 60.0, 60.0, 400.0, 225.0);
        let press = at[0].round() == 20.0;
        keys.push(Input { actions: press as u32, pointer: Some(Box::new(answer(at, press))), ..Input::default() });
    }
    keys.extend(std::iter::repeat_n(Input { pointer: Some(Box::new(answer(at, false))), ..Input::default() }, 300));
    keys
}

/// Over a bad network a guest's pad button carries what the pointer its
/// stick moves was over as it went down and where, though the stick moved
/// it on the next frames, as a mouse's click does; every recording is the
/// host's, and it plays back.
#[test]
fn a_pad_pointers_click_carries_its_answer_over_a_bad_network() {
    let dir = pointing_game();
    let conf = std::fs::read_to_string(dir.join("conf.lua")).unwrap().replace("c.pointer = \"system\"", "c.pointer = \"own\"\n  c.pointer_stick = \"left\"\n  c.pad.click = { \"south\" }");
    std::fs::write(dir.join("conf.lua"), conf).unwrap();
    for (seed, link) in [(21, Link::lan()), (22, Link::bad())] {
        let mut game = Game::new(&dir, seed, link, "none:3000");
        let picture = crate::input::picture_mark(game.game.game.level_mark());
        game.guest_holding(0, gliding_and_pressing(picture, 120));
        game.to(5_000_000);
        let recorded = game.agree();
        assert_eq!(game.game.game.eval("return table.concat(world.state.clicks, ',')").unwrap(), "\"2:door:nil:20,30:true:nil\"", "seed {seed}");
        let moves: u32 = game.game.game.eval("return world.state.moves").unwrap().parse().unwrap();
        assert!(moves >= 10, "seed {seed}: gliding, it moved tick by tick: {moves}");
        assert_eq!(play_through::<Lua>(&dir, &recorded).unwrap(), Verdict::Same, "seed {seed}: plays back");
    }
}

/// APPLY in a network game of sealed files (a JAM's PLAY): the files go to
/// every guest first, then come in on every machine before one tick, the
/// game played on with its state. A guest coming after it gets them in the
/// run so far (its store has only the files the game began on); F5 after
/// it begins on the files as applied; a script's error halts every machine
/// alike and the APPLY that mends it lifts the halt everywhere.
#[test]
fn an_apply_comes_in_on_every_machine_at_one_tick() {
    let dir = crate::scratch::Scratch::new("net-apply");
    std::fs::write(dir.join("conf.lua"), "function conf(c)\n  c.world.size = { 32, 32, 8 }\n  c.players = 3\nend\n").unwrap();
    let main = |step: &str| format!("function on_tick()\n  world.state.n = (world.state.n or 0) + {step}\nend\n");
    std::fs::write(dir.join("main.lua"), main("1")).unwrap();
    let stores = crate::scratch::Scratch::new("net-apply-stores");
    let store = |name: &str| crate::files::Store::at(&stores.join(name));
    let (host_store, guest_store, late_store) = (store("host"), store("guest"), store("late"));
    // The guests have the files PLAY began on, as a JAM's guests fetch them.
    crate::files::Files::seal(&dir, &guest_store).unwrap();
    crate::files::Files::seal(&dir, &late_store).unwrap();
    let (_, files) = crate::files::Files::seal(&dir, &host_store).unwrap();
    let session = crate::session::Session::<Lua>::load_from(files, crate::saves::Slots::default()).unwrap();
    let mut game = Game::of(session, 11, Link::lan(), "none:100000");
    game.guest(0, "none:100000");
    game.guests[0].store = Some(guest_store.clone());
    game.to(2_000_000);
    let n = |g: &crate::session::Session<Lua>| g.game.inspect()["state"]["n"].as_i64().unwrap();
    let apply = |game: &mut Game, text: &str| {
        std::fs::write(dir.join("main.lua"), text).unwrap();
        let changes = game.game.files.changes_since(&host_store).unwrap();
        assert_eq!(changes.len(), 1);
        game.host.apply(&game.game, changes).unwrap();
    };
    apply(&mut game, &main("2"));
    game.to(4_000_000);
    let ticks = game.game.game.sim().tick as i64;
    assert!(n(&game.game) > ticks, "played on at two a tick: {} after {ticks} ticks", n(&game.game));
    // One coming late plays the run through, the APPLY's file carried.
    game.guest(4_000_000, "none:100000");
    game.guests[1].store = Some(late_store.clone());
    game.to(6_000_000);
    let applied = game.agree();
    assert_eq!(applied.applies.len(), 1, "the APPLY is in the run");
    assert!(!late_store.has(&applied.applies[0].files["main.lua"]), "carried in the run so far, not fetched");
    // F5 begins on the files as applied.
    game.held = false;
    game.host.restart(&game.game).unwrap();
    game.to(8_000_000);
    let restarted = game.agree();
    let ticks = game.game.game.sim().tick as i64;
    assert!(restarted.ticks < 200 && n(&game.game) == 2 * ticks, "a new run on the files applied: {} after {ticks}", n(&game.game));
    // A mistake halts all, the APPLY that mends it lifts it.
    game.held = false;
    apply(&mut game, "function on_tick()\n  world.state.n = world.state.n + nil\nend\n");
    game.to(10_000_000);
    assert!(game.game.trouble().is_some(), "the host halted");
    for v in &game.guests {
        assert!(v.game.as_ref().unwrap().trouble().is_some(), "every guest halted");
    }
    let halted = game.game.game.sim().tick;
    apply(&mut game, &main("3"));
    game.to(12_000_000);
    assert!(game.game.trouble().is_none() && game.game.game.sim().tick > halted, "played on");
    game.agree();
}

