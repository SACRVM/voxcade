//! Things: what acts in a game's world besides its voxels (enemies,
//! hostages, gunships, pickups, huts ...). One list, in the order they came
//! into the world; each thing has an id that stays with it, its kind (which
//! of the game's definitions it is), the parts the engine knows (a body to
//! stand and move with, health, a white flash after a hit) and its brain:
//! the game's own state for it, a type the game chooses (the shooter's
//! `Brain`). A game runs its behaviors as systems, each going through the
//! things it moves in this order, so every run goes the same.
//!
//! Plain data throughout: a copy of the list is a copy of every thing
//! (`Session::snapshot`). New things go to the end, removing one keeps the
//! order of the others, so the list stays sorted by id.

use std::collections::BTreeMap;

use anyhow::{Context, Result, bail};
use serde::Deserialize;

use super::{Body, Motion};
use crate::config::{GameConfig, resolve_like};

/// A kind of thing as the config defines it (`things.NAME`), with what it
/// is like filled in: its behavior (one of the game's; none: the game's
/// script moves it), the parts the engine knows (its model's file, the hits
/// it takes, the numbers the game's code reads, its families) and the
/// rest, for its behavior to read.
#[derive(Clone, Debug)]
pub struct Def {
    pub name: String,
    pub behavior: Option<String>,
    pub model: Option<String>,
    pub hp: Option<i32>,
    /// What the game's code reads of its things (`thing.props`), by name:
    /// fixed, never a state (`c.things.gem.props = { worth = 100 }`).
    pub props: toml::Table,
    /// Which of its props name something of the game, and what
    /// (`c.things.door.names = { to = "level" }`): checked as the game
    /// loads, `level:spawn` too.
    pub names: BTreeMap<String, Named>,
    /// The families it belongs to (`level:things("enemies")`).
    pub families: Vec<String>,
    /// What shows and sounds when one of its things goes (dies, or is
    /// taken away): a model played once, or the thing bursting into its
    /// voxels (`BURST`); a sound event.
    pub effect: Option<Effect>,
    pub sound: Option<String>,
    /// Voxels its things send flying as long as they live (`particles = {
    /// rate = 6, ... }`): a fire's sparks, a fountain's drops.
    pub particles: Option<std::sync::Arc<super::Emitter>>,
    /// Touched by what stands this close to it on the ground, not by its
    /// box (a pickup, a helipad).
    pub reach: Option<f32>,
    /// Whose side it is on (`team = "enemies"`): rounds and blows hurt
    /// those of other teams (and those of none), not their own.
    pub team: Option<String>,
    /// What does not hurt it: `round`, `melee`, `blast` (a hostage the
    /// rounds fly past).
    pub immune: Vec<String>,
    /// Drawn facing exactly its way, off the grid (`rotates = "free"`), not
    /// in quarter turns (`"quarter"`, the default): the game's choice.
    pub free_turn: bool,
    /// The way its things face as they come in (`facing = { x, y }`), in
    /// any game, kit or none (`Sim::body_facing`): a thing's own way (its
    /// level's file, `level:spawn`) beats it, and without either a thing
    /// rests facing the camera (`Sim::rest_way`). Every behavior of a kit
    /// starts so, then turns as its rules turn it.
    pub facing: Option<[f32; 2]>,
    /// How fast its model turns round its upright axis as it is drawn,
    /// degrees a second (`spin`; 0: not at all): a gem, a coin. Only the
    /// picture turns.
    pub spin: f32,
    /// Stays where it is put (`fixed = true`): no gravity, no landing on
    /// voxels, whatever the script asks of it (a sign, a switch, a thing
    /// hung in the air). Only for kinds the script moves.
    pub fixed: bool,
    /// Stops bodies in the cells its model is drawn in where it stands
    /// (`solid = true`), as a level's solid piece does (`world::Solids`):
    /// only a kind that stands, `fixed` and without a behavior.
    pub solid: bool,
    /// Its things a level's file sets down stay as left for the whole run,
    /// in any level (`persistent = true`: a chest, a lever; `lua::memory`).
    pub persistent: bool,
    /// Its model's frames for what it does and its poses, by name
    /// (`frames`), and how many a second where a set does not say (`fps`).
    pub frames: BTreeMap<String, Frames>,
    pub fps: f32,
    /// A figure of parts: the parts that swing as it walks, by name, and
    /// how far, degrees forward and back (`session::swinging`; less than
    /// 0: back first).
    pub swing: BTreeMap<String, f32>,
    /// A figure of parts moved by the engine's built-in movements (`rig =
    /// "humanoid"`: `session::humanoid`), in place of its swing.
    pub rig: Option<crate::session::Rig>,
    pub params: toml::Table,
}

/// How many frames a second a set goes where neither it nor its kind says.
pub const FPS: f32 = 10.0;

/// A set of a model's frames, played for one thing a figure does or one
/// pose: `first` to `last`, `fps` a second or a frame every `stride`
/// voxels walked (the steps match the speed), round and round or once
/// (its last frame held then: a jump, a pull).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frames {
    pub first: usize,
    pub last: usize,
    pub fps: f32,
    pub stride: Option<f32>,
    pub looped: bool,
    /// A figure of parts' named poses (`[pose.NAME]` in its file) in place
    /// of frames, `first` to `last` their places in this list; empty for
    /// frames.
    pub poses: &'static [&'static str],
}

impl Frames {
    /// Always the one frame.
    pub fn held(frame: usize) -> Self {
        Self { first: frame, last: frame, fps: FPS, stride: None, looped: true, poses: &[] }
    }

    /// The frame shown `ticks` after it began, `walked` voxels walked since.
    pub fn at(&self, ticks: u64, walked: f32) -> usize {
        let step = match self.stride {
            Some(stride) => (walked / stride) as usize,
            None => (ticks as f32 * self.fps / 60.0) as usize,
        };
        if self.looped { self.first + step % (self.last - self.first + 1) } else { self.first + step.min(self.last - self.first) }
    }

    /// A set of poses at `ticks` after it began, `walked` voxels walked
    /// since: the pose it is at, the next and how far towards it (0 to 1),
    /// so that a figure goes smoothly from one to the next; None for frames.
    pub fn pose_at(&self, ticks: f32, walked: f32) -> Option<(&'static str, &'static str, f32)> {
        let n = self.poses.len();
        if n == 0 {
            return None;
        }
        let step = match self.stride {
            Some(stride) => walked / stride,
            None => ticks * self.fps / 60.0,
        }
        .max(0.0);
        let (i, t) = (step as usize, step.fract());
        Some(if self.looped { (self.poses[i % n], self.poses[(i + 1) % n], t) } else if i + 1 >= n { (self.poses[n - 1], self.poses[n - 1], 0.0) } else { (self.poses[i], self.poses[i + 1], t) })
    }
}

/// A set of frames as `frames.NAME` writes it in full.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FramesTable {
    first: Option<usize>,
    last: Option<usize>,
    poses: Option<Vec<String>>,
    fps: Option<f32>,
    stride: Option<f32>,
    #[serde(rename = "loop", default = "round")]
    looped: bool,
}

fn round() -> bool {
    true
}

/// The sets of frames a table names (`what`: where it is written, as
/// `c.things.hero.frames`): each `{ first, last }` at `fps`, round and
/// round, or `{ first = 9, last = 11, fps = 12, stride = 6, loop = false }`.
pub fn frame_sets(what: &str, sets: toml::Table, fps: f32) -> Result<BTreeMap<String, Frames>> {
    sets.into_iter()
        .map(|(name, v)| {
            let what = format!("{what}.{name}");
            let full = "the first and the last frame ({ 2, 5 }), or { first = 2, last = 5, fps = 8, stride = 6, loop = false }; a figure of parts its poses by name (\"wave\", { \"step_a\", \"step_b\" }, { poses = { \"step_a\", \"step_b\" }, stride = 8 })";
            let names = |list: &[toml::Value]| -> Option<Vec<String>> { list.iter().map(|v| v.as_str().map(str::to_string)).collect() };
            let (first, last, own, stride, looped, poses) = match v {
                toml::Value::String(pose) => (0, 0, None, None, true, vec![pose]),
                toml::Value::Array(list) if !list.is_empty() && list.iter().all(toml::Value::is_str) => (0, list.len() - 1, None, None, true, names(&list).unwrap_or_default()),
                toml::Value::Array(pair) => match pair.as_slice() {
                    [a, b] => match (a.as_integer(), b.as_integer()) {
                        (Some(a), Some(b)) if a >= 0 && b >= 0 => (a as usize, b as usize, None, None, true, Vec::new()),
                        _ => bail!("{what}: the first and the last frame, from 0 ({{ 2, 5 }})"),
                    },
                    _ => bail!("{what}: {full}"),
                },
                toml::Value::Table(_) => {
                    let t: FramesTable = v.try_into().with_context(|| format!("{what} (first, last, poses, fps, stride, loop)"))?;
                    match (t.first, t.last, t.poses) {
                        (None, None, Some(poses)) if !poses.is_empty() => (0, poses.len() - 1, t.fps, t.stride, t.looped, poses),
                        (Some(first), Some(last), None) => (first, last, t.fps, t.stride, t.looped, Vec::new()),
                        _ => bail!("{what}: {full}"),
                    }
                }
                _ => bail!("{what}: {full}"),
            };
            if poses.iter().any(|p| p.trim().is_empty()) {
                bail!("{what}: a pose's name, not empty");
            }
            let poses = if poses.is_empty() { &[][..] } else { crate::names::intern_list(&poses.iter().map(String::as_str).collect::<Vec<_>>()) };
            let frames = Frames { first: first.min(last), last: first.max(last), fps: own.map_or(fps, |f| f.max(0.1)), stride: stride.map(|s| s.max(0.1)), looped, poses };
            Ok((name, frames))
        })
        .collect()
}

/// The frame a figure shows for what its body does: its `sets` named
/// `idle` (standing), `walk` and `jump` (in the air), each from when it
/// began. A set it leaves out is the model's own layout (`count` frames,
/// `tall` voxels): frame 0 standing, 1 in the air, 1 onwards walking, a
/// frame every half its height walked (a stride grows with the legs); one
/// frame alone shows always.
pub fn figure_frame(sets: &BTreeMap<String, Frames>, body: &Body, count: usize, tall: f32) -> usize {
    if count < 2 {
        return 0;
    }
    let (motion, ticks) = body.motion();
    let (name, own) = match motion {
        Motion::Still => ("idle", Frames::held(0)),
        Motion::Walking => ("walk", Frames { first: 1, last: count - 1, fps: FPS, stride: Some((tall * 0.5).max(1.0)), looped: true, poses: &[] }),
        Motion::Air => ("jump", Frames::held(1)),
    };
    sets.get(name).unwrap_or(&own).at(ticks as u64, body.walked).min(count - 1)
}

/// The set of `sets` for what a body does (`idle`, `walk`, `jump`, as
/// `figure_frame` chooses) and the ticks since that began; None where the
/// kind names none.
pub fn figure_set<'a>(sets: &'a BTreeMap<String, Frames>, body: &Body) -> Option<(&'a Frames, u64)> {
    let (motion, ticks) = body.motion();
    let name = match motion {
        Motion::Still => "idle",
        Motion::Walking => "walk",
        Motion::Air => "jump",
    };
    sets.get(name).map(|f| (f, ticks as u64))
}

/// A model played once where one of a kind's things goes, its frames
/// `fps` a second (`effect = "poof.vvx"`, or `{ model = "poof.vvx", fps =
/// 20 }`).
#[derive(Clone, Debug, PartialEq)]
pub struct Effect {
    pub model: String,
    pub fps: f32,
}

/// How fast an effect's frames go unless it says.
pub const EFFECT_FPS: f32 = 12.0;

/// The effect that is no model: the thing bursts into its own voxels,
/// which fall, lie a moment and are gone (`effect = "burst"`; the
/// simulation's, as a shooter's men burst).
pub const BURST: &str = "burst";

impl Effect {
    /// Whether the thing bursts into its voxels (`BURST`) rather than
    /// showing a model.
    pub fn bursts(&self) -> bool {
        self.model == BURST
    }
}

/// The keys every kind has besides `like`, `behavior`, `model` and `hp`
/// (`Def`): a behavior's own numbers are the rest.
pub const COMMON: [&str; 16] = ["props", "names", "family", "effect", "sound", "reach", "team", "immune", "rotates", "spin", "frames", "fps", "swing", "rig", "persistent", "particles"];

/// The player's team (a kind's `team` names others).
pub const PLAYER_TEAM: &str = "player";

/// What can hurt a thing, for `immune`.
pub const HARMS: [&str; 4] = ["round", "melee", "blast", "stagger"];

/// A kind's keys under the names they had before Voxcade took other
/// tools' words, and their names now.
pub const RENAMED: [(&str, &str); 2] = [("behaviour", "behavior"), ("turns", "rotates")];

/// A kit's key under the name it had before, written in a kind of its
/// behavior (`renamed`: behavior, old name, name now; the behavior through
/// `like`), is a mistake naming the new one: a spawner's `range` is
/// `wake` now, a soldier's is still his.
pub fn check_renamed(cfg: &GameConfig, def: &Def, renamed: &[(&str, &str, &str)]) -> Result<()> {
    let written = cfg.things.get(&def.name);
    if let Some((_, old, new)) = renamed.iter().find(|(b, old, _)| def.behavior.as_deref() == Some(*b) && written.is_some_and(|t| t.contains_key(*old))) {
        let name = &def.name;
        bail!("c.things.{name}.{old} is called c.things.{name}.{new} now (voxcade upgrade renames it)");
    }
    Ok(())
}

/// Behaviors that were and are no more: what to write instead.
const RETIRED: [(&str, &str); 3] = [
    ("goal", "a goal is a thing your code answers: a kind of its own (the platformer's behavior = \"prop\", stands = true; or none, touched within its reach), and on_touch: world:win(), world:go_to"),
    ("checkpoint", "a checkpoint is a thing your code answers: a kind without a behavior (or the platformer's prop), and player.state.checkpoint = b.name in on_touch or on_tick"),
    ("hazard", "spikes are a thing your code answers: a kind with a family (the platformer's behavior = \"prop\"), and in on_tick: if #player:touching(\"hazards\") > 0 then player:hurt(1) end"),
];

/// The behavior the ready-made rules stand the player as (the jump & run's
/// hero): of a level's things of such kinds the first becomes the player
/// (`levels::thing_names`).
pub const PLAYER_BEHAVIOR: &str = "hero";

/// The kinds of things a game defines, in the order of their names: a
/// thing's and a marker's `kind` is the place here. `behaviors` are the
/// game's; any other is a mistake in `conf.lua`.
pub fn defs(cfg: &GameConfig, behaviors: &[&str]) -> Result<Vec<Def>> {
    if cfg.things.contains_key(crate::grid::PIECE) {
        bail!("c.things.{0}: '{0}' is the engine's own kind, of the models and lights a level sets down; call yours otherwise", crate::grid::PIECE);
    }
    let mut defs = own_defs(cfg, behaviors)?;
    defs.push(piece());
    Ok(defs)
}

/// The kind of the pieces a level sets down (`grid::PIECE`), last among
/// the kinds so the game's keep their places: no behavior, no model of
/// its own (each piece has its own), fixed where it is put.
fn piece() -> Def {
    Def {
        name: crate::grid::PIECE.to_string(),
        behavior: None,
        model: None,
        hp: None,
        props: toml::Table::new(),
        names: BTreeMap::new(),
        families: Vec::new(),
        effect: None,
        particles: None,
        sound: None,
        reach: None,
        team: None,
        immune: Vec::new(),
        free_turn: false,
        facing: None,
        spin: 0.0,
        fixed: true,
        solid: false,
        persistent: false,
        frames: BTreeMap::new(),
        fps: FPS,
        swing: BTreeMap::new(),
        rig: None,
        params: toml::Table::new(),
    }
}

/// The default of the prop `key` a kind declares (`c.things.KIND.props`):
/// a thing's own props are those, wherever they come from (`level:spawn`,
/// a level's `[[thing]]`). The mistake names what it declares, and the
/// name nearly meant.
pub fn declared_prop<'a>(kind: &str, declared: &'a toml::Table, key: &str) -> std::result::Result<&'a toml::Value, String> {
    declared.get(key).ok_or_else(|| {
        let near = crate::audio::words::near(key, declared.keys().map(String::as_str)).map(|k| format!(": did you mean `{k}`?")).unwrap_or_default();
        let has = if declared.is_empty() { " declares none".to_string() } else { format!(": {}", declared.keys().map(String::as_str).collect::<Vec<_>>().join(", ")) };
        format!("props.{key}: a {kind} has no such prop (c.things.{kind}.props{has}){near}")
    })
}

/// A thing's own prop is of the type its default is: a number for a
/// number, a string, a boolean, a table (or list) for either.
pub fn prop_of_its_type(kind: &str, key: &str, default: &toml::Value, value: &toml::Value) -> std::result::Result<(), String> {
    let sort = |v: &toml::Value| match v {
        toml::Value::Integer(_) | toml::Value::Float(_) => "number",
        toml::Value::String(_) => "string",
        toml::Value::Boolean(_) => "boolean",
        _ => "table",
    };
    if sort(default) == sort(value) {
        return Ok(());
    }
    Err(format!("props.{key} is a {} by its kind (c.things.{kind}.props.{key} = {default}), not a {}", sort(default), sort(value)))
}

/// A thing's own prop checked against its kind's declared ones.
pub fn check_prop(kind: &str, declared: &toml::Table, key: &str, value: &toml::Value) -> std::result::Result<(), String> {
    prop_of_its_type(kind, key, declared_prop(kind, declared, key)?, value)
}

/// What a prop a kind declares names (`c.things.KIND.names`): a level of
/// the game, a place (in the level its thing's `Level` prop names, else
/// in its own), a named thing of its own level, a list of such things. ""
/// (or an empty list) names nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Named {
    Level,
    Place,
    Thing,
    Things,
}

impl Named {
    /// The words `names` takes, as `conf.lua` writes them.
    pub const WORDS: [(&str, Named); 4] = [("level", Named::Level), ("place", Named::Place), ("thing", Named::Thing), ("things", Named::Things)];

    pub fn word(self) -> &'static str {
        Self::WORDS.iter().find(|(_, n)| *n == self).expect("each has its word").0
    }
}

/// The names a kind's table (`like` filled in) gives its props, read as
/// `defs` reads them: for the level editor, which reads the kinds without
/// the game.
pub fn kind_names(kind: &str, table: &toml::Table) -> Result<BTreeMap<String, Named>> {
    let props = table.get("props").and_then(toml::Value::as_table).cloned().unwrap_or_default();
    read_names(kind, table.get("names").cloned(), &props)
}

/// A kind's `names`: each key a prop it declares, its word one of
/// `Named::WORDS`, its default of that word's type (a list for `things`,
/// else a string); a `place` beside two `level` props could lie in either.
fn read_names(kind: &str, names: Option<toml::Value>, props: &toml::Table) -> Result<BTreeMap<String, Named>> {
    let what = |key: &str| format!("c.things.{kind}.names.{key}");
    let names = match names {
        None => return Ok(BTreeMap::new()),
        Some(toml::Value::Table(t)) => t,
        Some(toml::Value::Array(a)) if a.is_empty() => return Ok(BTreeMap::new()),
        Some(_) => bail!("c.things.{kind}.names: which of its props name a level, a place or things, by the prop (names = {{ to = \"level\" }})"),
    };
    let mut out = BTreeMap::new();
    for (key, word) in names {
        let Some(default) = props.get(&key) else {
            let near = crate::audio::words::near(&key, props.keys().map(String::as_str)).map(|k| format!(": did you mean `{k}`?")).unwrap_or_default();
            let has = if props.is_empty() { " declares none".to_string() } else { format!(": {}", props.keys().map(String::as_str).collect::<Vec<_>>().join(", ")) };
            bail!("{}: a {kind} has no such prop (c.things.{kind}.props{has}){near}", what(&key));
        };
        let Some(&(_, named)) = word.as_str().and_then(|w| Named::WORDS.iter().find(|(n, _)| *n == w)) else {
            let near = word.as_str().and_then(|w| crate::audio::words::near(w, Named::WORDS.iter().map(|(n, _)| *n))).map(|w| format!(": did you mean \"{w}\"?")).unwrap_or_default();
            bail!("{}: \"level\", \"place\", \"thing\" or \"things\"{}{near}", what(&key), got(&word));
        };
        let (fits, wants) = match named {
            Named::Things => (default.is_array() || default.as_table().is_some_and(toml::Table::is_empty), "a list of names ({})"),
            _ => (default.is_str(), "a name in quotes (\"\" for none)"),
        };
        if !fits {
            bail!("{} = \"{}\": its default is {wants}, not c.things.{kind}.props.{key} = {default}", what(&key), named.word());
        }
        out.insert(key, named);
    }
    let levels: Vec<&str> = out.iter().filter(|(_, n)| **n == Named::Level).map(|(k, _)| k.as_str()).collect();
    if levels.len() > 1
        && let Some((place, _)) = out.iter().find(|(_, n)| **n == Named::Place)
    {
        bail!("{} = \"place\": a place lies in the level its thing names, and a {kind} names two ({}): which one? (one prop names the level, the place is in it)", what(place), levels.join(" and "));
    }
    Ok(out)
}

/// What a wrong value was, for a mistake: ", not \"three\"".
fn got(v: &toml::Value) -> String {
    match v {
        toml::Value::String(s) => format!(", not \"{s}\""),
        toml::Value::Table(_) => ", not a table".to_string(),
        toml::Value::Array(_) => ", not a list".to_string(),
        other => format!(", not {other}"),
    }
}

/// A way on the ground written `{ x, y }`, two numbers not both 0 (a
/// kind's `facing`).
pub fn way(v: &toml::Value) -> Option<[f32; 2]> {
    let n = |v: &toml::Value| v.as_float().or_else(|| v.as_integer().map(|i| i as f64)).filter(|n| n.is_finite());
    match v.as_array()?.as_slice() {
        [x, y] => Some([n(x)? as f32, n(y)? as f32]).filter(|&w| w != [0.0, 0.0]),
        _ => None,
    }
}

fn own_defs(cfg: &GameConfig, behaviors: &[&str]) -> Result<Vec<Def>> {
    resolve_like("things", &cfg.things)?
        .into_iter()
        .map(|(name, mut params)| {
            let what = |key: &str| format!("c.things.{name}.{key}");
            for (old, new) in RENAMED {
                if params.contains_key(old) {
                    bail!("{} is called {} now (voxcade upgrade renames it)", what(old), what(new));
                }
            }
            let behavior = params.remove("behavior").map(|b| b.as_str().map(str::to_string).with_context(|| format!("{}: the name of a behavior, in quotes{}", what("behavior"), got(&b)))).transpose()?;
            if let Some(b) = &behavior
                && !behaviors.contains(&b.as_str())
                && let Some((_, instead)) = RETIRED.iter().find(|(r, _)| r == b)
            {
                bail!("c.things.{name}.behavior = \"{b}\" is no more: {instead} (docs/game-model.md)");
            }
            if let Some(b) = &behavior
                && !behaviors.contains(&b.as_str())
            {
                if behaviors.is_empty() {
                    bail!("c.things.{name}.behavior = \"{b}\": no behaviors without a kit (c.kit)");
                }
                bail!("c.things.{name}.behavior = \"{b}\": no such behavior (behaviors: {})", behaviors.join(", "));
            }
            let model = params.remove("model").map(|m| m.as_str().map(str::to_string).with_context(|| format!("{}: a model's file name, in quotes{}", what("model"), got(&m)))).transpose()?;
            let hp = params.remove("hp").map(|h| h.as_integer().map(|h| h as i32).with_context(|| format!("{}: a whole number of hits{}", what("hp"), got(&h)))).transpose()?;
            let props = match params.remove("props") {
                None => toml::Table::new(),
                Some(toml::Value::Table(t)) => t,
                Some(_) => bail!("{}: a table of what the game's code reads (props = {{ worth = 100 }})", what("props")),
            };
            let names = read_names(&name, params.remove("names"), &props)?;
            let families = match params.remove("family") {
                None => Vec::new(),
                Some(toml::Value::String(f)) => vec![f],
                Some(toml::Value::Array(list)) => list.iter().map(|f| f.as_str().map(str::to_string)).collect::<Option<Vec<_>>>().with_context(|| format!("{}: names of families", what("family")))?,
                Some(_) => bail!("{}: a family's name or a list of them (family = {{ \"enemies\" }})", what("family")),
            };
            let text = |key: &str, params: &mut toml::Table| params.remove(key).map(|v| v.as_str().map(str::to_string).with_context(|| format!("{}: a name, in quotes{}", what(key), got(&v)))).transpose();
            let effect_is = || format!("{}: a model, {{ model = \"poof.vvx\", fps = 20 }} (its frames a second, {EFFECT_FPS} without), or \"{BURST}\" (it bursts into its voxels)", what("effect"));
            let effect = match params.remove("effect") {
                None => None,
                Some(toml::Value::String(model)) => Some(Effect { model, fps: EFFECT_FPS }),
                Some(toml::Value::Table(mut t)) => {
                    let model = t.remove("model").and_then(|m| m.as_str().map(str::to_string));
                    let fps = t.remove("fps").map(|f| f.as_float().or_else(|| f.as_integer().map(|i| i as f64)));
                    match (model, fps) {
                        (Some(model), None) if t.is_empty() => Some(Effect { model, fps: EFFECT_FPS }),
                        (Some(model), Some(Some(fps))) if t.is_empty() => Some(Effect { model, fps: (fps as f32).max(0.1) }),
                        _ => bail!(effect_is()),
                    }
                }
                Some(_) => bail!(effect_is()),
            };
            let sound = text("sound", &mut params)?;
            let particles = match params.remove("particles") {
                None => None,
                Some(toml::Value::Table(t)) => Some(std::sync::Arc::new(super::Emitter::from_toml(&t).map_err(|why| anyhow::anyhow!("{}: {why}", what("particles")))?)),
                Some(_) => bail!("{}: what its things send flying, {{ rate = 6, color = \"#ffb040\", rise = 20 }}", what("particles")),
            };
            let reach = params.remove("reach").map(|r| r.as_float().or_else(|| r.as_integer().map(|i| i as f64)).map(|r| r as f32).with_context(|| format!("{}: a length in voxels, a number", what("reach")))).transpose()?;
            let team = text("team", &mut params)?;
            let immune = match params.remove("immune") {
                None => Vec::new(),
                Some(toml::Value::Array(list)) => list.iter().map(|f| f.as_str().map(str::to_string)).collect::<Option<Vec<_>>>().with_context(|| format!("{}: what does not hurt it ({})", what("immune"), HARMS.join(", ")))?,
                Some(_) => bail!("{}: a list of what does not hurt it (immune = {{ \"round\" }}: {})", what("immune"), HARMS.join(", ")),
            };
            if let Some(harm) = immune.iter().find(|h| !HARMS.contains(&h.as_str())) {
                bail!("{}: \"{harm}\" is none of {}", what("immune"), HARMS.join(", "));
            }
            let free_turn = match text("rotates", &mut params)?.as_deref() {
                None | Some("quarter") => false,
                Some("free") => true,
                Some(other) => bail!("{}: \"{other}\" is neither \"quarter\" (on the grid, the default) nor \"free\" (facing exactly its way)", what("rotates")),
            };
            let facing = match params.remove("facing") {
                None => None,
                Some(v) => Some(way(&v).with_context(|| format!("{}: a way, {{ x, y }} (x east, y north: {{ 1, 0 }} faces east, {{ 0, -1 }} south){}", what("facing"), if v.is_array() { String::new() } else { got(&v) }))?),
            };
            let spin = match params.remove("spin") {
                None => 0.0,
                Some(v) => v.as_float().or_else(|| v.as_integer().map(|i| i as f64)).with_context(|| format!("{}: how fast it turns round, degrees a second", what("spin")))? as f32,
            };
            let fixed = match params.remove("fixed") {
                None => false,
                Some(toml::Value::Boolean(b)) => b,
                Some(_) => bail!("{}: true or false (a thing that stays where it is put)", what("fixed")),
            };
            let persistent = match params.remove("persistent") {
                None => false,
                Some(toml::Value::Boolean(b)) => b,
                Some(_) => bail!("{}: true or false (true: its things a level sets down stay as left for the whole run)", what("persistent")),
            };
            if persistent && behavior.as_deref() == Some(PLAYER_BEHAVIOR) {
                bail!("{}: the first {name} a level sets down becomes the player, who goes from level to level and has no name in a level to be kept by; the player's own data goes in player.state", what("persistent"));
            }
            if fixed && behavior.is_some() {
                bail!("{}: a kind with a behavior is moved by its ready-made rules; fixed is for kinds the script moves (no behavior)", what("fixed"));
            }
            let solid = match params.remove("solid") {
                None => false,
                Some(toml::Value::Boolean(b)) => b,
                Some(_) => bail!("{}: true or false (its model's cells stop bodies, as a solid piece's)", what("solid")),
            };
            if solid && behavior.is_some() {
                bail!("{}: only a thing that stands stops bodies, and a kind with a behavior moves by its ready-made rules: solid is for a kind with fixed = true and no behavior", what("solid"));
            }
            if solid && !fixed {
                bail!("{}: only a thing that stands stops bodies: fixed = true with it (it stays where it is put)", what("solid"));
            }
            if solid && model.is_none() {
                bail!("{}: the cells its model is drawn in stop bodies: give it a model (model = \"post.vvx\")", what("solid"));
            }
            let fps = match params.remove("fps") {
                None => FPS,
                Some(f) => f.as_float().or_else(|| f.as_integer().map(|i| i as f64)).with_context(|| format!("{}: frames a second, a number", what("fps")))?.max(0.1) as f32,
            };
            let frames = match params.remove("frames") {
                None => BTreeMap::new(),
                Some(toml::Value::Table(sets)) => frame_sets(&what("frames"), sets, fps)?,
                Some(_) => bail!("{}: its model's frames by name (frames = {{ walk = {{ 1, 4 }} }})", what("frames")),
            };
            let swing = match params.remove("swing") {
                None => BTreeMap::new(),
                Some(toml::Value::Table(parts)) => parts
                    .into_iter()
                    .map(|(part, v)| match v.as_float().or_else(|| v.as_integer().map(|i| i as f64)) {
                        Some(degrees) => Ok((part, degrees as f32)),
                        None => bail!("{}.{part}: how far it swings, degrees", what("swing")),
                    })
                    .collect::<Result<_>>()?,
                Some(_) => bail!("{}: parts by name and how far they swing (swing = {{ leg_left = 30, leg_right = -30 }})", what("swing")),
            };
            let rig = match params.remove("rig") {
                None => None,
                Some(toml::Value::String(r)) => Some(crate::session::Rig::from_name(&r).with_context(|| format!("{}: \"{r}\" is no rig (the engine's: {})", what("rig"), crate::session::Rig::NAMES.join(", ")))?),
                Some(_) => bail!("{}: the name of a rig, rig = \"humanoid\" (a figure of parts the engine moves)", what("rig")),
            };
            if rig.is_some() && model.is_none() {
                bail!("{}: a rig moves a figure of parts: give the kind a model (model = \"hero.vvx\")", what("rig"));
            }
            if behavior.is_none()
                && let Some(key) = params.keys().find(|k| !["width", "height"].contains(&k.as_str()))
            {
                let known = ["like", "behavior", "model", "hp", "fixed", "solid", "width", "height", "facing"].into_iter().chain(COMMON);
                let near = crate::audio::words::near(key, known).map(|k| format!(" (did you mean `{k}`?)")).unwrap_or_default();
                bail!("{}: not a setting of a kind without a behavior (the script's: model, hp, fixed, solid, width, height, facing and {}){near}", what(key), COMMON.join(", "));
            }
            Ok(Def { name, behavior, model, hp, props, names, families, effect, sound, particles, reach, team, immune, free_turn, facing, spin, fixed, solid, persistent, frames, fps, swing, rig, params })
        })
        .collect()
}

/// The names of the kinds of things a game defines, in order (what its
/// markers may name).
pub fn names(cfg: &GameConfig) -> Vec<&str> {
    cfg.things.keys().map(String::as_str).collect()
}

/// A thing's name in its world: never given to another thing in the same
/// run.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Id(u32);

impl Id {
    /// As a number (for scripts and saved state), and back.
    pub fn raw(self) -> u32 {
        self.0
    }

    pub fn from_raw(raw: u32) -> Self {
        Self(raw)
    }
}

/// What a game's script set a thing to do this tick: the way to walk (on
/// the ground, length 1 or 0) and how fast.
#[derive(Clone, Copy, Debug, Default)]
pub struct Walk {
    pub wish: glam::Vec3,
    pub speed: f32,
}

#[derive(Clone)]
pub struct Thing<B> {
    pub id: Id,
    /// Which of the game's kinds it is.
    pub kind: usize,
    /// Where it is and how it moves (only walkers advance it).
    pub body: Body,
    /// Hits it takes yet (0 for things that take none).
    pub hp: i32,
    /// Ticks left of the white flash after a hit.
    pub flash: u32,
    /// What it shows instead of its rules' own animation
    /// (`thing.state.pose`), and from which tick.
    pub pose: Option<(String, u64)>,
    /// Its ready-made rules switched off (`thing:enable`): physics and the
    /// script move it as one of its own, this its walk.
    pub off: Option<Walk>,
    pub brain: B,
}

#[derive(Clone)]
pub struct Things<B> {
    list: Vec<Thing<B>>,
    next: u32,
}

impl<B> Default for Things<B> {
    fn default() -> Self {
        Self { list: Vec::new(), next: 0 }
    }
}

impl<B> Things<B> {
    /// A new thing at the end of the list.
    pub fn spawn(&mut self, kind: usize, body: Body, hp: i32, brain: B) -> Id {
        let id = Id(self.next);
        self.next += 1;
        self.list.push(Thing { id, kind, body, hp, flash: 0, pose: None, off: None, brain });
        id
    }

    fn index(&self, id: Id) -> Option<usize> {
        self.list.binary_search_by_key(&id, |t| t.id).ok()
    }

    pub fn get(&self, id: Id) -> Option<&Thing<B>> {
        self.index(id).map(|i| &self.list[i])
    }

    pub fn get_mut(&mut self, id: Id) -> Option<&mut Thing<B>> {
        self.index(id).map(|i| &mut self.list[i])
    }

    /// Takes a thing out; the others keep their order.
    pub fn remove(&mut self, id: Id) -> Option<Thing<B>> {
        self.index(id).map(|i| self.list.remove(i))
    }

    pub fn retain(&mut self, keep: impl FnMut(&Thing<B>) -> bool) {
        self.list.retain(keep);
    }

    /// Empties the list; ids go on counting.
    pub fn clear(&mut self) {
        self.list.clear();
    }

    pub fn iter(&self) -> std::slice::Iter<'_, Thing<B>> {
        self.list.iter()
    }

    pub fn iter_mut(&mut self) -> std::slice::IterMut<'_, Thing<B>> {
        self.list.iter_mut()
    }

    pub fn len(&self) -> usize {
        self.list.len()
    }

    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    /// The ids of the things `pick` chooses, in order.
    pub fn ids(&self, mut pick: impl FnMut(&Thing<B>) -> bool) -> Vec<Id> {
        self.list.iter().filter(|t| pick(t)).map(|t| t.id).collect()
    }

    /// The `n`th of the things `pick` chooses, counting from 0 in order.
    pub fn nth(&self, n: usize, mut pick: impl FnMut(&Thing<B>) -> bool) -> Option<Id> {
        self.list.iter().filter(|t| pick(t)).nth(n).map(|t| t.id)
    }
}

#[cfg(test)]
mod tests {
    use glam::Vec3;

    use super::*;

    /// A kind like another has the other's keys and its own on top; a
    /// circle, an unknown one and a missing behavior are mistakes.
    #[test]
    fn kinds_build_on_one_another() {
        let defs_of = |text: &str| own_defs(&toml::from_str(text).unwrap(), &["walker", "door"]);
        let found = defs_of("[things.b]\nlike = \"a\"\nhp = 4\n[things.a]\nbehavior = \"walker\"\nmodel = \"a.vox\"\nhp = 2\nspeed = 3\n").unwrap();
        assert_eq!(found.iter().map(|d| d.name.as_str()).collect::<Vec<_>>(), ["a", "b"], "kinds go by name");
        assert_eq!((found[1].behavior.as_deref(), found[1].model.as_deref(), found[1].hp), (Some("walker"), Some("a.vox"), Some(4)));
        assert_eq!(found[1].params.get("speed").and_then(|v| v.as_integer()), Some(3));
        assert!(!found[1].params.contains_key("like"));
        assert!(defs_of("[things.a]\nlike = \"b\"\n[things.b]\nlike = \"a\"\n").unwrap_err().to_string().contains("circle"));
        assert!(defs_of("[things.a]\nlike = \"c\"\n").unwrap_err().to_string().contains("no c.things.c"));
        assert_eq!(defs_of("[things.a]\nhp = 2\n").unwrap()[0].behavior, None, "without one the game's script moves it");
        assert!(defs_of("[things.a]\nbehavior = \"flyer\"\n").unwrap_err().to_string().contains("no such behavior"));
    }

    /// Every game has the kind of the pieces a level sets down, last
    /// (the game's kinds keep their places), fixed where it is put; a
    /// game's own may not take its name.
    #[test]
    fn the_pieces_kind_comes_last() {
        let found = defs(&toml::from_str("[things.zebra]\n[things.apple]\n").unwrap(), &[]).unwrap();
        assert_eq!(found.iter().map(|d| d.name.as_str()).collect::<Vec<_>>(), ["apple", "zebra", crate::grid::PIECE]);
        assert!(found[2].fixed && found[2].behavior.is_none() && found[2].model.is_none());
        assert!(defs(&toml::from_str("[things.piece]\n").unwrap(), &[]).unwrap_err().to_string().contains("the engine's own kind"));
    }

    /// Things stay in the order they came; taking one out keeps the
    /// others' order and ids, and an id is never given twice.
    #[test]
    fn things_keep_their_order_and_their_ids() {
        let mut things = Things::default();
        let body = || Body::new(Vec3::ZERO, 1.0);
        let ids: Vec<Id> = (0..5).map(|n| things.spawn(n, body(), 1, n % 2 == 0)).collect();
        assert_eq!(things.remove(ids[1]).map(|t| t.kind), Some(1));
        assert!(things.get(ids[1]).is_none());
        assert_eq!(things.iter().map(|t| t.kind).collect::<Vec<_>>(), [0, 2, 3, 4]);
        assert_eq!(things.nth(1, |t| t.brain), Some(ids[2]));
        assert_eq!(things.nth(3, |t| t.brain), None);
        let late = things.spawn(9, body(), 1, true);
        assert!(late > ids[4], "an id came twice");
        assert_eq!(things.get(ids[3]).map(|t| t.kind), Some(3));
        assert_eq!(things.ids(|t| t.brain), [ids[0], ids[2], ids[4], late]);
        things.clear();
        assert!(things.spawn(0, body(), 1, true) > late);
    }
}
