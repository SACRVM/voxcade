//! The kinds of things and the weapons as the RPG kit's behaviors read
//! them (`Rules`): every number that makes a hero a hero, a skeleton a
//! fighter, a sword a blow. A thing's `kind` is its place in
//! `Rules::kinds`, a weapon's its place in `Rules::weapons`. The defaults
//! are the kit's (`kit.toml`), at the scale of a figure 16 voxels tall.

use std::collections::BTreeMap;

use anyhow::{Context, Result, bail};
use glam::IVec3;
use serde::Deserialize;

use crate::config::{GameConfig, resolve_like};
use crate::sim::things::{self, Frames};

#[derive(Clone, Debug)]
pub struct Rules {
    pub kinds: Vec<Kind>,
    pub weapons: Vec<Weapon>,
    pub weapon_names: Vec<String>,
    /// Every action of the game in the order its keys' bits go (the
    /// heroes' attacks, then `c.actions`), and the dodge's among them.
    pub actions: Vec<&'static str>,
    pub dodge: Option<usize>,
}

#[derive(Clone, Debug)]
pub struct Kind {
    pub name: String,
    /// Its model's file (None: drawn as nothing).
    pub model: Option<String>,
    /// Hits it takes (0: none).
    pub hp: i32,
    /// Its body: across and deep, and high.
    pub width: f32,
    pub height: f32,
    /// Its model's size (1 each way without one).
    pub size: IVec3,
    pub frames: BTreeMap<String, Frames>,
    pub fps: f32,
    pub swing: BTreeMap<String, f32>,
    /// Moved by the engine's built-in movements (`rig`).
    pub rig: Option<crate::session::Rig>,
    pub spin: f32,
    /// Touched within this on the ground, not by its box (a pickup).
    pub reach: Option<f32>,
    pub facing: Option<[f32; 2]>,
    /// Drawn facing exactly its way (`rotates = "free"`).
    pub free_turn: bool,
    /// Its side (`team`): blows and what flies hurt other teams and those
    /// of none, never their own.
    pub team: Option<String>,
    /// What does not hurt it (`round`: what flies, `melee`: a blow,
    /// `blast`), or does not stop it (`stagger`).
    pub immune: Vec<String>,
    /// How a hero or fighter takes a fight (none for the rest).
    pub fights: Option<Fights>,
    pub rules: KindRules,
}

impl Kind {
    pub fn immune_to(&self, harm: &str) -> bool {
        self.immune.iter().any(|h| h == harm)
    }
}

/// What a kind does: its behavior and the numbers it reads. How things
/// move and fight, never what a hit, a death or a pickup means: that is
/// the game's code.
#[derive(Clone, Debug)]
pub enum KindRules {
    /// No behavior: a Lua game's script moves it.
    Script,
    Hero(HeroRules),
    Fighter(FighterRules),
    Spawner(SpawnerRules),
    Pickup(PickupRules),
    /// What a weapon fires: it flies as the weapon says.
    Projectile,
}

/// The behavior's name as `c.things.NAME.behavior` writes it (none for
/// the script's kinds).
pub fn behavior_name(rules: &KindRules) -> &'static str {
    match rules {
        KindRules::Script => "",
        KindRules::Hero(_) => crate::sim::things::PLAYER_BEHAVIOR,
        KindRules::Fighter(_) => "fighter",
        KindRules::Spawner(_) => "spawner",
        KindRules::Pickup(_) => "pickup",
        KindRules::Projectile => "projectile",
    }
}

/// How a hero or a fighter takes a fight: the keys both have.
#[derive(Clone, Debug, PartialEq)]
pub struct Fights {
    /// Percent of every hit's damage taken off, 0 to 90.
    pub armor: i32,
    /// A hit's knockback is divided by it.
    pub mass: f32,
    /// Ticks after a hit nothing hurts it.
    pub invulnerable: u32,
    /// While nothing hurts it, it blinks: ticks shown, as many not.
    pub blink: u32,
    /// Degrees a second it turns to its new way.
    pub rotation_speed: f32,
}

impl Fights {
    /// Checked as `conf.lua` writes them, `here` the kind's table.
    fn checked(self, here: &str) -> Result<Self> {
        if !(0..=90).contains(&self.armor) {
            bail!("{here}.armor: percent of a hit taken off, 0 to 90, not {}", self.armor);
        }
        if self.mass <= 0.0 {
            bail!("{here}.mass: above 0 (a hit's knockback is divided by it), not {}", self.mass);
        }
        Ok(self)
    }
}

/// Who plays: walks any way, attacks by its actions, dodges.
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct HeroRules {
    pub speed: f32,
    pub accel: f32,
    /// The weapons of each action, by the action's name: a name, or a
    /// list whose first that can is taken.
    pub attacks: BTreeMap<String, OneOrMore>,
    /// Ticks a press of an attack or the dodge waits to be taken.
    pub buffer: u32,
    pub dodge_speed: f32,
    pub dodge_time: u32,
    /// Ticks of the dodge, from its start, nothing hurts it (unset: all).
    pub dodge_invulnerable: Option<u32>,
    pub dodge_cooldown: u32,
    /// The ways its direction keys walk: `"screen"` (up is up the screen)
    /// or `"level"` (each key along the level's axis clockwise of it).
    pub key_ways: KeyWays,
    /// The action that, held, walks it to the pointer (a mouse button's),
    /// in a game with one (`c.pointer`).
    pub pointer_walk: Option<String>,
    /// The attack (a key of `attacks`) it makes on a foe `pointer_walk`
    /// is held on, walking into its reach first.
    pub pointer_attack: Option<String>,
    /// Attacks made towards the pointer: the action that begins each (a
    /// mouse button's), and the attack (a key of `attacks`) it makes.
    pub pointer_aims: BTreeMap<String, String>,
    pub armor: i32,
    pub mass: f32,
    pub invulnerable: u32,
    pub blink: u32,
    pub rotation_speed: f32,
}

impl Default for HeroRules {
    fn default() -> Self {
        Self {
            speed: 60.0,
            accel: 600.0,
            attacks: BTreeMap::new(),
            buffer: 8,
            dodge_speed: 150.0,
            dodge_time: 18,
            dodge_invulnerable: None,
            dodge_cooldown: 30,
            key_ways: KeyWays::Screen,
            pointer_walk: None,
            pointer_attack: None,
            pointer_aims: BTreeMap::new(),
            armor: 0,
            mass: 1.0,
            invulnerable: 30,
            blink: 4,
            rotation_speed: 720.0,
        }
    }
}

impl HeroRules {
    fn fights(&self) -> Fights {
        Fights { armor: self.armor, mass: self.mass, invulnerable: self.invulnerable, blink: self.blink, rotation_speed: self.rotation_speed }
    }
}

/// The ways a hero's direction keys walk.
#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Default)]
#[serde(rename_all = "lowercase")]
pub enum KeyWays {
    /// Up is up the screen, whatever way the camera looks.
    #[default]
    Screen,
    /// Each key walks along the level's axis clockwise of it: with the
    /// camera across a corner (`c.camera.yaw = 45`) up walks up and to
    /// the right, along a wall, where up the screen walks into it.
    Level,
}

/// A name, or a list of names in order.
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(untagged)]
pub enum OneOrMore {
    One(String),
    More(Vec<String>),
}

impl OneOrMore {
    pub fn names(&self) -> Vec<&str> {
        match self {
            OneOrMore::One(n) => vec![n.as_str()],
            OneOrMore::More(l) => l.iter().map(String::as_str).collect(),
        }
    }
}

/// Wakes on a target in sight, finds its way to it, keeps its distance,
/// attacks within reach, gives up and goes home.
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct FighterRules {
    pub weapon: Option<OneOrMore>,
    pub speed: f32,
    pub accel: f32,
    pub idle_speed: f32,
    pub wander: f32,
    pub sight: f32,
    pub lose_sight: f32,
    pub distance: f32,
    /// It attacks only this near (unset: its blow's reach, else 90).
    pub range: Option<f32>,
    pub ledges: bool,
    pub armor: i32,
    pub mass: f32,
    pub invulnerable: u32,
    pub blink: u32,
    pub rotation_speed: f32,
}

impl Default for FighterRules {
    fn default() -> Self {
        Self {
            weapon: None,
            speed: 40.0,
            accel: 400.0,
            idle_speed: 0.0,
            wander: 24.0,
            sight: 80.0,
            lose_sight: 160.0,
            distance: 0.0,
            range: None,
            ledges: false,
            armor: 0,
            mass: 1.0,
            invulnerable: 0,
            blink: 4,
            rotation_speed: 720.0,
        }
    }
}

impl FighterRules {
    fn fights(&self) -> Fights {
        Fights { armor: self.armor, mass: self.mass, invulnerable: self.invulnerable, blink: self.blink, rotation_speed: self.rotation_speed }
    }
}

/// Sends things of a kind while a target is near.
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct SpawnerRules {
    pub spawns: String,
    pub count: u32,
    pub first: u32,
    pub every: u32,
    pub wake: f32,
    pub not_near: f32,
    pub at_once: u32,
}

impl Default for SpawnerRules {
    fn default() -> Self {
        Self { spawns: String::new(), count: 4, first: 60, every: 240, wake: 120.0, not_near: 0.0, at_once: 0 }
    }
}

/// Lies there and bobs; glides to the nearest standing player near.
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct PickupRules {
    pub frame: usize,
    pub bob: Option<f32>,
    pub bob_ticks: u32,
    pub magnet: f32,
    pub magnet_speed: f32,
    pub magnet_after: u32,
}

impl Default for PickupRules {
    fn default() -> Self {
        Self { frame: 0, bob: None, bob_ticks: 30, magnet: 24.0, magnet_speed: 120.0, magnet_after: 20 }
    }
}

/// How hard a hit throws: back, and up (a number: back only).
#[derive(Deserialize, Clone, Copy, Debug, PartialEq)]
#[serde(untagged)]
pub enum Knock {
    Back(f32),
    BackUp([f32; 2]),
}

impl Knock {
    pub fn parts(self) -> [f32; 2] {
        match self {
            Knock::Back(b) => [b, 0.0],
            Knock::BackUp(p) => p,
        }
    }
}

/// A weapon: a blow (`reach`) or what it fires (`projectile`). Each
/// field's words are what `voxcade api` shows for the key.
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct WeaponRules {
    /// What the HUD calls it.
    pub label: String,
    /// The hits it takes off what it hits, before armor.
    pub damage: i32,
    /// Ticks after its strike before the attacker attacks again.
    pub cooldown: u32,
    /// A random number of ticks below this is added to the cooldown.
    pub jitter: u32,
    /// A blow: it reaches this far along the ground.
    pub reach: f32,
    /// A blow reaches those within this many degrees of the attacker's way.
    pub cone: f32,
    /// What it fires: how fast, voxels a second, and how long, seconds.
    pub speed: f32,
    pub life: f32,
    /// How many of its item the inventory holds: a player's weapon spends the item of its own name (0: never runs out).
    pub ammo: u32,
    /// Held, it attacks again (along its chain).
    pub auto: bool,
    pub sound: String,
    /// Where what it fires ends, everyone this near is hurt, and a crater dug unless `digs = false`.
    pub blast: f32,
    pub falloff: bool,
    pub friendly_fire: bool,
    pub digs: bool,
    pub windup: u32,
    pub strike: u32,
    pub recovery: u32,
    pub knockback: Knock,
    pub stagger: u32,
    pub combo: String,
    pub projectile: String,
    pub pierce: bool,
    pub aim_assist: f32,
    pub lunge: f32,
    /// How a figure with a rig moves to it: slash, thrust, overhead, sweep, slam, bow, throw or cast.
    pub animation: String,
    /// The blow comes the other way (the second of a chain coming back).
    pub mirror: bool,
    /// The model a figure with a rig holds while it attacks with it (a file of the game).
    pub model: String,
    /// The hand that holds its model: "right" or "left".
    pub hand: String,
}

impl Default for WeaponRules {
    fn default() -> Self {
        Self {
            label: String::new(),
            damage: 1,
            cooldown: 0,
            jitter: 0,
            reach: 0.0,
            cone: 90.0,
            speed: 120.0,
            life: 1.0,
            ammo: 0,
            auto: true,
            sound: String::new(),
            blast: 0.0,
            falloff: false,
            friendly_fire: true,
            digs: true,
            windup: 0,
            strike: 4,
            recovery: 8,
            knockback: Knock::BackUp([80.0, 0.0]),
            stagger: 12,
            combo: String::new(),
            projectile: String::new(),
            pierce: false,
            aim_assist: 0.0,
            lunge: 0.0,
            animation: String::new(),
            mirror: false,
            model: String::new(),
            hand: "right".to_string(),
        }
    }
}

/// A weapon as the rules use it: its numbers, what it chains to, what it
/// fires (a kind).
#[derive(Clone, Debug)]
pub struct Weapon {
    pub rules: WeaponRules,
    /// How a figure with a rig moves to it (`animation`).
    pub animation: Option<crate::session::Animation>,
    /// The model held, and the part that holds it (`hand_right`,
    /// `hand_left`).
    pub held: Option<(String, &'static str)>,
    pub combo: Option<usize>,
    pub projectile: Option<usize>,
}

/// How tall the figures were that a behavior's defaults were tuned on: a
/// kind of another height that leaves a length or speed unset gets it
/// scaled to its own height.
pub const TUNED_ON: [(&str, f32); 2] = [("hero", 16.0), ("fighter", 16.0)];

fn scale(own: &toml::Table, f: f32, keys: &mut [(&str, &mut f32)]) {
    for (key, value) in keys.iter_mut() {
        if !own.contains_key(*key) {
            **value *= f;
        }
    }
}

/// The keys every kind of the kit may have besides its behavior's (and
/// the engine's, `things::COMMON`).
#[derive(Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
struct Common {
    width: Option<f32>,
    height: Option<f32>,
}

const COMMON: [&str; 2] = ["width", "height"];

/// The kit (`kit.toml`): weapons and kinds of things to copy into a game.
pub const KIT: &str = include_str!("kit.toml");

/// The sounds a weapon may name: the kit's and the game's own files.
fn known_sound(cfg: &GameConfig, s: &str) -> bool {
    super::SOUNDS.contains(&s) || cfg.sounds.contains_key(s)
}

/// The weapons a game writes (`c.weapons`), by name, `like` resolved.
pub(super) fn weapon_tables(cfg: &GameConfig) -> Result<BTreeMap<String, toml::Table>> {
    let mut tables: BTreeMap<String, toml::Table> = BTreeMap::new();
    if let Some(section) = cfg.game.get("weapons") {
        let toml::Value::Table(section) = section else { bail!("c.weapons is a table") };
        for (name, value) in section {
            match value {
                toml::Value::Table(t) => {
                    tables.insert(name.clone(), t.clone());
                }
                _ => bail!("c.weapons.{name}: a weapon is a table of its own, c.weapons.{name} = {{ ... }}"),
            }
        }
    }
    // A mistake shows in the table that makes it, not in one like it.
    for (name, table) in &tables {
        let mut own = table.clone();
        own.remove("like");
        toml::Value::Table(own).try_into::<WeaponRules>().with_context(|| format!("c.weapons.{name}"))?;
        if let Some(toml::Value::String(sound)) = table.get("sound")
            && !known_sound(cfg, sound)
        {
            bail!("c.weapons.{name}.sound = \"{sound}\": no sound called that (a sound is a file, sounds/{sound}.toml; the kit's: {})", super::SOUNDS.join(", "));
        }
    }
    resolve_like("weapons", &tables)
}

/// The actions every hero attacks by, in their kinds' order and each
/// kind's by name: the kit's actions (`Game::actions`).
pub fn attack_actions(cfg: &GameConfig) -> Vec<&'static str> {
    let mut actions = Vec::new();
    let Ok(defs) = things::defs(cfg, &super::BEHAVIORS) else { return actions };
    for def in defs.iter().filter(|d| d.behavior.as_deref() == Some(crate::sim::things::PLAYER_BEHAVIOR)) {
        if let Some(toml::Value::Table(attacks)) = def.params.get("attacks") {
            for action in attacks.keys() {
                let a = crate::names::intern(action);
                if !actions.contains(&a) {
                    actions.push(a);
                }
            }
        }
    }
    actions
}

impl Rules {
    /// The kinds and weapons from the config; `size` gives a model's size
    /// (None: no such model).
    pub fn from_game(cfg: &GameConfig, size: impl Fn(&str) -> Option<IVec3>) -> Result<Self> {
        if let Some(other) = cfg.game.keys().find(|k| *k != "weapons") {
            bail!("conf.lua: no section c.{other} (the RPG kit reads c.weapons; kinds of things are c.things.NAME)");
        }
        let tables = weapon_tables(cfg)?;
        let weapon_names: Vec<String> = tables.keys().cloned().collect();
        let defs = things::defs(cfg, &super::BEHAVIORS)?;
        let weapon_of = |name: &str, what: &str| -> Result<usize> {
            weapon_names.iter().position(|n| n == name).with_context(|| {
                let have = if weapon_names.is_empty() { "none yet: c.weapons.NAME = { ... }, src/rpg/kit.toml has the kit's to copy".to_string() } else { weapon_names.join(", ") };
                format!("{what} = \"{name}\": there is no c.weapons.{name} ({have})")
            })
        };
        let kind_of = |name: &str, what: &str| -> Result<usize> { defs.iter().position(|d| d.name == name).with_context(|| format!("{what} = \"{name}\": there is no c.things.{name}")) };
        let mut weapons = Vec::new();
        for (name, table) in &tables {
            let rules: WeaponRules = toml::Value::Table(table.clone()).try_into().with_context(|| format!("c.weapons.{name}"))?;
            let what = |key: &str| format!("c.weapons.{name}.{key}");
            if rules.reach <= 0.0 && rules.projectile.is_empty() {
                bail!("c.weapons.{name}: a blow (reach = 8) or what it fires (projectile = \"arrow\", a kind of c.things)");
            }
            if rules.blast > 0.0 && rules.projectile.is_empty() {
                bail!("{}: a blast comes where what it fires ends (projectile = \"fireball\"); a blow all round is cone = 360", what("blast"));
            }
            if !(0.0..=360.0).contains(&rules.cone) {
                bail!("{}: degrees, 0 to 360, not {}", what("cone"), rules.cone);
            }
            if rules.strike == 0 {
                bail!("{}: at least 1 tick", what("strike"));
            }
            let combo = (!rules.combo.is_empty()).then(|| weapon_of(&rules.combo, &what("combo"))).transpose()?;
            let projectile = match rules.projectile.as_str() {
                "" => None,
                p => {
                    let k = kind_of(p, &what("projectile"))?;
                    if defs[k].behavior.as_deref() != Some("projectile") {
                        bail!("{} = \"{p}\": c.things.{p} flies by the behavior \"projectile\" (behavior = \"projectile\")", what("projectile"));
                    }
                    Some(k)
                }
            };
            let animation = match rules.animation.as_str() {
                "" => None,
                a => Some(crate::session::Animation::from_name(a).with_context(|| format!("{} = \"{a}\": no such animation (the engine's: {})", what("animation"), crate::session::Animation::NAMES.join(", ")))?),
            };
            let hand = match rules.hand.as_str() {
                "right" => "hand_right",
                "left" => "hand_left",
                h => bail!("{} = \"{h}\": \"right\" or \"left\"", what("hand")),
            };
            let held = match rules.model.as_str() {
                "" => None,
                m => Some((m.to_string(), hand)),
            };
            weapons.push(Weapon { rules, animation, held, combo, projectile });
        }
        let mut actions = attack_actions(cfg);
        for a in &cfg.actions {
            let a = crate::names::intern(a);
            if !actions.contains(&a) {
                actions.push(a);
            }
        }
        let kinds = defs
            .iter()
            .map(|def| -> Result<Kind> {
                let name = &def.name;
                let here = format!("c.things.{name}");
                let mut own = def.params.clone();
                let mut take = |keys: &[&str]| {
                    let mut t = toml::Table::new();
                    for key in keys {
                        if let Some(v) = own.remove(*key) {
                            t.insert(key.to_string(), v);
                        }
                    }
                    t
                };
                let common: Common = toml::Value::Table(take(&COMMON)).try_into().with_context(|| here.clone())?;
                let size = match &def.model {
                    Some(file) => size(file).with_context(|| format!("{here}.model = \"{file}\": no such model"))?,
                    None => IVec3::ONE,
                };
                let tall = common.height.or(def.model.as_ref().map(|_| size.z as f32));
                let f = |behavior: &str| match (tall, TUNED_ON.iter().find(|(b, _)| *b == behavior)) {
                    (Some(h), Some((_, on))) => h.max(1.0) / on,
                    _ => 1.0,
                };
                let (rules, fought) = match def.behavior.as_deref() {
                    None => {
                        if let Some(key) = own.keys().next() {
                            bail!("{here}.{key}: a kind without a behavior (the script's) takes the engine's keys alone");
                        }
                        (KindRules::Script, None)
                    }
                    Some(crate::sim::things::PLAYER_BEHAVIOR) => {
                        let unset = own.clone();
                        let mut r: HeroRules = toml::Value::Table(own.clone()).try_into().with_context(|| here.clone())?;
                        let fought = r.fights().checked(&here)?;
                        scale(&unset, f("hero"), &mut [("speed", &mut r.speed), ("accel", &mut r.accel), ("dodge_speed", &mut r.dodge_speed)]);
                        for (action, list) in &r.attacks {
                            if list.names().is_empty() {
                                bail!("{here}.attacks.{action}: the weapons it attacks with, in order (the first that can)");
                            }
                            for w in list.names() {
                                weapon_of(w, &format!("{here}.attacks.{action}"))?;
                            }
                            if action == "dodge" {
                                bail!("{here}.attacks.dodge: dodge is the action that dodges, no attack's");
                            }
                        }
                        if r.dodge_invulnerable.is_some_and(|d| d > r.dodge_time) {
                            bail!("{here}.dodge_invulnerable: ticks of the dodge, at most its dodge_time ({})", r.dodge_time);
                        }
                        // The pointer's keys name actions of the game and attacks of the hero.
                        let an_action = |name: &str, key: &str| -> Result<()> {
                            if !cfg.actions.iter().any(|a| a == name) {
                                bail!("{here}.{key}: \"{name}\" is no action of the game (c.actions: {}); bind a mouse button to one, c.keys.{name} = {{ \"mouse_left\" }}", cfg.actions.join(", "));
                            }
                            Ok(())
                        };
                        let an_attack = |name: &str, key: &str| -> Result<()> {
                            if !r.attacks.contains_key(name) {
                                bail!("{here}.{key}: \"{name}\" is no attack of {here}.attacks ({})", r.attacks.keys().cloned().collect::<Vec<_>>().join(", "));
                            }
                            Ok(())
                        };
                        if let Some(a) = &r.pointer_walk {
                            an_action(a, "pointer_walk")?;
                        }
                        if let Some(a) = &r.pointer_attack {
                            an_attack(a, "pointer_attack")?;
                            if r.pointer_walk.is_none() {
                                bail!("{here}.pointer_attack: the attack made on a foe pointer_walk is held on; set pointer_walk too");
                            }
                        }
                        for (action, attack) in &r.pointer_aims {
                            an_action(action, &format!("pointer_aims.{action}"))?;
                            an_attack(attack, &format!("pointer_aims.{action}"))?;
                        }
                        if (r.pointer_walk.is_some() || !r.pointer_aims.is_empty()) && cfg.pointer.is_none() {
                            bail!("{here}: pointer_walk and pointer_aims need a pointer in the game: c.pointer = \"system\"");
                        }
                        (KindRules::Hero(r), Some(fought))
                    }
                    Some("fighter") => {
                        let unset = own.clone();
                        let mut r: FighterRules = toml::Value::Table(own.clone()).try_into().with_context(|| here.clone())?;
                        let fought = r.fights().checked(&here)?;
                        let mut range = r.range.unwrap_or(0.0);
                        scale(&unset, f("fighter"), &mut [
                            ("speed", &mut r.speed), ("accel", &mut r.accel), ("idle_speed", &mut r.idle_speed), ("wander", &mut r.wander),
                            ("sight", &mut r.sight), ("lose_sight", &mut r.lose_sight), ("distance", &mut r.distance),
                        ]);
                        if r.range.is_some() {
                            scale(&unset, f("fighter"), &mut [("range", &mut range)]);
                            r.range = Some(range);
                        }
                        for w in r.weapon.as_ref().map(|w| w.names()).unwrap_or_default() {
                            weapon_of(w, &format!("{here}.weapon"))?;
                        }
                        (KindRules::Fighter(r), Some(fought))
                    }
                    Some("spawner") => {
                        let r: SpawnerRules = toml::Value::Table(own.clone()).try_into().with_context(|| here.clone())?;
                        if r.spawns.is_empty() {
                            bail!("{here}.spawns: the kind it sends, a name of c.things");
                        }
                        kind_of(&r.spawns, &format!("{here}.spawns"))?;
                        (KindRules::Spawner(r), None)
                    }
                    Some("pickup") => (KindRules::Pickup(toml::Value::Table(own.clone()).try_into().with_context(|| here.clone())?), None),
                    Some("projectile") => {
                        if let Some(key) = own.keys().next() {
                            bail!("{here}.{key}: what flies takes its numbers from the weapon that fires it (c.weapons: speed, life, damage)");
                        }
                        (KindRules::Projectile, None)
                    }
                    Some(other) => bail!("{here}.behavior = \"{other}\": no such behavior"),
                };
                Ok(Kind {
                    name: name.clone(),
                    model: def.model.clone(),
                    hp: def.hp.unwrap_or(0),
                    width: common.width.unwrap_or(cfg.physics.body_width).max(1.0),
                    height: common.height.unwrap_or(size.z as f32).max(1.0),
                    size,
                    frames: def.frames.clone(),
                    fps: def.fps,
                    swing: def.swing.clone(),
                    rig: def.rig,
                    spin: def.spin,
                    reach: def.reach,
                    facing: def.facing,
                    free_turn: def.free_turn,
                    team: def.team.clone(),
                    immune: def.immune.clone(),
                    fights: fought,
                    rules,
                })
            })
            .collect::<Result<Vec<_>>>()?;
        let dodge = actions.iter().position(|a| *a == "dodge");
        Ok(Self { kinds, weapons, weapon_names, actions, dodge })
    }

    pub fn find(&self, name: &str) -> Option<usize> {
        self.kinds.iter().position(|k| k.name == name)
    }

    pub fn weapon(&self, name: &str) -> Option<usize> {
        self.weapon_names.iter().position(|n| n == name)
    }

    /// The bit of an action in the keys (`Input::held`).
    pub fn action(&self, name: &str) -> Option<usize> {
        self.actions.iter().position(|a| *a == name)
    }

    /// Every kind and weapon with the numbers in effect, a line each as
    /// `conf.lua` would write it (`voxcade kinds`): nothing hidden.
    pub fn numbers(&self) -> Vec<String> {
        use crate::config::{conf_line, lua_list};
        let text = |s: &str| format!("{s:?}");
        let names = |l: &OneOrMore| match l {
            OneOrMore::One(n) => text(n),
            OneOrMore::More(l) => format!("{{ {} }}", l.iter().map(|n| text(n)).collect::<Vec<_>>().join(", ")),
        };
        let mut lines: Vec<String> = self
            .weapon_names
            .iter()
            .zip(&self.weapons)
            .map(|(name, w)| {
                let r = &w.rules;
                let mut keys = vec![("label", text(&r.label)), ("damage", r.damage.to_string()), ("cooldown", r.cooldown.to_string()), ("jitter", r.jitter.to_string())];
                if r.projectile.is_empty() {
                    keys.extend([("reach", r.reach.to_string()), ("cone", r.cone.to_string())]);
                } else {
                    keys.extend([("projectile", text(&r.projectile)), ("speed", r.speed.to_string()), ("life", r.life.to_string()), ("pierce", r.pierce.to_string()), ("blast", r.blast.to_string())]);
                }
                keys.extend([
                    ("windup", r.windup.to_string()), ("strike", r.strike.to_string()), ("recovery", r.recovery.to_string()),
                    ("knockback", lua_list(&r.knockback.parts())), ("stagger", r.stagger.to_string()), ("aim_assist", r.aim_assist.to_string()),
                    ("lunge", r.lunge.to_string()), ("ammo", r.ammo.to_string()), ("auto", r.auto.to_string()),
                ]);
                if !r.combo.is_empty() {
                    keys.push(("combo", text(&r.combo)));
                }
                if !r.sound.is_empty() {
                    keys.push(("sound", text(&r.sound)));
                }
                conf_line("weapons", name, &keys)
            })
            .collect();
        lines.extend(self.kinds.iter().filter(|k| k.name != crate::grid::PIECE).map(|k| {
            let behavior = behavior_name(&k.rules);
            let mut keys = vec![("behavior", if behavior.is_empty() { "nil".into() } else { text(behavior) })];
            if let Some(m) = &k.model {
                keys.push(("model", text(m)));
            }
            keys.extend([("hp", k.hp.to_string()), ("width", k.width.to_string()), ("height", k.height.to_string())]);
            if let Some(f) = &k.fights {
                keys.extend([("armor", f.armor.to_string()), ("mass", f.mass.to_string()), ("invulnerable", f.invulnerable.to_string()), ("blink", f.blink.to_string()), ("rotation_speed", f.rotation_speed.to_string())]);
            }
            match &k.rules {
                KindRules::Script | KindRules::Projectile => {}
                KindRules::Hero(r) => {
                    keys.extend([("speed", r.speed.to_string()), ("accel", r.accel.to_string())]);
                    if !r.attacks.is_empty() {
                        keys.push(("attacks", format!("{{ {} }}", r.attacks.iter().map(|(a, l)| format!("{a} = {}", names(l))).collect::<Vec<_>>().join(", "))));
                    }
                    keys.extend([
                        ("buffer", r.buffer.to_string()), ("dodge_speed", r.dodge_speed.to_string()), ("dodge_time", r.dodge_time.to_string()),
                        ("dodge_invulnerable", r.dodge_invulnerable.unwrap_or(r.dodge_time).to_string()), ("dodge_cooldown", r.dodge_cooldown.to_string()),
                    ]);
                    if r.key_ways == KeyWays::Level {
                        keys.push(("key_ways", "\"level\"".to_string()));
                    }
                    if let Some(a) = &r.pointer_walk {
                        keys.push(("pointer_walk", format!("\"{a}\"")));
                    }
                    if let Some(a) = &r.pointer_attack {
                        keys.push(("pointer_attack", format!("\"{a}\"")));
                    }
                    if !r.pointer_aims.is_empty() {
                        keys.push(("pointer_aims", format!("{{ {} }}", r.pointer_aims.iter().map(|(a, b)| format!("{a} = \"{b}\"")).collect::<Vec<_>>().join(", "))));
                    }
                }
                KindRules::Fighter(r) => {
                    if let Some(w) = &r.weapon {
                        keys.push(("weapon", names(w)));
                    }
                    keys.extend([
                        ("speed", r.speed.to_string()), ("accel", r.accel.to_string()), ("idle_speed", r.idle_speed.to_string()), ("wander", r.wander.to_string()),
                        ("sight", r.sight.to_string()), ("lose_sight", r.lose_sight.to_string()), ("distance", r.distance.to_string()), ("ledges", r.ledges.to_string()),
                    ]);
                    if let Some(range) = r.range {
                        keys.push(("range", range.to_string()));
                    }
                }
                KindRules::Spawner(r) => keys.extend([
                    ("spawns", text(&r.spawns)), ("count", r.count.to_string()), ("first", r.first.to_string()), ("every", r.every.to_string()),
                    ("wake", r.wake.to_string()), ("not_near", r.not_near.to_string()), ("at_once", r.at_once.to_string()),
                ]),
                KindRules::Pickup(r) => keys.extend([
                    ("frame", r.frame.to_string()), ("bob_ticks", r.bob_ticks.to_string()), ("magnet", r.magnet.to_string()),
                    ("magnet_speed", r.magnet_speed.to_string()), ("magnet_after", r.magnet_after.to_string()),
                ]),
            }
            conf_line("things", &k.name, &keys)
        }));
        lines
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The kit's weapons and kinds, as a game's.
    pub(crate) fn kit() -> GameConfig {
        let table: toml::Table = toml::from_str(KIT).unwrap();
        let mut cfg = GameConfig::default();
        for (name, t) in table["things"].as_table().unwrap() {
            cfg.things.insert(name.clone(), t.as_table().unwrap().clone());
        }
        cfg.game.insert("weapons".into(), table["weapons"].clone());
        cfg.kit = Some("rpg".into());
        cfg
    }

    /// A kind that names only its behavior is the kit's of that behavior:
    /// the numbers in `kit.toml` are the behaviors' defaults.
    #[test]
    fn the_kits_kinds_are_the_behaviors_defaults() {
        let mut cfg = kit();
        for b in super::super::BEHAVIORS {
            let extra = if b == "spawner" { "\nspawns = \"fighter\"" } else { "" };
            cfg.things.insert(format!("bare_{b}"), toml::from_str(&format!("behavior = \"{b}\"{extra}")).unwrap());
        }
        let r = Rules::from_game(&cfg, |_| None).unwrap();
        // The library's kind of each behavior.
        fn library(b: &str) -> &str {
            match b {
            "spawner" => "grave",
            "pickup" => "coin",
            "projectile" => "arrow",
            other => other,
            }
        }
        for b in super::super::BEHAVIORS {
            let (bare, kit) = (&r.kinds[r.find(&format!("bare_{b}")).unwrap()], &r.kinds[r.find(library(b)).unwrap()]);
            let strip = |k: &Kind| match &k.rules {
                // (What a spawner sends and a hero's weapons are the game's.)
                KindRules::Spawner(s) => format!("{:?}", SpawnerRules { spawns: String::new(), ..s.clone() }),
                KindRules::Hero(h) => format!("{:?}", HeroRules { attacks: BTreeMap::new(), ..h.clone() }),
                KindRules::Fighter(f) => format!("{:?}", FighterRules { weapon: None, ..f.clone() }),
                other => format!("{other:?}"),
            };
            assert_eq!(strip(bare), strip(kit), "a bare {b} is not the kit's");
            assert_eq!(bare.fights, kit.fights, "a bare {b} fights as the kit's");
        }
    }

    /// A figure of another height gets the lengths and speeds it leaves
    /// unset scaled; counts and times stay.
    #[test]
    fn unset_lengths_and_speeds_follow_the_height() {
        let mut cfg = kit();
        cfg.things.insert("rat".into(), toml::from_str("behavior = \"fighter\"\nheight = 8\nsight = 70").unwrap());
        let r = Rules::from_game(&cfg, |_| None).unwrap();
        let KindRules::Fighter(rat) = &r.kinds[r.find("rat").unwrap()].rules else { unreachable!() };
        assert_eq!((rat.speed, rat.sight, rat.lose_sight), (20.0, 70.0, 80.0));
    }

    /// Mistakes name the table that makes them.
    #[test]
    fn mistakes_in_kinds_and_weapons_are_named() {
        for (table, value, says) in [
            ("things", "behavior = \"fighter\"\nweapon = \"spoon\"", "c.things.x.weapon = \"spoon\": there is no c.weapons.spoon"),
            ("things", "behavior = \"fighter\"\narmor = 95", "c.things.x.armor: percent of a hit taken off, 0 to 90"),
            ("things", "behavior = \"hero\"\nturn = 5", "c.things.x"),
            ("weapons", "damage = 2", "c.weapons.x: a blow (reach = 8) or what it fires"),
            ("weapons", "reach = 8\nburst = 3", "c.weapons.x"),
            ("weapons", "projectile = \"fighter\"", "c.things.fighter flies by the behavior \"projectile\""),
            ("weapons", "reach = 8\ncombo = \"nothing\"", "c.weapons.x.combo = \"nothing\""),
        ] {
            let mut cfg = kit();
            match table {
                "things" => {
                    cfg.things.insert("x".into(), toml::from_str(value).unwrap());
                }
                _ => {
                    let w = cfg.game.get_mut("weapons").unwrap().as_table_mut().unwrap();
                    w.insert("x".into(), toml::Value::Table(toml::from_str(value).unwrap()));
                }
            }
            let e = format!("{:#}", Rules::from_game(&cfg, |_| None).unwrap_err());
            assert!(e.contains(says), "{value}: {e}");
        }
    }
}
