//! The RPG kit (`c.kit = "rpg"`): building blocks for action RPGs seen
//! from above, dungeon crawlers, a Zelda-like's fights, a brawler
//! (`shots/reviews/rpg-kit-draft.md`, the owner's "bau es", 2026-12-06).
//! Its behaviors run as systems in a fixed order every tick (the heroes,
//! the fighters, the blows that strike, what flies, the spawners, the
//! pickups, then the walking things pushed apart), each over its own
//! things in the order they came, and its state hash takes the things in
//! that order: keep both, or a run plays differently.
//!
//! A hero walks any way at the stick's lean, attacks by its actions and
//! dodges by the action `dodge`. A fighter wakes on a foe in sight (a thing
//! of another team with hit points, standing), finds its way to it round
//! walls (`paths`), keeps its distance and attacks within reach. A blow
//! has three phases: a wind-up it is seen coming by, the strike that hits
//! whoever comes into it (each once), the recovery. A hit takes armor off
//! its damage, throws back by the weapon's knockback over the mass hit,
//! and staggers (not again until the one staggered has acted itself).
//! What a hit, a death, a pickup or a drop means is the game's code
//! (`docs/game-model.md`): the kit only moves and fights.

pub mod kinds;
pub mod paths;
mod script;

use std::collections::BTreeMap;
use std::sync::Arc;

use glam::Vec3;

use kinds::{KindRules, Rules};
use crate::audio::SoundDef;
use crate::config::GameConfig;
use crate::controls::Bindings;
use crate::game::{Game, ModelSpec, Outcome, Setup};
use crate::input::Input;
use crate::session::{Drawing, Models};
use crate::sim::things::{Id, Things, Walk};
use crate::sim::{Body, DT, Event, Sim, Who, body_hits, math};
use crate::world::{Marker, World};

/// The behaviors a kind may have (`c.things.NAME.behavior`).
pub const BEHAVIORS: [&str; 5] = [crate::sim::things::PLAYER_BEHAVIOR, "fighter", "spawner", "pickup", "projectile"];

/// The sound events it makes.
pub const SOUNDS: [&str; 8] = ["swing", "hit", "hurt", "dodge", "shoot", "pickup", "spawn", "downed"];

/// The kit's sounds' files, built in (`sounds/`), in the order of
/// `SOUNDS`; a game's file of the same name replaces one.
pub const SOUND_FILES: &[(&str, &str)] = &[
    ("swing", include_str!("sounds/swing.toml")),
    ("hit", include_str!("sounds/hit.toml")),
    ("hurt", include_str!("sounds/hurt.toml")),
    ("dodge", include_str!("sounds/dodge.toml")),
    ("shoot", include_str!("sounds/shoot.toml")),
    ("pickup", include_str!("sounds/pickup.toml")),
    ("spawn", include_str!("sounds/spawn.toml")),
    ("downed", include_str!("sounds/downed.toml")),
];

/// Ticks a thing shows white after a hit.
const FLASH: u32 = 6;

/// Ticks after a stagger ends before a hit may stagger it again, unless
/// it strikes or dodges first.
const STEADY: u32 = 60;

/// The phases of a blow or a shot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Windup,
    Strike,
    Recovery,
}

impl Phase {
    pub fn name(self) -> &'static str {
        match self {
            Phase::Windup => "windup",
            Phase::Strike => "strike",
            Phase::Recovery => "recovery",
        }
    }
}

/// An attack under way: its weapon, its phase and the ticks left of it,
/// whom it hit already, and the action that began it (a hero's: its
/// combo comes by the same action).
#[derive(Clone, Debug)]
pub struct Act {
    pub weapon: usize,
    pub phase: Phase,
    pub left: u32,
    /// The ticks of the phase whole (its weapon's, at the attacker's
    /// attack speed).
    pub length: u32,
    hit: Vec<Id>,
    action: Option<usize>,
    /// The next blow of the chain, asked for during this one.
    next: bool,
}

/// What a hero or fighter does in a fight between ticks.
#[derive(Clone, Debug)]
pub struct Fight {
    pub act: Option<Act>,
    /// Each weapon's cooldown running: its weapon, the ticks left and the
    /// whole of it (a weapon on its cooldown waits, the others do not).
    pub cools: Vec<Cool>,
    /// Ticks it stands staggered, and whether a hit may stagger it: not
    /// again until it has struck or dodged itself, or stood steady a while
    /// (`steady` ticks; no stun lock).
    pub stagger: u32,
    pub staggerable: bool,
    pub steady: u32,
    /// Ticks after a hit nothing hurts it.
    pub hurt: u32,
    /// A dodge: ticks left, of them nothing hurting it, its way, and the
    /// ticks until the next.
    pub dodge: u32,
    pub dodge_safe: u32,
    pub dodge_way: Vec3,
    pub dodge_cool: u32,
    /// The way it turns to.
    pub way: Vec3,
    /// Its own armor (`thing.state.armor`), over its kind's.
    pub armor: Option<i32>,
    /// An attack the game asked for (`thing:attack`), begun at the tick's end.
    pub asked: Option<(usize, Option<Vec3>)>,
    /// Its own scales (`thing.state.damage_scale` and the rest) and most
    /// hit points (`max_hp`); None: all as its kind's.
    pub own: Option<Box<Own>>,
}

/// A weapon's cooldown running (`Fight::cools`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cool {
    pub weapon: usize,
    pub left: u32,
    pub whole: u32,
}

/// A fighter's own numbers over its kind's: the damage it deals, how fast
/// it attacks and walks, in whole percent (100 as its kind's), and its
/// most hit points (None: its kind's `hp`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Own {
    pub damage: u32,
    pub attack_speed: u32,
    pub move_speed: u32,
    pub max_hp: Option<i32>,
}

impl Default for Own {
    fn default() -> Self {
        Self { damage: 100, attack_speed: 100, move_speed: 100, max_hp: None }
    }
}

/// The scales a thing's state may set, each its range in whole percent.
pub const SCALES: [(&str, std::ops::RangeInclusive<i64>); 3] = [("damage_scale", 0..=1000), ("attack_speed_scale", 25..=400), ("move_speed_scale", 25..=400)];

impl Default for Fight {
    fn default() -> Self {
        Self { act: None, cools: Vec::new(), stagger: 0, staggerable: true, steady: 0, hurt: 0, dodge: 0, dodge_safe: 0, dodge_way: Vec3::ZERO, dodge_cool: 0, way: Vec3::ZERO, armor: None, asked: None, own: None }
    }
}

impl Fight {
    /// The ticks weapon `w` still waits.
    pub fn cool_of(&self, w: usize) -> u32 {
        self.cools.iter().find(|c| c.weapon == w).map_or(0, |c| c.left)
    }

    /// Every cooldown a tick nearer its end, those ended gone.
    fn cool_on(&mut self) {
        for c in &mut self.cools {
            c.left = c.left.saturating_sub(1);
        }
        self.cools.retain(|c| c.left > 0);
    }

    /// Weapon `w` waits `ticks` now.
    fn cool(&mut self, w: usize, ticks: u32) {
        self.cools.retain(|c| c.weapon != w);
        if ticks > 0 {
            self.cools.push(Cool { weapon: w, left: ticks, whole: ticks });
        }
    }

    /// Its own numbers, as set or its kind's.
    pub fn own(&self) -> Own {
        self.own.as_deref().copied().unwrap_or_default()
    }

    /// Ticks `ticks` of an attack at its attack speed (100: as many; 200:
    /// half as many, a phase at least one where it had one).
    fn quick(&self, ticks: u32) -> u32 {
        let speed = self.own().attack_speed.max(1);
        if speed == 100 || ticks == 0 { ticks } else { (ticks as u64 * 100 / speed as u64).max(1) as u32 }
    }

    /// A tick nearer standing steady again: staggerable once it is.
    fn steady_on(&mut self) {
        if self.steady > 0 {
            self.steady -= 1;
            if self.steady == 0 {
                self.staggerable = true;
            }
        }
    }

    /// What it does now, by the names its frames and `thing.phase` use.
    pub fn phase(&self) -> Option<(&'static str, u32)> {
        if self.dodge > 0 {
            Some(("dodge", self.dodge))
        } else if self.stagger > 0 {
            Some(("stagger", self.stagger))
        } else {
            self.act.as_ref().map(|a| (a.phase.name(), a.left))
        }
    }
}

/// A hero between ticks.
#[derive(Clone, Debug, Default)]
pub struct Hero {
    pub fight: Fight,
    /// Presses waiting to be taken (an action, ticks since), the actions
    /// held the tick before.
    pressed: Vec<(usize, u32)>,
    held: u32,
    /// The player's own weapons by action (`p.state.attacks`).
    pub attacks: BTreeMap<String, String>,
    /// It went down (hit points 0) and has not stood up yet.
    down: bool,
    /// An attack the pointer began, waiting to be taken: its action and
    /// the point it goes towards (`pointer_attack`, `pointer_aims`).
    aimed: Option<(usize, Vec3)>,
    /// Where a click sent it (`pointer_walk`): it walks there by itself,
    /// the button let go, until it is there, the keys walk it, it dodges
    /// or something has stopped it for `STUCK` ticks (`stuck` counts).
    goal: Option<Goal>,
    stuck: u8,
}

/// Where a click sent a hero.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Goal {
    /// A point of the level.
    Point(Vec3),
    /// A foe: into its reach, then a blow.
    Foe(Id),
}

/// Ticks a hero walking to where a click sent it may make no way (a wall
/// between) before it gives the goal up.
const STUCK: u8 = 20;

/// A fighter between ticks.
#[derive(Clone, Debug)]
pub struct Fighter {
    pub fight: Fight,
    /// Where it stood as it came, and goes back to.
    pub home: Vec3,
    awake: bool,
    target: Option<Id>,
    /// Where it wanders to, and the ticks it waits before the next.
    wander: Option<Vec3>,
    wait: u32,
    /// Its own weapon (`thing.state.weapon`), over its kind's.
    pub weapon: Option<usize>,
}

/// A spawner between ticks.
#[derive(Clone, Debug, Default)]
pub struct Spawner {
    sent: u32,
    wait: u32,
    awake: bool,
    own: Vec<Id>,
}

/// What a weapon fired: its weapon, who fired it, its way, ticks left,
/// whom it hit.
#[derive(Clone, Debug)]
pub struct Flight {
    weapon: usize,
    by: Option<Id>,
    team: Option<String>,
    way: Vec3,
    left: u32,
    hit: Vec<Id>,
}

/// What a thing is to the kit's systems.
#[derive(Clone, Debug)]
pub enum Brain {
    /// A Lua game's script moves it.
    Script(Walk),
    Hero(Box<Hero>),
    Fighter(Box<Fighter>),
    Spawner(Spawner),
    Pickup { age: u32 },
    Projectile(Flight),
}

impl Brain {
    fn fight(&self) -> Option<&Fight> {
        match self {
            Brain::Hero(h) => Some(&h.fight),
            Brain::Fighter(f) => Some(&f.fight),
            _ => None,
        }
    }

    fn fight_mut(&mut self) -> Option<&mut Fight> {
        match self {
            Brain::Hero(h) => Some(&mut h.fight),
            Brain::Fighter(f) => Some(&mut f.fight),
            _ => None,
        }
    }
}

/// How the run goes: what the kit keeps of it (lives and the like are the
/// game's).
#[derive(Clone, Debug, Default)]
pub struct Status {
    pub score: u32,
    /// Seat 1's hero's hit points (`player.state.hp`).
    pub hp: u32,
    pub outcome: Option<Outcome>,
    /// Each seat's part of its inventory the weapons spend (their ammo),
    /// seat 1 first.
    pub stock: Vec<BTreeMap<String, u32>>,
}

#[derive(Clone)]
pub struct Rpg {
    pub sim: Sim,
    pub rules: Arc<Rules>,
    pub things: Things<Brain>,
    /// Seat 1's hero.
    pub hero: Option<Id>,
    pub status: Status,
    /// The heroes of the seats after the first (seat 2 first), what each
    /// holds this tick, each seat's team (seat 1 first).
    pub seat_heroes: Vec<Option<Id>>,
    pub seat_inputs: Vec<Option<Input>>,
    pub seat_teams: Vec<Option<&'static str>>,
    seating: bool,
    pub watch: crate::sim::Watch,
    markers: Arc<Vec<Marker>>,
    /// The ground in squares, and each standing hero's field round walls.
    ground: Arc<paths::Ground>,
    fields: Vec<(Id, Arc<paths::Field>)>,
}

impl Rpg {
    pub fn new(world: World, cfg: &GameConfig, rules: Rules, markers: &[Marker]) -> Self {
        let ground = Arc::new(paths::Ground::new(&world));
        let seats = cfg.players.max(1) as usize;
        let mut game = Self {
            sim: Sim::new(world, cfg, Vec3::ZERO),
            rules: Arc::new(rules),
            things: Things::default(),
            hero: None,
            status: Status { stock: vec![BTreeMap::new(); seats], ..Status::default() },
            seat_heroes: vec![None; seats - 1],
            seat_inputs: Vec::new(),
            seat_teams: Vec::new(),
            seating: false,
            watch: Default::default(),
            markers: Arc::new(markers.to_vec()),
            ground,
            fields: Vec::new(),
        };
        game.start();
        game
    }

    /// Everything placed anew from the level's markers.
    fn start(&mut self) {
        self.things.clear();
        self.hero = None;
        self.seat_heroes.fill(None);
        self.fields.clear();
        for m in self.markers.clone().iter() {
            self.place(m.kind, m.cell.as_vec3() + Vec3::new(0.5, 0.5, 0.0));
        }
        self.status.hp = self.sim.cfg.state.player_number("hp").unwrap_or(0).max(0) as u32;
        self.look_at_heroes();
    }

    /// Every hero with its seat: seat 1's, then the others' in order.
    fn heroes(&self) -> Vec<(usize, Id)> {
        let first = self.hero.map(|id| (1, id));
        first.into_iter().chain(self.seat_heroes.iter().enumerate().filter_map(|(i, h)| h.map(|id| (i + 2, id)))).collect()
    }

    /// The seat whose hero `id` is.
    fn seat_of(&self, id: Id) -> Option<usize> {
        self.heroes().into_iter().find(|(_, h)| *h == id).map(|(s, _)| s)
    }

    /// Who a thing is in an event: seat 1's hero is the player.
    fn who(&self, id: Id) -> Who {
        if self.hero == Some(id) { Who::Player } else { Who::Thing(id) }
    }

    /// The kind the heroes of the seats after the first are.
    pub(crate) fn hero_kind(&self) -> Option<usize> {
        self.hero.and_then(|id| self.things.get(id)).map(|t| t.kind).or_else(|| self.rules.kinds.iter().position(|k| matches!(k.rules, KindRules::Hero(_))))
    }

    /// A thing's hit points: seat 1's hero's are the run's.
    fn hp_of(&self, id: Id) -> i32 {
        if self.hero == Some(id) { self.status.hp as i32 } else { self.things.get(id).map_or(0, |t| t.hp) }
    }

    /// Whether hits count on it: a hero, or a thing of a kind with hit
    /// points that is no pickup and does not fly.
    fn takes_hits(&self, id: Id) -> bool {
        let Some(t) = self.things.get(id) else { return false };
        match &self.rules.kinds[t.kind].rules {
            KindRules::Hero(_) => true,
            KindRules::Pickup(_) | KindRules::Projectile => false,
            _ => self.rules.kinds[t.kind].hp > 0,
        }
    }

    /// Whether it stands: takes hits and has hit points left.
    fn standing(&self, id: Id) -> bool {
        self.takes_hits(id) && self.hp_of(id) > 0
    }

    /// Its team: a hero's its seat's (the players' unless set), else its
    /// kind's.
    fn team_of(&self, id: Id) -> Option<&str> {
        if let Some(seat) = self.seat_of(id) {
            return Some(self.seat_teams.get(seat - 1).copied().flatten().unwrap_or(crate::sim::things::PLAYER_TEAM));
        }
        self.things.get(id).and_then(|t| self.rules.kinds[t.kind].team.as_deref())
    }

    /// Whether `a` and `b` are foes: `b` has a team other than `a`'s.
    fn foes(&self, a: Option<&str>, b: Id) -> bool {
        matches!((a, self.team_of(b)), (Some(x), Some(y)) if x != y) || (a.is_none() && self.team_of(b).is_some())
    }

    /// The nearest standing foe of a thing of team `team` at `at` within
    /// `reach` (and seen from `eye` if asked), not `me`.
    fn nearest_foe(&self, me: Id, team: Option<&str>, at: Vec3, reach: f32, seen_from: Option<Vec3>) -> Option<Id> {
        let mut best: Option<(f32, Id)> = None;
        for t in self.things.iter() {
            if t.id == me || !self.standing(t.id) || !self.foes(team, t.id) {
                continue;
            }
            let d = (t.body.pos - at).truncate().length();
            if d > reach || best.is_some_and(|(b, _)| d >= b) {
                continue;
            }
            if let Some(eye) = seen_from
                && !crate::sim::sight::clear_line(&self.sim.world, eye, t.body.centre())
            {
                continue;
            }
            best = Some((d, t.id));
        }
        best.map(|(_, id)| id)
    }

    /// The camera on the heroes at once.
    fn look_at_heroes(&mut self) {
        if self.watch != crate::sim::Watch::Player {
            return;
        }
        if let Some(at) = self.middle_of_heroes() {
            (self.sim.cam_target, self.sim.cam_prev) = (at, at);
        }
    }

    /// The middle of the heroes in play, standing or down (the owner,
    /// 2026-12-06: a body stays on the screen for a friend to raise).
    fn middle_of_heroes(&self) -> Option<Vec3> {
        let at: Vec<Vec3> = self.heroes().iter().filter_map(|&(_, id)| self.things.get(id)).map(|t| t.body.pos).collect();
        let first = *at.first()?;
        let (lo, hi) = at.iter().fold((first, first), |(lo, hi), p| (lo.min(*p), hi.max(*p)));
        Some(Vec3::new((lo.x + hi.x) * 0.5, (lo.y + hi.y) * 0.5, first.z + self.rules.kinds[self.things.get(self.heroes()[0].1)?.kind].height * 0.5))
    }

    /// A thing of `kind` at `at`: lifted out of anything solid, then down
    /// onto the floor (what flies stays where it is put).
    pub fn place(&mut self, kind: usize, at: Vec3) -> Id {
        let rules = self.rules.clone();
        let k = &rules.kinds[kind];
        let half = k.width * 0.5;
        let (from, mut at) = (at, at);
        let flies = matches!(k.rules, KindRules::Projectile);
        if !flies {
            let world = &self.sim.world;
            while body_hits(world, at, half, k.height) && at.z < world.size.z as f32 + 8.0 {
                at.z += 1.0;
            }
            self.sim.lifted_out(&k.name, from, at);
            let world = &self.sim.world;
            while at.z > 0.0 && !body_hits(world, at - Vec3::Z, half, k.height) {
                at.z -= 1.0;
            }
        }
        let body = self.sim.body_facing(at, k.height, k.facing);
        let fight = || Fight { way: body.facing, ..Fight::default() };
        let brain = match &k.rules {
            KindRules::Script => Brain::Script(Walk::default()),
            KindRules::Hero(_) => Brain::Hero(Box::new(Hero { fight: fight(), ..Hero::default() })),
            KindRules::Fighter(_) => Brain::Fighter(Box::new(Fighter { fight: fight(), home: at, awake: false, target: None, wander: None, wait: 0, weapon: None })),
            KindRules::Spawner(s) => Brain::Spawner(Spawner { wait: s.first, ..Spawner::default() }),
            KindRules::Pickup(_) => Brain::Pickup { age: 0 },
            KindRules::Projectile => Brain::Projectile(Flight { weapon: 0, by: None, team: None, way: body.facing, left: 0, hit: Vec::new() }),
        };
        let hero = matches!(k.rules, KindRules::Hero(_));
        let id = self.things.spawn(kind, body, k.hp, brain);
        if hero && self.hero.is_none() && !self.seating {
            self.hero = Some(id);
        }
        id
    }

    /// One tick of its rules.
    pub fn run(&mut self, input: &Input) {
        if !self.sim.begin_tick() {
            return;
        }
        for t in self.things.iter_mut() {
            t.body.prev = t.body.pos;
            t.flash = t.flash.saturating_sub(1);
        }
        if self.status.outcome.is_none() {
            self.mind_the_ground();
            self.hero_steps(input);
            self.fighters();
            self.blows();
            self.flights();
            self.spawners();
            self.pickups();
            self.apart();
            self.fell_out();
        }
        self.sim.update_particles((Vec3::splat(-1.0), Vec3::splat(-1.0)));
        self.sim.update_flares();
        match self.watch {
            crate::sim::Watch::Player => {
                if let Some(at) = self.middle_of_heroes() {
                    self.sim.follow(at);
                }
            }
            crate::sim::Watch::Thing(id) => match self.things.get(id).map(|t| t.body.pos) {
                Some(at) => self.sim.follow(at),
                None => self.watch = crate::sim::Watch::Player,
            },
            crate::sim::Watch::Still => self.sim.follow(self.sim.cam_target),
        }
    }

    /// The ground in squares made anew where the level's voxels changed,
    /// and each standing hero's field where it moved to another square.
    fn mind_the_ground(&mut self) {
        if self.ground.changes != self.sim.world.changes() {
            self.ground = Arc::new(paths::Ground::new(&self.sim.world));
            self.fields.clear();
        }
        let reach = self.rules.kinds.iter().filter_map(|k| match &k.rules {
            KindRules::Fighter(f) => Some(f.lose_sight),
            _ => None,
        });
        let reach = reach.fold(0.0f32, f32::max);
        if reach <= 0.0 {
            return;
        }
        let mut fields = Vec::new();
        for (_, id) in self.heroes() {
            if !self.standing(id) {
                continue;
            }
            let Some(t) = self.things.get(id) else { continue };
            let here = paths::square(t.body.pos);
            let kept = self.fields.iter().find(|(h, f)| *h == id && f.from == here).map(|(_, f)| f.clone());
            fields.push((id, kept.unwrap_or_else(|| Arc::new(paths::Field::new(&self.ground, here, reach)))));
        }
        self.fields = fields;
    }

    /// The keys a seat holds this tick (seat 1's `input`).
    fn input_of(&self, seat: usize, first: &Input) -> Input {
        if seat == 1 { first.clone() } else { self.seat_inputs.get(seat - 2).cloned().flatten().unwrap_or_default() }
    }

    /// The heroes, each by its seat's keys.
    fn hero_steps(&mut self, input: &Input) {
        for (seat, id) in self.heroes() {
            let input = self.input_of(seat, input);
            self.hero_step(seat, id, &input);
        }
    }

    /// The way the keys or the stick lean, on the ground, turned with the
    /// camera: its length the lean (1 at most).
    ///
    /// `along_level`: the keys walk along the level's axes instead (a
    /// kind's `key_ways = "level"`), each along the axis clockwise of its
    /// way on the screen; the stick leans as the screen shows it always.
    fn leaning(&self, stick: [i8; 2], keys: Option<&Input>, along_level: bool) -> Vec3 {
        let (sin, cos) = self.sim.yaw_sin_cos();
        let (forward, right) = (Vec3::new(sin, cos, 0.0), Vec3::new(cos, -sin, 0.0));
        if stick != [0, 0] {
            let v = right * (stick[0] as f32 / 127.0) + forward * (stick[1] as f32 / 127.0);
            return if v.length() > 1.0 { v.normalize() } else { v };
        }
        let Some(k) = keys else { return Vec3::ZERO };
        let (forward, right) = if along_level {
            // The camera's way turned on clockwise to the next quarter
            // turn: its sine and cosine there, exactly.
            let (sin, cos) = match (self.sim.yaw().rem_euclid(360.0) / 90.0).ceil() as i32 % 4 {
                1 => (1.0, 0.0),
                2 => (0.0, -1.0),
                3 => (-1.0, 0.0),
                _ => (0.0, 1.0),
            };
            (Vec3::new(sin, cos, 0.0), Vec3::new(cos, -sin, 0.0))
        } else {
            (forward, right)
        };
        let mut wish = Vec3::ZERO;
        for (held, way) in [(k.up, forward), (k.down, -forward), (k.right, right), (k.left, -right)] {
            if held {
                wish += way;
            }
        }
        wish.normalize_or_zero()
    }

    /// What the pointer asks of a hero this tick (`pointer_walk`,
    /// `pointer_attack`, `pointer_aims` of its kind): the way it walks,
    /// its length the lean; the attacks it begins, each with the point it
    /// goes towards; and where it is sent from now on. `newly`: the
    /// actions pressed this tick.
    ///
    /// As such games are played: a click of `pointer_walk` sends the hero
    /// to where the pointer meets the level, and it walks there by itself;
    /// held, it follows the pointer. A click on a foe (a standing thing of
    /// another team the pointer is on or just beside) sends it into the
    /// reach of `pointer_attack`'s weapon for one blow; held, it strikes
    /// on. An action of `pointer_aims` pressed begins its attack towards
    /// the pointer.
    fn pointer_wish(&self, id: Id, r: &kinds::HeroRules, input: &Input, newly: u32) -> (Vec3, Vec<(usize, Vec3)>, Option<Goal>) {
        let Some(t) = self.things.get(id) else { return (Vec3::ZERO, Vec::new(), None) };
        let Brain::Hero(h) = &t.brain else { return (Vec3::ZERO, Vec::new(), None) };
        let pos = t.body.pos;
        let flat = |p: Vec3| (p - pos).truncate().extend(0.0);
        let team = self.team_of(id);
        let a_foe = |o: Id| o != id && self.standing(o) && self.foes(team, o);
        let action = |name: &str| self.rules.action(name);
        let met = input.pointer.as_deref().and_then(|p| p.level.as_ref());
        let point = met.and_then(|m| m.at).map(|(at, _)| Vec3::new(at[0] as f32, at[1] as f32, at[2] as f32) / 16.0);
        // The foe the pointer is on, or the nearest within half the hero's
        // height of where it meets the ground: a click just beside a foe
        // means the foe.
        let on = met.and_then(|m| m.thing).and_then(|key| self.things.iter().find(|o| o.id.raw() == key)).map(|o| o.id).filter(|&o| a_foe(o));
        let foe = on.or_else(|| point.and_then(|p| self.nearest_foe(id, team, p, t.body.height * 0.5, None)));
        let mut begun = Vec::new();
        for (button, attack) in &r.pointer_aims {
            if let (Some(b), Some(a)) = (action(button), action(attack))
                && newly >> b & 1 == 1
                && let Some(at) = foe.and_then(|o| self.things.get(o)).map(|o| o.body.pos).or(point)
            {
                begun.push((a, at));
            }
        }
        let held = r.pointer_walk.as_deref().and_then(action).is_some_and(|a| input.actions >> a & 1 == 1);
        let strike = r.pointer_attack.as_deref().and_then(action);
        // Held (a click is its first tick), the pointer says where to; let
        // go, the hero goes on to where it was sent.
        let mut goal = h.goal;
        if held {
            goal = match (foe.filter(|_| strike.is_some()), point) {
                (Some(o), _) => Some(Goal::Foe(o)),
                (None, Some(p)) => Some(Goal::Point(p)),
                (None, None) => goal,
            };
        }
        match goal {
            Some(Goal::Foe(o)) if a_foe(o) => {
                let (Some(other), Some(a)) = (self.things.get(o), strike) else { return (Vec3::ZERO, begun, None) };
                let to = flat(other.body.pos);
                let reach = self.weapon_for(h, r, a).map_or(0.0, |w| self.rules.weapons[w].rules.reach);
                let near = self.rules.kinds[t.kind].width * 0.5 + self.rules.kinds[other.kind].width * 0.5 + reach * 0.7;
                if to.length() > near {
                    return (to.normalize(), begun, goal);
                }
                // In reach: a blow; that done, a click's errand is over.
                if h.fight.act.is_none() {
                    begun.push((a, other.body.pos));
                } else if !held {
                    goal = None;
                }
                (Vec3::ZERO, begun, goal)
            }
            // To the point: slower over the last voxels, there within one.
            Some(Goal::Point(p)) => {
                let to = flat(p);
                let far = to.length();
                if far > 1.5 { (to / far * (far / 6.0).min(1.0), begun, goal) } else { (Vec3::ZERO, begun, None) }
            }
            // (A foe that fell or is gone is no goal.)
            _ => (Vec3::ZERO, begun, None),
        }
    }

    /// One hero's tick: its presses waiting, its dodge, its attack, its walk.
    fn hero_step(&mut self, seat: usize, id: Id, input: &Input) {
        let Some(t) = self.things.get(id) else { return };
        if t.off.is_some() {
            return;
        }
        let kind = t.kind;
        let (KindRules::Hero(r), Some(fights)) = (&self.rules.kinds[kind].rules, &self.rules.kinds[kind].fights) else { return };
        let (r, fights) = (r.clone(), fights.clone());
        let down = self.hp_of(id) <= 0;
        let still = Input::default();
        let input = if down { &still } else { input };
        let keys = self.leaning(input.moves, Some(input), r.key_ways == kinds::KeyWays::Level);
        let aim = self.leaning(input.aim, None, false);
        // Presses: the ones of this tick join the waiting ones.
        let held_now = input.actions;
        // The pointer: where it walks the hero, and the attacks it begins.
        let held_before = match &self.things.get(id).map(|t| &t.brain) {
            Some(Brain::Hero(h)) => h.held,
            _ => 0,
        };
        let (go, pointed, goal) = if down { (Vec3::ZERO, Vec::new(), None) } else { self.pointer_wish(id, &r, input, held_now & !held_before) };
        // (The keys and the stick before the pointer.)
        let wish = if keys != Vec3::ZERO { keys } else { go };
        let rules = self.rules.clone();
        let mut sounds: Vec<(&'static str, Vec3)> = Vec::new();
        let mut begin: Option<(usize, usize)> = None;
        {
            let Some(t) = self.things.get_mut(id) else { return };
            let Brain::Hero(h) = &mut t.brain else { return };
            if down && !h.down {
                h.down = true;
                h.fight = Fight { way: h.fight.way, armor: h.fight.armor, ..Fight::default() };
                h.pressed.clear();
                sounds.push(("downed", t.body.pos));
            }
            if !down {
                h.down = false;
            }
            let newly = held_now & !h.held;
            h.held = held_now;
            for p in &mut h.pressed {
                p.1 += 1;
            }
            h.pressed.retain(|p| p.1 <= r.buffer);
            for bit in 0..32 {
                if newly >> bit & 1 == 1 {
                    h.pressed.push((bit, 0));
                }
            }
            // (The keys take the hero over: where a click sent it is forgotten.)
            h.goal = if keys != Vec3::ZERO { None } else { goal };
            for &(action, at) in &pointed {
                if !h.pressed.iter().any(|p| p.0 == action) {
                    h.pressed.push((action, 0));
                }
                h.aimed = Some((action, at));
            }
            // An aimed attack whose press ran out is aimed no more.
            if h.aimed.is_some_and(|(a, _)| !h.pressed.iter().any(|p| p.0 == a)) {
                h.aimed = None;
            }
        }
        // The dodge: from standing, walking or a blow's recovery.
        let dodge = rules.dodge.filter(|&d| {
            let Some(Brain::Hero(h)) = self.things.get(id).map(|t| &t.brain) else { return false };
            let f = &h.fight;
            h.pressed.iter().any(|p| p.0 == d) && f.dodge == 0 && f.dodge_cool == 0 && f.stagger == 0 && f.act.as_ref().is_none_or(|a| a.phase == Phase::Recovery)
        });
        let world = &self.sim.world;
        let physics = self.sim.cfg.physics.clone();
        let half = self.rules.kinds[kind].width * 0.5;
        let (want_attack, combo_wanted) = {
            let Some(Brain::Hero(h)) = self.things.get(id).map(|t| &t.brain) else { return };
            // The attack actions pressed (or held, where the weapon repeats).
            let wants = |action: usize| h.pressed.iter().any(|p| p.0 == action) || (held_now >> action & 1 == 1 && self.weapon_for(h, &r, action).is_some_and(|w| rules.weapons[w].rules.auto));
            // (One whose weapon waits on its cooldown gives way to the next.)
            let waits = |action: usize| self.weapon_for(h, &r, action).is_some_and(|w| h.fight.cool_of(w) > 0);
            let attack = r.attacks.keys().filter_map(|a| rules.action(a)).find(|&a| wants(a) && !waits(a));
            let combo = h.fight.act.as_ref().and_then(|a| a.action).is_some_and(wants);
            (attack, combo)
        };
        let choice = want_attack.and_then(|a| self.choose(id, seat, a, &r));
        let Some(t) = self.things.get_mut(id) else { return };
        let Brain::Hero(h) = &mut t.brain else { return };
        let f = &mut h.fight;
        let b = &mut t.body;
        f.hurt = f.hurt.saturating_sub(1);
        f.steady_on();
        f.dodge_cool = f.dodge_cool.saturating_sub(1);
        f.cool_on();
        if let Some(d) = dodge {
            h.pressed.retain(|p| p.0 != d);
            f.act = None;
            f.dodge = r.dodge_time.max(1);
            f.dodge_safe = r.dodge_invulnerable.unwrap_or(r.dodge_time);
            f.dodge_way = if wish != Vec3::ZERO { wish.normalize() } else { b.facing };
            h.goal = None;
            (f.staggerable, f.steady) = (true, 0);
            sounds.push(("dodge", b.pos));
        }
        let f = &mut h.fight;
        let mut walk = Vec3::ZERO;
        let mut begin_at: Option<Vec3> = None;
        if f.dodge > 0 {
            f.dodge -= 1;
            f.dodge_safe = f.dodge_safe.saturating_sub(1);
            b.vel.x = f.dodge_way.x * r.dodge_speed;
            b.vel.y = f.dodge_way.y * r.dodge_speed;
            f.way = f.dodge_way;
            if f.dodge == 0 {
                f.dodge_cool = r.dodge_cooldown;
            }
        } else if f.stagger > 0 {
            f.stagger -= 1;
        } else if f.act.is_some() {
            if combo_wanted && let Some(a) = &mut f.act {
                a.next = true;
                if let Some(action) = a.action {
                    h.pressed.retain(|p| p.0 != action);
                }
            }
        } else if !down {
            walk = wish;
            if let Some((action, weapon)) = choice
                && f.cool_of(weapon) == 0
            {
                h.pressed.retain(|p| p.0 != action);
                begin = Some((action, weapon));
                // Begun by the pointer, it goes where the pointer was.
                if let Some((_, at)) = h.aimed.take_if(|(a, _)| *a == action) {
                    begin_at = Some(at);
                }
            }
            // The way it looks and strikes: where a stick aims (held on
            // purpose), else the way it walks. Not the mouse: the window
            // gives `aim` from it whenever the game has a pointer, which is
            // always somewhere; a hero turned to it walked sideways, and
            // blows begun by keys or a pad went where the mouse rested. (A
            // tick does not know which device pressed an action.)
            let mouse = input.pointer.is_some();
            if aim != Vec3::ZERO && !mouse {
                f.way = aim.normalize();
            } else if wish != Vec3::ZERO {
                f.way = wish.normalize();
            }
        }
        if f.dodge == 0 {
            // (At its own walking speed: `move_speed_scale`.)
            let pace = f.own().move_speed as f32 / 100.0;
            b.steer(walk.normalize_or_zero(), r.speed * pace * walk.length().min(1.0), r.accel * pace);
        }
        turn(b, f.way, fights.rotation_speed);
        b.advance_in(world, &physics, half, &[]);
        // Sent somewhere by a click and making no way (a wall between): it
        // gives up, or it would lean on the wall for good.
        let making_way = (b.pos - b.prev).truncate().length() > 0.05;
        h.stuck = if h.goal.is_some() && walk != Vec3::ZERO && !making_way { h.stuck + 1 } else { 0 };
        if h.stuck >= STUCK {
            (h.goal, h.stuck) = (None, 0);
        }
        for (name, at) in sounds {
            self.sim.sound(name, at, 0.8);
        }
        if let Some((action, weapon)) = begin {
            self.begin(id, weapon, Some(action), begin_at);
        }
        self.advance_act(id);
    }

    /// The weapon an action of a hero names first: the player's own over
    /// its kind's.
    fn weapon_for(&self, h: &Hero, r: &kinds::HeroRules, action: usize) -> Option<usize> {
        let name = self.rules.actions.get(action)?;
        if let Some(own) = h.attacks.get(*name) {
            return self.rules.weapon(own);
        }
        r.attacks.get(*name).and_then(|l| l.names().first().and_then(|w| self.rules.weapon(w)))
    }

    /// The weapon a hero attacks with by `action`: the first of its list
    /// that can (a blow with a foe in reach, what flies with ammo left),
    /// else the last; the player's own choice over its kind's.
    fn choose(&self, id: Id, seat: usize, action: usize, r: &kinds::HeroRules) -> Option<(usize, usize)> {
        let name = self.rules.actions.get(action)?;
        let t = self.things.get(id)?;
        let Brain::Hero(h) = &t.brain else { return None };
        let list: Vec<usize> = match h.attacks.get(*name) {
            Some(own) => self.rules.weapon(own).into_iter().collect(),
            None => r.attacks.get(*name)?.names().iter().filter_map(|w| self.rules.weapon(w)).collect(),
        };
        let team = self.team_of(id).map(str::to_string);
        let can = |w: usize| {
            let rules = &self.rules.weapons[w].rules;
            let stocked = rules.ammo == 0 || self.status.stock.get(seat - 1).and_then(|s| s.get(&self.rules.weapon_names[w])).is_some_and(|&n| n > 0);
            let reaches = rules.reach <= 0.0 || self.nearest_foe(id, team.as_deref(), t.body.pos, rules.reach + 2.0, None).is_some();
            stocked && reaches
        };
        let pick = list.iter().copied().find(|&w| can(w)).or_else(|| list.last().copied().filter(|&w| {
            let rules = &self.rules.weapons[w].rules;
            rules.ammo == 0 || self.status.stock.get(seat - 1).and_then(|s| s.get(&self.rules.weapon_names[w])).is_some_and(|&n| n > 0)
        }))?;
        Some((action, pick))
    }

    /// An attack begins: its wind-up (the attacker turned to the nearest
    /// foe within its aim assist), its ammo spent.
    fn begin(&mut self, id: Id, weapon: usize, action: Option<usize>, at: Option<Vec3>) {
        let w = self.rules.weapons[weapon].clone();
        let team = self.team_of(id).map(str::to_string);
        let Some(t) = self.things.get(id) else { return };
        let pos = t.body.pos;
        let mut way = t.brain.fight().map_or(t.body.facing, |f| f.way);
        if let Some(p) = at {
            way = (p - pos).truncate().extend(0.0).normalize_or(way);
        } else if w.rules.aim_assist > 0.0
            && let Some(foe) = self.nearest_foe(id, team.as_deref(), pos, w.rules.reach.max(w.rules.speed * w.rules.life), None)
            && let Some(f) = self.things.get(foe)
        {
            let to = (f.body.pos - pos).truncate().extend(0.0).normalize_or(way);
            if way.dot(to) >= math::cos(w.rules.aim_assist.to_radians()) {
                way = to;
            }
        }
        if w.rules.ammo > 0
            && let Some(seat) = self.seat_of(id)
            && let Some(n) = self.status.stock.get_mut(seat - 1).and_then(|s| s.get_mut(&self.rules.weapon_names[weapon]))
        {
            *n = n.saturating_sub(1);
        }
        let Some(t) = self.things.get_mut(id) else { return };
        let Some(f) = t.brain.fight_mut() else { return };
        f.way = way;
        let (phase, left) = if w.rules.windup > 0 { (Phase::Windup, f.quick(w.rules.windup)) } else { (Phase::Strike, f.quick(w.rules.strike)) };
        f.act = Some(Act { weapon, phase, left, length: left, hit: Vec::new(), action, next: false });
        // Without a wind-up it is turned at once.
        if phase == Phase::Strike {
            t.body.face(way);
            self.struck(id);
        }
    }

    /// A blow's or shot's strike begins: its sound, and what it fires.
    fn struck(&mut self, id: Id) {
        if let Some(f) = self.things.get_mut(id).and_then(|t| t.brain.fight_mut()) {
            (f.staggerable, f.steady) = (true, 0);
        }
        let Some(t) = self.things.get(id) else { return };
        let Some(act) = t.brain.fight().and_then(|f| f.act.clone()) else { return };
        let w = self.rules.weapons[act.weapon].clone();
        let (pos, facing, height, half) = (t.body.pos, t.body.facing, t.body.height, self.rules.kinds[t.kind].width * 0.5);
        if !w.rules.sound.is_empty() {
            self.sim.sound(crate::names::intern(&w.rules.sound), pos, 0.8);
        }
        if let Some(kind) = w.projectile {
            let team = self.team_of(id).map(str::to_string);
            let at = pos + facing * (half + 1.0) + Vec3::Z * height * 0.5;
            let p = self.place(kind, at);
            let life = (w.rules.life / DT).round().max(1.0) as u32;
            if let Some(t) = self.things.get_mut(p) {
                t.body.face(facing);
                t.brain = Brain::Projectile(Flight { weapon: act.weapon, by: Some(id), team, way: facing, left: life, hit: Vec::new() });
            }
        }
    }

    /// An attack a tick on: its phase counts down, the strike turns to the
    /// recovery, the recovery ends it (or its combo begins).
    fn advance_act(&mut self, id: Id) {
        let Some(t) = self.things.get_mut(id) else { return };
        let Some(f) = t.brain.fight_mut() else { return };
        let speed = f.own().attack_speed.max(1);
        let quick = |ticks: u32| if speed == 100 || ticks == 0 { ticks } else { (ticks as u64 * 100 / speed as u64).max(1) as u32 };
        let Some(a) = &mut f.act else { return };
        let w = &self.rules.weapons[a.weapon];
        let lunge = w.rules.lunge;
        a.left = a.left.saturating_sub(1);
        let mut strike = false;
        let mut combo = None;
        if a.phase == Phase::Strike && lunge > 0.0 {
            let way = t.body.facing;
            t.body.vel.x = way.x * lunge;
            t.body.vel.y = way.y * lunge;
        }
        if a.left == 0 {
            match a.phase {
                Phase::Windup => {
                    (a.phase, a.left) = (Phase::Strike, quick(w.rules.strike));
                    a.length = a.left;
                    strike = true;
                }
                Phase::Strike if a.next && w.combo.is_some() => combo = Some((w.combo.unwrap_or(0), a.action)),
                Phase::Strike => {
                    (a.phase, a.left) = (Phase::Recovery, quick(w.rules.recovery.max(1)));
                    a.length = a.left;
                }
                Phase::Recovery => {
                    if a.next && let Some(next) = w.combo {
                        combo = Some((next, a.action));
                    } else {
                        let jitter = if w.rules.jitter > 0 { self.sim.rng.next_u32() % w.rules.jitter } else { 0 };
                        let weapon = a.weapon;
                        let ticks = f.quick(w.rules.cooldown + jitter);
                        f.cool(weapon, ticks);
                        f.act = None;
                    }
                }
            }
        } else if a.phase == Phase::Recovery && a.next && w.combo.is_some() {
            combo = Some((w.combo.unwrap_or(0), a.action));
        }
        if strike {
            let way = f.way;
            t.body.face(way);
            self.struck(id);
        }
        if let Some((next, action)) = combo {
            if let Some(f) = self.things.get_mut(id).and_then(|t| t.brain.fight_mut()) {
                f.act = None;
            }
            self.begin(id, next, action, None);
        }
    }

    /// The fighters: awake or not, after their foe, home again.
    fn fighters(&mut self) {
        let ids = self.things.ids(|t| t.off.is_none() && matches!(t.brain, Brain::Fighter(_)));
        for id in ids {
            self.fighter_step(id);
            self.advance_act(id);
        }
    }

    fn fighter_step(&mut self, id: Id) {
        let Some(t) = self.things.get(id) else { return };
        let kind = t.kind;
        let (KindRules::Fighter(r), Some(fights)) = (&self.rules.kinds[kind].rules, &self.rules.kinds[kind].fights) else { return };
        let (r, fights) = (r.clone(), fights.clone());
        let k = &self.rules.kinds[kind];
        let (half, height) = (k.width * 0.5, k.height);
        let team = k.team.clone();
        let Brain::Fighter(me) = &t.brain else { return };
        let (pos, eye, facing) = (t.body.pos, t.body.pos + Vec3::Z * height * 0.8, t.body.facing);
        // Its foe: kept while standing and within lose_sight, else the
        // nearest in sight.
        let kept = me.target.filter(|&f| self.standing(f) && self.things.get(f).is_some_and(|t| (t.body.pos - pos).truncate().length() <= r.lose_sight));
        let target = kept.or_else(|| self.nearest_foe(id, team.as_deref(), pos, r.sight, Some(eye)));
        let weapons: Vec<usize> = match me.weapon {
            Some(w) => vec![w],
            None => r.weapon.as_ref().map(|l| l.names().iter().filter_map(|w| self.rules.weapon(w)).collect()).unwrap_or_default(),
        };
        let (busy, staggered) = (me.fight.act.is_some(), me.fight.stagger > 0);
        let mut walk = Vec3::ZERO;
        let mut speed = r.speed;
        let mut turn_to = None;
        let mut attack = None;
        let mut wander: Option<Option<Vec3>> = None;
        let mut wait = me.wait.saturating_sub(1);
        if let Some(foe) = target.and_then(|f| self.things.get(f)) {
            let to = (foe.body.pos - pos).truncate().extend(0.0);
            let d = to.length();
            let sees = crate::sim::sight::clear_line(&self.sim.world, eye, foe.body.centre());
            turn_to = Some(to.normalize_or(facing));
            // The first weapon that reaches.
            let reach_of = |w: usize| {
                let wr = &self.rules.weapons[w].rules;
                if wr.reach > 0.0 { r.range.unwrap_or(wr.reach) + half } else { r.range.unwrap_or(90.0) }
            };
            if !busy && !staggered && sees {
                attack = weapons.iter().copied().find(|&w| me.fight.cool_of(w) == 0 && d <= reach_of(w));
            }
            let close = weapons.iter().map(|&w| reach_of(w)).fold(0.0f32, f32::max) * 0.8;
            let keep = if r.distance > 0.0 { r.distance } else { close.max(half) };
            if d > keep * 1.1 {
                walk = if sees { to.normalize_or_zero() } else { self.way_toward(foe.id, pos).unwrap_or(to.normalize_or_zero()) };
            } else if r.distance > 0.0 && d < keep * 0.8 {
                walk = -to.normalize_or_zero();
            }
        } else {
            // Nobody: home, or wandering about it.
            let home = me.home;
            let from_home = (home - pos).truncate().extend(0.0);
            speed = if r.idle_speed > 0.0 { r.idle_speed } else { r.speed };
            let roams = if r.idle_speed > 0.0 { r.wander.max(4.0) } else { 2.0 };
            if from_home.length() > roams && me.wander.is_none() {
                walk = from_home.normalize_or_zero();
                speed = r.speed;
            } else if r.idle_speed > 0.0 {
                match me.wander {
                    Some(goal) if (goal - pos).truncate().length() > 2.0 && wait > 0 => walk = (goal - pos).truncate().extend(0.0).normalize_or_zero(),
                    _ if wait == 0 => {
                        let a = self.sim.rng.f32() * std::f32::consts::TAU;
                        let rr = self.sim.rng.f32() * r.wander;
                        let (s, c) = math::sin_cos(a);
                        wander = Some(Some(home + Vec3::new(c * rr, s * rr, 0.0)));
                        wait = 120 + self.sim.rng.next_u32() % 120;
                    }
                    _ => wander = Some(None),
                }
            }
            if walk != Vec3::ZERO {
                turn_to = Some(walk);
            }
        }
        // It stops at a step down unless it walks off them.
        if !r.ledges && walk != Vec3::ZERO {
            let ahead = pos + walk.normalize() * (half + 1.5);
            let floor = |p: Vec3| self.sim.world.column_top(p.x.floor() as i32, p.y.floor() as i32) as f32;
            if floor(ahead) < pos.z - 2.5 {
                walk = Vec3::ZERO;
            }
        }
        let world = &self.sim.world;
        let physics = self.sim.cfg.physics.clone();
        let Some(t) = self.things.get_mut(id) else { return };
        let Brain::Fighter(me) = &mut t.brain else { return };
        me.target = target;
        me.awake = target.is_some();
        me.wait = wait;
        if let Some(w) = wander {
            me.wander = w;
        }
        let f = &mut me.fight;
        f.hurt = f.hurt.saturating_sub(1);
        f.steady_on();
        f.cool_on();
        if f.stagger > 0 {
            f.stagger -= 1;
            walk = Vec3::ZERO;
        } else if f.act.is_some() {
            walk = Vec3::ZERO;
        } else if let Some(way) = turn_to {
            f.way = way;
        }
        let pace = f.own().move_speed as f32 / 100.0;
        t.body.steer(walk, speed * pace, r.accel * pace);
        turn(&mut t.body, f.way, fights.rotation_speed);
        t.body.advance_in(world, &physics, half, &[]);
        if let Some(w) = attack {
            self.begin(id, w, None, None);
        }
    }

    /// Where a thing at `pos` walks to come nearer `foe` round the walls:
    /// down the foe's field, where it has one.
    fn way_toward(&self, foe: Id, pos: Vec3) -> Option<Vec3> {
        let (_, field) = self.fields.iter().find(|(h, _)| *h == foe)?;
        let next = field.toward(pos)?;
        Some((next - pos).truncate().extend(0.0).normalize_or_zero())
    }

    /// Every blow in its strike hits whoever is in it, each once.
    fn blows(&mut self) {
        let striking: Vec<(Id, usize)> = self
            .things
            .iter()
            .filter_map(|t| {
                let a = t.brain.fight()?.act.as_ref()?;
                (a.phase == Phase::Strike && self.rules.weapons[a.weapon].rules.reach > 0.0).then_some((t.id, a.weapon))
            })
            .collect();
        for (id, weapon) in striking {
            let w = self.rules.weapons[weapon].clone();
            let Some(t) = self.things.get(id) else { continue };
            let (pos, way, height, half) = (t.body.pos, t.body.facing, t.body.height, self.rules.kinds[t.kind].width * 0.5);
            let hit_already = t.brain.fight().and_then(|f| f.act.as_ref()).map(|a| a.hit.clone()).unwrap_or_default();
            let team = self.team_of(id).map(str::to_string);
            let cone = math::cos((w.rules.cone * 0.5).to_radians());
            let mut hits = Vec::new();
            for o in self.things.iter() {
                if o.id == id || hit_already.contains(&o.id) || !self.takes_hits(o.id) || self.hp_of(o.id) <= 0 {
                    continue;
                }
                let ok = &self.rules.kinds[o.kind];
                if !crate::shooter::kinds::hurts(team.as_deref(), self.team_of(o.id)) || ok.immune_to("melee") {
                    continue;
                }
                let to = (o.body.pos - pos).truncate().extend(0.0);
                let d = to.length();
                let reach = w.rules.reach + half + ok.width * 0.5;
                let level = o.body.pos.z < pos.z + height && o.body.pos.z + o.body.height > pos.z;
                let ahead = w.rules.cone >= 360.0 || d < 0.01 || to.normalize().dot(way) >= cone;
                if d <= reach && level && ahead {
                    hits.push(o.id);
                }
            }
            if let Some(a) = self.things.get_mut(id).and_then(|t| t.brain.fight_mut()).and_then(|f| f.act.as_mut()) {
                a.hit.extend(hits.iter().copied());
            }
            for o in hits {
                self.hit(o, &w.rules, weapon, Some(id), pos);
            }
        }
    }

    /// `o` hit by weapon `weapon` from `from` (by `by`): armor off the
    /// damage, thrown back, staggered, white for a moment; its events.
    fn hit(&mut self, o: Id, w: &kinds::WeaponRules, weapon: usize, by: Option<Id>, from: Vec3) {
        // At the attacker's own damage (`damage_scale`, whole percent).
        let scale = by.and_then(|b| self.things.get(b)).and_then(|t| t.brain.fight()).map_or(100, |f| f.own().damage);
        let damage = if scale == 100 { w.damage } else { (w.damage as i64 * scale as i64 / 100) as i32 };
        self.hit_by(o, damage, w.knockback.parts(), w.stagger, Some(self.rules.weapon_names[weapon].clone()), by, from);
    }

    #[allow(clippy::too_many_arguments)]
    fn hit_by(&mut self, o: Id, damage: i32, knock: [f32; 2], stagger: u32, weapon: Option<String>, by: Option<Id>, from: Vec3) {
        let Some(t) = self.things.get(o) else { return };
        let k = &self.rules.kinds[t.kind];
        if let Some(f) = t.brain.fight()
            && (f.hurt > 0 || f.dodge_safe > 0)
        {
            return;
        }
        let armor = t.brain.fight().and_then(|f| f.armor).or(k.fights.as_ref().map(|f| f.armor)).unwrap_or(0).clamp(0, 90);
        let damage = taken(damage, armor);
        let mass = k.fights.as_ref().map_or(1.0, |f| f.mass);
        let invulnerable = k.fights.as_ref().map_or(0, |f| f.invulnerable);
        let unstoppable = k.immune_to("stagger");
        let hero = matches!(t.brain, Brain::Hero(_));
        let away = (t.body.pos - from).truncate().extend(0.0).normalize_or(t.body.facing * -1.0);
        let who = self.who(o);
        let by = by.map(|b| self.who(b));
        let left = (self.hp_of(o) - damage).max(0);
        let Some(t) = self.things.get_mut(o) else { return };
        t.flash = FLASH;
        t.body.vel += away * knock[0] / mass + Vec3::Z * knock[1] / mass;
        if knock[1] > 0.0 {
            t.body.on_ground = false;
        }
        let at = t.body.pos;
        if let Some(f) = t.brain.fight_mut() {
            f.hurt = invulnerable;
            if stagger > 0 && f.staggerable && !unstoppable {
                (f.stagger, f.staggerable, f.steady, f.act) = (stagger, false, stagger + STEADY, None);
            }
        }
        if self.hero == Some(o) {
            self.status.hp = left as u32;
        } else if let Some(t) = self.things.get_mut(o) {
            t.hp = left;
        }
        self.sim.sound(if hero { "hurt" } else { "hit" }, at, 0.9);
        self.sim.events.push(Event::Hit { who, by, damage, weapon: weapon.clone() });
        if left == 0 {
            let Some(t) = self.things.get(o) else { return };
            self.sim.events.push(Event::Death { who, by, kind: t.kind, body: t.body.clone(), weapon });
            // A hero lies down (the game raises it); anything else goes.
            if !hero {
                self.things.remove(o);
            }
        }
    }

    /// What flies: along its way in steps of a voxel, stopping at the
    /// first solid voxel or after its life; it hits those of other teams in
    /// its way (each once; on through them if it pierces), its blast where
    /// it ends.
    fn flights(&mut self) {
        let ids = self.things.ids(|t| t.off.is_none() && matches!(t.brain, Brain::Projectile(_)));
        for id in ids {
            let Some(t) = self.things.get(id) else { continue };
            let Brain::Projectile(f) = &t.brain else { continue };
            let f = f.clone();
            let w = self.rules.weapons[f.weapon].clone();
            let mut pos = t.body.pos;
            let travel = w.rules.speed * DT;
            let steps = travel.ceil().max(1.0) as i32;
            let mut ended = f.left <= 1;
            let mut hit = f.hit.clone();
            let mut struck = Vec::new();
            'fly: for _ in 0..steps {
                let next = pos + f.way * (travel / steps as f32);
                if self.sim.world.solid(next.floor().as_ivec3()) {
                    ended = true;
                    break;
                }
                pos = next;
                for o in self.things.iter() {
                    if Some(o.id) == f.by || o.id == id || hit.contains(&o.id) || !self.takes_hits(o.id) || self.hp_of(o.id) <= 0 {
                        continue;
                    }
                    let ok = &self.rules.kinds[o.kind];
                    if !crate::shooter::kinds::hurts(f.team.as_deref(), self.team_of(o.id)) || ok.immune_to("round") {
                        continue;
                    }
                    if o.body.contains(pos, ok.width * 0.5, 0.5) {
                        hit.push(o.id);
                        struck.push(o.id);
                        if !w.rules.pierce {
                            ended = true;
                            break 'fly;
                        }
                    }
                }
            }
            for o in struck {
                let from = pos - f.way * 4.0;
                self.hit(o, &w.rules, f.weapon, f.by, from);
            }
            if ended {
                if w.rules.blast > 0.0 {
                    self.blast(pos, &w.rules, f.weapon, f.by, f.team.as_deref());
                }
                self.things.remove(id);
                continue;
            }
            if let Some(t) = self.things.get_mut(id)
                && let Brain::Projectile(fl) = &mut t.brain
            {
                fl.left -= 1;
                fl.hit = hit;
                t.body.pos = pos;
            }
        }
    }

    /// A blast at `at`: everyone of another team this near hurt (its own
    /// too where friendly fire is on), less towards the edge with
    /// `falloff`; a crater dug unless it `digs` not.
    fn blast(&mut self, at: Vec3, w: &kinds::WeaponRules, weapon: usize, by: Option<Id>, team: Option<&str>) {
        if w.digs {
            self.sim.explode(at, w.blast);
        } else {
            self.sim.fireball(at, w.blast);
        }
        let near: Vec<(Id, f32)> = self
            .things
            .iter()
            .filter(|o| self.takes_hits(o.id) && self.hp_of(o.id) > 0 && !self.rules.kinds[o.kind].immune_to("blast"))
            .filter(|o| w.friendly_fire || crate::shooter::kinds::hurts(team, self.team_of(o.id)))
            .map(|o| (o.id, o.body.distance_to(at)))
            .filter(|&(_, d)| d <= w.blast)
            .collect();
        let scale = by.and_then(|b| self.things.get(b)).and_then(|t| t.brain.fight()).map_or(100, |f| f.own().damage);
        let base = if scale == 100 { w.damage } else { (w.damage as i64 * scale as i64 / 100) as i32 };
        for (o, d) in near {
            let share = if w.falloff { 1.0 - d / w.blast } else { 1.0 };
            let damage = ((base as f32 * share).round() as i32).max(1);
            self.hit_by(o, damage, w.knockback.parts(), w.stagger, Some(self.rules.weapon_names[weapon].clone()), by, at);
        }
    }

    /// The spawners: while a foe is near (and none too near), one of their
    /// kind every so often, as many as they hold, as many alive at once as
    /// they let.
    fn spawners(&mut self) {
        let ids = self.things.ids(|t| t.off.is_none() && matches!(t.brain, Brain::Spawner(_)));
        for id in ids {
            let Some(t) = self.things.get(id) else { continue };
            let KindRules::Spawner(r) = &self.rules.kinds[t.kind].rules else { continue };
            let r = r.clone();
            let team = self.rules.kinds[t.kind].team.clone();
            let pos = t.body.pos;
            let Brain::Spawner(s) = &t.brain else { continue };
            let mut s = s.clone();
            s.own.retain(|o| self.things.get(*o).is_some());
            let woke = self.nearest_foe(id, team.as_deref(), pos, r.wake, None).is_some();
            let crowded = r.not_near > 0.0 && self.nearest_foe(id, team.as_deref(), pos, r.not_near, None).is_some();
            s.awake |= woke;
            let mut sent = None;
            if s.awake && s.sent < r.count {
                s.wait = s.wait.saturating_sub(1);
                let room = r.at_once == 0 || (s.own.len() as u32) < r.at_once;
                if s.wait == 0 && room && !crowded {
                    s.wait = r.every.max(1);
                    s.sent += 1;
                    sent = self.rules.find(&r.spawns);
                }
            }
            if let Some(kind) = sent {
                let a = self.sim.rng.f32() * std::f32::consts::TAU;
                let (sn, c) = math::sin_cos(a);
                let half = self.rules.kinds[t.kind].width * 0.5 + self.rules.kinds[kind].width * 0.5 + 1.0;
                let o = self.place(kind, pos + Vec3::new(c * half, sn * half, 0.0));
                s.own.push(o);
                self.sim.sound("spawn", pos, 0.8);
            }
            if let Some(t) = self.things.get_mut(id) {
                t.brain = Brain::Spawner(s);
            }
        }
    }

    /// The pickups: lying (falling where thrown), then gliding to the
    /// nearest standing hero within their magnet.
    fn pickups(&mut self) {
        let heroes: Vec<Vec3> = self.heroes().into_iter().filter(|&(_, id)| self.standing(id)).filter_map(|(_, id)| self.things.get(id)).map(|t| t.body.centre()).collect();
        let physics = self.sim.cfg.physics.clone();
        let world = &self.sim.world;
        for t in self.things.iter_mut().filter(|t| t.off.is_none()) {
            let k = &self.rules.kinds[t.kind];
            let (KindRules::Pickup(r), Brain::Pickup { age }) = (&k.rules, &mut t.brain) else { continue };
            *age = age.saturating_add(1);
            let near = heroes.iter().copied().filter(|h| (*h - t.body.pos).length() <= r.magnet).min_by(|a, b| (*a - t.body.pos).length().total_cmp(&(*b - t.body.pos).length()));
            match near.filter(|_| r.magnet > 0.0 && *age >= r.magnet_after) {
                Some(h) => {
                    let to = h - t.body.centre();
                    let step = (r.magnet_speed * DT).min(to.length());
                    t.body.pos += to.normalize_or_zero() * step;
                    t.body.vel = Vec3::ZERO;
                }
                None => {
                    t.body.vel.x *= 0.9;
                    t.body.vel.y *= 0.9;
                    t.body.advance_in(world, &physics, k.width * 0.5, &[]);
                }
            }
        }
    }

    /// The walking things of one team pushed apart where they stand in
    /// each other, in the order they came: they never stack.
    fn apart(&mut self) {
        let bodies: Vec<(Id, Vec3, f32, Option<String>)> = self
            .things
            .iter()
            .filter(|t| t.off.is_none() && matches!(t.brain, Brain::Hero(_) | Brain::Fighter(_)))
            .map(|t| (t.id, t.body.pos, self.rules.kinds[t.kind].width * 0.5, self.team_of(t.id).map(str::to_string)))
            .collect();
        let mut push: BTreeMap<Id, Vec3> = BTreeMap::new();
        for (i, a) in bodies.iter().enumerate() {
            for b in &bodies[i + 1..] {
                if a.3 != b.3 {
                    continue;
                }
                let d = (b.1 - a.1).truncate();
                let room = a.2 + b.2;
                let len = d.length();
                if len >= room {
                    continue;
                }
                let way = if len > 0.01 { (d / len).extend(0.0) } else { Vec3::X };
                let shove = way * (room - len) * 0.25;
                *push.entry(a.0).or_default() -= shove;
                *push.entry(b.0).or_default() += shove;
            }
        }
        for (id, by) in push {
            let Some(t) = self.things.get_mut(id) else { continue };
            let to = t.body.pos + by;
            let half = self.rules.kinds[t.kind].width * 0.5;
            if !body_hits(&self.sim.world, to, half, t.body.height) {
                t.body.pos = to;
            }
        }
    }

    /// What fell out of the level: told to the game every tick it is out.
    fn fell_out(&mut self) {
        for t in self.things.iter().filter(|t| !matches!(t.brain, Brain::Script(_) | Brain::Projectile(_))) {
            if crate::sim::fell_out(&self.sim.world, &t.body, self.sim.cfg.physics.lost_below) {
                let who = if Some(t.id) == self.hero { Who::Player } else { Who::Thing(t.id) };
                self.sim.events.push(Event::FellOut { who });
            }
        }
    }

    /// The frame a thing shows: what it does by name (its pose the game
    /// set over that), idle where its kind has no such set.
    /// What a thing does as the built-in movements take it
    /// (`session::humanoid`): its body's motion, its blow, dodge, hit,
    /// stagger and whether it is down. `ticks` the game's, between two too.
    fn doing(&self, t: &crate::sim::things::Thing<Brain>, ticks: f32) -> crate::session::Doing {
        use crate::session::{Blow, Doing, Stroke};
        let k = &self.rules.kinds[t.kind];
        let full_speed = match &k.rules {
            KindRules::Hero(r) => r.speed,
            KindRules::Fighter(r) => r.speed,
            _ => 0.0,
        };
        let mut d = Doing::of_body(&t.body, full_speed, k.height, ticks);
        match self.held(t) {
            Some((_, "hand_left")) => d.armed_left = true,
            Some(_) => d.armed_right = true,
            None => {}
        }
        if t.flash > 0 {
            d.hurt = Some(1.0 - t.flash as f32 / FLASH as f32);
        }
        if let Brain::Hero(h) = &t.brain
            && h.down
        {
            d.down = true;
            return d;
        }
        let Some(f) = t.brain.fight() else { return d };
        if f.dodge > 0 {
            if let KindRules::Hero(r) = &k.rules {
                d.dodge = Some(1.0 - (f.dodge as f32 - ticks.fract()) / r.dodge_time.max(1) as f32);
            }
        } else if f.stagger > 0 {
            d.stagger = Some(f.stagger as f32);
        } else if let Some(a) = &f.act {
            let w = &self.rules.weapons[a.weapon];
            if let Some(animation) = w.animation {
                let stroke = match a.phase {
                    Phase::Windup => Stroke::Windup,
                    Phase::Strike => Stroke::Strike,
                    Phase::Recovery => Stroke::Recovery,
                };
                let length = a.length.max(1) as f32;
                let ticks_in = length - a.left as f32 + ticks.fract();
                d.blow = Some(Blow { animation, stroke, through: (ticks_in / length).clamp(0.0, 1.0), ticks_in, mirror: w.rules.mirror });
            }
        }
        d
    }

    /// The light a blade leaves as it cuts across (a weapon swung, `slash`
    /// or `sweep`, by a figure with a rig): the part of its arc already
    /// cut while it strikes, at the weapon's reach across its cone from
    /// the figure's right to its left (the other way mirrored), then the
    /// whole arc fading over the recovery's first third. Seen from above
    /// a blade alone is a few voxels: the arc says where the blow goes
    /// and how far it reaches. Only the picture.
    fn blade_arc(&self, out: &mut Drawing, t: &crate::sim::things::Thing<Brain>, ticks: f32) {
        use crate::session::Animation;
        let Some(f) = t.brain.fight() else { return };
        let Some(a) = &f.act else { return };
        let w = &self.rules.weapons[a.weapon];
        if !matches!(w.animation, Some(Animation::Slash | Animation::Sweep)) || w.rules.reach <= 0.0 {
            return;
        }
        let through = ((a.length.max(1) as f32 - a.left as f32 + ticks.fract()) / a.length.max(1) as f32).clamp(0.0, 1.0);
        let (cut, fade) = match a.phase {
            Phase::Windup => return,
            Phase::Strike => (1.0 - (1.0 - through) * (1.0 - through) * (1.0 - through), 1.0),
            Phase::Recovery => (1.0, 1.0 - through * 3.0),
        };
        if fade <= 0.0 {
            return;
        }
        let k = &self.rules.kinds[t.kind];
        let span = w.rules.cone.clamp(60.0, 300.0).to_radians();
        let ahead = math::atan2(f.way.y, f.way.x);
        let radius = k.width * 0.5 + w.rules.reach * 0.8;
        let middle = t.body.pos + Vec3::Z * k.height * 0.5;
        let steps = (span * radius).ceil().max(1.0) as usize;
        for i in 0..=((steps as f32 * cut) as usize) {
            // From its right (clockwise of ahead) round to its left.
            let along = i as f32 / steps as f32;
            let side = if w.rules.mirror { 0.5 - along } else { along - 0.5 };
            let (sin, cos) = math::sin_cos(ahead + side * span);
            // Brightest at the blade, fading back along what it has cut.
            let age = (cut - along).clamp(0.0, 1.0);
            let opacity = fade * (1.0 - age * 0.8);
            for r in [radius, radius - 1.0] {
                let at = middle + Vec3::new(cos * r, sin * r, 0.0);
                out.cube(at.floor(), [255, 250, 235, 255], 0.9, opacity);
            }
        }
    }

    /// The model a figure holds and the part that holds it: its blow's
    /// weapon's while it attacks with one that has a model, else a hero's
    /// first action's first weapon with one (the actions in their order),
    /// a fighter's first.
    fn held(&self, t: &crate::sim::things::Thing<Brain>) -> Option<(&str, &'static str)> {
        let of = |w: usize| self.rules.weapons[w].held.as_ref().map(|(file, hand)| (file.as_str(), *hand));
        let f = t.brain.fight()?;
        if let Some(held) = f.act.as_ref().and_then(|a| of(a.weapon)) {
            return Some(held);
        }
        match (&t.brain, &self.rules.kinds[t.kind].rules) {
            (Brain::Hero(h), KindRules::Hero(r)) => (0..self.rules.actions.len()).filter_map(|a| self.weapon_for(h, r, a)).find_map(of),
            (Brain::Fighter(x), KindRules::Fighter(r)) => match x.weapon {
                Some(w) => of(w),
                None => r.weapon.as_ref()?.names().iter().filter_map(|w| self.rules.weapon(w)).find_map(of),
            },
            _ => None,
        }
    }

    /// What a thing does now as its kind's frames name it (its pose over
    /// all: None then), and the ticks since it began.
    fn doing_name(&self, t: &crate::sim::things::Thing<Brain>) -> (&str, u64) {
        let tick = self.sim.tick;
        match &t.brain {
            Brain::Hero(h) if h.down => ("downed", tick),
            Brain::Pickup { age } => ("spin", *age as u64),
            b => match b.fight().and_then(|f| f.phase()) {
                Some((phase, _)) => (phase, tick),
                None if t.body.walked > 0.0 => ("walk", tick),
                None => ("idle", tick),
            },
        }
    }

    /// The set of its kind's frames for what a thing does now (its pose
    /// over all), the ticks since it began and the voxels walked; None
    /// where the kind names none.
    fn chosen(&self, t: &crate::sim::things::Thing<Brain>) -> Option<(&crate::sim::things::Frames, u64, f32)> {
        let k = &self.rules.kinds[t.kind];
        if let Some((pose, from)) = &t.pose
            && let Some(f) = k.frames.get(pose)
        {
            return Some((f, self.sim.tick - from, t.body.walked));
        }
        let (name, age) = self.doing_name(t);
        k.frames.get(name).map(|f| (f, age, t.body.walked))
    }

    fn frame(&self, t: &crate::sim::things::Thing<Brain>) -> usize {
        let k = &self.rules.kinds[t.kind];
        if let Some((pose, from)) = &t.pose
            && let Some(f) = k.frames.get(pose)
        {
            return f.at(self.sim.tick - from, t.body.walked);
        }
        let (name, age) = self.doing_name(t);
        k.frames.get(name).or_else(|| k.frames.get("idle")).map_or(0, |f| f.at(age, t.body.walked))
    }
}

/// The damage a hit takes off after `armor` percent: whole hits, at least 1.
pub fn taken(damage: i32, armor: i32) -> i32 {
    if damage <= 0 {
        return 0;
    }
    ((damage * (100 - armor) + 50) / 100).max(1)
}

/// Turns a body towards `way` at most `speed` degrees a second.
fn turn(b: &mut Body, way: Vec3, speed: f32) {
    let way = way.truncate();
    if way.length_squared() < 1e-6 {
        return;
    }
    let (now, want) = (math::atan2(b.facing.y, b.facing.x), math::atan2(way.y, way.x));
    let tau = std::f32::consts::TAU;
    let mut d = (want - now).rem_euclid(tau);
    if d > std::f32::consts::PI {
        d -= tau;
    }
    let most = speed.to_radians() * DT;
    let a = now + d.clamp(-most, most);
    let (s, c) = math::sin_cos(a);
    b.face(Vec3::new(c, s, 0.0));
}

impl Game for Rpg {
    type Snapshot = Rpg;

    fn sections(_cfg: &GameConfig) -> Vec<&'static str> {
        vec!["weapons"]
    }

    fn behaviors(_cfg: &GameConfig) -> Vec<&'static str> {
        BEHAVIORS.to_vec()
    }

    fn actions(cfg: &GameConfig) -> Vec<&'static str> {
        kinds::attack_actions(cfg)
    }

    /// Keys for the actions every game of the kind is likely to name:
    /// attack, shoot and dodge.
    fn default_keys(cfg: &GameConfig) -> Bindings {
        let has = |a: &str| kinds::attack_actions(cfg).contains(&a) || cfg.actions.iter().any(|x| x == a);
        let all: [(&str, &[&str]); 3] = [("attack", &["Z", "J"]), ("shoot", &["X", "K"]), ("dodge", &["Space", "L"])];
        let keys: Vec<(&str, &[&str])> = all.into_iter().filter(|(a, _)| has(a)).collect();
        Bindings::new(&keys)
    }

    fn default_pad(cfg: &GameConfig) -> Bindings {
        let has = |a: &str| kinds::attack_actions(cfg).contains(&a) || cfg.actions.iter().any(|x| x == a);
        let all: [(&str, &[&str]); 3] = [("attack", &["west"]), ("shoot", &["north"]), ("dodge", &["south"])];
        let keys: Vec<(&str, &[&str])> = all.into_iter().filter(|(a, _)| has(a)).collect();
        Bindings::new(&keys)
    }

    fn sounds(_cfg: &GameConfig) -> Vec<(&'static str, SoundDef)> {
        let all = crate::audio::sound::builtin(SOUND_FILES);
        SOUNDS.iter().map(|name| all.iter().find(|(n, _)| n == name).cloned().unwrap_or_else(|| panic!("the RPG kit's {name} has no file"))).collect()
    }

    fn models(cfg: &GameConfig) -> anyhow::Result<Vec<ModelSpec>> {
        let mut specs: Vec<ModelSpec> = Vec::new();
        let defs = crate::sim::things::defs(cfg, &BEHAVIORS)?;
        for file in defs.iter().filter_map(|d| d.model.clone()) {
            if !specs.iter().any(|s| s.file == file) {
                specs.push(ModelSpec { name: file.clone(), file, shaped: true });
            }
        }
        // The models the weapons are held by: only drawn.
        for table in kinds::weapon_tables(cfg)?.values() {
            if let Some(toml::Value::String(file)) = table.get("model")
                && !specs.iter().any(|s| &s.file == file)
            {
                specs.push(ModelSpec { name: file.clone(), file: file.clone(), shaped: false });
            }
        }
        Ok(specs)
    }

    fn load(setup: Setup) -> anyhow::Result<Self> {
        let rules = Rules::from_game(setup.cfg, |file| setup.models.get(file).map(|m| m.size))?;
        check_held(&rules, |file| setup.models.get(file))?;
        Ok(Self::new(setup.world, setup.cfg, rules, &setup.markers))
    }

    fn snapshot(&self) -> anyhow::Result<Rpg> {
        Ok(self.clone())
    }

    fn restore(&mut self, kept: &Rpg) {
        *self = kept.clone();
    }

    fn sim(&self) -> &Sim {
        &self.sim
    }

    fn sim_mut(&mut self) -> &mut Sim {
        &mut self.sim
    }

    fn step(&mut self, input: &Input) {
        self.run(input);
    }

    /// The core's, the things' in the order they came, the run's.
    fn state_hash(&self) -> u64 {
        let mut h = crate::hash::Stable::default();
        h.u64(self.sim.tick).u64(self.sim.rng.state()).u64(self.sim.world.changes()).u64(self.sim.freeze as u64);
        h.u64(self.things.len() as u64);
        let fight = |h: &mut crate::hash::Stable, f: &Fight| {
            // One cooldown running hashes as the one there was; more, each.
            match f.cools.as_slice() {
                [] => h.u64(0),
                [c] => h.u64(c.left as u64),
                cools => {
                    h.u64(u64::MAX - cools.len() as u64);
                    for c in cools {
                        h.u64(c.weapon as u64).u64(c.left as u64).u64(c.whole as u64);
                    }
                    &mut *h
                }
            };
            h.u64(f.stagger as u64).u64(f.staggerable as u64).u64(f.steady as u64).u64(f.hurt as u64);
            if let Some(o) = f.own.as_deref() {
                h.u64(o.damage as u64).u64(o.attack_speed as u64).u64(o.move_speed as u64).i32(o.max_hp.unwrap_or(-1));
            }
            h.u64(f.dodge as u64).u64(f.dodge_safe as u64).u64(f.dodge_cool as u64).vec3(f.dodge_way).vec3(f.way);
            h.i32(f.armor.unwrap_or(-1));
            match &f.act {
                Some(a) => {
                    h.u64(a.weapon as u64).bytes(a.phase.name().as_bytes()).u64(a.left as u64).u64(a.next as u64).u64(a.hit.len() as u64);
                    for id in &a.hit {
                        h.u64(id.raw() as u64);
                    }
                }
                None => {
                    h.u64(u64::MAX);
                }
            }
        };
        for t in self.things.iter() {
            let b = &t.body;
            h.u64(t.id.raw() as u64).u64(t.kind as u64).vec3(b.pos).vec3(b.vel).vec3(b.facing).u64(b.on_ground as u64).i32(t.hp).u64(t.flash as u64);
            match &t.brain {
                Brain::Hero(x) => {
                    fight(&mut h, &x.fight);
                    h.u64(x.held as u64).u64(x.down as u64).u64(x.pressed.len() as u64);
                    for (a, age) in &x.pressed {
                        h.u64(*a as u64).u64(*age as u64);
                    }
                    for (a, w) in &x.attacks {
                        h.bytes(a.as_bytes()).bytes(w.as_bytes());
                    }
                    // (Only once the pointer aims: earlier replays stay.)
                    if let Some((a, at)) = x.aimed {
                        h.u64(u64::MAX - 1).u64(a as u64).vec3(at);
                    }
                    match x.goal {
                        Some(Goal::Point(at)) => h.u64(u64::MAX - 2).vec3(at).u64(x.stuck as u64),
                        Some(Goal::Foe(foe)) => h.u64(u64::MAX - 3).u64(foe.raw() as u64).u64(x.stuck as u64),
                        None => &mut h,
                    };
                }
                Brain::Fighter(x) => {
                    fight(&mut h, &x.fight);
                    h.vec3(x.home).u64(x.awake as u64).u64(x.target.map_or(u64::MAX, |t| t.raw() as u64)).u64(x.wait as u64);
                    h.u64(x.weapon.map_or(u64::MAX, |w| w as u64));
                    if let Some(w) = x.wander {
                        h.vec3(w);
                    }
                }
                Brain::Spawner(s) => {
                    h.u64(s.sent as u64).u64(s.wait as u64).u64(s.awake as u64).u64(s.own.len() as u64);
                }
                Brain::Pickup { age } => {
                    h.u64(*age as u64);
                }
                Brain::Projectile(f) => {
                    h.u64(f.weapon as u64).u64(f.by.map_or(u64::MAX, |b| b.raw() as u64)).vec3(f.way).u64(f.left as u64).u64(f.hit.len() as u64);
                }
                Brain::Script(_) => {}
            }
            if let Some((pose, from)) = &t.pose {
                h.bytes(pose.as_bytes()).u64(*from);
            }
            if t.off.is_some() {
                h.u64(0x0ff);
            }
        }
        let s = &self.status;
        h.u64(s.score as u64).u64(s.hp as u64);
        for seat in &s.stock {
            for (item, n) in seat {
                h.bytes(item.as_bytes()).u64(*n as u64);
            }
        }
        h.u64(match s.outcome {
            None => 0,
            Some(Outcome::Won) => 1,
            Some(Outcome::Lost) => 2,
        });
        h.finish()
    }

    fn draw(&self, out: &mut Drawing) {
        let ticks = self.sim.tick as f32 + out.alpha();
        for t in self.things.iter() {
            let k = &self.rules.kinds[t.kind];
            if matches!(k.rules, KindRules::Script) {
                continue; // the script draws its own
            }
            let Some(model) = &k.model else { continue };
            if let (Some(f), Some(fights)) = (t.brain.fight(), &k.fights)
                && f.hurt > 0
                && fights.blink > 0
                && (f.hurt / fights.blink) % 2 == 1
            {
                continue; // blinking while nothing hurts it
            }
            let mut origin = out.body_origin(&t.body);
            if let (Brain::Pickup { age }, KindRules::Pickup(r)) = (&t.brain, &k.rules) {
                let bob = r.bob.unwrap_or(k.height * 0.2);
                if r.bob_ticks > 0 && bob > 0.0 {
                    let phase = (*age as f32 + out.alpha()) / r.bob_ticks as f32 * std::f32::consts::PI;
                    origin.z += (bob * 0.5 * (1.0 - math::cos(phase))).round();
                }
            }
            let turn = crate::session::facing(k.free_turn, &t.body) * crate::session::spinning(k.spin, ticks);
            let tint = (t.flash > 0).then_some([255, 255, 255, 255]);
            out.of_thing(Some(t.id.raw()));
            // A set of its kind's frames naming the figure's poses, in place
            // of what moves those parts otherwise.
            let laid = out.set_pose(model, self.chosen(t).map(|(f, age, walked)| (f, age as f32 + out.alpha(), walked)));
            match k.rig {
                Some(_) => {
                    let moved = crate::session::replacing(&laid, crate::session::humanoid(&self.doing(t, ticks), k.height));
                    out.model_posed(model, 0, origin, t.body.look, turn, &moved, tint);
                    // What it holds: a figure without the hand draws it not
                    // (`check_held` says so as the game loads).
                    // (Rolling, what it holds is put away: tucked into a
                    // ball it has no hand free, and a blade whirled round.)
                    let rolling = t.brain.fight().is_some_and(|f| f.dodge > 0);
                    if let Some((file, hand)) = self.held(t).filter(|_| !rolling) {
                        let _ = out.held(t.id.raw(), hand, file, 0, Default::default());
                    }
                    self.blade_arc(out, t, ticks);
                }
                None => {
                    let swung = crate::session::replacing(&laid, crate::session::swinging(&k.swing, &t.body, k.height));
                    out.model_posed(model, self.frame(t), origin, t.body.look, turn, &swung, tint);
                }
            }
        }
        out.of_thing(None);
    }

    fn focus(&self) -> Option<&Body> {
        match self.watch {
            crate::sim::Watch::Player => self.hero.or_else(|| self.seat_heroes.iter().flatten().next().copied()).and_then(|id| self.things.get(id)).map(|t| &t.body),
            crate::sim::Watch::Thing(id) => self.things.get(id).map(|t| &t.body),
            crate::sim::Watch::Still => None,
        }
    }

    fn outcome(&self) -> Option<Outcome> {
        self.status.outcome
    }

    fn scored(&self) -> bool {
        true
    }

    fn score(&self) -> u32 {
        self.status.score
    }

    fn summary(&self) -> Option<String> {
        Some(format!("score {} | hp {}", self.status.score, self.status.hp))
    }

    fn numbers(&self) -> Vec<String> {
        self.rules.numbers()
    }

    fn report(&self) -> Vec<String> {
        let mut lines = Vec::new();
        for (seat, id) in self.heroes() {
            let Some(t) = self.things.get(id) else { continue };
            let b = &t.body;
            let doing = t.brain.fight().and_then(|f| f.phase()).map_or("", |(p, _)| p);
            lines.push(format!("hero {seat} at ({:.1}, {:.1}, {:.1}) hp {} {doing}", b.pos.x, b.pos.y, b.pos.z, self.hp_of(id)));
        }
        let awake = self.things.iter().filter(|t| matches!(&t.brain, Brain::Fighter(f) if f.awake)).count();
        let fighters = self.things.iter().filter(|t| matches!(t.brain, Brain::Fighter(_))).count();
        lines.push(format!("fighters {fighters}, awake {awake}"));
        lines
    }

    /// The hero put at (x, y), dropped onto the floor below.
    fn place_player(&mut self, x: f32, y: f32) {
        let Some(id) = self.hero else { return };
        let Some(t) = self.things.get(id) else { return };
        let (kind, z) = (t.kind, t.body.pos.z);
        self.things.remove(id);
        self.hero = None;
        self.place(kind, Vec3::new(x, y, z.max(self.sim.world.column_top(x.floor() as i32, y.floor() as i32) as f32)));
        self.look_at_heroes();
    }

    /// New settings: the kinds' and weapons' numbers anew; things keep
    /// their kind by its name, a kind gone takes its things with it.
    fn apply_config(&mut self, cfg: &GameConfig) -> anyhow::Result<()> {
        let old = self.rules.clone();
        let sizes: BTreeMap<String, glam::IVec3> = old.kinds.iter().filter_map(|k| Some((k.model.clone()?, k.size))).collect();
        let rules = Rules::from_game(cfg, |file| sizes.get(file).copied())?;
        let now = |kind: usize| rules.find(&old.kinds[kind].name);
        let weapon_now = |w: usize| rules.weapon(&old.weapon_names[w]);
        self.things.retain(|t| now(t.kind).is_some());
        for t in self.things.iter_mut() {
            t.kind = now(t.kind).expect("kept by its kind");
            // An attack or a flight of a weapon gone ends.
            if let Some(f) = t.brain.fight_mut()
                && let Some(a) = &mut f.act
            {
                match weapon_now(a.weapon) {
                    Some(w) => a.weapon = w,
                    None => f.act = None,
                }
            }
            if let Brain::Fighter(fi) = &mut t.brain {
                fi.weapon = fi.weapon.and_then(weapon_now);
            }
        }
        let gone: Vec<Id> = self.things.iter().filter(|t| matches!(&t.brain, Brain::Projectile(f) if weapon_now(f.weapon).is_none())).map(|t| t.id).collect();
        for id in gone {
            self.things.remove(id);
        }
        for t in self.things.iter_mut() {
            if let Brain::Projectile(f) = &mut t.brain {
                f.weapon = weapon_now(f.weapon).expect("kept above");
            }
        }
        if self.hero.is_some_and(|id| self.things.get(id).is_none()) {
            self.hero = None;
        }
        self.rules = Arc::new(rules);
        self.sim.apply_config(cfg);
        Ok(())
    }

    /// A new level: everything placed anew from its markers.
    fn replace_world(&mut self, world: World, markers: &[Marker]) {
        self.sim.replace_world(world);
        self.ground = Arc::new(paths::Ground::new(&self.sim.world));
        self.watch = Default::default();
        self.markers = Arc::new(markers.to_vec());
        let (score, hp, stock) = (self.status.score, self.status.hp, self.status.stock.clone());
        self.start();
        (self.status.score, self.status.hp, self.status.stock) = (score, hp, stock);
    }

    /// New models: the kinds' sizes and heights follow them.
    fn reshape(&mut self, models: &Models) {
        let mut rules = (*self.rules).clone();
        for k in &mut rules.kinds {
            if let Some(m) = k.model.as_deref().and_then(|f| models.get(f)) {
                let explicit = (k.height - k.size.z as f32).abs() > 0.5;
                k.size = m.size;
                if !explicit {
                    k.height = m.size.z as f32;
                }
            }
        }
        self.rules = Arc::new(rules);
    }
}

/// Each weapon's model is a model of the game, and a figure with a rig
/// that may hold one (a hero's attacks, a fighter's weapons) has the part
/// that holds it (`hand_right`, `hand_left`).
fn check_held<'m>(rules: &Rules, model: impl Fn(&str) -> Option<&'m crate::vox::VoxModel>) -> anyhow::Result<()> {
    for (w, name) in rules.weapons.iter().zip(&rules.weapon_names) {
        if let Some((file, _)) = &w.held
            && model(file).is_none()
        {
            anyhow::bail!("c.weapons.{name}.model = \"{file}\": no model of the game called that (a .vvx file in the game's folder)");
        }
    }
    for k in &rules.kinds {
        let (Some(_), Some(file)) = (k.rig, &k.model) else { continue };
        let Some(m) = model(file) else { continue };
        let names: Vec<&str> = match &k.rules {
            KindRules::Hero(r) => r.attacks.values().flat_map(|l| l.names()).collect(),
            KindRules::Fighter(r) => r.weapon.as_ref().map(|l| l.names()).unwrap_or_default(),
            _ => Vec::new(),
        };
        for name in names {
            let Some((held, hand)) = rules.weapon(name).and_then(|w| rules.weapons[w].held.as_ref()) else { continue };
            if !m.parts.iter().any(|p| p.name == *hand) {
                anyhow::bail!("c.things.{}: its model {file} has no part {hand} to hold {held} (c.weapons.{name}.model); an empty part {hand} at the hand holds it", k.name);
            }
        }
    }
    Ok(())
}

/// What `thing.attacking`, `thing.phase` and `thing.phase_left` say.
pub fn doing(rpg: &Rpg, id: Id) -> Option<(Option<String>, &'static str, u32)> {
    let t = rpg.things.get(id)?;
    let f = t.brain.fight()?;
    let (phase, left) = f.phase()?;
    let weapon = f.act.as_ref().map(|a| rpg.rules.weapon_names[a.weapon].clone());
    Some((weapon, phase, left))
}

#[cfg(test)]
mod tests;
