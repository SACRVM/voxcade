//! Replays: a run of a game, written down as the keys held at every tick
//! from a freshly loaded game. The simulation is deterministic, so that is
//! the whole run, a few kilobytes a minute. A replay also carries the
//! fingerprint of the game's data (`Session::fingerprint`) and the
//! simulation's state every second (`Game::state_hash`): one recorded for
//! other data is not played, and one that plays out differently (the
//! engine or game changed since) is caught at the second it runs apart.
//! The state at its end is written down too (`final_state`), so the last
//! fraction of a second is checked as well, and the fingerprint's parts by
//! name (`fingerprint_parts`), so a replay recorded on other data says
//! which files differ. A replay from before either was kept still plays:
//! `check` says how many of its last ticks went unchecked.
//!
//! The input is written in `shot`'s script format, `keys:ticks;...`, so a
//! script is a replay without checks and every replay can go to `shot`.
//! What the player played with (`Controls`: the device, the keys as their
//! keyboard names them) is input too: written down whenever it changed.
//!
//! A run on sealed files (`crate::files`: a JAM's) is version 2: it names
//! the files it began on and those applied while it ran by their hashes, so
//! it plays on exactly those, whatever the folder holds since; the bytes
//! lie in the store (`files::Store`), or in the replay itself once kept
//! with F9 (`carried`).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};

use crate::controls::Controls;
use crate::files::{Changes, File, Files, Set, Store};
use crate::game::{Game, Outcome};
use crate::input::{DIRECTIONS, Input};
use crate::saves::Slots;
use crate::session::{Event, Session};

/// The simulation's state is checked this often: once a second.
pub const CHECK_EVERY: u64 = 60;
/// The newest version written: 1 for a run on the game's folder as it is,
/// 2 for one that carries its files (`files`).
const VERSION: u32 = 2;

/// Whether a replay's number says nothing (`seed` 0: not written).
fn is_zero(v: &u64) -> bool {
    *v == 0
}

/// A run as written to a file (TOML).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Replay {
    pub version: u32,
    /// The game's title, for people reading the file.
    pub game: String,
    /// `Session::fingerprint` of the data it was recorded on (hex).
    pub fingerprint: String,
    /// How many times the game stepped (hit stop included).
    pub ticks: u64,
    /// "won", "game over" or "quit".
    pub outcome: String,
    pub score: u32,
    /// The keys held at every step, in `shot`'s script format.
    pub input: String,
    /// `Game::state_hash` after every `CHECK_EVERY` steps (hex).
    pub checks: Vec<String>,
    /// `Game::state_hash` at the run's end (hex), after its last step and
    /// the console lines run after it: the ticks after the last second's
    /// check are checked too. None: a replay from before it was kept, or a
    /// run kept while a level change was being shown (`Session::fading`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub final_state: Option<String>,
    /// The fingerprint's parts (`Session::fingerprint_files`: "conf.lua",
    /// each level, model and Lua file) by name, each as a hash (hex): a
    /// replay recorded on other data names the files that differ. Empty: a
    /// replay from before they were kept.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub fingerprint_parts: BTreeMap<String, String>,
    /// The save the run began from (LOAD in the pause menu).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    /// What lay in the save slots as it began: each filled slot's first
    /// lines, by its number (`world.saves` reads the same played back).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub slots: BTreeMap<String, String>,
    /// The saves it loaded (`world:load`), in order: played back, a load
    /// reads these, never the slots as they are now.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub loads: Vec<String>,
    /// Saves made from the pause menu, between two steps: after how many
    /// steps, into which slot.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub menu_saves: Vec<[u64; 2]>,
    /// What the player played with, from the step it changed on (the
    /// first at 0); none: nobody played (a replay from before it was kept).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub controls: Vec<ControlsAt>,
    /// The scenario the run began from (`scenarios/NAME.lua`), by name:
    /// played back from it as it is now.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scenario: Option<String>,
    /// The run's seed (`world.seed`), set before its first tick: 0 unless
    /// it had one.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub seed: u64,
    /// The console lines run during it, each after how many steps: played
    /// back there again.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub evals: Vec<EvalAt>,
    /// The seats after the first someone sat on (`c.players`): what was
    /// held there at every step, `away` while nobody sat there.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub seats: Vec<SeatRun>,
    /// The game's files it began on, by name and hash (a sealed set,
    /// version 2); none: the folder as it is.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub files: Set,
    /// Files applied while it ran (APPLY), in order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub applies: Vec<ApplyAt>,
    /// The bytes of its files by hash (base64), for a run kept to be played
    /// on another machine (F9); else they are in the store.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub carried: BTreeMap<String, String>,
    /// Played where level changes fade (a window): the music's clock went
    /// on through each fade (the song plays on), so played back each level
    /// change takes a fade's steps on it (`Session::fade_clock`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub fades: bool,
}

/// Files applied during a run: after how many steps, and how many of its
/// console lines had run before them then; each file's new hash, "" where
/// a file went.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct ApplyAt {
    pub at: u64,
    #[serde(default)]
    pub after: usize,
    pub files: BTreeMap<String, String>,
}

/// What one seat after the first held through a run.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct SeatRun {
    /// Its number (2 and on).
    pub seat: usize,
    /// Its keys at every step in `shot`'s script format, `away` where the
    /// seat was free.
    pub input: String,
    /// What its player played with, from the step it changed on.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub controls: Vec<ControlsAt>,
}

/// A console line, after how many steps it was run.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct EvalAt {
    pub at: u64,
    pub code: String,
}

/// The controls from a step on.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct ControlsAt {
    /// After how many steps.
    pub at: u64,
    #[serde(flatten)]
    pub controls: Controls,
}

impl Replay {
    pub fn load(path: &Path) -> Result<Self> {
        let text = std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
        let replay: Replay = toml::from_str(&text).with_context(|| format!("{} is no replay", path.display()))?;
        if !(1..=VERSION).contains(&replay.version) {
            bail!("{}: replay version {}, this engine reads 1 to {VERSION}", path.display(), replay.version);
        }
        Ok(replay)
    }

    /// A file of its by its hash: carried in it, else from `store`.
    fn file(&self, hash: &str, store: &Store) -> Result<File> {
        use base64::Engine;
        match self.carried.get(hash) {
            Some(text) => {
                let file = File::of(base64::engine::general_purpose::STANDARD.decode(text).with_context(|| format!("the carried file {hash}"))?);
                anyhow::ensure!(file.hash == hash, "the carried file {hash} is damaged");
                Ok(file)
            }
            None => store.get(hash),
        }
    }

    /// The files it began on, sealed (None: the folder as it is).
    pub fn files_in(&self, dir: &Path, store: &Store) -> Result<Option<Files>> {
        if self.files.is_empty() {
            return Ok(None);
        }
        let files = self.files.iter().map(|(name, hash)| Ok((name.clone(), self.file(hash, store).with_context(|| format!("the replay's {name}"))?))).collect::<Result<_>>()?;
        Ok(Some(Files::sealed(dir, files)))
    }

    /// Its APPLYs with their files: after how many steps and console lines.
    fn applies_in(&self, store: &Store) -> Result<Vec<(u64, usize, Arc<Changes>)>> {
        self.applies
            .iter()
            .map(|a| {
                let changes = a.files.iter().map(|(name, hash)| Ok((name.clone(), if hash.is_empty() { None } else { Some(self.file(hash, store).with_context(|| format!("the replay's {name}"))?) }))).collect::<Result<Changes>>()?;
                Ok((a.at, a.after, Arc::new(changes)))
            })
            .collect()
    }

    /// Puts the bytes of every file it names into it (from `store`), so it
    /// plays on a machine that has none of them.
    pub fn carry(&mut self, store: &Store) -> Result<()> {
        use base64::Engine;
        let hashes: Vec<String> = self.files.values().chain(self.applies.iter().flat_map(|a| a.files.values())).filter(|h| !h.is_empty()).cloned().collect();
        for hash in hashes {
            if !self.carried.contains_key(&hash) {
                let file = self.file(&hash, store)?;
                self.carried.insert(hash, base64::engine::general_purpose::STANDARD.encode(&file.bytes));
            }
        }
        Ok(())
    }

    /// Puts in the bytes of the files it names that `known` holds (by
    /// hash): a network game's APPLYs, for a guest coming late.
    pub fn carry_these(&mut self, known: &BTreeMap<String, File>) {
        use base64::Engine;
        let hashes: Vec<&String> = self.files.values().chain(self.applies.iter().flat_map(|a| a.files.values())).collect();
        let carried: Vec<(String, String)> = hashes.into_iter().filter(|h| !self.carried.contains_key(*h)).filter_map(|h| Some((h.clone(), base64::engine::general_purpose::STANDARD.encode(&known.get(h)?.bytes)))).collect();
        self.carried.extend(carried);
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
        }
        let text = format!("# Voxcade replay: {}, {} ticks, {}, score {}\n{}", self.game, self.ticks, self.outcome, self.score, toml::to_string(self)?);
        std::fs::write(path, text).with_context(|| format!("writing {}", path.display()))
    }

    /// Whether it was recorded on this data.
    pub fn fits(&self, fingerprint: u64) -> bool {
        self.fingerprint == hex(fingerprint)
    }

    /// The parts of the fingerprint that differ from `now`'s
    /// (`Session::fingerprint_files`), by name: "main.lua", "levels/2.toml
    /// (new)", "a.vvx (gone)". Empty: it does not know its parts (a replay
    /// from before they were kept), or none differs.
    pub fn differing(&self, now: &[(String, u64)]) -> Vec<String> {
        if self.fingerprint_parts.is_empty() {
            return Vec::new();
        }
        let mut out: Vec<String> = now
            .iter()
            .filter_map(|(name, hash)| match self.fingerprint_parts.get(name) {
                None => Some(format!("{name} (new)")),
                Some(was) if *was != hex(*hash) => Some(name.clone()),
                Some(_) => None,
            })
            .collect();
        out.extend(self.fingerprint_parts.keys().filter(|name| !now.iter().any(|(n, _)| n == *name)).map(|name| format!("{name} (gone)")));
        out
    }

    /// How many of its last ticks no check covers: those after the last
    /// second's check of a replay without `final_state`; none with it.
    pub fn unchecked_tail(&self) -> u64 {
        match self.final_state {
            Some(_) => 0,
            None => self.ticks.saturating_sub(self.checks.len() as u64 * CHECK_EVERY),
        }
    }

    /// The save slots as the run began, and the saves it loaded, for this
    /// run only: a replay never reads or writes the player's.
    pub fn save_slots(&self) -> Slots {
        Slots::holding(self.slots.iter().filter_map(|(n, text)| Some((n.parse().ok()?, text.clone()))).collect()).replaying(&self.loads)
    }
}

/// The game in `dir` loaded for playing `replay` back: from its start the
/// save slots as the run had them, and the saves it loaded
/// (`Playback::new` then goes on from the save it began from).
pub fn replay_session<G: Game>(dir: &Path, replay: &Replay) -> Result<Session<G>> {
    replay_session_in(dir, replay, &Store::local())
}

/// `replay_session`, the files of a run that carries its own from `store`.
pub fn replay_session_in<G: Game>(dir: &Path, replay: &Replay, store: &Store) -> Result<Session<G>> {
    match replay.files_in(dir, store)? {
        Some(files) => Session::<G>::load_from(files, replay.save_slots()),
        None => Session::<G>::load_with(dir, replay.save_slots()),
    }
}

pub fn hex(v: u64) -> String {
    format!("{v:016x}")
}

/// Reads a script: `keys:ticks` segments joined by `;`, keys joined by `+`:
/// the directions (`left right up down`), the game's `actions`, or `none`;
/// and what else a tick holds (`SCRIPT_WORDS`).
pub fn parse_script(text: &str, actions: &[&str]) -> Result<Vec<(Input, u32)>> {
    parse_script_with(text, &Words { actions, ..Words::default() })
}

/// `parse_script` with the words a game's script may use besides
/// (`Words`: the mouse's keys, the pointer).
pub fn parse_script_with(text: &str, words: &Words) -> Result<Vec<(Input, u32)>> {
    parse_seat_script_with(text, words)?
        .into_iter()
        .map(|(input, ticks)| input.map(|i| (i, ticks)).context("away is for the seats after the first (--input2 and on)"))
        .collect()
}

/// What a script's keys may name: the game's actions; the mouse's keys as
/// the game binds them (`c.keys`: `mouse_left` holds what it is bound
/// to); whether the game has a pointer (else `pointer=` is a mistake).
#[derive(Clone, Copy, Default)]
pub struct Words<'a> {
    pub actions: &'a [&'a str],
    pub keys: Option<&'a crate::controls::Bindings>,
    /// None: anything a replay may hold; Some(false): a game without a
    /// pointer, which is told so.
    pub pointer: Option<bool>,
}

/// What a step of a script holds besides keys, as `word=value` (the help
/// table says them too): the sticks, the pointer and its answers, text.
pub const SCRIPT_WORDS: &str = "move=X,Y and aim=X,Y the sticks (-1 to 1, y up); pointer=X,Y where the pointer is in the HUD's measure (its answers are found in the picture before the step: a game with c.pointer); text=WORDS typed (%3B for ;, %2B for +, %25 for %), erase=N backspaces, typed=done (Enter) or typed=cancel (Escape); mouse_left mouse_right mouse_middle wheel_up wheel_down as the game binds them";

/// Reads a seat's script: as `parse_script`, and `away:ticks` while nobody
/// sits there (None).
pub fn parse_seat_script(text: &str, actions: &[&str]) -> Result<SeatSegments> {
    parse_seat_script_with(text, &Words { actions, ..Words::default() })
}

pub fn parse_seat_script_with(text: &str, words: &Words) -> Result<SeatSegments> {
    let actions = words.actions;
    let mut script = Vec::new();
    for segment in text.split(';').map(str::trim).filter(|s| !s.is_empty()) {
        let (keys, ticks) = segment.rsplit_once(':').with_context(|| format!("input segment '{segment}' must be 'keys:ticks'"))?;
        let ticks = ticks.trim().parse().with_context(|| format!("ticks in '{segment}'"))?;
        if keys.trim() == AWAY {
            script.push((None, ticks));
            continue;
        }
        let mut input = Input::default();
        for key in keys.split('+').map(str::trim).filter(|k| !k.is_empty() && *k != "none") {
            if let Some((word, value)) = key.split_once('=') {
                step_word(&mut input, word.trim(), value, words).with_context(|| format!("'{key}' in '{segment}'"))?;
            } else if let Some(d) = DIRECTIONS.iter().position(|d| *d == key) {
                input.set_direction(d, true);
            } else if let Some(a) = actions.iter().position(|a| *a == key) {
                input.hold(a, true);
            } else if crate::input::MOUSE_KEYS.contains(&key) && words.pointer == Some(false) {
                bail!("{key}: the game has no pointer (c.pointer = \"system\" or \"own\" in conf.lua)");
            } else if crate::input::MOUSE_KEYS.contains(&key) && let Some(bound) = words.keys {
                let held: Vec<usize> = bound.pairs().filter(|(_, k)| k.eq_ignore_ascii_case(key)).filter_map(|(a, _)| actions.iter().position(|x| *x == a)).collect();
                if held.is_empty() {
                    bail!("{key}: the game binds it to no action (c.keys)");
                }
                held.into_iter().for_each(|a| input.hold(a, true));
            } else {
                bail!("unknown key '{key}' (use {} {} none, or {SCRIPT_WORDS})", DIRECTIONS.join(" "), actions.join(" "));
            }
        }
        script.push((Some(input), ticks));
    }
    Ok(script)
}

/// A step's `word=value` taken into its input.
fn step_word(input: &mut Input, word: &str, value: &str, words: &Words) -> Result<()> {
    use crate::input::{Panel, Pointer, Typed};
    let numbers = |n: usize| -> Result<Vec<f64>> {
        let v: Vec<f64> = value.split(',').map(|x| x.trim().parse::<f64>().with_context(|| format!("{word}: '{x}' is no number"))).collect::<Result<_>>()?;
        anyhow::ensure!(v.len() == n && v.iter().all(|x| x.is_finite()), "{word} takes {n} numbers, as {word}={}", ["0.5"; 4][..n].join(","));
        Ok(v)
    };
    let stick = |v: Vec<f64>| -> Result<[i8; 2]> {
        anyhow::ensure!(v.iter().all(|x| (-1.0..=1.0).contains(x)), "{word}: each from -1 to 1");
        let [x, y] = [v[0], v[1]].map(|x| (x * 127.0).round() as i32);
        anyhow::ensure!(x * x + y * y <= 127 * 127, "{word}: no longer than 1 (a diagonal is 0.7,0.7)");
        Ok([x as i8, y as i8])
    };
    let whole = |v: f64, most: f64| -> Result<i64> {
        anyhow::ensure!(v.fract() == 0.0 && v.abs() <= most, "{word}: a whole number up to {most}");
        Ok(v as i64)
    };
    fn pointer<'a>(input: &'a mut Input, words: &Words) -> Result<&'a mut Pointer> {
        anyhow::ensure!(words.pointer != Some(false), "the game has no pointer (c.pointer = \"system\" or \"own\" in conf.lua)");
        Ok(input.pointer.get_or_insert_with(Default::default))
    }
    match word {
        "move" => input.moves = stick(numbers(2)?)?,
        "aim" => input.aim = stick(numbers(2)?)?,
        "pointer" => {
            let v = numbers(2)?;
            let (x, y) = (whole(v[0], i16::MAX as f64)? as i32, whole(v[1], i16::MAX as f64)? as i32);
            let p = pointer(input, words)?;
            (p.x, p.y) = (x, y);
        }
        "picture" => {
            let n = whole(numbers(1)?[0], u16::MAX as f64)?;
            anyhow::ensure!(n >= 0, "picture: from 0");
            pointer(input, words)?.picture = Some(n as u16);
        }
        "yaw" => {
            let n = numbers(1)?[0];
            anyhow::ensure!((0.0..360.0).contains(&n), "yaw: degrees from 0 up to 360");
            pointer(input, words)?.seen_yaw = Some(crate::input::yaw_hundredths(n as f32));
        }
        "hud" => {
            anyhow::ensure!(crate::input::panel_name(value), "hud: a panel's name, letters, digits and _");
            pointer(input, words)?.panel.get_or_insert_with(Panel::default).name = value.to_string();
        }
        "index" => {
            let n = whole(numbers(1)?[0], u16::MAX as f64)?;
            anyhow::ensure!(n >= 1, "index: from 1");
            pointer(input, words)?.panel.get_or_insert_with(Panel::default).index = n as u16;
        }
        "uv" => {
            let v = numbers(2)?;
            anyhow::ensure!(v.iter().all(|x| (0.0..=1.0).contains(x)), "uv: each from 0 to 1");
            let panel = pointer(input, words)?.panel.get_or_insert_with(Panel::default);
            let steps = crate::input::PANEL_STEPS as f64;
            (panel.u, panel.v) = ((v[0] * steps).round() as u16, (v[1] * steps).round() as u16);
        }
        "text" => {
            let text = unescape(value)?;
            let t = input.typed.get_or_insert_with(Default::default);
            t.text.push_str(&Typed::text(&text).text);
        }
        "erase" => {
            let n = whole(numbers(1)?[0], crate::input::MOST_ERASE as f64)?;
            anyhow::ensure!(n >= 1, "erase: from 1");
            input.typed.get_or_insert_with(Default::default).erase = n as u16;
        }
        "typed" => {
            let t = input.typed.get_or_insert_with(Default::default);
            match value {
                "done" => t.done = true,
                "cancel" => t.cancel = true,
                _ => bail!("typed=done (Enter) or typed=cancel (Escape)"),
            }
        }
        _ => step_level_word(input, word, value, words)?,
    }
    Ok(())
}

/// The words of what the pointer meets in the level, as a replay writes
/// them: `thing=KEY`, `part=NAME`, `area=N` (from 1), `at=X,Y,Z,FACE`
/// (sixteenths of a voxel, the face in `mesh::DIRS`' order).
fn step_level_word(input: &mut Input, word: &str, value: &str, words: &Words) -> Result<()> {
    anyhow::ensure!(words.pointer != Some(false), "the game has no pointer (c.pointer = \"system\" or \"own\" in conf.lua)");
    let met = input.pointer.get_or_insert_with(Default::default).level.get_or_insert_with(Default::default);
    let whole = |v: &str| -> Result<i64> { v.trim().parse::<i64>().with_context(|| format!("{word}: '{v}' is no whole number")) };
    match word {
        "thing" => {
            let n = whole(value)?;
            anyhow::ensure!((0..=u32::MAX as i64).contains(&n), "thing: a thing's number");
            met.thing = Some(n as u32);
        }
        "part" => {
            let name = unescape(value)?;
            anyhow::ensure!(!name.is_empty() && name.len() <= crate::input::MOST_PART_NAME, "part: a part's name, up to {} long", crate::input::MOST_PART_NAME);
            met.part = Some(name);
        }
        "area" => {
            let n = whole(value)?;
            anyhow::ensure!((1..=u16::MAX as i64).contains(&n), "area: from 1");
            met.area = n as u16;
        }
        "at" if value == "none" => {}
        "at" => {
            let v: Vec<i64> = value.split(',').map(whole).collect::<Result<_>>()?;
            anyhow::ensure!(v.len() == 4 && v[..3].iter().all(|n| n.abs() < 1 << 20) && (0..6).contains(&v[3]), "at=X,Y,Z,FACE: sixteenths of a voxel and the face, 0 to 5");
            met.at = Some(([v[0] as i32, v[1] as i32, v[2] as i32], v[3] as u8));
        }
        _ => bail!("no word '{word}=' ({SCRIPT_WORDS})"),
    }
    Ok(())
}

/// A text as a script writes it: `%XX` a byte.
fn unescape(text: &str) -> Result<String> {
    let mut bytes = Vec::new();
    let mut it = text.bytes();
    while let Some(b) = it.next() {
        if b == b'%' {
            let hex: Vec<u8> = it.by_ref().take(2).collect();
            let s = std::str::from_utf8(&hex).ok().filter(|h| h.len() == 2).context("text: % takes two hex digits (%3B for ;)")?;
            bytes.push(u8::from_str_radix(s, 16).context("text: % takes two hex digits (%3B for ;)")?);
        } else {
            bytes.push(b);
        }
    }
    String::from_utf8(bytes).context("text: not UTF-8")
}

/// A text as a script writes it (`unescape` reads it back): what would
/// end a word, a step or the script as `%XX`, spaces at its ends too.
fn escape(text: &str) -> String {
    let n = text.chars().count();
    let mut out = String::new();
    for (i, c) in text.chars().enumerate() {
        let edge = c == ' ' && (i == 0 || i + 1 == n);
        if matches!(c, '%' | ';' | '+') || c.is_control() || edge {
            let mut buf = [0u8; 4];
            for b in c.encode_utf8(&mut buf).bytes() {
                out.push_str(&format!("%{b:02X}"));
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// A number as a script writes it: as few decimals as it takes.
fn decimal(v: f64) -> String {
    let s = format!("{v:.3}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" { "0".into() } else { s.to_string() }
}

/// A step's `word=value`s for what it holds besides keys (`step_word`
/// reads them back).
fn step_words(input: &Input) -> Vec<String> {
    let mut out = Vec::new();
    let stick = |v: [i8; 2]| format!("{},{}", decimal(v[0] as f64 / 127.0), decimal(v[1] as f64 / 127.0));
    if input.moves != [0, 0] {
        out.push(format!("move={}", stick(input.moves)));
    }
    if input.aim != [0, 0] {
        out.push(format!("aim={}", stick(input.aim)));
    }
    if let Some(p) = &input.pointer {
        out.push(format!("pointer={},{}", p.x, p.y));
        if let Some(n) = p.picture {
            out.push(format!("picture={n}"));
        }
        if let Some(y) = p.seen_yaw {
            out.push(format!("yaw={}", decimal(f64::from(y) / 100.0)));
        }
        if let Some(panel) = &p.panel {
            out.push(format!("hud={}", panel.name));
            if panel.index > 0 {
                out.push(format!("index={}", panel.index));
            }
            let steps = crate::input::PANEL_STEPS as f64;
            out.push(format!("uv={},{}", decimal(panel.u as f64 / steps), decimal(panel.v as f64 / steps)));
        }
        out.extend(level_words(p));
    }
    if let Some(t) = &input.typed {
        if !t.text.is_empty() {
            out.push(format!("text={}", escape(&t.text)));
        }
        if t.erase > 0 {
            out.push(format!("erase={}", t.erase));
        }
        if t.done {
            out.push("typed=done".into());
        }
        if t.cancel {
            out.push("typed=cancel".into());
        }
    }
    out
}

/// The words of what the pointer meets in the level (`step_level_word`
/// reads them back).
fn level_words(p: &crate::input::Pointer) -> Vec<String> {
    let Some(m) = &p.level else { return Vec::new() };
    let mut out = Vec::new();
    if let Some(t) = m.thing {
        out.push(format!("thing={t}"));
    }
    if let Some(part) = &m.part {
        out.push(format!("part={}", escape(part)));
    }
    if m.area > 0 {
        out.push(format!("area={}", m.area));
    }
    if let Some(([x, y, z], face)) = m.at {
        out.push(format!("at={x},{y},{z},{face}"));
    }
    // Nothing met: the level's answers as none, kept apart from no answer.
    if out.is_empty() {
        out.push("at=none".into());
    }
    out
}

/// A seat's script while nobody sits there.
const AWAY: &str = "away";

/// Writes runs of held keys as a script (`parse_script` reads it back),
/// runs of the same keys as one: the directions, then the game's `actions`.
pub fn write_script(script: &[(Input, u32)], actions: &[&str]) -> String {
    let seated: Vec<(Option<Input>, u32)> = script.iter().map(|(input, ticks)| (Some(input.clone()), *ticks)).collect();
    write_seat_script(&seated, actions)
}

/// Writes a seat's runs as a script, `away` where nobody sat there
/// (`parse_seat_script` reads it back).
pub fn write_seat_script(script: &[(Option<Input>, u32)], actions: &[&str]) -> String {
    let mut runs: Vec<(Option<Input>, u32)> = Vec::new();
    for (input, ticks) in script.iter().filter(|(_, ticks)| *ticks > 0) {
        match runs.last_mut() {
            Some((last, n)) if last == input => *n += ticks,
            _ => runs.push((input.clone(), *ticks)),
        }
    }
    let segments: Vec<String> = runs
        .iter()
        .map(|(input, ticks)| {
            let Some(input) = input else { return format!("{AWAY}:{ticks}") };
            let directions = DIRECTIONS.iter().zip(input.directions()).filter(|(_, on)| *on).map(|(d, _)| d.to_string());
            let held = actions.iter().enumerate().filter(|(n, _)| input.held(*n)).map(|(_, a)| a.to_string());
            let keys: Vec<String> = directions.chain(held).chain(step_words(input)).collect();
            format!("{}:{ticks}", if keys.is_empty() { "none".to_string() } else { keys.join("+") })
        })
        .collect();
    segments.join(";")
}

/// The seats' scripts (`--input2` and on, a replay's seats), each played
/// into its seat tick by tick: after its end its seat stays as it was,
/// holding nothing.
#[derive(Clone, Default)]
pub struct SeatScripts {
    /// Each seat and what it held, tick by tick.
    seats: Vec<(usize, Segments<Option<Input>>)>,
}

/// A seat's input in runs: what it held (None: nobody sat there), how many
/// ticks.
type SeatSegments = Vec<(Option<Input>, u32)>;

impl SeatScripts {
    /// Reads `(seat, script)` pairs for a game with `seats` seats.
    pub fn parse(scripts: &[(usize, String)], actions: &[&str], seats: u32) -> Result<Self> {
        Self::parse_with(scripts, &Words { actions, ..Words::default() }, seats)
    }

    /// `parse` with the words of a game's own scripts (`Words`).
    pub fn parse_with(scripts: &[(usize, String)], words: &Words, seats: u32) -> Result<Self> {
        let mut read = Vec::new();
        for (seat, text) in scripts {
            if *seat < 2 || *seat > seats as usize {
                bail!("--input{seat}: the game has {seats} seat{} (c.players)", if seats == 1 { "" } else { "s" });
            }
            read.push((*seat, Segments::new(parse_seat_script_with(text, words).with_context(|| format!("--input{seat}"))?)));
        }
        Ok(Self { seats: read })
    }

    /// Answers each seat's pointer for the next step from the picture
    /// drawn last (`Session::answer`), in the shape `aspect`.
    pub fn answer<G: Game>(&self, game: &mut Session<G>, aspect: f32) {
        for (seat, _) in &self.seats {
            if let Some(mut input) = game.seats().get(seat - 2).and_then(|s| s.input.clone()) {
                game.answer(&mut input, *seat, aspect);
                game.set_seat(*seat, Some(input));
            }
        }
    }

    /// Sets each seat's input for the next step on `game`.
    pub fn next<G: Game>(&mut self, game: &mut Session<G>) {
        for (seat, segments) in &mut self.seats {
            // After the end: as the last segment left it, nothing held.
            let held = segments.next().unwrap_or_else(|| segments.last().and_then(|held| held.map(|_| Input::default())));
            game.set_seat(*seat, held);
        }
    }

    pub fn is_empty(&self) -> bool {
        self.seats.is_empty()
    }
}

/// Runs of a value, each held for some ticks, played tick by tick: the
/// runs, the run at and the ticks of it used.
#[derive(Clone, Default)]
struct Segments<T> {
    all: Vec<(T, u32)>,
    at: usize,
    used: u32,
}

impl<T: Clone> Segments<T> {
    fn new(all: Vec<(T, u32)>) -> Self {
        Self { all, at: 0, used: 0 }
    }

    /// The next tick's value; None after the last run.
    fn next(&mut self) -> Option<T> {
        while let Some((value, ticks)) = self.all.get(self.at) {
            if self.used < *ticks {
                self.used += 1;
                return Some(value.clone());
            }
            self.at += 1;
            self.used = 0;
        }
        None
    }

    /// The last run's value.
    fn last(&self) -> Option<T> {
        self.all.last().map(|(value, _)| value.clone())
    }
}

/// A script's input tick by tick, nothing held after its end.
#[derive(Clone)]
pub struct Script(Segments<Input>);

impl Script {
    pub fn new(segments: Vec<(Input, u32)>) -> Self {
        Self(Segments::new(segments))
    }

    /// The next tick's input.
    pub fn next_input(&mut self) -> Input {
        self.0.next().unwrap_or_default()
    }
}

/// The fingerprint's parts by name (`Session::fingerprint_files`).
type Parts = Vec<(String, u64)>;

/// Writes down a run while it is played: every tick as it was played
/// (`Session::played`: its saves and console lines, the keys every seat
/// held, the controls), the simulation's state every second and at the
/// end.
#[derive(Default)]
pub struct Recorder {
    script: Vec<(Input, u32)>,
    checks: Vec<String>,
    steps: u64,
    /// How the run began (the save it went on from, the slots), taken at
    /// the first step; the saves loaded and made from the menu since.
    began: bool,
    from: Option<String>,
    slots: BTreeMap<String, String>,
    loads: Vec<String>,
    menu_saves: Vec<[u64; 2]>,
    controls: Vec<ControlsAt>,
    scenario: Option<String>,
    seed: u64,
    evals: Vec<EvalAt>,
    /// The sealed files it began on, their fingerprint and its parts
    /// (None: the folder), and the files applied since.
    files: Option<(Set, u64, Parts)>,
    applies: Vec<ApplyAt>,
    /// A check due at a tick whose level change waited for its fade out:
    /// taken once the change is done, as a replay (which cuts) sees it.
    check_due: bool,
    /// The seats after the first, seat 2 first: what each held at every
    /// step (None: nobody sat there) and its player's controls.
    seats: Vec<(SeatSegments, Vec<ControlsAt>)>,
}

impl Recorder {
    /// After each `Session::step`.
    pub fn record<G: Game>(&mut self, game: &Session<G>) {
        if !self.began {
            self.began = true;
            self.from = game.started_from.clone();
            self.scenario = game.scenario.clone();
            self.seed = game.game.seed();
            self.slots = game.slots_at_start.iter().map(|(n, t)| (n.to_string(), t.clone())).collect();
            self.files = game.files.set().map(|set| (set, game.fingerprint().unwrap_or_default(), game.fingerprint_files().unwrap_or_default()));
        }
        if let Some(new) = game.game.loaded().get(self.loads.len()..) {
            self.loads.extend(new.iter().map(|t| t.to_string()));
        }
        if self.check_due && !game.changing() {
            self.check_due = false;
            self.checks.push(hex(game.game.state_hash()));
        }
        // A fade's frames are no ticks: the replay plays without them.
        if !game.ticked {
            return;
        }
        let tick = game.played();
        // The saves and console lines before it: after this many steps.
        self.events(&tick.events);
        if self.controls.last().is_none_or(|c| c.controls != tick.controls) {
            self.controls.push(ControlsAt { at: self.steps, controls: tick.controls.clone() });
        }
        match self.script.last_mut() {
            Some((last, ticks)) if *last == tick.input => *ticks += 1,
            _ => self.script.push((tick.input.clone(), 1)),
        }
        self.seats.resize_with(tick.seats.len(), Default::default);
        for ((script, controls), seat) in self.seats.iter_mut().zip(&tick.seats) {
            match script.last_mut() {
                Some((last, ticks)) if *last == seat.input => *ticks += 1,
                _ => script.push((seat.input.clone(), 1)),
            }
            if seat.input.is_some() && controls.last().is_none_or(|c| c.controls != seat.controls) {
                controls.push(ControlsAt { at: self.steps, controls: seat.controls.clone() });
            }
        }
        self.steps += 1;
        if self.steps.is_multiple_of(CHECK_EVERY) {
            if game.changing() {
                self.check_due = true;
            } else {
                self.checks.push(hex(game.game.state_hash()));
            }
        }
    }

    /// Writes down the saves and console lines before the next step.
    fn events(&mut self, events: &[Event]) {
        for event in events {
            match event {
                Event::Save { slot, .. } => self.menu_saves.push([self.steps, *slot as u64]),
                Event::Eval(code) => self.evals.push(EvalAt { at: self.steps, code: code.clone() }),
                Event::Apply(changes) => self.applies.push(ApplyAt {
                    at: self.steps,
                    after: self.evals.len(),
                    files: changes.iter().map(|(name, file)| (name.clone(), file.as_ref().map(|f| f.hash.clone()).unwrap_or_default())).collect(),
                }),
            }
        }
    }

    /// The run so far as a replay of `game` (the one it was recorded on).
    pub fn replay<G: Game>(&self, game: &Session<G>) -> Result<Replay> {
        // The saves and console lines since the last step too.
        let mut done = Self { menu_saves: self.menu_saves.clone(), evals: self.evals.clone(), applies: self.applies.clone(), steps: self.steps, ..Self::default() };
        done.events(game.pending());
        let outcome = match game.game.outcome() {
            Some(Outcome::Won) => "won",
            Some(Outcome::Lost) => "game over",
            None => "quit",
        };
        // A run on sealed files began on them, whatever was applied since.
        // Nothing recorded yet, it begins on the files as they are.
        let (version, fingerprint, parts, files) = match (&self.files, self.began) {
            (Some((set, fingerprint, parts)), _) => (2, *fingerprint, parts.clone(), set.clone()),
            (None, false) if let Some(set) = game.files.set() => (2, game.fingerprint()?, game.fingerprint_files()?, set),
            (None, _) => (1, game.fingerprint()?, game.fingerprint_files()?, Set::new()),
        };
        // The state as the run ends: a check due while a level change was
        // shown is taken once it is done, as `record` would; while one is
        // shown the game stands between two levels, where a replay (which
        // cuts) never stands: no final state then.
        let mut checks = self.checks.clone();
        if self.check_due && !game.changing() {
            checks.push(hex(game.game.state_hash()));
        }
        let final_state = (!game.fading()).then(|| hex(game.game.state_hash()));
        Ok(Replay {
            version,
            game: game.cfg.title.clone(),
            fingerprint: hex(fingerprint),
            fingerprint_parts: parts.into_iter().map(|(name, hash)| (name, hex(hash))).collect(),
            ticks: self.steps,
            outcome: outcome.to_string(),
            score: game.game.score(),
            input: write_script(&self.script, game.actions()),
            checks,
            final_state,
            from: self.from.clone(),
            slots: self.slots.clone(),
            loads: self.loads.clone(),
            menu_saves: done.menu_saves,
            controls: self.controls.clone(),
            scenario: if self.began { self.scenario.clone() } else { game.scenario.clone() },
            seed: if self.began { self.seed } else { game.game.seed() },
            evals: done.evals,
            // Only the seats someone sat on.
            seats: self
                .seats
                .iter()
                .enumerate()
                .filter(|(_, (script, _))| script.iter().any(|(input, _)| input.is_some()))
                .map(|(i, (script, controls))| SeatRun { seat: i + 2, input: write_seat_script(script, game.actions()), controls: controls.clone() })
                .collect(),
            files,
            applies: done.applies,
            carried: BTreeMap::new(),
            fades: game.fades || game.fade_clock,
        })
    }
}

/// Plays a replay into a freshly loaded game and checks it as it goes.
#[derive(Clone)]
pub struct Playback {
    script: Script,
    checks: Vec<String>,
    /// The state at the run's end, if the replay knows it.
    final_state: Option<String>,
    ticks: u64,
    steps: u64,
    /// The saves made from the pause menu, by the step after which.
    menu_saves: Vec<[u64; 2]>,
    controls: Vec<ControlsAt>,
    /// The console lines, and how many of them ran.
    evals: Vec<EvalAt>,
    evaluated: usize,
    /// The files applied (after how many steps and console lines), and how
    /// many of them were.
    applies: Vec<(u64, usize, Arc<Changes>)>,
    applied: usize,
    /// What the seats after the first held, and played with.
    seats: SeatScripts,
    seat_controls: Vec<(usize, Vec<ControlsAt>)>,
    /// Where it ran apart, once it did.
    apart: Option<Apart>,
}

/// Where a replay stopped matching its run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Apart {
    /// Seconds into the run (checks are a second apart; at its end, the
    /// second the end falls in).
    pub second: u64,
    /// Only its state at the end differed (`Replay::final_state`): it ran
    /// apart after the last second's check.
    pub at_end: bool,
}

impl Playback {
    /// Plays `replay` into `game`, a game loaded for it (`replay_session`:
    /// the slots and loads as the run had them, none of the player's), from
    /// the save it began from.
    pub fn new<G: Game>(replay: &Replay, game: &mut Session<G>) -> Result<Self> {
        Self::new_in(replay, game, &Store::local())
    }

    /// `new`, the files it applies from `store` (where the replay does not
    /// carry them).
    pub fn new_in<G: Game>(replay: &Replay, game: &mut Session<G>, store: &Store) -> Result<Self> {
        anyhow::ensure!(!game.slots.on_disk_now(), "a replay plays on a game loaded for it (replay_session), never on the player's save slots");
        // Nobody plays until the first step, as when it was recorded.
        let nobody = Controls::nobody(game.actions());
        game.set_controls(nobody);
        game.fade_clock = replay.fades;
        // Its seed before anything begins (a scenario's own over it).
        game.set_seed(replay.seed);
        if let Some(from) = &replay.from {
            game.start_from(from)?;
        }
        if let Some(scenario) = &replay.scenario {
            game.start_scenario(scenario)?;
        }
        for &[at, slot] in &replay.menu_saves {
            if at == 0 {
                game.save_to(slot as u32)?;
            }
        }
        let script = Script::new(parse_script(&replay.input, game.actions())?);
        // Keys for the actions the game has now, those it gained since too.
        let fit = |list: &[ControlsAt]| list.iter().map(|c| ControlsAt { at: c.at, controls: c.controls.clone().with_actions(game.actions()) }).collect::<Vec<_>>();
        let controls = fit(&replay.controls);
        let scripts: Vec<(usize, String)> = replay.seats.iter().map(|s| (s.seat, s.input.clone())).collect();
        let seats = SeatScripts::parse(&scripts, game.actions(), game.cfg.players)?;
        let seat_controls = replay.seats.iter().map(|s| (s.seat, fit(&s.controls))).collect();
        let applies = replay.applies_in(store)?;
        Ok(Self { script, checks: replay.checks.clone(), final_state: replay.final_state.clone(), ticks: replay.ticks, steps: 0, menu_saves: replay.menu_saves.clone(), controls, evals: replay.evals.clone(), evaluated: 0, applies, applied: 0, seats, seat_controls, apart: None })
    }

    pub fn done(&self) -> bool {
        self.steps >= self.ticks
    }

    pub fn steps(&self) -> u64 {
        self.steps
    }

    /// How many steps the replay has.
    pub fn ticks(&self) -> u64 {
        self.ticks
    }

    /// The input of the next step, and what the player played with then
    /// (set on `game`).
    pub fn next_input<G: Game>(&mut self, game: &mut Session<G>) -> Input {
        if let Some(c) = self.controls_at(self.steps) {
            game.set_controls(c.clone());
        }
        for (seat, list) in &self.seat_controls {
            if let Some(c) = list.iter().rfind(|c| c.at == self.steps) {
                game.set_seat_controls(*seat, c.controls.clone());
            }
        }
        self.seats.next(game);
        self.lines(game);
        self.script.next_input()
    }

    /// The console lines run after these steps, run again (a mistake made
    /// in one then is made again), and the files applied among them, in
    /// the order they came.
    fn lines<G: Game>(&mut self, game: &mut Session<G>) {
        loop {
            if let Some((_, _, changes)) = self.applies.get(self.applied).filter(|(at, after, _)| *at <= self.steps && *after <= self.evaluated) {
                let changes = changes.clone();
                self.applied += 1;
                let _ = game.apply(changes);
            } else if let Some(line) = self.evals.get(self.evaluated).filter(|e| e.at <= self.steps) {
                let code = line.code.clone();
                self.evaluated += 1;
                let _ = game.eval(&code);
            } else {
                break;
            }
        }
    }

    /// Whether the replay has anything to check its run by: a second's
    /// check or the state at its end.
    pub fn checks_anything(&self) -> bool {
        !self.checks.is_empty() || self.final_state.is_some()
    }

    /// The controls that came at `step`, if they changed there.
    fn controls_at(&self, step: u64) -> Option<&Controls> {
        self.controls.iter().rfind(|c| c.at == step).map(|c| &c.controls)
    }

    /// After each `Game::step`: whether the run still matches the replay
    /// (it says so once, where it ran apart). After the last step the
    /// console lines run after it run too, and the state is checked
    /// against the one the run ended in (`Replay::final_state`).
    pub fn check<G: Game>(&mut self, game: &mut Session<G>) -> Result<(), Apart> {
        self.steps += 1;
        // A save from the pause menu after this step, as the run made it.
        for &[at, slot] in &self.menu_saves {
            if at == self.steps
                && let Err(e) = game.save_to(slot as u32)
            {
                eprintln!("the replay's save into slot {slot}: {e:#}");
            }
        }
        let end = self.steps == self.ticks;
        if end {
            self.lines(game);
        }
        if self.apart.is_some() {
            return Ok(());
        }
        let mut apart = None;
        if self.steps.is_multiple_of(CHECK_EVERY) {
            let n = (self.steps / CHECK_EVERY) as usize;
            if self.checks.get(n - 1).is_some_and(|expected| *expected != hex(game.game.state_hash())) {
                apart = Some(Apart { second: n as u64, at_end: false });
            }
        }
        if end && apart.is_none() && self.final_state.as_ref().is_some_and(|expected| *expected != hex(game.game.state_hash())) {
            apart = Some(Apart { second: self.steps.div_ceil(CHECK_EVERY), at_end: true });
        }
        match apart {
            Some(apart) => {
                self.apart = Some(apart);
                Err(apart)
            }
            None => Ok(()),
        }
    }

    /// One step of the game with the replay's input, checked.
    pub fn step<G: Game>(&mut self, game: &mut Session<G>) -> Result<(), Apart> {
        let input = self.next_input(game);
        game.step(&input);
        self.check(game)
    }
}

/// What playing a replay through showed.
#[derive(Debug, PartialEq, Eq)]
pub enum Verdict {
    Same,
    /// Recorded on other game data: the parts of its fingerprint that
    /// differ, by name (none known for a replay from before they were kept).
    OtherData(Vec<String>),
    RunsApart(Apart),
    /// Played through with nothing to check it by: no second's check and no
    /// final state (shorter than a second and from before final states
    /// were kept, or its checks taken out).
    Unchecked,
}

impl Verdict {
    /// What `check` says of the replay `name` with this verdict.
    fn said(&self, name: &str, replay: &Replay) -> String {
        match self {
            Verdict::Same => match replay.unchecked_tail() {
                0 => format!("{name}: same ({} s)", replay.ticks / CHECK_EVERY),
                tail => format!("{name}: same ({} s), its last {tail} ticks unchecked (recorded before replays kept their final state: `voxcade check --update` checks them)", replay.ticks / CHECK_EVERY),
            },
            Verdict::OtherData(parts) if parts.is_empty() => format!("{name}: recorded on other game data (`voxcade check --update` records it anew)"),
            Verdict::OtherData(parts) => format!("{name}: recorded on other game data, changed since: {} (`voxcade check --update` records it anew)", parts.join(", ")),
            Verdict::RunsApart(Apart { at_end: true, .. }) => format!("{name}: runs apart at its end, in the {} ticks after its last second's check", replay.ticks.saturating_sub(replay.checks.len() as u64 * CHECK_EVERY)),
            Verdict::RunsApart(Apart { second, .. }) => format!("{name}: runs apart after {second} s"),
            Verdict::Unchecked => format!("{name}: nothing to check it by, no checks and no final state (`voxcade check --update` records them)"),
        }
    }
}

/// The replays (`.toml` files) right in a folder, by name; none if it
/// cannot be read.
fn tomls_in(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut paths: Vec<PathBuf> = entries.filter_map(|e| e.ok().map(|e| e.path())).filter(|p| p.is_file() && p.extension().is_some_and(|e| e == "toml")).collect();
    paths.sort();
    paths
}

/// The game's replays (`replays/` and the folders in it, by name): the
/// regression runs in `replays/tests/` and the ones the title shows.
pub fn game_replays(dir: &Path) -> Vec<PathBuf> {
    fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
        let Ok(entries) = std::fs::read_dir(dir) else { return };
        let mut paths: Vec<PathBuf> = entries.filter_map(|e| e.ok().map(|e| e.path())).collect();
        paths.sort();
        for path in paths {
            if path.is_dir() {
                walk(&path, out);
            } else if path.extension().is_some_and(|e| e == "toml") {
                out.push(path);
            }
        }
    }
    let mut out = Vec::new();
    walk(&dir.join("replays"), &mut out);
    out
}

/// Plays a replay through a freshly loaded game without a window.
pub fn play_through<G: Game>(dir: &Path, replay: &Replay) -> Result<Verdict> {
    play_going_back::<G>(dir, replay, None, &mut Costs::default())
}

/// `play_through`, going back every `every` ticks if given (`check
/// --rollback`), what keeping and bringing back the game cost added up in
/// `costs`.
fn play_going_back<G: Game>(dir: &Path, replay: &Replay, every: Option<u64>, costs: &mut Costs) -> Result<Verdict> {
    let mut game = replay_session::<G>(dir, replay)?;
    // Begun as the run began (a save, a scenario, whose file counts):
    // then the data it was recorded on can be told.
    let playback = Playback::new(replay, &mut game)?;
    if !replay.fits(game.fingerprint()?) {
        return Ok(Verdict::OtherData(replay.differing(&game.fingerprint_files()?)));
    }
    play::<G>(&mut game, playback, every, costs)
}

/// Every this many seconds of a replay `check` keeps the game, plays the
/// next second, brings the game back and plays the second again (`guard`).
const GUARD_EVERY: u64 = 5;

/// What keeping and bringing back a game cost while going back (`check
/// --rollback`): how often, and the time each took in all.
#[derive(Default)]
pub struct Costs {
    pub times: u32,
    pub keep: std::time::Duration,
    pub restore: std::time::Duration,
}

impl Costs {
    /// A line of the average costs.
    fn said(&self) -> String {
        let ms = |d: std::time::Duration| d.as_secs_f64() * 1000.0 / self.times.max(1) as f64;
        format!("kept and brought back {} times: {:.3} ms to keep, {:.3} ms to bring back", self.times, ms(self.keep), ms(self.restore))
    }
}

/// Plays a replay through `game`, whatever data it was recorded on, the
/// game drawn after every tick as in a window (`Session::look`). Every
/// 5 s it plays a second twice from a snapshot (`guard`); going back
/// `every` ticks, it plays every stretch of that many twice instead, as
/// rollback over a network would.
fn play<G: Game>(game: &mut Session<G>, mut playback: Playback, every: Option<u64>, costs: &mut Costs) -> Result<Verdict> {
    let (often, span) = every.map_or((GUARD_EVERY * CHECK_EVERY, CHECK_EVERY), |k| (k, k));
    while !playback.done() {
        if playback.steps.is_multiple_of(often) && playback.steps + span <= playback.ticks {
            guard(game, &playback, span, costs)?;
        }
        let step = playback.step(game);
        // Drawn as the window draws it (without the picture): a mistake in
        // the game's drawing stops the replay where it would stop the game.
        game.look();
        game.stopped()?;
        if let Err(apart) = step {
            return Ok(Verdict::RunsApart(apart));
        }
    }
    Ok(if playback.checks_anything() { Verdict::Same } else { Verdict::Unchecked })
}

/// The hidden-state guard: from a snapshot, the next `span` steps of the
/// replay twice (its input, controls and console lines); the same input
/// must give the same states. A game that runs differently the second time
/// keeps state its snapshots miss (a Lua game: a local of `main.lua` its
/// functions change, named from `Game::hidden`), and its replays could not
/// be trusted, nor could going back over a network. What keeping and
/// bringing back cost goes into `costs`.
fn guard<G: Game>(game: &mut Session<G>, playback: &Playback, span: u64, costs: &mut Costs) -> Result<()> {
    let started = std::time::Instant::now();
    let kept = game.snapshot()?;
    costs.keep += started.elapsed();
    costs.times += 1;
    let before = game.game.hidden();
    let states = |game: &mut Session<G>| -> Result<Vec<u64>> {
        let mut ahead = playback.clone();
        let mut out = Vec::new();
        for _ in 0..span {
            let input = ahead.next_input(game);
            game.step(&input);
            ahead.steps += 1;
            game.stopped()?;
            out.push(game.game.state_hash());
        }
        Ok(out)
    };
    let first = states(game)?;
    let after = game.game.hidden();
    let started = std::time::Instant::now();
    game.restore(&kept);
    costs.restore += started.elapsed();
    let second = states(game)?;
    game.restore(&kept);
    let Some(apart) = first.iter().zip(&second).position(|(a, b)| a != b) else {
        return Ok(());
    };
    if span != CHECK_EVERY {
        bail!("going back to tick {} and playing on, tick {} came out differently", playback.steps, playback.steps + apart as u64 + 1);
    }
    let at = playback.steps / CHECK_EVERY;
    let mut changed: Vec<&str> = after.iter().filter(|v| !before.contains(v)).map(|(name, _)| name.as_str()).collect();
    changed.sort_unstable();
    changed.dedup();
    match changed.as_slice() {
        [] => bail!("the game runs differently from a snapshot (after {at} s): it keeps state its snapshots miss"),
        names => bail!(
            "{} changed while the game ran (after {at} s): game state belongs in a state (world.state, player.state, thing.state), where snapshots and replays see it",
            names.iter().map(|n| format!("'{n}' (main.lua)")).collect::<Vec<_>>().join(", ")
        ),
    }
}

/// Plays every replay of a game and says how each went; with `update`,
/// records their checks and fingerprint anew from their input (after a
/// change to the game or engine that was meant), never a run the
/// hidden-state guard refuses. Whether all played the same; a replay that
/// cannot be read or played (a script's mistake, the guard) is said, the
/// next one played, and the mistakes are the error at the end.
pub fn check<G: Game>(dir: &Path, update: bool) -> Result<bool> {
    if update {
        return record_anew_saying::<G>(dir, &mut |line| println!("{line}"));
    }
    // Each replay its own session, several at once (`check_threads`): the
    // lines come in the files' order all the same.
    let one = |path: &Path, name: &str| {
        let replay = Replay::load(path)?;
        let verdict = play_through::<G>(dir, &replay)?;
        Ok((verdict == Verdict::Same, verdict.said(name, &replay)))
    };
    each_replay(dir, check_threads(game_replays(dir).len()), one, &mut |line| println!("{line}"))
}

/// How many replays `check` plays at once: one a core, but at most
/// `CHECKS_AT_ONCE`, each a session of its own in memory (BunnyFarm's
/// check peaked at 53 MB one at a time, More Blood's at 102 MB);
/// `VOXCADE_CHECKS` says another number (1: one after another).
fn check_threads(replays: usize) -> usize {
    let asked = std::env::var("VOXCADE_CHECKS").ok().and_then(|n| n.parse::<usize>().ok()).filter(|&n| n > 0);
    asked.unwrap_or_else(|| crate::par::cores().min(CHECKS_AT_ONCE)).min(replays).max(1)
}

/// The most replays `check` plays at once unless told otherwise.
const CHECKS_AT_ONCE: usize = 6;

/// `check --update`, each line of what it does said to `say` (the IDE's
/// upgrade page shows them): every replay's checks and fingerprint
/// recorded anew from its input, one after another (each writes its
/// file), never a run the hidden-state guard refuses.
pub fn record_anew_saying<G: Game>(dir: &Path, say: &mut dyn FnMut(String)) -> Result<bool> {
    let one = |path: &Path, name: &str| {
        let replay = Replay::load(path)?;
        let fresh = rerecord::<G>(dir, &replay).context("not recorded anew")?;
        fresh.save(path)?;
        Ok((true, format!("{name}: recorded anew ({} ticks, {}, score {})", fresh.ticks, fresh.outcome, fresh.score)))
    };
    each_replay(dir, 1, one, say)
}

/// What the IDE's upgrade page asks of the replays: `refit_saying`, or
/// with `anew` `record_anew_saying`.
pub fn fit_saying<G: Game>(dir: &Path, anew: bool, say: &mut dyn FnMut(String)) -> Result<bool> {
    if anew { record_anew_saying::<G>(dir, say) } else { refit_saying::<G>(dir, say) }
}

/// Plays every replay of a game as `check` does, going back every `every`
/// ticks and playing on from there (rollback over a network): each must
/// come out as recorded. Says what keeping and bringing back the game cost.
pub fn check_going_back<G: Game>(dir: &Path, every: u64) -> Result<bool> {
    anyhow::ensure!(every > 0, "--rollback: going back a number of ticks, 1 or more");
    let one = |path: &Path, name: &str| {
        let replay = Replay::load(path)?;
        let mut costs = Costs::default();
        let verdict = play_going_back::<G>(dir, &replay, Some(every), &mut costs)?;
        let said = verdict.said(name, &replay);
        Ok(match verdict {
            Verdict::Same => (true, format!("{said}, going back every {every} ticks; {}", costs.said())),
            _ => (false, said),
        })
    };
    each_replay(dir, 1, one, &mut |line| println!("{line}"))
}

/// `one` for every replay of the game in `dir` (its path and its name in
/// the game), `threads` of them at once, each on a thread of its own taking
/// the next replay not yet begun; each line it says is said (to `say`) as
/// soon as it and every one before it in the files' order are done, so the
/// output is the same as one after another. Whether every one was fine;
/// one that fails is said and the next one played, their mistakes, each
/// with its replay's name, the error at the end.
fn each_replay(dir: &Path, threads: usize, one: impl Fn(&Path, &str) -> Result<(bool, String)> + Sync, say: &mut dyn FnMut(String)) -> Result<bool> {
    let replays = game_replays(dir);
    if replays.is_empty() {
        say(format!("{}: no replays", dir.display()));
        return Ok(true);
    }
    let next = std::sync::atomic::AtomicUsize::new(0);
    let (tell, heard) = std::sync::mpsc::channel();
    let (all, failed) = std::thread::scope(|scope| {
        for _ in 0..threads.clamp(1, replays.len()) {
            let (tell, next, one, replays) = (tell.clone(), &next, &one, &replays);
            // The main thread's stack: a game's Lua may go deep.
            let worker = std::thread::Builder::new().name("check".into()).stack_size(8 << 20);
            worker
                .spawn_scoped(scope, move || {
                    loop {
                        let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        let Some(path) = replays.get(i) else { break };
                        let name = path.strip_prefix(dir).unwrap_or(path).display().to_string();
                        // A panic in one replay is that replay's mistake.
                        let done = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| one(path, &name))).unwrap_or_else(|_| Err(anyhow::anyhow!("the check panicked")));
                        if tell.send((i, name, done)).is_err() {
                            break;
                        }
                    }
                })
                .expect("a thread to check replays on");
        }
        drop(tell);
        let mut waiting = BTreeMap::new();
        let (mut all, mut failed, mut printed) = (true, Vec::new(), 0);
        for (i, name, done) in heard {
            waiting.insert(i, (name, done));
            while let Some((name, done)) = waiting.remove(&printed) {
                match done {
                    Ok((fine, line)) => {
                        say(line);
                        all &= fine;
                    }
                    Err(e) => {
                        say(format!("{name}: failed (below)"));
                        failed.push(format!("{name}: {e:#}"));
                    }
                }
                printed += 1;
            }
        }
        (all, failed)
    });
    match failed.len() {
        0 => Ok(all),
        n => bail!("{n} of {} replays failed:\n{}", replays.len(), failed.join("\n")),
    }
}

/// Plays every replay of a game whatever data it was recorded on and, only
/// if every one runs exactly as recorded (every second's check, and the
/// state at its end where it has one), writes the data's fingerprint into
/// them (and its parts, where it has them), changing nothing else in the
/// files: after a change to the game's files that was meant to leave the
/// game as it was (a new layout of `conf.lua`). If any runs apart or has
/// nothing to tell it by, nothing is written. Whether all were refitted.
pub fn refit<G: Game>(dir: &Path) -> Result<bool> {
    refit_saying::<G>(dir, &mut |line| println!("{line}"))
}

/// `refit`, each line of what it does said to `say` (the IDE's upgrade
/// page shows them).
pub fn refit_saying<G: Game>(dir: &Path, say: &mut dyn FnMut(String)) -> Result<bool> {
    let replays = game_replays(dir);
    if replays.is_empty() {
        say(format!("{}: no replays", dir.display()));
        return Ok(true);
    }
    let mut fitted = Vec::new();
    let mut all = true;
    // A replay that ran apart whose recorded parts lack the music's: the
    // game's code names music now and the replay was recorded without.
    let mut music_new = false;
    for path in &replays {
        let name = path.strip_prefix(dir).unwrap_or(path).display().to_string();
        let played = Replay::load(path).and_then(|replay| {
            let mut game = replay_session::<G>(dir, &replay)?;
            let playback = Playback::new(&replay, &mut game)?;
            let fingerprint = hex(game.fingerprint()?);
            let parts: BTreeMap<String, String> = game.fingerprint_files()?.into_iter().map(|(name, hash)| (name, hex(hash))).collect();
            let verdict = play::<G>(&mut game, playback, None, &mut Costs::default())?;
            Ok((replay, verdict, fingerprint, parts))
        });
        match played {
            Err(e) => {
                say(format!("{name}: {e:#}"));
                all = false;
            }
            Ok((replay, Verdict::Same, fingerprint, parts)) => {
                let stale = !replay.fingerprint_parts.is_empty() && replay.fingerprint_parts != parts;
                if replay.fingerprint == fingerprint && !stale {
                    say(format!("{name}: same ({} s), fits already", replay.ticks / CHECK_EVERY));
                } else {
                    say(format!("{name}: same ({} s), fingerprint {} -> {fingerprint}", replay.ticks / CHECK_EVERY, replay.fingerprint));
                    let parts = if replay.fingerprint_parts.is_empty() { None } else { Some(parts) };
                    fitted.push((path, fingerprint, parts));
                }
            }
            Ok((_, Verdict::Unchecked, ..)) => {
                say(format!("{name}: no checks, nothing to tell it by"));
                all = false;
            }
            Ok((replay, verdict, _, parts)) => {
                say(verdict.said(&name, &replay));
                music_new |= !replay.fingerprint_parts.is_empty() && !replay.fingerprint_parts.contains_key("music") && parts.contains_key("music");
                all = false;
            }
        }
    }
    if !all {
        say("nothing written: a replay that does not run the same keeps its fingerprint".into());
        if music_new {
            say(format!("the game's code names music now, which these replays were recorded without: if the game plays as before, `voxcade check {} --update` records them anew", dir.display()));
        }
        return Ok(false);
    }
    for (path, fingerprint, parts) in fitted {
        let text = std::fs::read_to_string(path)?;
        let mut doc: toml_edit::DocumentMut = text.parse().with_context(|| format!("{} is no replay", path.display()))?;
        anyhow::ensure!(doc.contains_key("fingerprint"), "{}: no fingerprint", path.display());
        doc["fingerprint"] = toml_edit::value(fingerprint);
        if let Some(parts) = parts {
            let table = doc["fingerprint_parts"].as_table_mut().with_context(|| format!("{}: fingerprint_parts is no table", path.display()))?;
            table.clear();
            for (name, hash) in parts {
                table.insert(&name, toml_edit::value(hash));
            }
        }
        std::fs::write(path, doc.to_string()).with_context(|| format!("writing {}", path.display()))?;
    }
    Ok(true)
}

/// The replay's input played into a fresh game and recorded again, a
/// second played twice from a snapshot every 5 s as `check` does
/// (`guard`): a run the guard refuses is not recorded.
fn rerecord<G: Game>(dir: &Path, replay: &Replay) -> Result<Replay> {
    let mut game = replay_session::<G>(dir, replay)?;
    let mut playback = Playback::new(replay, &mut game)?;
    let mut recorder = Recorder::default();
    let often = GUARD_EVERY * CHECK_EVERY;
    while !playback.done() {
        if playback.steps.is_multiple_of(often) && playback.steps + CHECK_EVERY <= playback.ticks {
            guard(&mut game, &playback, CHECK_EVERY, &mut Costs::default())?;
        }
        let input = playback.next_input(&mut game);
        game.step(&input);
        game.look();
        game.stopped()?;
        recorder.record(&game);
        // For the menu's saves and, after the last step, the console lines
        // run after it: the old checks are what is renewed.
        let _ = playback.check(&mut game);
    }
    game.stopped()?;
    recorder.replay(&game)
}

/// A run is kept in the config folder from this many steps on (10 s).
const KEEP_FROM: u64 = 600;
/// How many kept runs stay there (the oldest go).
const KEEP: usize = 20;
/// Steps a run goes on after it is won or lost (the end plays out).
const END_AFTER: u64 = 180;

/// The runs played in the window: the one being recorded and the last one
/// finished. Finished runs of 10 s or more are kept in the user's config
/// folder (`settings::replays_for`), the newest 20; `keep` puts a run in
/// the game's own `replays/` (F9), where the title shows it.
pub struct Runs {
    game_dir: PathBuf,
    kept: PathBuf,
    recording: Option<Recorder>,
    /// Steps since the run was won or lost.
    over: u64,
    last: Option<Replay>,
}

impl Runs {
    pub fn new(game_dir: &Path) -> Self {
        Self { game_dir: game_dir.to_path_buf(), kept: crate::settings::replays_for(game_dir), recording: None, over: 0, last: None }
    }

    /// A run starts on a freshly loaded game; the game's own title is none
    /// (`c.title_screen.level`: never recorded).
    pub fn start<G: Game>(&mut self, game: &Session<G>) {
        self.end(game);
        self.recording = (!game.touched && !game.on_title()).then(Recorder::default);
        self.over = 0;
    }

    /// After each `Session::step`.
    pub fn step<G: Game>(&mut self, game: &Session<G>) {
        let Some(recorder) = &mut self.recording else { return };
        recorder.record(game);
        if game.game.outcome().is_some() {
            self.over += 1;
            if self.over >= END_AFTER {
                self.end(game);
            }
        }
    }

    /// The run is over (or left): kept if long enough, and the last run.
    pub fn end<G: Game>(&mut self, game: &Session<G>) {
        let Some(recorder) = self.recording.take() else { return };
        if game.touched {
            println!("run not kept: the game's files changed during it");
            return;
        }
        if game.game.halted().is_some() {
            println!("run not kept: the game stopped with an error");
            return;
        }
        match recorder.replay(game) {
            Ok(replay) => {
                if replay.ticks >= KEEP_FROM
                    && let Err(e) = self.keep_in_config(&replay)
                {
                    eprintln!("keeping the run: {e:#}");
                }
                self.last = Some(replay);
            }
            Err(e) => eprintln!("recording the run: {e:#}"),
        }
    }

    fn keep_in_config(&self, replay: &Replay) -> Result<()> {
        self.keep_named(replay, &stamp())
    }

    /// Keeps a run played elsewhere than by this recorder (a network
    /// game's guest: its recording, the host's) among the runs in the
    /// config folder, if it is long enough.
    pub fn keep_also(&self, replay: &Replay, tag: &str) {
        if replay.ticks >= KEEP_FROM
            && let Err(e) = self.keep_named(replay, &format!("{}-{tag}", stamp()))
        {
            eprintln!("keeping the run: {e:#}");
        }
    }

    fn keep_named(&self, replay: &Replay, name: &str) -> Result<()> {
        replay.save(&self.kept.join(format!("{name}.toml")))?;
        let kept = tomls_in(&self.kept);
        let gone = kept.len().saturating_sub(KEEP);
        for old in &kept[..gone] {
            std::fs::remove_file(old)?;
        }
        Ok(())
    }

    /// Puts the run being played, or else the last one, in the game's
    /// `replays/` folder (F9); where it went.
    pub fn keep<G: Game>(&self, game: &Session<G>) -> Result<PathBuf> {
        if game.on_title() {
            bail!("the title (c.title_screen.level) is no run: nothing to keep");
        }
        let mut replay = match &self.recording {
            Some(recorder) if !game.touched => recorder.replay(game)?,
            Some(_) => bail!("the game's files changed during this run"),
            None => self.last.clone().context("no run to keep yet")?,
        };
        // A run on sealed files takes its bytes along.
        replay.carry(&Store::local())?;
        let path = self.game_dir.join("replays").join(format!("{}-{}.toml", stamp(), replay.score));
        replay.save(&path)?;
        Ok(path)
    }
}

/// The title's attract mode: after some seconds on the title without a key
/// pressed, the game's replays play one after another, as the arcade
/// machines showed theirs. Only those in `replays/` itself (put there with
/// F9), not the regression runs in its folders; read afresh each time, so
/// a run just kept is among them.
pub struct Attract {
    game_dir: PathBuf,
    idle: f32,
    next: usize,
}

impl Attract {
    pub fn new(game_dir: &Path) -> Self {
        Self { game_dir: game_dir.to_path_buf(), idle: 0.0, next: 0 }
    }

    /// A key, button or stick was touched: the wait starts over.
    pub fn input(&mut self) {
        self.idle = 0.0;
    }

    /// `seconds` more on the title without input; whether `after` seconds
    /// have passed (0: never).
    pub fn wait(&mut self, seconds: f32, after: f32) -> bool {
        self.idle += seconds;
        after > 0.0 && self.idle >= after
    }

    /// The next replay recorded on this data (`fingerprint`), round the
    /// list; the wait starts over.
    pub fn next(&mut self, fingerprint: u64) -> Option<Replay> {
        self.idle = 0.0;
        let paths = tomls_in(&self.game_dir.join("replays"));
        for _ in 0..paths.len() {
            let path = &paths[self.next % paths.len()];
            self.next += 1;
            match Replay::load(path) {
                Ok(replay) if replay.fits(fingerprint) => return Some(replay),
                Ok(_) => {}
                Err(e) => eprintln!("{e:#}"),
            }
        }
        None
    }
}

/// The time now (UTC) as a file name that sorts by time: `20261015-140312`.
pub(crate) fn stamp() -> String {
    stamp_of(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()) as i64)
}

/// Seconds since 1970 (UTC) as `stamp` writes them.
fn stamp_of(secs: i64) -> String {
    let (days, day) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    // Days since 1970 to a date (Howard Hinnant's civil_from_days).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}{m:02}{d:02}-{:02}{:02}{:02}", day / 3600, day / 60 % 60, day % 60)
}

/// Lists the runs kept for a game in the config folder.
pub fn list<G: Game>(game_dir: &Path) -> Result<()> {
    crate::settings::settle(game_dir);
    let kept = crate::settings::replays_for(game_dir);
    let fingerprint = Session::<G>::load(game_dir)?.fingerprint()?;
    let paths = tomls_in(&kept);
    if paths.is_empty() {
        println!("no runs kept yet in {}", kept.display());
    }
    for path in paths {
        match Replay::load(&path) {
            Ok(r) => {
                let data = match &r.scenario {
                    // Its scenario's file counts for its data: told by playing it.
                    Some(name) => format!("  (from the scenario {name})"),
                    None if r.fits(fingerprint) => String::new(),
                    None => "  (other game data)".into(),
                };
                println!("{}  {:>4} s  {:<9}  score {:>6}{data}", path.display(), r.ticks / CHECK_EVERY, r.outcome, r.score);
            }
            Err(e) => println!("{}: {e:#}", path.display()),
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shooter::Shooter;
    use crate::shooter::ACTIONS;
    /// The shooter's keys, to build its input with.
    use crate::shooter::Controls as Keys;

    /// Replays checked several at once are said in the files' order,
    /// however long each takes, a failed one among them, with the same
    /// verdict as one after another.
    #[test]
    fn replays_checked_at_once_are_said_in_order() {
        let dir = crate::scratch::Scratch::new("at-once");
        for name in ["a", "b", "c", "d", "e", "f", "g"] {
            std::fs::create_dir_all(dir.join("replays/tests")).unwrap();
            std::fs::write(dir.join(if name < "d" { format!("replays/{name}.toml") } else { format!("replays/tests/{name}.toml") }), "").unwrap();
        }
        // The first ones take longest: the later ones finish first.
        let one = |path: &Path, name: &str| -> Result<(bool, String)> {
            let stem = path.file_stem().unwrap().to_string_lossy().into_owned();
            std::thread::sleep(std::time::Duration::from_millis(match stem.as_str() { "a" => 120, "b" => 60, _ => 5 }));
            anyhow::ensure!(stem != "e", "e will not play");
            Ok((stem != "c", format!("{name}: {}", if stem == "c" { "runs apart" } else { "same" })))
        };
        let mut serial = Vec::new();
        let serial_done = each_replay(&dir, 1, one, &mut |l| serial.push(l));
        for threads in [2, 4, 16] {
            let mut lines = Vec::new();
            let done = each_replay(&dir, threads, one, &mut |l| lines.push(l));
            assert_eq!(lines, serial, "{threads} at once");
            assert_eq!(format!("{:#}", done.as_ref().unwrap_err()), format!("{:#}", serial_done.as_ref().unwrap_err()));
        }
        assert_eq!(serial, ["replays/a.toml: same", "replays/b.toml: same", "replays/c.toml: runs apart", "replays/tests/d.toml: same", "replays/tests/e.toml: failed (below)", "replays/tests/f.toml: same", "replays/tests/g.toml: same"]);
        assert!(format!("{:#}", serial_done.unwrap_err()).contains("1 of 7 replays failed:\nreplays/tests/e.toml: e will not play"));
    }

    /// Copies a game folder for a test to change.
    fn copy(from: &Path, to: &Path) {
        std::fs::create_dir_all(to).unwrap();
        for entry in std::fs::read_dir(from).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                copy(&path, &to.join(entry.file_name()));
            } else {
                std::fs::copy(&path, to.join(entry.file_name())).unwrap();
            }
        }
    }

    /// Steps `ticks` with the player walking right, recorded.
    fn walk(game: &mut Session<crate::Voxcade>, recorder: &mut Recorder, ticks: u32) {
        let right = Input { right: true, ..Input::default() };
        for _ in 0..ticks {
            game.step(&right);
            game.look();
            recorder.record(game);
        }
    }

    /// A run on sealed files (a JAM's) plays on those files whatever the
    /// folder holds since, the files applied while it ran too: its replay,
    /// version 2, comes out the same from the store, and from itself once
    /// it carries its bytes on a machine whose store has none of them. The
    /// files applied took effect with the game's state kept, and the run
    /// counts as helped.
    #[test]
    fn a_run_on_sealed_files_replays_with_its_applies() {
        let tmp = crate::scratch::Scratch::new("sealed-run");
        let _ = std::fs::remove_dir_all(&tmp);
        let dir = tmp.join("game");
        copy(Path::new("templates/empty"), &dir);
        let store = Store::at(&tmp.join("store"));
        let (_, files) = Files::seal(&dir, &store).unwrap();
        let mut game = Session::<crate::Voxcade>::load_from(files, Slots::default()).unwrap();
        let x = |game: &Session<crate::Voxcade>| game.game.focus().unwrap().pos.x;
        let mut recorder = Recorder::default();
        let start = x(&game);
        // The world is 96 voxels across, the player starts in its middle.
        walk(&mut game, &mut recorder, 30);
        let slow = x(&game) - start;
        assert!(slow > 10.0, "the player walks: {slow}");
        // The folder changes on disk: nothing of it reaches the game ...
        let main = std::fs::read_to_string(dir.join("main.lua")).unwrap();
        std::fs::write(dir.join("main.lua"), main.replace("p:walk(p.input.dir, 40)", "p:walk(p.input.dir, 80)")).unwrap();
        assert_eq!(game.reload(&dir.join("main.lua")).unwrap(), crate::session::Reloaded::Nothing, "a sealed game is not touched by the folder");
        // ... until it is applied, between two ticks; a console line too.
        let _ = game.eval("player.state.score = 5");
        let changes = game.files.changes_since(&store).unwrap();
        assert_eq!(changes.keys().collect::<Vec<_>>(), ["main.lua"]);
        game.apply(Arc::new(changes)).unwrap();
        assert_eq!(game.trouble(), None);
        let before = x(&game);
        walk(&mut game, &mut recorder, 15);
        let fast = x(&game) - before;
        assert!((fast - slow).abs() < 1.0, "the new main.lua walks twice as fast, as far in half the time: {slow} then {fast}");
        walk(&mut game, &mut recorder, 60);
        assert!(!game.touched && game.helped(), "an applied run is kept, and counts as helped");
        let end = game.game.state_hash();
        let replay = recorder.replay(&game).unwrap();
        assert_eq!(replay.version, 2);
        assert_eq!(replay.applies.len(), 1);
        assert_eq!(replay.applies[0].after, 1, "applied after the console line");
        assert!(replay.files.contains_key("main.lua") && replay.files.contains_key("conf.lua"));

        // The folder moves on: the replay plays on its own files.
        std::fs::write(dir.join("main.lua"), "error('not these files')").unwrap();
        let path = tmp.join("run.toml");
        replay.save(&path).unwrap();
        let replay = Replay::load(&path).unwrap();
        let play_back = |replay: &Replay, store: &Store, every: Option<u64>| {
            let mut again = replay_session_in::<crate::Voxcade>(&dir, replay, store).unwrap();
            let playback = Playback::new_in(replay, &mut again, store).unwrap();
            assert!(replay.fits(again.fingerprint().unwrap()), "begun on the files it was recorded on");
            let verdict = play::<crate::Voxcade>(&mut again, playback, every, &mut Costs::default()).unwrap();
            (verdict, again.game.state_hash())
        };
        assert_eq!(play_back(&replay, &store, None), (Verdict::Same, end));
        // Going back again and again across the APPLY (rollback): the state
        // kept before it comes back with the files and code before it.
        assert_eq!(play_back(&replay, &store, Some(8)), (Verdict::Same, end));
        // On a machine with none of its files, carrying them.
        let empty = Store::at(&tmp.join("empty"));
        assert!(replay_session_in::<crate::Voxcade>(&dir, &replay, &empty).is_err(), "without its files it cannot play");
        let mut carrying = replay.clone();
        carrying.carry(&store).unwrap();
        carrying.save(&path).unwrap();
        assert_eq!(play_back(&Replay::load(&path).unwrap(), &empty, None), (Verdict::Same, end));
        let _ = std::fs::remove_dir_all(&tmp);
    }

    /// A run of 10 s or more is kept in the config folder, the newest 20
    /// stay; a shorter one is only the last run; F9 puts a run in the game's
    /// folder, and it plays back; a run during which files reloaded is not
    /// kept.
    #[test]
    fn runs_are_kept_and_the_oldest_go() {
        let tmp = crate::scratch::Scratch::new("runs");
        let kept = tmp.join("kept");
        std::fs::create_dir_all(&kept).unwrap();
        for n in 0..21 {
            std::fs::write(kept.join(format!("1999{n:04}-000000.toml")), "").unwrap();
        }
        let mut runs = Runs { game_dir: tmp.join("game"), kept: kept.clone(), recording: None, over: 0, last: None };
        let files = || std::fs::read_dir(&kept).unwrap().count();
        let play = |runs: &mut Runs, steps: u32| {
            let mut game = Session::<Shooter>::load(Path::new("games/moreblood")).unwrap();
            runs.start(&game);
            for t in 0..steps {
                let input: Input = Keys { up: true, fire: t % 40 < 10, ..Keys::default() }.into();
                game.step(&input);
                runs.step(&game);
            }
            game
        };
        let game = play(&mut runs, 650);
        runs.end(&game);
        assert_eq!(files(), KEEP, "the oldest were not taken away");
        assert!(!kept.join("19990000-000000.toml").exists() && !kept.join("19990001-000000.toml").exists());
        let long = runs.last.clone().unwrap();
        assert_eq!(long.ticks, 650);

        let game = play(&mut runs, 100);
        runs.end(&game);
        assert_eq!(runs.last.as_ref().unwrap().ticks, 100);
        assert_eq!(files(), KEEP, "a short run was kept");

        let kept_by_hand = runs.keep(&game).unwrap();
        assert!(kept_by_hand.starts_with(tmp.join("game").join("replays")));
        let back = Replay::load(&kept_by_hand).unwrap();
        assert_eq!(play_through::<Shooter>(Path::new("games/moreblood"), &back).unwrap(), Verdict::Same);

        let mut game = play(&mut runs, 700);
        game.touched = true;
        let before = runs.last.clone();
        runs.end(&game);
        assert_eq!(runs.last, before, "a run with reloaded files counted");
        std::fs::remove_dir_all(&tmp).unwrap();
    }

    /// The title waits its time without input, then plays the game's own
    /// replays in turn, those for other data left out, the regression runs
    /// too; a key starts the wait over.
    #[test]
    fn the_title_plays_the_games_own_replays_in_turn() {
        let tmp = crate::scratch::Scratch::new("attract");
        let replays = tmp.join("replays");
        std::fs::create_dir_all(replays.join("tests")).unwrap();
        let replay = |fingerprint: u64, score: u32| Replay {
            version: 1,
            game: "Test".into(),
            fingerprint: hex(fingerprint),
            fingerprint_parts: BTreeMap::new(),
            ticks: 60,
            outcome: "quit".into(),
            score,
            input: "up:60".into(),
            checks: Vec::new(),
            final_state: None,
            from: None,
            slots: BTreeMap::new(),
            loads: Vec::new(),
            menu_saves: Vec::new(),
            controls: Vec::new(),
            scenario: None,
            seed: 0,
            evals: Vec::new(),
            seats: Vec::new(),
            files: Set::new(),
            applies: Vec::new(),
            carried: BTreeMap::new(),
            fades: false,
        };
        replay(42, 1).save(&replays.join("a.toml")).unwrap();
        replay(7, 2).save(&replays.join("b.toml")).unwrap();
        replay(42, 3).save(&replays.join("c.toml")).unwrap();
        replay(42, 4).save(&replays.join("tests").join("t.toml")).unwrap();

        let mut attract = Attract::new(&tmp);
        assert!(!attract.wait(20.0, 30.0));
        attract.input();
        assert!(!attract.wait(20.0, 30.0), "a key did not start the wait over");
        assert!(attract.wait(10.0, 30.0));
        assert!(!attract.wait(100.0, 0.0), "0 means never");
        let scores: Vec<u32> = (0..3).map(|_| attract.next(42).unwrap().score).collect();
        assert_eq!(scores, [1, 3, 1]);
        assert!(!attract.wait(1.0, 30.0), "playing did not start the wait over");
        assert!(attract.next(99).is_none());
        std::fs::remove_dir_all(&tmp).unwrap();
    }

    /// Kept runs are named by the time, so they sort by it.
    #[test]
    fn a_stamp_is_a_sortable_date() {
        assert_eq!(stamp_of(0), "19700101-000000");
        assert_eq!(stamp_of(951_868_798), "20000229-235958");
        assert_eq!(stamp_of(1_792_072_992), "20261015-140312");
        assert_eq!(stamp().len(), 15);
    }

    /// A script reads back as written, and runs of the same keys merge.
    #[test]
    fn a_script_reads_back_as_written() {
        let text = "up:30;up+fire:12;none:5;left+grenade+strafe:1";
        let script = parse_script(text, &ACTIONS).unwrap();
        assert_eq!(write_script(&script, &ACTIONS), text);
        assert_eq!(write_script(&parse_script("up:3;up:4;none:2", &ACTIONS).unwrap(), &ACTIONS), "up:7;none:2");
        assert!(parse_script("up+shoot:3", &ACTIONS).is_err(), "a key the game does not have");
        let mut s = Script::new(script);
        let inputs: Vec<Input> = (0..50).map(|_| s.next_input()).collect();
        let (fire, strafe) = (0, 3);
        assert!(inputs[29].up && !inputs[29].held(fire) && inputs[30].held(fire) && inputs[47].held(strafe));
        assert_eq!(inputs[48], Input::default(), "keys held after the end");
    }

    /// A recorded run of More Blood plays back the same, and a replay with
    /// one key changed is caught within the second it makes a difference.
    #[test]
    fn a_recorded_run_plays_back_and_a_changed_one_is_caught() {
        let dir = Path::new("games/moreblood");
        let mut game = Session::<Shooter>::load(dir).unwrap();
        let mut recorder = Recorder::default();
        for t in 0..400 {
            let input: Input = Keys { up: true, fire: t % 30 < 12, left: (120..170).contains(&t), grenade: t == 200, ..Keys::default() }.into();
            game.step(&input);
            recorder.record(&game);
        }
        let replay = recorder.replay(&game).unwrap();
        assert_eq!(replay.checks.len(), 6);
        let back: Replay = toml::from_str(&toml::to_string(&replay).unwrap()).unwrap();
        assert_eq!(back, replay, "the file does not read back");
        assert_eq!(play_through::<Shooter>(dir, &replay).unwrap(), Verdict::Same);

        // Fire held a second longer at tick 250: apart in the fifth second.
        let mut script = parse_script(&replay.input, &ACTIONS).unwrap();
        let mut ticks = Vec::new();
        for (input, n) in script.drain(..) {
            ticks.extend(std::iter::repeat_n(input, n as usize));
        }
        for input in &mut ticks[250..310] {
            input.hold(0, true);
        }
        let changed = Replay { input: write_script(&ticks.iter().map(|i| (i.clone(), 1)).collect::<Vec<_>>(), &ACTIONS), ..replay.clone() };
        assert!(matches!(play_through::<Shooter>(dir, &changed).unwrap(), Verdict::RunsApart(Apart { second: 5 | 6, at_end: false })));

        let other = Replay { fingerprint: hex(1), ..replay };
        assert!(matches!(play_through::<Shooter>(dir, &other).unwrap(), Verdict::OtherData(_)));
    }

    /// A replay recorded before `conf.lua` changed in a way that leaves the
    /// game as it was gets the new fingerprint and nothing else; after a
    /// change that alters the game nothing is written.
    #[test]
    fn refit_takes_a_new_layout_and_refuses_a_new_game() {
        let tmp = crate::scratch::Scratch::new("refit");
        let _ = std::fs::remove_dir_all(&tmp);
        let copy = |from: &Path, to: &Path| {
            std::fs::create_dir_all(to.parent().unwrap()).unwrap();
            std::fs::copy(from, to).unwrap();
        };
        let arena = Path::new("games/arena");
        for file in ["conf.lua", "main.lua", "world.vvx", "player.vvx", "replays/tests/walkabout.toml"] {
            copy(&arena.join(file), &tmp.join(file));
        }
        let conf = std::fs::read_to_string(arena.join("conf.lua")).unwrap();
        let replay = tmp.join("replays/tests/walkabout.toml");
        let before = std::fs::read_to_string(&replay).unwrap();
        assert!(check::<crate::Voxcade>(&tmp, false).unwrap());

        // Room for more debris than the run ever throws: the same game, new data.
        std::fs::write(tmp.join("conf.lua"), conf.replace("max_particles = 30000", "max_particles = 40000")).unwrap();
        assert!(!check::<crate::Voxcade>(&tmp, false).unwrap(), "the fingerprint should no longer fit");
        assert!(refit::<crate::Voxcade>(&tmp).unwrap());
        let after = std::fs::read_to_string(&replay).unwrap();
        let changed: Vec<_> = before.lines().zip(after.lines()).filter(|(a, b)| a != b).collect();
        assert_eq!(changed.len(), 1, "only the fingerprint may change: {changed:?}");
        assert!(changed[0].0.starts_with("fingerprint = "));
        assert_eq!(before.lines().count(), after.lines().count());
        assert!(check::<crate::Voxcade>(&tmp, false).unwrap());

        // Heavier gravity changes the game: nothing is written.
        std::fs::write(tmp.join("conf.lua"), conf.replace("\nend", "\n  c.physics.gravity = 300\nend")).unwrap();
        assert!(!refit::<crate::Voxcade>(&tmp).unwrap());
        assert_eq!(std::fs::read_to_string(&replay).unwrap(), after);
        std::fs::remove_dir_all(&tmp).unwrap();
    }

    /// The replays in the games' folders play out as recorded: the
    /// regression net for every change to the engine (after a change that
    /// was meant, `voxcade check <game> --update`).
    #[test]
    fn the_games_replays_play_out_the_same() {
        for game in ["games/moreblood", "games/arena", "games/sokovox"] {
            assert!(check::<crate::Voxcade>(Path::new(game), false).unwrap(), "a replay of {game} plays out differently");
        }
    }

    /// More Blood played `ticks` steps, fire held from `fire_from` on,
    /// recorded.
    fn more_blood_run(ticks: u32, fire_from: u32) -> Replay {
        let mut game = Session::<Shooter>::load(Path::new("games/moreblood")).unwrap();
        let mut recorder = Recorder::default();
        for t in 0..ticks {
            let input: Input = Keys { up: true, fire: t >= fire_from, ..Keys::default() }.into();
            game.step(&input);
            recorder.record(&game);
        }
        recorder.replay(&game).unwrap()
    }

    /// The arena's files in a folder of their own, for a test to change.
    fn arena_in(name: &str) -> crate::scratch::Scratch {
        let tmp = crate::scratch::Scratch::new(name);
        for file in ["conf.lua", "main.lua", "world.vvx", "player.vvx"] {
            std::fs::copy(Path::new("games/arena").join(file), tmp.join(file)).unwrap();
        }
        std::fs::create_dir_all(tmp.join("replays")).unwrap();
        tmp
    }

    /// The arena in `dir` walked `ticks` steps to the right, recorded.
    fn arena_run(dir: &Path, ticks: u32) -> Replay {
        let mut game = Session::<crate::Voxcade>::load(dir).unwrap();
        let mut recorder = Recorder::default();
        walk(&mut game, &mut recorder, ticks);
        recorder.replay(&game).unwrap()
    }

    /// The ticks after the last second's check are checked by the state the
    /// run ended in: a run changed in its last fraction of a second runs
    /// apart at its end. A replay from before final states were kept still
    /// plays the same, its unchecked ticks counted.
    #[test]
    fn the_end_of_a_run_is_checked_too() {
        let dir = Path::new("games/moreblood");
        let replay = more_blood_run(100, 1000);
        assert_eq!(replay.checks.len(), 1);
        assert!(replay.final_state.is_some());
        let back: Replay = toml::from_str(&toml::to_string(&replay).unwrap()).unwrap();
        assert_eq!(back, replay, "the file does not read back");
        assert_eq!(play_through::<Shooter>(dir, &replay).unwrap(), Verdict::Same);
        assert_eq!(replay.unchecked_tail(), 0);

        // Fire from tick 80 on: after the only second's check.
        let changed = Replay { input: more_blood_run(100, 80).input, ..replay.clone() };
        assert_eq!(play_through::<Shooter>(dir, &changed).unwrap(), Verdict::RunsApart(Apart { second: 2, at_end: true }));

        let old = Replay { final_state: None, ..changed };
        assert_eq!(play_through::<Shooter>(dir, &old).unwrap(), Verdict::Same, "an older replay still plays");
        assert_eq!(old.unchecked_tail(), 40);
    }

    /// A replay with nothing to check its run by (no second's check, no
    /// final state) is no proof of anything: it fails.
    #[test]
    fn a_replay_with_nothing_to_check_it_by_fails() {
        let dir = Path::new("games/moreblood");
        let replay = more_blood_run(30, 10);
        assert!(replay.checks.is_empty());
        assert_eq!(play_through::<Shooter>(dir, &replay).unwrap(), Verdict::Same, "its final state checks it");
        let bare = Replay { final_state: None, ..replay };
        assert_eq!(play_through::<Shooter>(dir, &bare).unwrap(), Verdict::Unchecked);
    }

    /// A console line run after the run's last step is part of the state it
    /// ended in: played back, it runs there too.
    #[test]
    fn a_console_line_after_the_last_step_is_played_back() {
        let tmp = arena_in("late-line");
        let mut game = Session::<crate::Voxcade>::load(&tmp).unwrap();
        let mut recorder = Recorder::default();
        walk(&mut game, &mut recorder, 70);
        game.eval("world.state.late = 1").unwrap();
        let replay = recorder.replay(&game).unwrap();
        assert_eq!(replay.evals, vec![EvalAt { at: 70, code: "world.state.late = 1".into() }]);
        assert_eq!(play_through::<crate::Voxcade>(&tmp, &replay).unwrap(), Verdict::Same);
    }

    /// A replay recorded on other data names the files that changed since
    /// (`fingerprint_parts`); `--refit` writes the parts anew with the
    /// fingerprint, nothing else.
    #[test]
    fn other_data_is_named_and_refit_renews_the_parts() {
        let tmp = arena_in("parts");
        // The Arena has no code of its own: give the copy some, as a part to name.
        std::fs::write(tmp.join("main.lua"), "local quiet = true\n").unwrap();
        arena_run(&tmp, 90).save(&tmp.join("replays/run.toml")).unwrap();
        let replay = Replay::load(&tmp.join("replays/run.toml")).unwrap();
        assert!(replay.fingerprint_parts.contains_key("main.lua") && replay.fingerprint_parts.contains_key("conf.lua"), "{:?}", replay.fingerprint_parts);

        let main = std::fs::read_to_string(tmp.join("main.lua")).unwrap();
        std::fs::write(tmp.join("main.lua"), format!("{main}\nfunction unused() end\n")).unwrap();
        assert_eq!(play_through::<crate::Voxcade>(&tmp, &replay).unwrap(), Verdict::OtherData(vec!["main.lua".into()]));
        std::fs::write(tmp.join("main.lua"), main).unwrap();

        // Room for more debris than the run throws: the same game, new data.
        let conf = std::fs::read_to_string(tmp.join("conf.lua")).unwrap();
        std::fs::write(tmp.join("conf.lua"), conf.replace("max_particles = 30000", "max_particles = 40000")).unwrap();
        assert_eq!(play_through::<crate::Voxcade>(&tmp, &replay).unwrap(), Verdict::OtherData(vec!["conf.lua".into()]));
        let before = std::fs::read_to_string(tmp.join("replays/run.toml")).unwrap();
        assert!(refit::<crate::Voxcade>(&tmp).unwrap());
        let after = std::fs::read_to_string(tmp.join("replays/run.toml")).unwrap();
        let changed: Vec<_> = before.lines().zip(after.lines()).filter(|(a, b)| a != b).map(|(a, _)| a.split(" = ").next().unwrap()).collect();
        assert_eq!(changed, ["fingerprint", "\"conf.lua\""], "only the fingerprint and its changed part");
        assert_eq!(before.lines().count(), after.lines().count());
        let game = Session::<crate::Voxcade>::load(&tmp).unwrap();
        let refitted = Replay::load(&tmp.join("replays/run.toml")).unwrap();
        assert!(refitted.fits(game.fingerprint().unwrap()));
        assert_eq!(refitted.differing(&game.fingerprint_files().unwrap()), Vec::<String>::new());
        assert!(check::<crate::Voxcade>(&tmp, false).unwrap());
    }

    /// A game whose code names music since the replay was recorded runs
    /// apart (the music's clock joins the state hash): `--refit` refuses
    /// and says `--update` records them anew, which does; a replay that
    /// runs apart for another reason gets no such line.
    #[test]
    fn refit_says_update_where_the_music_part_is_new() {
        let tmp = arena_in("music-new");
        arena_run(&tmp, 120).save(&tmp.join("replays/run.toml")).unwrap();
        let said = |tmp: &Path| {
            let mut lines = Vec::new();
            let all = refit_saying::<crate::Voxcade>(tmp, &mut |l| lines.push(l)).unwrap();
            (all, lines.join("\n"))
        };
        // Heavier gravity: the game plays otherwise, no word of --update.
        let conf = std::fs::read_to_string(tmp.join("conf.lua")).unwrap();
        std::fs::write(tmp.join("conf.lua"), conf.replace("\nend", "\n  c.physics.gravity = 300\nend")).unwrap();
        let (all, text) = said(&tmp);
        assert!(!all && text.contains("nothing written") && !text.contains("--update"), "{text}");
        std::fs::write(tmp.join("conf.lua"), conf).unwrap();
        // The code names music now.
        let main = std::fs::read_to_string(tmp.join("main.lua")).unwrap();
        std::fs::write(tmp.join("main.lua"), format!("{main}\nfunction on_beat() end\n")).unwrap();
        let (all, text) = said(&tmp);
        assert!(!all && text.contains("nothing written") && text.contains("--update` records them anew"), "{text}");
        let mut lines = Vec::new();
        assert!(fit_saying::<crate::Voxcade>(&tmp, true, &mut |l| lines.push(l)).unwrap());
        assert!(lines[0].contains("recorded anew"), "{lines:?}");
        assert!(check::<crate::Voxcade>(&tmp, false).unwrap());
    }

    /// `check` goes on after a replay it cannot read or play: the next one
    /// is played (here recorded anew), and the mistakes are the error at
    /// the end, each with its replay's name.
    #[test]
    fn check_goes_on_after_a_replay_that_fails() {
        let tmp = arena_in("goes-on");
        std::fs::write(tmp.join("replays/a.toml"), "no replay at all").unwrap();
        let old = Replay { final_state: None, ..arena_run(&tmp, 90) };
        old.save(&tmp.join("replays/b.toml")).unwrap();
        let e = check::<crate::Voxcade>(&tmp, false).unwrap_err().to_string();
        assert!(e.contains("1 of 2") && e.contains("a.toml"), "{e}");
        let e = check::<crate::Voxcade>(&tmp, true).unwrap_err().to_string();
        assert!(e.contains("a.toml") && !e.contains("b.toml"), "{e}");
        assert!(Replay::load(&tmp.join("replays/b.toml")).unwrap().final_state.is_some(), "the replay after the broken one was recorded anew");
    }

    /// `check --update` records no run the hidden-state guard refuses (a
    /// local of `main.lua` that keeps state): the replay stays as it was.
    #[test]
    fn update_records_no_run_the_guard_refuses() {
        let tmp = arena_in("update-guard");
        std::fs::write(tmp.join("main.lua"), "local count = 0\nfunction on_tick()\n  count = count + 1\n  if count % 45 == 0 then world.state.n = (world.state.n or 0) + 1 end\nend\n").unwrap();
        arena_run(&tmp, 120).save(&tmp.join("replays/run.toml")).unwrap();
        let before = std::fs::read_to_string(tmp.join("replays/run.toml")).unwrap();
        let e = check::<crate::Voxcade>(&tmp, true).unwrap_err().to_string();
        assert!(e.contains("'count' (main.lua) changed"), "{e}");
        assert_eq!(std::fs::read_to_string(tmp.join("replays/run.toml")).unwrap(), before);
    }
}
