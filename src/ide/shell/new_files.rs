//! What a plus at a heading makes: a small Lua file, scenario, model,
//! sound, song or level to change, its name typed in place.

use super::*;

impl Shell {
    /// Makes the file `typed` names under the heading `sort` (a file of
    /// logic, a scenario, a model, a sound or a song, each a small one to change)
    /// and opens it; its path, or why not (nothing is ever overwritten).
    pub fn make_file(&mut self, sort: &str, typed: &str) -> Result<String, String> {
        let path = new_file(&self.dir, sort, typed)?;
        let name = path.rsplit('/').next().and_then(|n| n.rsplit_once('.')).map_or("", |(n, _)| n);
        let ident: String = name.chars().map(|c| if c == '-' { '_' } else { c }).collect();
        let ident = if ident.starts_with(|c: char| c.is_ascii_digit()) { format!("m_{ident}") } else { ident };
        let full = self.dir.join(&path);
        let made = std::fs::create_dir_all(full.parent().unwrap_or(&self.dir)).map_err(anyhow::Error::from).and_then(|()| match sort {
            "Logic" => Ok(std::fs::write(&full, NEW_LUA.replace("IDENT", &ident).replace("NAME", name))?),
            "Scenarios" => Ok(std::fs::write(&full, NEW_SCENARIO)?),
            "Music" => Ok(std::fs::write(&full, NEW_SONG.replace("NAME", name))?),
            "Sounds" => Ok(std::fs::write(&full, new_sound(name))?),
            // A figure of the humanoid rig (HUMANOID), 32 tall.
            _ if self.managing.naming.as_ref().is_some_and(|n| n.blocks) => crate::editor::frames::ModelFile::humanoid(&full, 4).save().map(drop),
            _ => crate::editor::frames::ModelFile::begun(&full).save().map(drop),
        });
        made.map_err(|e| format!("{path}: {e:#}"))?;
        self.show_made(&path);
        Ok(path)
    }

    /// Makes the level `typed` names in `levels/` and opens it in the level
    /// editor: a room of pieces as big as the game's camera shows (or a
    /// plain size), or a level of blocks as the game's start level is (its
    /// block size, blocks, view and grid), empty but for a floor of the
    /// block its bottom layer has most of (`floor_of`).
    pub fn make_level(&mut self, typed: &str, blocks: bool) -> Result<String, String> {
        let path = new_file(&self.dir, "Levels", typed)?;
        let text = if blocks {
            level_of_blocks(&self.dir, &self.cfg, self.level.clone())
        } else {
            let cam = &self.cfg.camera;
            let wide = cam.view_at_least.map_or(cam.view_width, |[w, _]| w);
            let round = |v: f32| ((v / 10.0).round() as i32 * 10).max(10);
            crate::grid::GridLevel::new(0, glam::IVec3::new(round(wide), round(wide * 0.6), round(wide * 0.4))).to_text()
        };
        let full = self.dir.join(&path);
        let made = std::fs::create_dir_all(full.parent().unwrap_or(&self.dir)).map_err(anyhow::Error::from).and_then(|()| Ok(std::fs::write(&full, text)?));
        made.map_err(|e| format!("{path}: {e:#}"))?;
        self.show_made(&path);
        self.edits.push(path.clone());
        Ok(path)
    }
}

/// The text of a new level of blocks in the game in `dir` (the plus at
/// LEVELS in a game of blocks; HELP's course makes its second room so):
/// as the level a run begins in is, or the others (`level`: the game's
/// level of blocks), empty but for a floor (`floor_of`).
pub fn level_of_blocks(dir: &Path, cfg: &crate::config::GameConfig, level: Option<String>) -> String {
    // The level a run begins in first, then the others.
    let game = crate::files::Files::folder(dir);
    let (names, mut files): (Vec<String>, Vec<String>) = crate::levels::level_files(&game, &cfg.world).into_iter().unzip();
    if let Some(start) = crate::levels::marked(cfg, &names).0 {
        let first = files.remove(start);
        files.insert(0, first);
    }
    let read = |f: String| std::fs::read_to_string(dir.join(f)).ok().and_then(|t| crate::grid::text::read(&t).ok()).filter(|(l, _)| l.has_grid());
    match files.into_iter().chain(level).chain(crate::editor::model::level_file(dir, cfg).ok()).find_map(read) {
        Some((start, legend)) => crate::grid::text::write(&floor_of(&start), &legend),
        None => crate::grid::GridLevel::new(10, glam::IVec3::new(24, 2, 13)).to_text(),
    }
}

/// A level of blocks as `start` is (its block size, blocks and grid), its
/// cells empty but for its bottom layer: the block `start`'s bottom layer
/// has most of (of two as many, the solid one, then the first listed).
fn floor_of(start: &crate::grid::GridLevel) -> crate::grid::GridLevel {
    use crate::grid::{Cell, GridLevel, Kind};
    let mut level = GridLevel { blocks: start.blocks.clone(), ..GridLevel::new(start.n, start.size) };
    let (s, mut counts) = (start.size, vec![0usize; start.blocks.len() + 1]);
    for (x, y) in (0..s.y).flat_map(|y| (0..s.x).map(move |x| (x, y))) {
        counts[start.cell(glam::IVec3::new(x, y, 0)).block as usize] += 1;
    }
    let solid = |b: usize| start.blocks[b - 1].kind == Kind::Solid;
    let Some(most) = (1..counts.len()).filter(|&b| counts[b] > 0).max_by_key(|&b| (counts[b], solid(b), std::cmp::Reverse(b))) else { return level };
    for (x, y) in (0..s.y).flat_map(|y| (0..s.x).map(move |x| (x, y))) {
        if let Some(i) = level.index(glam::IVec3::new(x, y, 0)) {
            level.cells[i] = Cell { block: most as u16, ..Cell::default() };
        }
    }
    level
}

/// A new scenario's file (the plus at SCENARIOS), to fill in.
pub(super) const NEW_SCENARIO: &str = "\
-- A scenario: a run begun late, to try what happens there without
-- playing to it first. PLAY SCENARIO above plays the game from it;
-- voxcade shot, inspect and run take --scenario with its file's name.
return {
  about = \"What it sets up, in a few words\",
  -- level = \"name\", place = \"name\",   -- where the run begins, if not the first level
  setup = function()
    -- The states as late in the game, with the game's own functions:
    -- player.state.score = 5000
  end,
}
";

/// A new Lua file (the plus at LOGIC): `NAME` is the file's name, `IDENT` the name as a Lua variable.
pub(super) const NEW_LUA: &str = "\
-- NAME.lua: a file of the game's code. main.lua takes it in while the game
-- starts, at its top (not inside a handler):
--   local IDENT = require(\"NAME\")
-- and gets back what this file returns (true if it returns nothing). The
-- files share main.lua's globals; saving one runs the game's code anew.
local IDENT = {}

function IDENT.hello()
  return \"hello from NAME\"
end

return IDENT
";

/// A new song (the plus at MUSIC): four bars over and over, a tune and a bass.
pub(super) const NEW_SONG: &str = "\
; NAME: a short song to change. Each line after a letter and : is a voice:
; notes c d e f g a b (+ sharp, - flat), a length (4 quarter, 8 eighth),
; r a rest, o4 the octave, l8 the default length, v12 the volume (0 to 15),
; @lead the instrument (an @ line above), | only marks a bar. PLAY SONG
; above plays it; HELP: A SONG IN MML. A game names it in conf.lua,
;   c.audio.music = { \"music/NAME.mml\" }
; and its code plays it by its name: music:play(\"NAME\").

#title NAME
#tempo 110

@lead triangle attack=0.02 decay=0.3 sustain=0.6 release=0.2 vibrato=0.006 vibrato_speed=5 volume=0.5
@bass triangle attack=0.01 decay=0.3 sustain=0.7 release=0.2 volume=0.6

A: @lead v12 q7 o4 l8 c e g e c e g e | a g f e d4 d4 | c e g e c e g e | f e d c g2
B: @bass v12 q7 o2 l4 c c c c | f f c c | c c c c | f f g g
";

/// A new sound (the plus at SOUNDS): a short blip to change, with the one
/// line saying what the file is.
pub(super) fn new_sound(name: &str) -> String {
    let blip = SoundDef::Synth(crate::audio::Synth { freq: 660.0, hold: 0.04, decay: 0.12, volume: 0.3, ..Default::default() });
    sound::write(&blip, &[format!("{name}: a sound, a few numbers a line; level:sound(\"{name}\", player) plays it.")])
}

/// A name being typed for a new file under a heading (a plus).
pub(super) struct Naming {
    pub(super) sort: String,
    pub(super) text: String,
    /// A new level: of blocks (else a room of pieces); a new model: a
    /// figure of the humanoid rig (else a cube to shape).
    pub(super) blocks: bool,
    /// Why the last Enter made nothing.
    pub(super) problem: Option<String>,
    /// Its field is to take the keys, once.
    pub(super) fresh: bool,
}

/// What a plus at a heading makes, and its hover text (`None`: no plus there).
pub(super) fn new_what(sort: &str) -> Option<&'static str> {
    Some(match sort {
        "Logic" => "New Lua file: code the game runs",
        "Scenarios" => "New scenario: a run begun late, to try what happens there",
        "Models" => "New model: a figure, prop or block, to shape in the editor",
        "Sounds" => "New sound: a blip to change",
        "Music" => "New song: a text to change and play",
        "Levels" => "New level",
        _ => return None,
    })
}

/// The file a name typed under the heading `sort` stands for, and its text
/// (a model's bytes are made by the editor's writer, not here): the name
/// lower case, spaces `_`, `.lua` and the like left off if typed; letters,
/// digits, `_` and `-` only. A plain sentence says why not.
pub(super) fn new_file(dir: &Path, sort: &str, typed: &str) -> Result<String, String> {
    let (folder, ext) = match sort {
        "Logic" => ("", "lua"),
        "Scenarios" => ("scenarios/", "lua"),
        "Models" => ("", "vvx"),
        "Sounds" => ("sounds/", "toml"),
        "Music" => ("music/", "mml"),
        "Levels" => ("levels/", "toml"),
        _ => return Err("Nothing is made here.".into()),
    };
    let name = typed.trim().to_lowercase().replace(' ', "_");
    let name = name.strip_suffix(&format!(".{ext}")).unwrap_or(&name);
    if name.is_empty() {
        return Err("Type a name first.".into());
    }
    if !name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-') {
        return Err("A name takes letters, digits, _ and - only.".into());
    }
    let path = format!("{folder}{name}.{ext}");
    if dir.join(&path).exists() {
        return Err(format!("{path} is already there."));
    }
    Ok(path)
}
