//! A level's text (`voxcade level 1`): reading, writing, rewriting only
//! what changed.
//!
//! A level of blocks as text (`levels/NAME.toml`, "voxcade level 1"):
//!
//! ```toml
//! format = "voxcade level 1"
//! block = 10            # a block is 10 voxels each way
//! size = [24, 2, 13]    # cells: across (x), deep (y, 0 in front), up (z)
//! view = "front"        # each layer the grid seen from the front, front layer first
//!
//! [blocks]              # blocks/NAME.vvx, each what it is to the game
//! wall = "decor"
//! stone = "solid"
//!
//! [legend]              # a sign is a block as it lies: its name, or the name and an orientation (0 to 47)
//! w = "wall"
//! s = "stone"
//! S = { block = "stone", orientation = 17 }
//!
//! [cells]
//! layers = """
//! ssssssssssssssssssssssss
//! s.....................ws
//! ...
//! """
//!
//! [[thing]]
//! kind = "gem"
//! at = [45, 5, 12]      # where its feet stand, in voxels from the grid's low corner
//!
//! [[thing]]
//! kind = "door"
//! at = [40, 5, 0]
//! props = { to = "02_crypt", at = "stairs" }   # over its kind's (c.things.door.props), each one it declares
//!
//! [[thing]]             # a piece: a model set down by its pivot, fixed
//! name = "lamp"         # its name in the level (level:thing("lamp")); else its kind's and a number
//! model = "room/lamp.vvx"
//! at = [212, 40, 0]
//! facing = "west"       # north, east, south (the default) or west; or rotation = 30 where c.camera.rotates = "free"
//! light = { at = [3, 3, 41], radius = 60, color = "#ffd9a0" }   # at: from the pivot in the model's voxels
//!
//! [[thing]]             # a piece with two lights that holds bodies up and stops them
//! name = "stove"
//! model = "room/stove.vvx"
//! at = [40, 150, 0]
//! solid = true          # its voxels block, exactly where the model is drawn (quarter turns only)
//! lights = [
//!   { at = [0, 2, 12], radius = 20, color = "#ffb060" },
//!   { at = [0, 2, 14], radius = 90, color = "#ff8040" },
//! ]
//!
//! [[thing]]             # a light alone
//! name = "moon"
//! at = [300, 190, 90]
//! light = { radius = 120, color = "#a0b8ff" }
//!
//! [[place]]
//! name = "door"
//! at = [25, 8, 70]
//! facing = [0, -1]      # or a way's name: "south"
//!
//! [[area]]              # a named box (level.areas.by_the_stove): its low corner and size
//! name = "by_the_stove"
//! at = [30, 120, 0]
//! size = [40, 30, 40]
//! ```
//!
//! A level may have its own daylight, before the things: `[light]` with
//! the words of `c.light` (each left out is the game's):
//!
//! ```toml
//! [light]
//! sun = [-0.4, 0.6, -1]     # the way the sunlight travels, towards the ground (z below 0)
//! sun_color = "#ffd0a0"     # its colour and strength
//! ambient = 0.3             # the light every face gets, 0 to 1
//! shadow = 0.6              # how dark shadows are, 0 to 1
//! sky = "#20304a"
//! ```
//!
//! A level may turn the camera, `[camera]` (its `yaw` over `c.camera.yaw`,
//! a quarter turn: 0, 90, 180, 270; a view from the side 0 or 180):
//!
//! ```toml
//! [camera]
//! yaw = 180                 # seen from the other side
//! ```
//!
//! The cells are layers of rows of signs, `.` empty, an empty line between
//! layers; a row followed by ` *N` stands N times in all, a line `*N`
//! after a layer's rows the layer N times (as in a `.vvx`). `view` says
//! which way the layers read, the same for every level of whatever
//! camera: `"above"` (the bottom layer first, each seen from above with
//! the far row first) or `"front"` (the front layer first, each seen from
//! the front with the top row first); x runs left to right in both. One
//! letter or digit a sign (62), two each when a level needs more (`..`
//! empty). Things, places and areas come in their order.
//!
//! A level without `block` has no grid (a room of models, a stage):
//! `size` is then its voxels, and it holds no `[blocks]`, `[legend]` or
//! `[cells]`, only what is set down in it. A piece (a `[[thing]]` with a
//! `model` or a `light` and no kind: its kind is `PIECE`) stays where it
//! is put, anywhere, on a wall or in the air; its `at` is where the
//! model's pivot stands (the cell `size / 2` across and deep on its floor,
//! `vvx::pivot`), as every thing's, so `thing.x` is `at`'s x and a half
//! (the middle of that cell) with the grid's low corner added. `rotation`
//! is a bearing, degrees clockwise seen from above: 0 faces north (a model's
//! own forward, away from the camera), 90 east, 180 south, 270 west. Names
//! are one thing's and one area's; every mistake says its line.

use super::*;
use crate::vvx::{self, ONE_SIGN, Reader};
use toml_edit::{Document, Item};

/// The level's text, keeping the view and the signs of `kept` (the
/// legend the file had; `Legend::default()` for a new one).
/// A level's `[blocks]`: each block's name and kind.
fn read_blocks(r: &Reader, top: &toml_edit::Table, level: &mut GridLevel) -> Result<()> {
    if let Some(item) = top.get("blocks") {
        let table = item.as_table_like().ok_or_else(|| r.fail(item.span(), "blocks must be a table: name = \"solid\" and the like"))?;
        for (name, kind) in table.iter() {
            let word = kind.as_str().unwrap_or_default();
            let kind = Kind::ALL.into_iter().find(|k| k.name() == word);
            let names: Vec<&str> = Kind::ALL.iter().map(|k| k.name()).collect();
            let kind = kind.ok_or_else(|| r.fail(table.get(name).and_then(Item::span), format!("block '{name}': '{word}' is no kind of block ({})", names.join(", "))))?;
            level.blocks.push(BlockEntry { name: name.to_string(), kind });
        }
    }
    Ok(())
}

pub fn write(level: &GridLevel, kept: &Legend) -> String {
    if !level.has_grid() {
        let s = level.size;
        let mut out = format!("format = \"{FORMAT}\"\nsize = [{}, {}, {}]    # voxels: across (x), deep (y, 0 in front), up (z); no grid of blocks\n", s.x, s.y, s.z);
        out += &remembers_text(level);
        if let Some(d) = &level.daylight {
            out += &format!("\n{}", daylight_text(d));
        }
        if let Some(c) = &level.camera {
            out += &format!("\n{}", camera_text(c));
        }
        if let Some(t) = &level.terrain {
            out += &format!("\n{}", crate::terrain::text(t));
        }
        write_set_down(level, &mut out);
        return out;
    }
    // A pool level: its blocks and its pool's words.
    if let Some(p) = &level.pool {
        let mut out = format!("format = \"{FORMAT}\"\nblock = {}            # a block is this many voxels each way\n", level.n);
        out += "\n[blocks]              # blocks/NAME.vvx, each what it is to the game\n";
        for b in &level.blocks {
            out += &format!("{} = \"{}\"\n", key(&b.name), b.kind.name());
        }
        out += &format!("\n[pool]                # laid from its rooms anew at every visit\nrooms = {}\nlength = [{}, {}]\nfirst = {}\nlast = {}\nclosed_by = {}\n", vvx::quoted(&p.rooms), p.length[0], p.length[1], vvx::quoted(&p.first), vvx::quoted(&p.last), vvx::quoted(&p.closed_by));
        return out;
    }
    let view = kept.view.unwrap_or_else(|| View::for_size(level.size));
    // The pairs of block and turn the cells hold, by first use in
    // reading order.
    let order = reading_order(level.size, view);
    let mut pairs: Vec<Cell> = Vec::new();
    for c in order.iter().flatten().flatten() {
        let cell = level.cells[*c];
        if cell.block != 0 && !pairs.contains(&cell) {
            pairs.push(cell);
        }
    }
    let name = |c: &Cell| level.blocks[c.block as usize - 1].name.clone();
    let width = if pairs.len() <= ONE_SIGN { 1 } else { 2 };
    let kept: Vec<&(String, String, u8, u8)> = kept.signs.iter().filter(|(s, ..)| s.len() == width).collect();
    let mut taken: Vec<String> = kept.iter().map(|(s, ..)| s.clone()).collect();
    let mut sign_of: Vec<(Cell, String)> = Vec::new();
    // Kept signs first, in the file's order.
    for (s, block, turn, variant) in &kept {
        if let Some(c) = pairs.iter().find(|c| name(c) == *block && c.turn.number() == *turn && c.variant == *variant)
            && !sign_of.iter().any(|(d, _)| d == c)
        {
            sign_of.push((*c, s.clone()));
        }
    }
    let kept_count = sign_of.len();
    for c in &pairs {
        if sign_of.iter().any(|(d, _)| d == c) {
            continue;
        }
        let s = new_sign(&name(c), width, &taken);
        taken.push(s.clone());
        sign_of.push((*c, s));
    }
    // The legend's order: the kept ones as the file had them, then the
    // new ones as they came.
    let mut legend = sign_of[..kept_count].to_vec();
    legend.extend(sign_of[kept_count..].iter().cloned());
    let s = level.size;
    let mut out = format!("format = \"{FORMAT}\"\nblock = {}            # a block is this many voxels each way\nsize = [{}, {}, {}]    # cells: across (x), deep (y, 0 in front), up (z)\n", level.n, s.x, s.y, s.z);
    out += &match view {
        View::Front => "view = \"front\"        # each layer the grid seen from the front, the front layer first, its top row first\n".to_string(),
        View::Above => "view = \"above\"        # each layer the grid seen from above, the bottom layer first, its far row first\n".to_string(),
    };
    out += &remembers_text(level);
    if !level.tags.is_empty() {
        out += &format!("tags = [{}]\n", level.tags.iter().map(|t| vvx::quoted(t)).collect::<Vec<_>>().join(", "));
    }
    out += "\n[blocks]              # blocks/NAME.vvx, each what it is to the game\n";
    for b in &level.blocks {
        out += &format!("{} = \"{}\"\n", key(&b.name), b.kind.name());
    }
    out += &format!("\n{LEGEND_HEAD}\n");
    for (c, sign) in &legend {
        match (c.turn.number(), c.variant) {
            (0, 0) => out += &format!("{sign} = {}\n", vvx::quoted(&name(c))),
            (t, 0) => out += &format!("{sign} = {{ block = {}, orientation = {t} }}\n", vvx::quoted(&name(c))),
            (0, v) => out += &format!("{sign} = {{ block = {}, variant = {v} }}\n", vvx::quoted(&name(c))),
            (t, v) => out += &format!("{sign} = {{ block = {}, orientation = {t}, variant = {v} }}\n", vvx::quoted(&name(c))),
        }
    }
    let dots = ".".repeat(width);
    let layers: Vec<Vec<String>> = order
        .iter()
        .map(|layer| {
            layer
                .iter()
                .map(|row| {
                    row.iter()
                        .map(|&i| {
                            let cell = level.cells[i];
                            if cell.block == 0 { dots.as_str() } else { sign_of.iter().find(|(d, _)| *d == cell).map_or("?", |(_, s)| s.as_str()) }
                        })
                        .collect()
                })
                .collect()
        })
        .collect();
    out += "\n[cells]\n";
    out += &vvx::layers_text(&layers);
    if let Some(d) = &level.daylight {
        out += &format!("\n{}", daylight_text(d));
    }
    if let Some(c) = &level.camera {
        out += &format!("\n{}", camera_text(c));
    }
    if let Some(t) = &level.terrain {
        out += &format!("\n{}", crate::terrain::text(t));
    }
    for rule in &level.scatter {
        out += &format!("\n{}", super::scatter::text(rule));
    }
    for d in &level.doorways {
        out += &format!("\n[[doorway]]           # a way in or out of the room\nat = [{}, {}, {}]\nfacing = \"{}\"\nwidth = {}\nheight = {}\n", d.at.x, d.at.y, d.at.z, d.facing.name(), d.width, d.height);
    }
    write_set_down(level, &mut out);
    out
}

/// The things, places and areas, in their order: each field as the
/// sketch in `docs/tiles.md` writes it, a field left out when the file
/// left it out.
fn write_set_down(level: &GridLevel, out: &mut String) {
    for t in &level.things {
        *out += &format!("\n{}", thing_text(t));
    }
    for p in &level.places {
        *out += &format!("\n{}", place_text(p));
    }
    for a in &level.areas {
        *out += &format!("\n{}", area_text(a));
    }
}

/// Three whole numbers as the file writes them.
fn triple([x, y, z]: [i32; 3]) -> String {
    format!("[{x}, {y}, {z}]")
}

/// The way a thing faces as its line says it: the key and the value.
fn facing_text(f: Facing) -> (&'static str, String) {
    match f {
        Facing::Way(w) => ("facing", format!("\"{}\"", w.name())),
        Facing::Turn(turn) => ("rotation", format!("{turn}")),
    }
}

/// A light as its line says it (the value after `light = `).
fn light_text(l: &ThingLight) -> String {
    let mut parts = Vec::new();
    if let Some(at) = l.at {
        parts.push(format!("at = {}", triple(at)));
    }
    parts.push(format!("radius = {}", l.radius));
    if let Some(c) = &l.color {
        parts.push(format!("color = {}", vvx::quoted(c)));
    }
    for (key, v) in [("falloff", l.falloff), ("cone", l.cone), ("blend", l.blend), ("rotation", l.rotation), ("pitch", l.pitch)] {
        if let Some(v) = v {
            parts.push(format!("{key} = {}", number(v)));
        }
    }
    if let Some(s) = l.shadows {
        parts.push(format!("shadows = \"{}\"", s.word()));
    }
    if let Some(v) = l.fog {
        parts.push(format!("fog = {}", number(v)));
    }
    format!("{{ {} }}", parts.join(", "))
}

/// Several lights as their lines say them (the value after `lights = `),
/// one a line.
fn lights_text(lights: &[ThingLight]) -> String {
    let mut out = "[\n".to_string();
    for l in lights {
        out += &format!("  {},\n", light_text(l));
    }
    out + "]"
}

/// A thing's lights as its line says them: `light = {...}` for one,
/// `lights = [...]` for more; the key and the value.
fn lights_field(lights: &[ThingLight]) -> Option<(&'static str, String)> {
    match lights {
        [] => None,
        [one] => Some(("light", light_text(one))),
        more => Some(("lights", lights_text(more))),
    }
}

/// A number as the file writes it: whole without a point, else as Rust
/// prints it.
fn number(v: f64) -> String {
    format!("{v}")
}

/// A level's daylight as its table, `[light]` and its lines, each word
/// the file gave.
fn daylight_text(d: &Daylight) -> String {
    let mut out = "[light]               # this level's daylight; what it leaves out is the game's c.light\n".to_string();
    if let Some([x, y, z]) = d.sun {
        out += &format!("sun = [{}, {}, {}]\n", number(x), number(y), number(z));
    }
    if let Some(c) = &d.sun_color {
        out += &format!("sun_color = {}\n", vvx::quoted(c));
    }
    if let Some(v) = d.ambient {
        out += &format!("ambient = {}\n", number(v));
    }
    if let Some(v) = d.shadow {
        out += &format!("shadow = {}\n", number(v));
    }
    if let Some(c) = &d.sky {
        out += &format!("sky = {}\n", vvx::quoted(c));
    }
    out
}

/// A level's own camera as its table, `[camera]` and its line.
fn camera_text(c: &LevelCamera) -> String {
    format!("[camera]              # this level's camera; what it leaves out is the game's c.camera\nyaw = {}\n", c.yaw)
}

/// A place's facing as its line says it: the way's name where the file
/// named it, else the step.
fn place_facing_text(p: &Place, pair: [i32; 2]) -> String {
    match Way::of_pair(pair) {
        Some(w) if p.named => format!("\"{}\"", w.name()),
        _ => format!("[{}, {}]", pair[0], pair[1]),
    }
}

/// A thing as its table, `[[thing]]` and its lines, each field as the
/// sketch writes it, a field left out when the file left it out.
fn thing_text(t: &Thing) -> String {
    let mut out = "[[thing]]\n".to_string();
    if let Some(name) = &t.name {
        out += &format!("name = {}\n", vvx::quoted(name));
    }
    // A piece says what it is by its model or its light.
    if !t.is_piece() {
        out += &format!("kind = {}\n", vvx::quoted(&t.kind));
    }
    if let Some(model) = &t.model {
        out += &format!("model = {}\n", vvx::quoted(model));
    }
    out += &format!("at = {}\n", triple(t.at));
    if let Some(f) = t.facing {
        let (key, value) = facing_text(f);
        out += &format!("{key} = {value}\n");
    }
    if t.pitch != 0.0 {
        out += &format!("pitch = {}\n", number(t.pitch));
    }
    if t.roll != 0.0 {
        out += &format!("roll = {}\n", number(t.roll));
    }
    if t.solid {
        out += "solid = true\n";
    }
    if t.baked {
        out += "baked = true\n";
    }
    if t.shadow_only {
        out += "shadow_only = true\n";
    }
    if let Some(n) = t.scatter {
        out += &format!("scatter = {n}\n");
    }
    if let Some((key, value)) = lights_field(&t.lights) {
        out += &format!("{key} = {value}\n");
    }
    if let Some(p) = &t.particles {
        out += &format!("particles = {}\n", prop_text(&toml::Value::Table(p.clone())));
    }
    if let Some(value) = props_text(&t.props) {
        out += &format!("props = {value}\n");
    }
    if let Some(group) = &t.group {
        out += &format!("group = {}\n", vvx::quoted(group));
    }
    out
}

/// A thing's own props as the file writes them, an inline table in their
/// order; none without any.
fn props_text(props: &[Prop]) -> Option<String> {
    (!props.is_empty()).then(|| format!("{{ {} }}", props.iter().map(|p| format!("{} = {}", key(&p.key), prop_text(&p.value))).collect::<Vec<_>>().join(", ")))
}

/// A prop's value as the file writes it: tables inline, keys bare where
/// they can be.
pub fn prop_text(v: &toml::Value) -> String {
    match v {
        toml::Value::String(s) => vvx::quoted(s),
        toml::Value::Array(a) => format!("[{}]", a.iter().map(prop_text).collect::<Vec<_>>().join(", ")),
        toml::Value::Table(t) if t.is_empty() => "{}".to_string(),
        toml::Value::Table(t) => format!("{{ {} }}", t.iter().map(|(k, v)| format!("{} = {}", key(k), prop_text(v))).collect::<Vec<_>>().join(", ")),
        other => other.to_string(),
    }
}

fn place_text(p: &Place) -> String {
    let mut out = format!("[[place]]\nname = {}\nat = {}\n", vvx::quoted(&p.name), triple(p.at));
    if let Some(pair) = p.facing {
        out += &format!("facing = {}\n", place_facing_text(p, pair));
    }
    out
}

fn area_text(a: &Area) -> String {
    format!("[[area]]\nname = {}\nat = {}\nsize = {}\n", vvx::quoted(&a.name), triple(a.at), triple(a.size))
}

/// The level `now` written over the text it was read from (`src`, which
/// says `was`), so that what did not change stays as it was, to the
/// character, comments too: a changed field is its value changed on
/// its line, a field come or gone its line; a new thing, place or area
/// comes after the last of its sort, one taken away goes with its
/// lines (and the comments right above it). A grid that changed is
/// written anew with the signs of `kept` (as `write`). Where the text
/// cannot be followed so (a text that does not read, things in another
/// order than the file's), the level is written whole (`write`).
pub fn rewrite(src: &str, was: &GridLevel, now: &GridLevel, kept: &Legend) -> String {
    if was == now && GridLevel::from_text(src).is_ok_and(|l| l == *was) {
        return src.to_string();
    }
    over(src, was, now, kept).unwrap_or_else(|| write(now, kept))
}

/// The sorts of what is set down, as the file names their tables.
const SORTS: [&str; 3] = ["thing", "place", "area"];

/// One `[[thing]]`, `[[place]]` or `[[area]]` of a text: its sort (its
/// place in `SORTS`), its place among those of its sort, where its
/// text begins (the comments right above its header with it), where
/// its header is, and its table.
struct Section<'a> {
    sort: usize,
    k: usize,
    start: usize,
    header: usize,
    table: &'a dyn toml_edit::TableLike,
}

/// `rewrite`, or None where it cannot follow the text.
fn over(src: &str, was: &GridLevel, now: &GridLevel, kept: &Legend) -> Option<String> {
    if was.has_grid() != now.has_grid() || !src.ends_with('\n') {
        return None;
    }
    let doc = Document::parse(src).ok()?;
    let top = doc.as_table();
    let line_begin = |at: usize| src[..at].rfind('\n').map_or(0, |i| i + 1);
    let line_end = |at: usize| src[at.min(src.len())..].find('\n').map_or(src.len(), |i| at + i + 1);
    // Every section with where its text begins.
    let mut sections: Vec<Section> = Vec::new();
    for (sort, key) in SORTS.iter().enumerate() {
        let Some(item) = top.get(key) else { continue };
        let tables = item.as_array_of_tables()?;
        for (k, t) in tables.iter().enumerate() {
            let first = t.iter().filter_map(|(key, v)| t.key(key).and_then(|k| k.span()).or_else(|| v.span())).map(|s| s.start).min()?;
            // Its header: the nearest line above that begins with [[.
            let mut header = line_begin(first);
            while !src[header..].trim_start().starts_with(&format!("[[{key}]]")) {
                if header == 0 {
                    return None;
                }
                header = line_begin(header - 1);
            }
            // The comments right above it are its.
            let mut start = header;
            while start > 0 {
                let above = line_begin(start - 1);
                if !src[above..start].trim_start().starts_with('#') {
                    break;
                }
                start = above;
            }
            sections.push(Section { sort, k, start, header, table: t as &dyn toml_edit::TableLike });
        }
    }
    sections.sort_by_key(|s| s.header);
    // Past the first section only sections' headers.
    if let Some(first) = sections.first() {
        let mut at = first.header;
        while at < src.len() {
            let line = src[at..line_end(at)].trim_start();
            if line.starts_with('[') && !SORTS.iter().any(|key| line.starts_with(&format!("[[{key}]]"))) {
                return None;
            }
            at = line_end(at);
        }
    }
    let ends: Vec<usize> = (0..sections.len()).map(|i| sections.get(i + 1).map_or(src.len(), |s| s.start)).collect();
    let head_end = sections.first().map_or(src.len(), |s| s.start);
    let mut edits: Vec<(std::ops::Range<usize>, String)> = Vec::new();

    // The grid, or a level's size.
    let same_head = was.n == now.n && was.size == now.size && was.blocks == now.blocks && was.cells == now.cells;
    if !same_head {
        if now.has_grid() {
            let bare = GridLevel { things: Vec::new(), places: Vec::new(), areas: Vec::new(), ..now.clone() };
            let gap = if sections.is_empty() { "" } else { "\n" };
            edits.push((0..head_end, format!("{}{gap}", write(&bare, kept))));
        } else {
            let span = top.get("size")?.span()?;
            let s = now.size;
            edits.push((span, triple(s.to_array())));
        }
    }

    // The level's own daylight and camera: a table changed, put in
    // before what is set down, or taken out (a grid written anew brought
    // them along).
    if same_head || !now.has_grid() {
        if was.daylight != now.daylight {
            head_table_edits(src, head_end, sections.is_empty(), "[light]", now.daylight.as_ref().map(daylight_text), &mut edits);
        }
        if was.camera != now.camera {
            head_table_edits(src, head_end, sections.is_empty(), "[camera]", now.camera.as_ref().map(camera_text), &mut edits);
        }
    }

    // What it says of remembering: its lines changed, put in after its
    // size (and view), or taken out.
    if (was.location != now.location || was.persistent != now.persistent) && (same_head || !now.has_grid()) {
        let head = Section { sort: 0, k: 0, start: 0, header: 0, table: top as &dyn toml_edit::TableLike };
        let after = if top.contains_key("view") { "view" } else { "size" };
        field(src, &head, "location", now.location.as_deref().map(vvx::quoted), Some(after), &mut edits)?;
        let after = if top.contains_key("location") { "location" } else { after };
        field(src, &head, "persistent", now.persistent.then(|| "true".to_string()), Some(after), &mut edits)?;
    }

    // The terrain: its fields and materials changed in place, put in
    // before what is set down, or taken out.
    if was.terrain != now.terrain && (same_head || !now.has_grid()) {
        terrain_edits(src, top, head_end, sections.is_empty(), was.terrain.as_ref(), now.terrain.as_ref(), &mut edits)?;
    }

    // Each sort: what became of the file's own, and the new ones after
    // the last of them.
    let lines: [Vec<usize>; 3] = [was.things.iter().map(|t| t.line).collect(), was.places.iter().map(|p| p.line).collect(), was.areas.iter().map(|a| a.line).collect()];
    let now_lines: [Vec<usize>; 3] = [now.things.iter().map(|t| t.line).collect(), now.places.iter().map(|p| p.line).collect(), now.areas.iter().map(|a| a.line).collect()];
    let mut appended = String::new();
    for sort in 0..3 {
        // The file's own (their place among the was's), then the new.
        let of = |line: usize| (line > 0).then(|| lines[sort].iter().position(|&l| l == line)).flatten();
        let origins: Vec<Option<usize>> = now_lines[sort].iter().map(|&l| of(l)).collect();
        let own: Vec<usize> = origins.iter().flatten().copied().collect();
        if own.windows(2).any(|w| w[0] >= w[1]) || origins.iter().skip_while(|o| o.is_some()).any(Option::is_some) {
            return None;
        }
        let of_sort: Vec<usize> = (0..sections.len()).filter(|&i| sections[i].sort == sort).collect();
        if of_sort.len() != lines[sort].len() {
            return None;
        }
        for (k, &i) in of_sort.iter().enumerate() {
            let s = &sections[i];
            debug_assert_eq!(s.k, k);
            match origins.iter().position(|o| *o == Some(k)) {
                // Taken away: its text goes; the last one's blank lines
                // above too.
                None => {
                    let mut start = s.start;
                    if ends[i] == src.len() {
                        while start > 0 && src[line_begin(start - 1)..start].trim().is_empty() {
                            start = line_begin(start - 1);
                        }
                    }
                    edits.push((start..ends[i], String::new()));
                }
                Some(j) => {
                    let changed = match sort {
                        0 => thing_edits(src, s, &was.things[k], &now.things[j], &mut edits),
                        1 => place_edits(src, s, &was.places[k], &now.places[j], &mut edits),
                        _ => area_edits(src, s, &was.areas[k], &now.areas[j], &mut edits),
                    };
                    if changed.is_none() {
                        // Written anew from its header on (its comments
                        // above kept).
                        let body = match sort {
                            0 => thing_text(&now.things[j]),
                            1 => place_text(&now.places[j]),
                            _ => area_text(&now.areas[j]),
                        };
                        let end = s.table.iter().filter_map(|(_, v)| v.span()).map(|v| line_end(v.end)).max()?;
                        edits.push((s.header..end, body));
                    }
                }
            }
        }
        // The new ones: after the last of their sort, else at the end.
        let new: Vec<String> = origins
            .iter()
            .enumerate()
            .filter(|(_, o)| o.is_none())
            .map(|(j, _)| match sort {
                0 => thing_text(&now.things[j]),
                1 => place_text(&now.places[j]),
                _ => area_text(&now.areas[j]),
            })
            .collect();
        if new.is_empty() {
            continue;
        }
        match of_sort.last().map(|&i| ends[i]).filter(|&e| e < src.len()) {
            Some(at) => edits.push((at..at, new.iter().map(|t| format!("{t}\n")).collect())),
            None => appended += &new.iter().map(|t| format!("\n{t}")).collect::<String>(),
        }
    }
    if !appended.is_empty() {
        edits.push((src.len()..src.len(), appended));
    }
    // From the last to the first, so that the places stay right; where
    // one is taken away and another put at its start, the taking first.
    edits.sort_by_key(|(r, _)| (r.start, r.end));
    if edits.windows(2).any(|w| w[0].0.end > w[1].0.start) {
        return None;
    }
    let mut out = src.to_string();
    for (range, with) in edits.into_iter().rev() {
        out.replace_range(range, &with);
    }
    Some(out)
}

/// The edits that make the level's own table `header` (`[light]`,
/// `[camera]`, in the text before what is set down, `head_end`) say
/// `text`: its lines written anew, the table put in before what is set
/// down (at the end where nothing is, `alone`), or taken out (None).
fn head_table_edits(src: &str, head_end: usize, alone: bool, header: &str, text: Option<String>, edits: &mut Vec<(std::ops::Range<usize>, String)>) {
    let line_begin = |at: usize| src[..at].rfind('\n').map_or(0, |i| i + 1);
    let line_end = |at: usize| src[at.min(src.len())..].find('\n').map_or(src.len(), |i| at + i + 1);
    let mut found = None;
    let mut at = 0;
    while at < head_end {
        if src[at..line_end(at)].trim_start().starts_with(header) {
            found = Some(at);
            break;
        }
        at = line_end(at);
    }
    match (found, text) {
        (Some(h), text) => {
            // Its lines: to the next table, its blank lines last.
            let mut end = line_end(h);
            let mut body_end = end;
            while end < head_end && !src[end..line_end(end)].trim_start().starts_with('[') {
                if !src[end..line_end(end)].trim().is_empty() {
                    body_end = line_end(end);
                }
                end = line_end(end);
            }
            match text {
                Some(t) => edits.push((h..body_end, t)),
                None => {
                    let mut start = h;
                    if end >= src.len() {
                        while start > 0 && src[line_begin(start - 1)..start].trim().is_empty() {
                            start = line_begin(start - 1);
                        }
                    }
                    edits.push((start..end, String::new()));
                }
            }
        }
        (None, Some(t)) if alone => edits.push((src.len()..src.len(), format!("\n{t}"))),
        (None, Some(t)) => edits.push((head_end..head_end, format!("{t}\n"))),
        (None, None) => {}
    }
}

/// The edits that make the file's `[terrain]` (in the text before
/// `head_end`) say `now` instead of `was`. None where the text cannot
/// be followed.
fn terrain_edits(src: &str, top: &toml_edit::Table, head_end: usize, alone: bool, was: Option<&crate::terrain::Terrain>, now: Option<&crate::terrain::Terrain>, edits: &mut Vec<(std::ops::Range<usize>, String)>) -> Option<()> {
    use crate::terrain;
    let line_begin = |at: usize| src[..at].rfind('\n').map_or(0, |i| i + 1);
    let line_end = |at: usize| src[at.min(src.len())..].find('\n').map_or(src.len(), |i| at + i + 1);
    let mut header = None;
    let mut at = 0;
    while at < head_end {
        if src[at..line_end(at)].trim_start().starts_with("[terrain]") {
            header = Some(at);
            break;
        }
        at = line_end(at);
    }
    // Its lines: to the next table that is not its.
    let end = match header {
        None => 0,
        Some(h) => {
            let mut end = line_end(h);
            while end < head_end {
                let line = src[end..line_end(end)].trim_start();
                if line.starts_with('[') && !line.starts_with("[[terrain.material]]") && !line.starts_with("[[terrain.layer]]") && !line.starts_with("[[terrain.scatter]]") {
                    break;
                }
                end = line_end(end);
            }
            end
        }
    };
    match (header, now) {
        (Some(h), Some(now)) => {
            let was = was?;
            let table = top.get("terrain")?.as_table_like()?;
            let sec = Section { sort: 0, k: 0, start: h, header: h, table };
            let was_f = terrain::fields(was);
            let now_f = terrain::fields(now);
            for key in ["spacing", "at", "heights", "shapes", "terrace", "rough", "roughness", "dip", "dip_to", "fold", "fault", "seed", "under"] {
                let get = |f: &Vec<(&str, String)>| f.iter().find(|(k, _)| *k == key).map(|(_, v)| v.clone());
                let (a, b) = (get(&was_f), get(&now_f));
                if a != b {
                    let after = match key {
                        "at" => "spacing",
                        "terrace" | "rough" | "roughness" | "dip" | "dip_to" | "fold" | "fault" if spans(table, "shapes").is_some() => "shapes",
                        _ => "heights",
                    };
                    field(src, &sec, key, b, (spans(table, after).is_some() && key != after).then_some(after), edits)?;
                }
            }
            // The materials, then the layers before them (where none
            // were, put in before the first material).
            let mats = vvx::tables(table.get("material")?)?;
            let mat_headers = headers_of(src, &mats, "[[terrain.material]]")?;
            let fields = |l: &[crate::terrain::Material]| l.iter().map(terrain::material_fields).collect::<Vec<_>>();
            let texts: Vec<String> = now.materials.iter().map(terrain::material_text).collect();
            list_edits(src, &mats, &mat_headers, &fields(&was.materials), &fields(&now.materials), &texts, 0, edits)?;
            let layers = table.get("layer").map_or(Some(Vec::new()), vvx::tables)?;
            let layer_headers = headers_of(src, &layers, "[[terrain.layer]]")?;
            let fields = |l: &[crate::terrain::Layer]| l.iter().map(terrain::layer_fields).collect::<Vec<_>>();
            let texts: Vec<String> = now.layers.iter().map(terrain::layer_text).collect();
            list_edits(src, &layers, &layer_headers, &fields(&was.layers), &fields(&now.layers), &texts, *mat_headers.first()?, edits)?;
            // The scatter rules, after the materials.
            let rules = table.get("scatter").map_or(Some(Vec::new()), vvx::tables)?;
            let rule_headers = headers_of(src, &rules, "[[terrain.scatter]]")?;
            let after_materials = mats.last()?.iter().filter_map(|(_, v)| v.span()).map(|v| src[v.end.min(src.len())..].find('\n').map_or(src.len(), |i| v.end + i + 1)).max()?;
            let fields = |l: &[crate::terrain::Scatter]| l.iter().map(terrain::scatter_fields).collect::<Vec<_>>();
            let texts: Vec<String> = now.scatter.iter().map(terrain::scatter_text).collect();
            let at = after_materials;
            let texts_at: Vec<String> = if was.scatter.is_empty() { texts.iter().map(|t| format!("\n{t}")).collect() } else { texts.clone() };
            list_edits(src, &rules, &rule_headers, &fields(&was.scatter), &fields(&now.scatter), if was.scatter.is_empty() { &texts_at } else { &texts }, at, edits)?;
        }
        (Some(h), None) => {
            let mut start = h;
            if end >= src.len() {
                while start > 0 && src[line_begin(start - 1)..start].trim().is_empty() {
                    start = line_begin(start - 1);
                }
            }
            edits.push((start..end, String::new()));
        }
        (None, Some(t)) if alone => edits.push((src.len()..src.len(), format!("\n{}", terrain::text(t)))),
        (None, Some(t)) => edits.push((head_end..head_end, format!("{}\n", terrain::text(t)))),
        (None, None) => {}
    }
    Some(())
}

/// Each table's header in a list of tables (`tag`, `[[terrain.material]]`):
/// the nearest line above its first field that begins with it.
fn headers_of(src: &str, tables: &[&dyn toml_edit::TableLike], tag: &str) -> Option<Vec<usize>> {
    let line_begin = |at: usize| src[..at].rfind('\n').map_or(0, |i| i + 1);
    let mut out = Vec::new();
    for t in tables {
        let first = t.iter().filter_map(|(key, v)| t.key(key).and_then(|k| k.span()).or_else(|| v.span())).map(|s| s.start).min()?;
        let mut h = line_begin(first);
        while !src[h..].trim_start().starts_with(tag) {
            if h == 0 {
                return None;
            }
            h = line_begin(h - 1);
        }
        out.push(h);
    }
    Some(out)
}

/// The edits of a list of tables (a terrain's materials or layers): as
/// many as before, each one's fields that changed (after its first,
/// where new); else written anew from the first one's header to the
/// last one's end, or put in at `at` where there were none.
#[allow(clippy::too_many_arguments)]
fn list_edits(src: &str, tables: &[&dyn toml_edit::TableLike], headers: &[usize], was: &[Vec<(&str, String)>], now: &[Vec<(&str, String)>], texts: &[String], at: usize, edits: &mut Vec<(std::ops::Range<usize>, String)>) -> Option<()> {
    let line_end = |at: usize| src[at.min(src.len())..].find('\n').map_or(src.len(), |i| at + i + 1);
    if tables.len() != was.len() {
        return None;
    }
    if was == now {
        return Some(());
    }
    if was.len() == now.len() {
        for (k, t) in tables.iter().enumerate() {
            if was[k] == now[k] {
                continue;
            }
            let sec = Section { sort: 0, k, start: headers[k], header: headers[k], table: *t };
            let mut keys: Vec<&str> = Vec::new();
            for (key, _) in was[k].iter().chain(&now[k]) {
                if !keys.contains(key) {
                    keys.push(key);
                }
            }
            let first = now[k].first().map(|(key, _)| *key);
            for key in keys {
                let get = |f: &Vec<(&str, String)>| f.iter().find(|(k, _)| *k == key).map(|(_, v)| v.clone());
                let (a, b) = (get(&was[k]), get(&now[k]));
                if a != b {
                    let anchor = [first, Some("color"), Some("colors"), Some("thick")].into_iter().flatten().find(|c| *c != key && spans(*t, c).is_some());
                    field(src, &sec, key, b, anchor, edits)?;
                }
            }
        }
        return Some(());
    }
    let text = texts.join("\n");
    match (headers.first(), tables.last()) {
        (Some(&first), Some(last)) => {
            let end = last.iter().filter_map(|(_, v)| v.span()).map(|v| line_end(v.end)).max()?;
            edits.push((first..end, text));
        }
        _ => edits.push((at..at, format!("{text}\n"))),
    }
    Some(())
}

/// The spans of a key of a table and of its value.
fn spans(t: &dyn toml_edit::TableLike, key: &str) -> Option<(std::ops::Range<usize>, std::ops::Range<usize>)> {
    let (k, v) = t.get_key_value(key)?;
    Some((k.span()?, v.span()?))
}

/// The edits of one field of a section: its value changed, its line
/// put in after the line `after` ends (`None`: after the header), or
/// taken out. None where its place is not known.
fn field(src: &str, s: &Section, key: &str, now: Option<String>, after: Option<&str>, edits: &mut Vec<(std::ops::Range<usize>, String)>) -> Option<()> {
    let line_begin = |at: usize| src[..at].rfind('\n').map_or(0, |i| i + 1);
    let line_end = |at: usize| src[at.min(src.len())..].find('\n').map_or(src.len(), |i| at + i + 1);
    match (spans(s.table, key), now) {
        (Some((_, v)), Some(value)) => {
            if src[v.clone()] != value {
                edits.push((v, value));
            }
        }
        (Some((k, v)), None) => edits.push((line_begin(k.start)..line_end(v.end), String::new())),
        (None, Some(value)) => {
            let at = match after {
                Some(key) => line_end(spans(s.table, key)?.1.end),
                None => line_end(s.header),
            };
            edits.push((at..at, format!("{key} = {value}\n")));
        }
        (None, None) => {}
    }
    Some(())
}

/// Where the last field of a section ends: the key a new line goes
/// after.
fn last_key(s: &Section) -> Option<String> {
    s.table.iter().filter_map(|(k, v)| Some((k.to_string(), v.span()?.end))).max_by_key(|(_, end)| *end).map(|(k, _)| k)
}

/// The edits that make a thing's section say `now` instead of `was`;
/// None where they cannot (it is written anew).
fn thing_edits(src: &str, s: &Section, was: &Thing, now: &Thing, edits: &mut Vec<(std::ops::Range<usize>, String)>) -> Option<()> {
    if was == now {
        return Some(());
    }
    if was.kind != now.kind || was.model.is_some() != now.model.is_some() {
        return None;
    }
    let mut mine = Vec::new();
    if was.name != now.name {
        field(src, s, "name", now.name.as_deref().map(vvx::quoted), None, &mut mine)?;
    }
    if was.model != now.model {
        field(src, s, "model", now.model.as_deref().map(vvx::quoted), None, &mut mine)?;
    }
    if was.at != now.at {
        field(src, s, "at", Some(triple(now.at)), None, &mut mine)?;
    }
    if was.facing != now.facing {
        match (was.facing, now.facing) {
            (Some(a), Some(b)) => {
                let ((ka, _), (kb, vb)) = (facing_text(a), facing_text(b));
                if ka == kb {
                    field(src, s, kb, Some(vb), None, &mut mine)?;
                } else {
                    // facing = "east" for rotation = 30, or the other way.
                    let (k, v) = spans(s.table, ka)?;
                    mine.push((k.start..v.end, format!("{kb} = {vb}")));
                }
            }
            (None, Some(b)) => {
                let (key, value) = facing_text(b);
                field(src, s, key, Some(value), Some("at"), &mut mine)?;
            }
            (Some(a), None) => field(src, s, facing_text(a).0, None, None, &mut mine)?,
            (None, None) => {}
        }
    }
    // Tipped further: its line after the way it faces, removed at 0.
    if was.pitch != now.pitch {
        let after = ["rotation", "facing", "at"].into_iter().find(|k| s.table.contains_key(k));
        field(src, s, "pitch", (now.pitch != 0.0).then(|| number(now.pitch)), after, &mut mine)?;
    }
    if was.roll != now.roll {
        // (A pitch line new too goes in at the same place, before it.)
        let after = ["pitch", "rotation", "facing", "at"].into_iter().find(|k| s.table.contains_key(k));
        field(src, s, "roll", (now.roll != 0.0).then(|| number(now.roll)), after, &mut mine)?;
    }
    if was.solid != now.solid {
        let after = ["roll", "pitch", "rotation", "facing", "at"].into_iter().find(|k| s.table.contains_key(k));
        field(src, s, "solid", now.solid.then(|| "true".to_string()), after, &mut mine)?;
    }
    if was.baked != now.baked {
        let after = ["solid", "roll", "pitch", "rotation", "facing", "at"].into_iter().find(|k| s.table.contains_key(k));
        field(src, s, "baked", now.baked.then(|| "true".to_string()), after, &mut mine)?;
    }
    if was.shadow_only != now.shadow_only {
        // (A solid line new too goes in at the same place, before it.)
        let after = ["solid", "roll", "pitch", "rotation", "facing", "at"].into_iter().find(|k| s.table.contains_key(k));
        field(src, s, "shadow_only", now.shadow_only.then(|| "true".to_string()), after, &mut mine)?;
    }
    if was.scatter != now.scatter {
        let after = ["shadow_only", "solid", "roll", "pitch", "rotation", "facing", "at"].into_iter().find(|k| s.table.contains_key(k));
        field(src, s, "scatter", now.scatter.map(|n| n.to_string()), after, &mut mine)?;
    }
    if was.props != now.props {
        // Its line after the thing's last, in the order the writer's are.
        let after = ["particles", "lights", "light", "scatter", "shadow_only", "solid", "roll", "pitch", "rotation", "facing", "at"].into_iter().find(|k| s.table.contains_key(k));
        field(src, s, "props", props_text(&now.props), after, &mut mine)?;
    }
    if was.lights != now.lights {
        // The key the file used, and the one the lights want now: one
        // light is `light = {...}`, more `lights = [...]`.
        let had = ["light", "lights"].into_iter().find(|k| s.table.contains_key(k));
        match (had, lights_field(&now.lights)) {
            (Some(old), Some((key, value))) if old != key => {
                let (k, v) = spans(s.table, old)?;
                mine.push((k.start..v.end, format!("{key} = {value}")));
            }
            (Some(old), None) => field(src, s, old, None, None, &mut mine)?,
            (_, Some((key, value))) => {
                let last = last_key(s)?;
                field(src, s, key, Some(value), Some(&last), &mut mine)?;
            }
            (None, None) => {}
        }
    }
    if was.particles != now.particles {
        let after = ["lights", "light", "scatter", "shadow_only", "solid", "roll", "pitch", "rotation", "facing", "at"].into_iter().find(|k| s.table.contains_key(k));
        field(src, s, "particles", now.particles.as_ref().map(|p| prop_text(&toml::Value::Table(p.clone()))), after, &mut mine)?;
    }
    if was.group != now.group {
        // The thing's last line (the writer's too), else after its last.
        let last = last_key(s)?;
        field(src, s, "group", now.group.as_deref().map(vvx::quoted), Some(&last), &mut mine)?;
    }
    edits.extend(mine);
    Some(())
}

fn place_edits(src: &str, s: &Section, was: &Place, now: &Place, edits: &mut Vec<(std::ops::Range<usize>, String)>) -> Option<()> {
    if was == now {
        return Some(());
    }
    let mut mine = Vec::new();
    if was.name != now.name {
        field(src, s, "name", Some(vvx::quoted(&now.name)), None, &mut mine)?;
    }
    if was.at != now.at {
        field(src, s, "at", Some(triple(now.at)), None, &mut mine)?;
    }
    if was.facing != now.facing || was.named != now.named {
        field(src, s, "facing", now.facing.map(|pair| place_facing_text(now, pair)), Some("at"), &mut mine)?;
    }
    edits.extend(mine);
    Some(())
}

fn area_edits(src: &str, s: &Section, was: &Area, now: &Area, edits: &mut Vec<(std::ops::Range<usize>, String)>) -> Option<()> {
    if was == now {
        return Some(());
    }
    let mut mine = Vec::new();
    if was.name != now.name {
        field(src, s, "name", Some(vvx::quoted(&now.name)), None, &mut mine)?;
    }
    if was.at != now.at {
        field(src, s, "at", Some(triple(now.at)), None, &mut mine)?;
    }
    if was.size != now.size {
        field(src, s, "size", Some(triple(now.size)), None, &mut mine)?;
    }
    edits.extend(mine);
    Some(())
}

/// The level's text with every thing turned off the quarter turns
/// (`rotation = 30`) facing its nearest way instead (`facing = "north"`; a
/// turn right between two goes clockwise: `Way::nearest`), the rest of
/// the file as it was, to the character: what a game on the grid shows.
pub fn align(src: &str) -> Result<String> {
    let doc = Document::parse(src).map_err(|e| anyhow!("{}", e.message()))?;
    let mut edits: Vec<(std::ops::Range<usize>, String)> = Vec::new();
    if let Some(item) = doc.as_table().get("thing")
        && let Some(tables) = vvx::tables(item)
    {
        let degrees = |value: &Item| value.as_float().or_else(|| value.as_integer().map(|i| i as f64));
        for t in tables {
            if let Some((key, value)) = t.get_key_value("rotation")
                && let Some(turn) = degrees(value)
                && Facing::Turn(turn).off_grid()
                && let (Some(k), Some(v)) = (key.span(), value.span())
            {
                edits.push((k.start..v.end, format!("facing = \"{}\"", Way::nearest(turn).name())));
            }
            // Tipped off the quarter turns: the nearest quarter (a tie
            // goes up, as a turn's goes clockwise); none, its line goes.
            for word in ["pitch", "roll"] {
                let Some((key, value)) = t.get_key_value(word) else { continue };
                let Some(d) = degrees(value).filter(|d| d.rem_euclid(90.0) != 0.0) else { continue };
                let (Some(k), Some(v)) = (key.span(), value.span()) else { continue };
                let quarter = Way::nearest(d).bearing();
                if quarter == 0.0 {
                    let begin = src[..k.start].rfind('\n').map_or(0, |i| i + 1);
                    let end = src[v.end..].find('\n').map_or(src.len(), |i| v.end + i + 1);
                    edits.push((begin..end, String::new()));
                } else {
                    edits.push((k.start..v.end, format!("{word} = {quarter}")));
                }
            }
        }
        edits.sort_by_key(|(r, _)| r.start);
    }
    let mut out = src.to_string();
    for (range, with) in edits.into_iter().rev() {
        out.replace_range(range, &with);
    }
    Ok(out)
}

/// A block's name as a key of TOML: bare when it can be.
fn key(name: &str) -> String {
    if !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') { name.to_string() } else { vvx::quoted(name) }
}

/// A sign for a block not taken yet: the letters of its name first
/// (`s` for stone, `S` turned), then any.
fn new_sign(name: &str, width: usize, taken: &[String]) -> String {
    let free = |s: &String| !taken.contains(s);
    if width == 1 {
        let letters = name.chars().filter(|c| c.is_ascii_alphanumeric());
        let mut wished: Vec<String> = Vec::new();
        for c in letters {
            wished.push(c.to_ascii_lowercase().to_string());
            wished.push(c.to_ascii_uppercase().to_string());
        }
        if let Some(s) = wished.into_iter().find(free) {
            return s;
        }
        return (0..ONE_SIGN).map(|i| vvx::nth_sign(i, 1)).find(free).expect("62 signs for 62 pairs");
    }
    (0..ONE_SIGN * ONE_SIGN).map(|i| vvx::nth_sign(i, 2)).find(free).expect("signs enough")
}

/// The cells' places in `cells` as the layers read: layers of rows of
/// cells.
fn reading_order(size: IVec3, view: View) -> Vec<Vec<Vec<usize>>> {
    let i = |x: i32, y: i32, z: i32| (x + y * size.x + z * size.x * size.y) as usize;
    match view {
        View::Above => (0..size.z).map(|z| (0..size.y).rev().map(|y| (0..size.x).map(|x| i(x, y, z)).collect()).collect()).collect(),
        View::Front => (0..size.y).map(|y| (0..size.z).rev().map(|z| (0..size.x).map(|x| i(x, y, z)).collect()).collect()).collect(),
    }
}

/// The level a text says and its legend, every mistake said with its
/// line.
pub fn read(src: &str) -> Result<(GridLevel, Legend)> {
    let doc = vvx::parse(src)?;
    let r = Reader { src };
    let top = doc.as_table();
    vvx::check_format_of(&r, top, FORMAT_NAME, VERSION, "level")?;
    r.only(top, &["format", "block", "size", "view", "location", "persistent", "blocks", "legend", "cells", "light", "camera", "terrain", "thing", "place", "area", "scatter", "doorway", "tags", "pool"], "a level")?;
    let remembers = read_remembers(&r, top)?;
    let daylight = top.get("light").map(|item| read_daylight(&r, item)).transpose()?;
    let camera = top.get("camera").map(|item| read_camera(&r, item)).transpose()?;
    let whole = |item: &Item, what: &str| -> Result<i32> {
        let v = r.number(item, what)?;
        if v.fract() != 0.0 {
            return Err(r.fail(item.span(), format!("{what} must be a whole number, 1 or more")));
        }
        if !(1.0..=100_000.0).contains(&v) {
            return Err(r.fail(item.span(), format!("{what} = {v}: it must be from 1 to 100000")));
        }
        Ok(v as i32)
    };
    // Without a block's size the level has no grid: its size is in
    // voxels, and it is what is set down in it.
    let Some(block) = top.get("block") else {
        for key in ["view", "blocks", "legend", "cells", "scatter"] {
            if let Some(item) = top.get(key) {
                return Err(r.fail(item.span(), format!("{key} is for a level of blocks: block = N first (a block's voxels each way)")));
            }
        }
        let (size, size_item) = r.size(top, "the level's voxels; or block = N and the grid's cells", "size must be at least one voxel each way")?;
        if let Some(why) = crate::world::too_big(size.as_i64vec3()) {
            return Err(r.fail(size_item.span(), format!("the level of {why}")));
        }
        let mut level = GridLevel::new(0, size);
        (level.location, level.persistent) = remembers;
        (level.daylight, level.camera) = (daylight, camera);
        read_terrain(&r, top, &mut level)?;
        read_set_down(&r, top, &mut level)?;
        return Ok((level, Legend::default()));
    };
    let n = whole(block, "block")?;
    // A pool level: its blocks and its pool's words; laid from its rooms.
    if let Some(item) = top.get("pool") {
        for key in ["size", "legend", "cells", "thing", "place", "area", "scatter", "doorway", "terrain"] {
            if let Some(i) = top.get(key) {
                return Err(r.fail(i.span(), format!("a pool level is laid from its rooms: no {key} of its own (its [blocks] and [pool] only)")));
            }
        }
        let mut level = GridLevel::new(n, IVec3::ONE);
        read_blocks(&r, top, &mut level)?;
        let t = item.as_table_like().ok_or_else(|| r.fail(item.span(), "pool must be a table: [pool]"))?;
        r.only(t, &["rooms", "length", "first", "last", "closed_by"], "[pool]")?;
        let text = |key: &str, why: &str| -> Result<String> { t.get(key).and_then(Item::as_str).filter(|v| !v.trim().is_empty()).map(str::to_string).ok_or_else(|| r.fail(t.get(key).and_then(Item::span).or(item.span()), format!("[pool] needs {key} = \"...\": {why}"))) };
        let rooms = text("rooms", "the rooms' folder in the game, rooms/crypt")?;
        let length = match t.get("length") {
            None => return Err(r.fail(item.span(), "[pool] needs length = [6, 9]: how many rooms its path has, from, to")),
            Some(i) => {
                let wrong = || r.fail(i.span(), "length must be two whole numbers, from 2 up, the first not more than the second: [6, 9]");
                let list = i.as_array().filter(|a| a.len() == 2).ok_or_else(wrong)?;
                let v: Vec<u32> = list.iter().map(|v| v.as_integer().filter(|n| (2..=200).contains(n)).map(|n| n as u32)).collect::<Option<_>>().ok_or_else(wrong)?;
                if v[0] > v[1] {
                    return Err(wrong());
                }
                [v[0], v[1]]
            }
        };
        let (first, last) = (text("first", "the tag of the room it begins with")?, text("last", "the tag of the room it ends with")?);
        let closed_by = text("closed_by", "the block a doorway left over is closed with")?;
        if !level.blocks.iter().any(|b| b.name == closed_by) {
            return Err(r.fail(t.get("closed_by").and_then(Item::span), format!("closed_by = \"{closed_by}\": no such block in its [blocks]")));
        }
        level.pool = Some(super::pool::Pool { rooms, length, first, last, closed_by });
        return Ok((level, Legend::default()));
    }
    let (size, size_item) = r.size(top, "the grid's cells", "size must be at least one cell each way")?;
    if (size.x as i64) * (size.y as i64) * (size.z as i64) > 1 << 26 {
        return Err(r.fail(size_item.span(), "the grid is too big: 67108864 cells at most"));
    }
    if let Some(why) = crate::world::too_big(size.as_i64vec3() * n as i64) {
        return Err(r.fail(size_item.span(), format!("the level of {why} (its cells times block = {n})")));
    }
    let view = match top.get("view") {
        None => None,
        Some(item) => Some(match item.as_str() {
            Some("above") => View::Above,
            Some("front") => View::Front,
            _ => return Err(r.fail(item.span(), "view must be \"above\" or \"front\" (which way the layers read)")),
        }),
    };
    let mut level = GridLevel::new(n, size);
    read_blocks(&r, top, &mut level)?;
    // A room's tags and doorways (a pool's room).
    if let Some(i) = top.get("tags") {
        let wrong = || r.fail(i.span(), "tags must be words in quotes, [\"start\"]");
        level.tags = i.as_array().ok_or_else(wrong)?.iter().map(|v| v.as_str().filter(|t| !t.trim().is_empty()).map(str::to_string)).collect::<Option<_>>().ok_or_else(wrong)?;
    }
    if let Some(item) = top.get("doorway") {
        for t in vvx::tables(item).ok_or_else(|| r.fail(item.span(), "doorway must be tables: [[doorway]]"))? {
            r.only(t, &["at", "facing", "width", "height"], "a doorway")?;
            let span = t.iter().filter_map(|(_, v)| v.span()).min_by_key(|s| s.start);
            let at = t.get("at").map(|i| r.ints(i, "at")).transpose()?.ok_or_else(|| r.fail(span.clone(), "a doorway needs at = [x, y, z]: its opening's lowest cell"))?;
            let facing = match t.get("facing").and_then(Item::as_str) {
                Some(w) => Way::of_name(w).ok_or_else(|| r.fail(t.get("facing").and_then(Item::span), "facing must be \"north\", \"east\", \"south\" or \"west\""))?,
                None => return Err(r.fail(span, "a doorway needs facing = \"west\": the way it opens out")),
            };
            let cells = |key: &str| t.get(key).map_or(Ok(1), |i| r.whole(i, key, 1..=64).map(|v| v as i32));
            let door = super::pool::Doorway { at, facing, width: cells("width")?, height: cells("height")? };
            level.doorways.push(door);
        }
    }
    // Models scattered over the blocks.
    if let Some(item) = top.get("scatter") {
        level.scatter = super::scatter::read(&r, item, &level.blocks)?;
    }
    // The legend: sign -> (block's number, turn).
    let mut legend = Legend { view, signs: Vec::new() };
    let mut cells_of: Vec<(String, Cell)> = Vec::new();
    let mut width = 0;
    if let Some(item) = top.get("legend") {
        let table = item.as_table_like().ok_or_else(|| r.fail(item.span(), "legend must be a table of signs"))?;
        for (sign, entry) in table.iter() {
            r.sign(sign, entry, &mut width)?;
            let (block, turn, variant) = match (entry.as_str(), entry.as_table_like()) {
                (Some(name), _) => (name.to_string(), 0, 0),
                (None, Some(t)) => {
                    r.renamed(t, &[("turn", "orientation")], &format!("the legend's '{sign}'"))?;
                    r.only(t, &["block", "orientation", "variant"], &format!("the legend's '{sign}'"))?;
                    let variant = match t.get("variant") {
                        None => 0,
                        Some(i) => r.whole(i, "variant", 1..=255)? as u8,
                    };
                    let name = t.get("block").and_then(Item::as_str).ok_or_else(|| r.fail(entry.span(), format!("the legend's '{sign}' needs block = \"name\"")))?;
                    let turn = match t.get("orientation") {
                        None => 0,
                        Some(i) => {
                            let v = r.number(i, "orientation")?;
                            if v.fract() != 0.0 || !(0.0..Turn::COUNT as f32).contains(&v) {
                                return Err(r.fail(i.span(), format!("orientation must be a whole number from 0 to {}", Turn::COUNT - 1)));
                            }
                            v as u8
                        }
                    };
                    (name.to_string(), turn, variant)
                }
                _ => return Err(r.fail(entry.span(), format!("the legend's '{sign}' must be a block's name, or {{ block = \"name\", orientation = 1, variant = 2 }}"))),
            };
            let number = level.blocks.iter().position(|b| b.name == block).ok_or_else(|| r.fail(entry.span(), format!("the legend's '{sign}': no block '{block}' in [blocks]")))?;
            cells_of.push((sign.to_string(), Cell { block: number as u16 + 1, turn: Turn::from_number(turn).expect("checked"), variant }));
            legend.signs.push((sign.to_string(), block, turn, variant));
        }
    }
    let width = width.max(1);
    let cells = top.get("cells").ok_or_else(|| anyhow!("no [cells] with the layers of signs (a level of blocks has them; a level of pieces or a landscape leaves `block` out and gives its `size` in voxels)"))?;
    let cells = cells.as_table_like().ok_or_else(|| r.fail(cells.span(), "cells must be a table with its layers: [cells]"))?;
    r.only(cells, &["layers"], "[cells]")?;
    let item = cells.get("layers").ok_or_else(|| anyhow!("[cells] has no layers = \"\"\" ... \"\"\""))?;
    let text = item.as_str().ok_or_else(|| r.fail(item.span(), "layers must be a text between \"\"\" marks"))?;
    let first = r.first_line(item);
    let line = |i: usize| if first > 0 { format!("line {}: ", first + i) } else { String::new() };
    let order = reading_order(size, view.unwrap_or_default());
    let (want_layers, want_rows) = (order.len(), order.first().map_or(0, Vec::len));
    let layers = vvx::layer_list(text, &line, vvx::Room { rows: want_rows, layers: want_layers })?;
    let read_layers: usize = layers.iter().map(|l| l.times).sum();
    let what = match view.unwrap_or_default() {
        View::Above => ("layers up", "rows deep"),
        View::Front => ("layers deep", "rows up"),
    };
    if read_layers != want_layers {
        return Err(r.fail(item.span(), format!("the cells have {read_layers} layers, but a grid {} by {} by {} seen {} has {want_layers} ({})", size.x, size.y, size.z, view.unwrap_or_default().name(), what.0)));
    }
    let known = || cells_of.iter().map(|(s, _)| s.as_str()).collect::<Vec<_>>().join(", ");
    let signs = vvx::SignTable::new(width, cells_of.iter().map(|(s, c)| (s.as_str(), *c)));
    let mut k = 0;
    for layer in &layers {
        if layer.rows.len() != want_rows {
            bail!("{}this layer has {} rows, a layer here has {want_rows} ({})", line(layer.rows[0].0), layer.rows.len(), what.1);
        }
        for _ in 0..layer.times {
            for (r_, &(i, row)) in layer.rows.iter().enumerate() {
                let bytes = row.as_bytes();
                if bytes.len() != size.x as usize * width {
                    let want = if width == 1 { format!("{} cells, a sign each", size.x) } else { format!("{} cells of {width} characters", size.x) };
                    bail!("{}this row has {} characters, a row here is {want}", line(i), bytes.len());
                }
                for (x, sign) in bytes.chunks(width).enumerate() {
                    if sign.iter().all(|&b| b == b'.') {
                        continue;
                    }
                    let cell = signs.get(sign).ok_or_else(|| anyhow!("{}'{}' is no sign of the legend (it has {})", line(i), String::from_utf8_lossy(sign), known()))?;
                    level.cells[order[k][r_][x]] = cell;
                }
            }
            k += 1;
        }
    }
    (level.location, level.persistent) = remembers;
    (level.daylight, level.camera) = (daylight, camera);
    read_terrain(&r, top, &mut level)?;
    read_set_down(&r, top, &mut level)?;
    Ok((level, legend))
}

/// The level's `[terrain]`, if it has one, within its voxels.
fn read_terrain(r: &Reader, top: &toml_edit::Table, level: &mut GridLevel) -> Result<()> {
    if let Some(item) = top.get("terrain") {
        let t = crate::terrain::read(r, item)?;
        crate::terrain::check_room(&t, level.voxels())?;
        level.terrain = Some(t);
    }
    Ok(())
}

/// The line a table of the file begins on (its first field's), 0
/// without a place in the file.
fn line_of_table(r: &Reader, t: &dyn toml_edit::TableLike) -> usize {
    t.iter().filter_map(|(k, v)| t.key(k).and_then(|k| k.span()).or_else(|| v.span())).map(|s| s.start).min().map_or(0, |at| vvx::line_of(r.src, at))
}

/// One light of a thing (`light = {...}`, or one of `lights = [...]`);
/// `span` where its field is, for a mistake without a place of its own.
fn read_light(r: &Reader, l: &dyn toml_edit::TableLike, span: Option<std::ops::Range<usize>>) -> Result<ThingLight> {
    r.only(l, &["at", "radius", "color", "falloff", "cone", "blend", "rotation", "pitch", "shadows", "fog"], "a light")?;
    let at = l.get("at").map(|a| r.ints(a, "a light's at").map(|v| v.to_array())).transpose()?;
    // How it shines, each number in its range (`render::LIGHT_WORDS`).
    let word = |key: &str| -> Result<Option<f64>> {
        let Some(item) = l.get(key) else { return Ok(None) };
        let (_, low, high) = crate::render::LIGHT_WORDS.iter().find(|(w, ..)| *w == key).copied().expect("a word of the light's");
        let v = item.as_float().or_else(|| item.as_integer().map(|i| i as f64)).filter(|v| (low..=high).contains(v));
        v.map(Some).ok_or_else(|| r.fail(item.span(), format!("a light's {key} must be a number from {low} to {high}")))
    };
    let (falloff, cone, blend, rotation, pitch, fog) = (word("falloff")?, word("cone")?, word("blend")?, word("rotation")?, word("pitch")?, word("fog")?);
    let shadows = l
        .get("shadows")
        .map(|item| match (item.as_str(), item.as_bool()) {
            (Some(w), _) => crate::render::LampShadows::read(w).map_err(|e| r.fail(item.span(), format!("a light's shadows: {e}"))),
            (_, Some(on)) => Err(r.fail(item.span(), format!("a light's {}", crate::render::LampShadows::boolean(on)))),
            _ => Err(r.fail(item.span(), format!("a light's shadows must be one of {} ({})", crate::render::LampShadows::list(), crate::render::LampShadows::MEANS))),
        })
        .transpose()?;
    let radius_item = l.get("radius").ok_or_else(|| r.fail(span.clone(), "a light needs radius = N (how far it reaches, voxels)"))?;
    let radius = radius_item.as_float().or_else(|| radius_item.as_integer().map(|i| i as f64)).filter(|v| (*v as f32).is_finite() && *v > 0.0);
    let radius = radius.ok_or_else(|| r.fail(radius_item.span(), "a light's radius must be a number above 0 (voxels)"))?;
    let color = l.get("color").map(|c| file_color(r, c, "a light's color", "a light has no transparency")).transpose()?;
    Ok(ThingLight { at, radius, color, falloff, cone, blend, rotation, pitch, shadows, fog })
}

/// What a level says of remembering (`docs/game-model.md`, "Levels that
/// remember"): the location it belongs to (`location = "station"`) and
/// whether everything it sets down stays as left for the run
/// (`persistent = true`).
fn read_remembers(r: &Reader, top: &toml_edit::Table) -> Result<(Option<String>, bool)> {
    let location = match top.get("location") {
        None => None,
        Some(item) => match item.as_str() {
            Some(name) if !name.trim().is_empty() && name.trim() == name && !name.contains(['\n', '"']) => Some(name.to_string()),
            Some(_) => return Err(r.fail(item.span(), "location is a name, in quotes (location = \"station\"): the levels that say the same name are one location")),
            None => return Err(r.fail(item.span(), "location is a name, in quotes (location = \"station\"): the levels that say the same name are one location")),
        },
    };
    let persistent = match top.get("persistent") {
        None => false,
        Some(item) => item.as_bool().ok_or_else(|| r.fail(item.span(), "persistent must be true or false (true: everything the level sets down, and its voxels, stay as left for the whole run)"))?,
    };
    Ok((location, persistent))
}

/// The lines of what a level says of remembering, after its size (and
/// view): `location`, `persistent`, each only where set.
fn remembers_text(level: &GridLevel) -> String {
    let mut out = String::new();
    if let Some(l) = &level.location {
        out += &format!("location = {}    # levels of one location are as left while the player stays among them\n", vvx::quoted(l));
    }
    if level.persistent {
        out += "persistent = true     # what it sets down, and its voxels, stay as left for the whole run\n";
    }
    out
}

/// A level's own daylight (`[light]`), each word checked.
/// The level's own camera (`[camera]`): its yaw, a quarter turn.
fn read_camera(r: &Reader, item: &Item) -> Result<LevelCamera> {
    let t = item.as_table_like().ok_or_else(|| r.fail(item.span(), "camera must be a table: [camera] with yaw"))?;
    r.only(t, &["yaw"], "the level's [camera]")?;
    let Some(yaw) = t.get("yaw") else { return Err(r.fail(item.span(), "[camera] needs yaw = 0, 90, 180 or 270 (degrees clockwise seen from above, as c.camera.yaw)")) };
    let v = r.number(yaw, "yaw")?;
    if !matches!(v, 0.0 | 90.0 | 180.0 | 270.0) {
        return Err(r.fail(yaw.span(), format!("yaw = {v}: a level turns its camera by quarter turns, 0, 90, 180 or 270 (degrees clockwise seen from above)")));
    }
    Ok(LevelCamera { yaw: v as i32, line: yaw.span().map_or(0, |s| vvx::line_of(r.src, s.start)) })
}

/// A color in a level's file, as `color::read` reads it: "#rrggbb" or
/// [r, g, b] from 0 to 255 (`why` it takes no fourth value), kept as the
/// file's hex (a fraction rounded, as the picture takes a level's colors).
/// An array on the scale from 0 to 1 says that a level's colors were so
/// before Voxcade 0.7.0.
fn file_color(r: &Reader, c: &Item, what: &str, why: &'static str) -> Result<String> {
    match crate::color::read(crate::color::written_item(c), crate::color::SeeThrough::No(why)) {
        Ok(color) => Ok(match c.as_str() {
            Some(s) => s.to_string(),
            None => color.hex(),
        }),
        Err(e) if e.old_scale => Err(r.fail(c.span(), format!("{what}: {e} (a level's colors were numbers from 0 to 1 before Voxcade 0.7.0; voxcade upgrade rewrites them)"))),
        Err(e) => Err(r.fail(c.span(), format!("{what}: {e}"))),
    }
}

fn read_daylight(r: &Reader, item: &Item) -> Result<Daylight> {
    let t = item.as_table_like().ok_or_else(|| r.fail(item.span(), "light must be a table: [light] with sun, sun_color, ambient, shadow, sky"))?;
    r.only(t, &Daylight::WORDS, "the level's [light]")?;
    let colour = |key: &str| -> Result<Option<String>> { t.get(key).map(|c| file_color(r, c, key, "the daylight has no transparency")).transpose() };
    let sun = match t.get("sun") {
        None => None,
        Some(s) => {
            let [x, y, z] = r.triple(s, "sun")?;
            if z >= 0.0 {
                return Err(r.fail(s.span(), "sun is the way its light travels, [x, y, z] with z below 0 (towards the ground)"));
            }
            // As the file wrote it (an f32 read back as the decimal it was).
            let back = |v: f32| format!("{v}").parse::<f64>().unwrap_or(v as f64);
            Some([back(x), back(y), back(z)])
        }
    };
    let unit = |key: &str| -> Result<Option<f64>> { t.get(key).map(|i| r.fraction(i, key).map(|v| format!("{v}").parse::<f64>().unwrap_or(v as f64))).transpose() };
    Ok(Daylight { sun, sun_color: colour("sun_color")?, ambient: unit("ambient")?, shadow: unit("shadow")?, sky: colour("sky")? })
}

/// A thing's own props (`props = { to = "crypt", locked = true }`), in the
/// file's order, each with its line; `props = {}` is none. Their kind
/// checks them as the game loads (`levels::Made::check_props`).
fn read_props(r: &Reader, item: &Item) -> Result<Vec<Prop>> {
    let t = item.as_table_like().ok_or_else(|| r.fail(item.span(), "props must be a table: props = { to = \"02_crypt\", locked = true }"))?;
    let mut props = Vec::new();
    for (key, value) in t.iter() {
        let span = t.key(key).and_then(|k| k.span()).or_else(|| value.span());
        let line = span.map_or(0, |s| vvx::line_of(r.src, s.start));
        props.push(Prop { key: key.to_string(), value: prop_item(r, value, &format!("props.{key}"))?, line });
    }
    Ok(props)
}

/// A prop's value: a number (at most `vvx::MOST_WHOLE` either way), a
/// string, true or false, or a list or table of those.
fn prop_item(r: &Reader, item: &Item, path: &str) -> Result<toml::Value> {
    match item {
        Item::Value(v) => prop_value(r, v, path),
        Item::Table(t) => Ok(toml::Value::Table(t.iter().map(|(k, v)| Ok((k.to_string(), prop_item(r, v, &format!("{path}.{k}"))?))).collect::<Result<_>>()?)),
        Item::ArrayOfTables(a) => Ok(toml::Value::Array(a.iter().map(|t| prop_item(r, &Item::Table(t.clone()), path)).collect::<Result<_>>()?)),
        Item::None => Err(anyhow!("{path} has no value")),
    }
}

fn prop_value(r: &Reader, v: &toml_edit::Value, path: &str) -> Result<toml::Value> {
    use toml_edit::Value as V;
    let past = |shown: String| r.fail(v.span(), format!("{path} = {shown}: past the limit, {} at most either way", vvx::MOST_WHOLE));
    Ok(match v {
        V::String(s) => toml::Value::String(s.value().clone()),
        V::Boolean(b) => toml::Value::Boolean(*b.value()),
        V::Integer(i) if i.value().abs() > vvx::MOST_WHOLE => return Err(past(i.value().to_string())),
        V::Integer(i) => toml::Value::Integer(*i.value()),
        V::Float(f) if !f.value().is_finite() => return Err(r.fail(v.span(), format!("{path} must be a number"))),
        V::Float(f) if f.value().abs() > vvx::MOST_WHOLE as f64 => return Err(past(f.value().to_string())),
        V::Float(f) => toml::Value::Float(*f.value()),
        V::Datetime(_) => return Err(r.fail(v.span(), format!("{path}: a prop is a number, a string, true or false, or a table of those"))),
        V::Array(a) => toml::Value::Array(a.iter().map(|v| prop_value(r, v, path)).collect::<Result<_>>()?),
        V::InlineTable(t) => toml::Value::Table(t.iter().map(|(k, v)| Ok((k.to_string(), prop_value(r, v, &format!("{path}.{k}"))?))).collect::<Result<_>>()?),
    })
}

/// The things, places and areas of a level's text.
fn read_set_down(r: &Reader, top: &toml_edit::Table, level: &mut GridLevel) -> Result<()> {
    let triple = |t: &dyn toml_edit::TableLike, key: &str, what: &str| -> Result<[i32; 3]> {
        let line = line_of_table(r, t);
        let item = t.get(key).ok_or_else(|| if line > 0 { anyhow!("line {line}: {what} has no {key} = [x, y, z]") } else { anyhow!("{what} has no {key} = [x, y, z]") })?;
        Ok(r.ints(item, key)?.to_array())
    };
    let text = |t: &dyn toml_edit::TableLike, key: &str, what: &str| -> Result<Option<String>> {
        match t.get(key) {
            None => Ok(None),
            Some(item) => match item.as_str() {
                Some(s) if !s.is_empty() => Ok(Some(s.to_string())),
                _ => Err(r.fail(item.span(), format!("{what}'s {key} must be a name in quotes"))),
            },
        }
    };
    if let Some(item) = top.get("thing") {
        for t in vvx::tables(item).ok_or_else(|| r.fail(item.span(), "things must be tables: [[thing]] with kind (or model) and at"))? {
            r.renamed(t, &[("turn", "rotation")], "a thing")?;
            r.only(t, &["name", "kind", "model", "at", "facing", "rotation", "pitch", "roll", "solid", "baked", "shadow_only", "light", "lights", "particles", "scatter", "props", "group"], "a thing")?;
            let line = line_of_table(r, t);
            let here = |why: &str| if line > 0 { anyhow!("line {line}: {why}") } else { anyhow!("{why}") };
            let name = text(t, "name", "a thing")?;
            let kind = text(t, "kind", "a thing")?;
            let model = text(t, "model", "a thing")?;
            if let Some(m) = &model
                && !m.ends_with(&format!(".{}", crate::vvx::EXTENSION))
            {
                return Err(r.fail(t.get("model").and_then(Item::span), format!("model = \"{m}\": a model is a .vvx file of the game")));
            }
            let lights = match (t.get("light"), t.get("lights")) {
                (Some(_), Some(more)) => return Err(r.fail(more.span(), "a thing has light = { ... } (one) or lights = [ ... ] (several), not both")),
                (Some(item), None) => {
                    let l = item.as_table_like().ok_or_else(|| r.fail(item.span(), "light must be a table: light = { at = [0, 0, 10], radius = 60, color = \"#ffd9a0\" }"))?;
                    vec![read_light(r, l, item.span())?]
                }
                (None, Some(item)) => {
                    let tables = vvx::tables(item).ok_or_else(|| r.fail(item.span(), "lights must be a list of lights: lights = [ { at = [0, 0, 10], radius = 60 }, { radius = 120 } ]"))?;
                    if tables.is_empty() {
                        return Err(r.fail(item.span(), "lights = [] holds no light: leave it out, or give one (light = { radius = 60 })"));
                    }
                    tables.into_iter().map(|l| read_light(r, l, item.span())).collect::<Result<Vec<_>>>()?
                }
                (None, None) => Vec::new(),
            };
            let solid = match t.get("solid") {
                None => false,
                Some(item) => item.as_bool().ok_or_else(|| r.fail(item.span(), "solid must be true or false"))?,
            };
            let shadow_only = match t.get("shadow_only") {
                None => false,
                Some(item) => item.as_bool().ok_or_else(|| r.fail(item.span(), "shadow_only must be true or false"))?,
            };
            let facing = match (t.get("facing"), t.get("rotation")) {
                (Some(_), Some(turn)) => return Err(r.fail(turn.span(), "a thing faces a way (facing = \"south\") or has a rotation (rotation = 30), not both")),
                (Some(f), None) => match f.as_str().and_then(Way::of_name) {
                    Some(w) => Some(Facing::Way(w)),
                    None => return Err(r.fail(f.span(), "facing must be \"north\", \"east\", \"south\" or \"west\" (or rotation = degrees, where the game rotates things freely)")),
                },
                (None, Some(turn)) => match turn.as_float().or_else(|| turn.as_integer().map(|i| i as f64)).filter(|v| v.is_finite() && v.abs() <= 1e6) {
                    Some(v) => Some(Facing::Turn(v)),
                    None => return Err(r.fail(turn.span(), "rotation must be degrees clockwise seen from above (north 0, east 90, south 180, west 270)")),
                },
                (None, None) => None,
            };
            // Tipped: degrees, a piece's with a model only.
            let mut tips = [0.0; 2];
            for (k, key) in ["pitch", "roll"].into_iter().enumerate() {
                let Some(item) = t.get(key) else { continue };
                tips[k] = match item.as_float().or_else(|| item.as_integer().map(|i| i as f64)).filter(|v| v.is_finite() && v.abs() <= 1e6) {
                    Some(v) => v,
                    None => return Err(r.fail(item.span(), format!("{key} must be degrees ({})", if k == 0 { "its nose up: 90 lays it on its back" } else { "its right side down: 90 lays it on its right side" }))),
                };
                if model.is_none() {
                    return Err(r.fail(item.span(), format!("{key} tips a model: a piece with model = \"...\" (a thing of a kind or a light alone has none to tip)")));
                }
            }
            let [pitch, roll] = tips;
            let light = lights.first();
            let kind = match (kind, &model, &light) {
                (Some(k), None, _) if k == PIECE && light.is_none() => return Err(here("a piece is a model set down (model = \"room/stove.vvx\") or a light (light = { radius = 60 })")),
                (Some(k), _, _) if k == PIECE => k,
                (Some(k), Some(_), _) => return Err(here(&format!("kind = \"{k}\" and a model: a thing of a kind has its kind's model (c.things.{k}.model); a model alone is a piece, set down as it is"))),
                (Some(k), None, Some(_)) => return Err(here(&format!("kind = \"{k}\" with a light: lights are pieces' so far (a light alone, or a model with its light)"))),
                (Some(k), None, None) => k,
                (None, Some(_), _) | (None, None, Some(_)) => PIECE.to_string(),
                (None, None, None) => return Err(here("a thing needs kind = \"name\" (a kind of c.things), model = \"file.vvx\" (a piece) or a light")),
            };
            let baked = match t.get("baked") {
                None => false,
                Some(item) => item.as_bool().ok_or_else(|| r.fail(item.span(), "baked must be true or false"))?,
            };
            if baked && (kind != PIECE || model.is_none() || !lights.is_empty() || shadow_only) {
                return Err(here("baked = true is a piece's with a model and no light: its voxels become the level's"));
            }
            if baked && (pitch % 90.0 != 0.0 || roll % 90.0 != 0.0) {
                return Err(here("a baked piece lies in quarter turns: its pitch and roll 0, 90, 180 or 270"));
            }
            if solid && model.is_none() {
                return Err(here(if kind == PIECE { "solid = true needs a model: a light alone has no voxels to hold anything up" } else { "solid = true is a piece's (a model set down); a thing of a kind is held up or stopped by its rules" }));
            }
            if shadow_only && model.is_none() {
                return Err(here(if kind == PIECE { "shadow_only = true needs a model: a light alone has no voxels to cast a shadow" } else { "shadow_only = true is a piece's (a model set down); a thing of a kind is drawn by its rules" }));
            }
            if shadow_only && !lights.is_empty() {
                return Err(here("shadow_only = true and a light: a piece that is not drawn would shine from nowhere; set the light down as a light alone (a [[thing]] with light = { ... } and no model)"));
            }
            if let Some(other) = name.as_ref().and_then(|n| level.things.iter().find(|o| o.name.as_ref() == Some(n))) {
                return Err(here(&format!("a second thing called '{}' (the first is on line {}): a name is one thing's", name.as_deref().unwrap_or_default(), other.line)));
            }
            let scatter = match t.get("scatter") {
                None => None,
                Some(i) => match i.as_integer() {
                    Some(v) if (1..=vvx::MOST_WHOLE).contains(&v) => Some(v as u32),
                    _ => return Err(r.fail(i.span(), "scatter must be the number of the terrain's scatter rule that set it down, from 1")),
                },
            };
            let props = match t.get("props") {
                None => Vec::new(),
                Some(item) => read_props(r, item)?,
            };
            // The editor's group: a name in quotes, nothing to the game.
            let group = text(t, "group", "a thing")?;
            if let Some(g) = &group
                && (g.trim() != g || g.contains(['"', '\\']) || g.chars().any(char::is_control))
            {
                return Err(r.fail(t.get("group").and_then(Item::span), "a thing's group must be a name in quotes, no spaces at its ends, no quotes or backslashes (group = \"forest\")"));
            }
            // Voxels it sends flying: a piece's, its words the emitter's.
            let particles = match t.get("particles") {
                None => None,
                Some(item) => {
                    let toml::Value::Table(table) = prop_item(r, item, "particles")? else { return Err(r.fail(item.span(), "particles must be a table: particles = { rate = 6, color = \"#ffb040\", rise = 20 }")) };
                    crate::sim::Emitter::from_toml(&table).map_err(|why| r.fail(item.span(), format!("particles: {why}")))?;
                    if kind != PIECE {
                        return Err(r.fail(item.span(), format!("particles on a thing of a kind: they are its kind's (c.things.{kind}.particles); in a level's file a piece's (a model or a light set down)")));
                    }
                    if baked || shadow_only {
                        return Err(r.fail(item.span(), "particles come from a piece that stands in the level: not from a baked one (its voxels are the level's) nor one only casting a shadow"));
                    }
                    Some(table)
                }
            };
            if !props.is_empty() && kind == PIECE {
                return Err(r.fail(t.get("props").and_then(Item::span), "props need a kind: a piece (a model or a light set down) has none to declare them (c.things.NAME.props); a thing with props has kind = \"NAME\""));
            }
            level.things.push(Thing { kind, at: triple(t, "at", "a thing")?, name, model, facing, pitch, roll, lights, particles, solid, baked, shadow_only, scatter, props, group, line });
        }
    }
    if let Some(item) = top.get("place") {
        for t in vvx::tables(item).ok_or_else(|| r.fail(item.span(), "places must be tables: [[place]] with name and at"))? {
            r.only(t, &["name", "at", "facing"], "a place")?;
            let name = t.get("name").and_then(Item::as_str).ok_or_else(|| anyhow!("a place has no name = \"name\""))?;
            let (facing, named) = match t.get("facing") {
                None => (None, false),
                Some(f) if f.as_str().is_some() => match f.as_str().and_then(Way::of_name) {
                    Some(w) => (Some(w.pair()), true),
                    None => return Err(r.fail(f.span(), "facing must be \"north\", \"east\", \"south\" or \"west\", or two whole numbers, like [0, -1]")),
                },
                Some(f) => {
                    let wrong = || r.fail(f.span(), "facing must be two whole numbers, like [0, -1], or a way's name (\"south\")");
                    let a = f.as_array().filter(|a| a.len() == 2).ok_or_else(wrong)?;
                    let v: Vec<i64> = a.iter().map(|v| v.as_integer().filter(|v| v.abs() <= vvx::MOST_WHOLE).ok_or_else(wrong)).collect::<Result<_>>()?;
                    (Some([v[0] as i32, v[1] as i32]), false)
                }
            };
            level.places.push(Place { name: name.to_string(), at: triple(t, "at", "a place")?, facing, named, line: line_of_table(r, t) });
        }
    }
    if let Some(item) = top.get("area") {
        for t in vvx::tables(item).ok_or_else(|| r.fail(item.span(), "areas must be tables: [[area]] with name, at and size"))? {
            r.only(t, &["name", "at", "size"], "an area")?;
            let line = line_of_table(r, t);
            let here = |why: &str| if line > 0 { anyhow!("line {line}: {why}") } else { anyhow!("{why}") };
            let name = text(t, "name", "an area")?.ok_or_else(|| here("an area has no name = \"name\""))?;
            let size = triple(t, "size", "an area")?;
            if size.iter().any(|s| *s < 1) {
                return Err(r.fail(t.get("size").and_then(Item::span), "an area's size must be at least one voxel each way"));
            }
            if let Some(other) = level.areas.iter().find(|a| a.name == name) {
                return Err(here(&format!("a second area called '{name}' (the first is on line {}): a name is one area's", other.line)));
            }
            level.areas.push(Area { name, at: triple(t, "at", "an area")?, size, line });
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A level of blocks with every sort of cell: two kinds, a block
    /// lying turned, empty cells, rows and layers that repeat.
    fn blocks(size: IVec3) -> GridLevel {
        let mut lv = GridLevel::new(4, size);
        lv.blocks.push(BlockEntry { name: "rock".into(), kind: Kind::Solid });
        lv.blocks.push(BlockEntry { name: "rope".into(), kind: Kind::Ladder });
        for z in 0..size.z {
            for y in 0..size.y {
                for x in 0..size.x {
                    let block = if z == 0 { 1 } else if x == 2 { 2 } else { 0 };
                    let turn = if x == size.x - 1 && z == 0 { 17 } else { 0 };
                    let i = lv.index(IVec3::new(x, y, z)).unwrap();
                    lv.cells[i] = Cell { block, turn: Turn::from_number(turn).unwrap(), variant: 0 };
                }
            }
        }
        lv.things.push(Thing::new("hero", [4, 4, 4]));
        lv
    }

    /// Without the lines things, places and areas were read on.
    fn unlined(mut lv: GridLevel) -> GridLevel {
        lv.things.iter_mut().for_each(|t| t.line = 0);
        lv.places.iter_mut().for_each(|p| p.line = 0);
        lv.areas.iter_mut().for_each(|a| a.line = 0);
        lv
    }

    /// A level of blocks, seen from above or from the front, reads back as
    /// written and is written again the same to the byte: its signs (an
    /// orientation a sign of its own), repeats and its things.
    #[test]
    fn a_level_of_blocks_reads_back_and_writes_the_same() {
        for (size, view) in [(IVec3::new(5, 4, 3), View::Above), (IVec3::new(5, 2, 6), View::Front)] {
            let lv = blocks(size);
            let text = write(&lv, &Legend::default());
            assert!(text.contains(&format!("view = \"{}\"", view.name())), "{text}");
            assert!(text.contains("= { block = \"rock\", orientation = 17 }"), "{text}");
            assert!(text.contains(" *"), "rows or layers repeated: {text}");
            let (back, legend) = read(&text).unwrap();
            assert_eq!(unlined(back.clone()), lv, "{text}");
            assert_eq!(write(&back, &legend), text, "written again the same");
        }
    }

    /// More pairs of block and orientation than one sign a cell holds take
    /// two signs a cell, and read back.
    #[test]
    fn many_pairs_take_two_signs_a_cell() {
        let mut lv = GridLevel::new(2, IVec3::new(48, 2, 1));
        lv.blocks.push(BlockEntry { name: "rock".into(), kind: Kind::Solid });
        lv.blocks.push(BlockEntry { name: "moss".into(), kind: Kind::Decor });
        for x in 0..48 {
            for (y, block) in [(0, 1), (1, 2)] {
                let i = lv.index(IVec3::new(x, y, 0)).unwrap();
                lv.cells[i] = Cell { block, turn: Turn::from_number(x as u8).unwrap(), variant: 0 };
            }
        }
        let text = write(&lv, &Legend::default());
        let (back, legend) = read(&text).unwrap();
        assert!(legend.signs.iter().all(|(s, ..)| s.len() == 2) && legend.signs.len() == 96, "{text}");
        assert_eq!(unlined(back.clone()), lv);
        assert_eq!(write(&back, &legend), text);
    }

    /// The repo's levels are read and kept to the byte (`rewrite` of an
    /// unchanged level), and what the writer makes of them reads back as
    /// the same level.
    #[test]
    fn the_games_levels_read_back_and_are_kept_to_the_byte() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let mut seen = 0;
        for game in ["games/voxkeep", "games/bunnyfarm"] {
            for entry in std::fs::read_dir(root.join(game).join("levels")).unwrap() {
                let path = entry.unwrap().path();
                if path.extension().is_none_or(|e| e != "toml") {
                    continue;
                }
                let src = std::fs::read_to_string(&path).unwrap();
                let (lv, legend) = read(&src).unwrap();
                assert_eq!(rewrite(&src, &lv, &lv, &legend), src, "{}", path.display());
                let again = write(&lv, &legend);
                assert_eq!(unlined(read(&again).unwrap().0), unlined(lv), "{}", path.display());
                seen += 1;
            }
        }
        assert!(seen >= 7, "the levels were found ({seen})");
    }

    /// A rewrite touches only the lines of what changed: a thing moved is
    /// its `at` line, a place gone its lines and its comment, a cell
    /// changed the grid; the comments and the rest stay to the character.
    #[test]
    fn a_rewrite_changes_only_its_lines() {
        let mut src = write(&blocks(IVec3::new(5, 4, 3)), &Legend::default());
        src = src.replace("[[thing]]\n", "# The hero starts here.\n[[thing]]   # him\n");
        src += "\n# A place to go.\n[[place]]\nname = \"door\"\nat = [1, 2, 3]\n";
        let (was, legend) = read(&src).unwrap();
        let mut now = was.clone();
        now.things[0].at = [6, 4, 4];
        let out = rewrite(&src, &was, &now, &legend);
        let changed: Vec<(&str, &str)> = src.lines().zip(out.lines()).filter(|(a, b)| a != b).collect();
        assert_eq!(changed, [("at = [4, 4, 4]", "at = [6, 4, 4]")], "{out}");
        assert_eq!(src.lines().count(), out.lines().count());
        let mut now = was.clone();
        now.places.clear();
        let out = rewrite(&src, &was, &now, &legend);
        assert_eq!(out, src.replace("\n# A place to go.\n[[place]]\nname = \"door\"\nat = [1, 2, 3]\n", ""), "{out}");
        let mut now = was.clone();
        let i = now.index(IVec3::new(0, 0, 2)).unwrap();
        now.cells[i] = Cell { block: 2, turn: Turn::from_number(0).unwrap(), variant: 0 };
        let out = rewrite(&src, &was, &now, &legend);
        assert!(out.contains("# The hero starts here.\n[[thing]]   # him\n") && out.contains("[blocks]              # blocks/NAME.vvx") && out != src, "{out}");
        assert_eq!(unlined(read(&out).unwrap().0), unlined(now));
    }

    /// Every mistake in a level's text says its line and what is wrong.
    #[test]
    fn mistakes_say_their_line() {
        let src = write(&blocks(IVec3::new(5, 4, 3)), &Legend::default());
        // (what is changed, into what, a piece of the line the mistake is
        // on, words of the mistake)
        let cases = [
            ("format = \"voxcade level 1\"", "format = \"voxcade level 9\"", "level 9", "newer Voxcade"),
            ("rock = \"solid\"", "rock = \"granite\"", "granite", "'granite' is no kind of block"),
            ("view = \"above\"", "view = \"sideways\"", "sideways", "view must be"),
            ("orientation = 17", "orientation = 48", "orientation = 48", "from 0 to 47"),
            ("o = \"rope\"\n", "o = \"rope\"\nq = \"brick\"\n", "q = \"brick\"", "no block 'brick'"),
            ("rrrrR *4", "rrxrR *4", "rrxrR", "'x' is no sign of the legend"),
            ("rrrrR *4", "rrrR *4", "rrrR", "this row has 4 characters"),
            ("rrrrR *4", "rrrrR *5", "rrrrR *5", "that makes 5 rows"),
            ("\n..o.. *4\n\"\"\"", "\n..o.. *4\n\n..o..\n\"\"\"", "..o..\n\"\"\"", "that makes 4 layers"),
            ("\n\n..o.. *4\n\"\"\"", "\n\"\"\"", "layers = \"\"\"", "the cells have 2 layers, but a grid 5 by 4 by 3 seen above has 3"),
            ("kind = \"hero\"", "kind = \"hero\"\nfacing = \"up\"", "facing = \"up\"", "facing must be"),
            ("kind = \"hero\"", "kind = \"hero\"\nspeed = 3", "speed = 3", "'speed' is no field of a thing"),
        ];
        for (from, to, needle, words) in cases {
            assert!(src.contains(from), "{from:?} in {src}");
            let text = src.replacen(from, to, 1);
            let e = read(&text).err().map(|e| e.to_string()).unwrap_or_else(|| panic!("{to:?}: read without a mistake"));
            let at = vvx::line_of(&text, text.find(needle).unwrap_or_else(|| panic!("{needle:?} in {text}")));
            assert!(e.starts_with(&format!("line {at}:")) && e.contains(words), "{to:?}: {e}");
        }
        // Things, places and areas: their own mistakes on their lines.
        let more = |extra: &str| read(&format!("{src}\n{extra}")).err().map(|e| e.to_string()).unwrap_or_default();
        let base = src.lines().count() + 1;
        let e = more("[[area]]\nname = \"a\"\nat = [0, 0, 0]\nsize = [0, 1, 1]\n");
        assert!(e.starts_with(&format!("line {}:", base + 4)) && e.contains("at least one voxel"), "{e}");
        let e = more("[[thing]]\nname = \"x\"\nkind = \"hero\"\nat = [0, 0, 0]\n\n[[thing]]\nname = \"x\"\nkind = \"hero\"\nat = [1, 0, 0]\n");
        assert!(e.starts_with(&format!("line {}:", base + 7)) && e.contains("a second thing called 'x'"), "{e}");
    }

    /// A legend's sign may pin its cells to a variant of the block, read
    /// and written back.
    #[test]
    fn a_legend_pins_a_variant() {
        let text = "format = \"voxcade level 1\"\nblock = 4            # a block is this many voxels each way\nsize = [2, 1, 1]    # cells: across (x), deep (y, 0 in front), up (z)\nview = \"front\"        # each layer the grid seen from the front, the front layer first, its top row first\n\n[blocks]              # blocks/NAME.vvx, each what it is to the game\nstone = \"solid\"\n\n[legend]              # a sign is a block as it lies: its name, or the name and an orientation (0 to 47)\ns = \"stone\"\nt = { block = \"stone\", variant = 2 }\n\n[cells]\nlayers = \"\"\"\nst\n\"\"\"\n";
        let level = GridLevel::from_text(text).unwrap();
        assert_eq!((level.cells[0].variant, level.cells[1].variant), (0, 2));
        assert_eq!(write(&level, &Legend::of_text(text)), text, "written back");
    }
}
