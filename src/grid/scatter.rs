//! Models scattered over a level's blocks (`[[scatter]]`, the RPG world
//! draft §4): a candle on a floor's top by a wall, cobwebs under a
//! ceiling, moss on a wall's side. The words of a terrain's scatter
//! (`model`/`models`, `density`, `apart`, `rotate`, `sink`, `as`), plus `on`
//! (the blocks it goes on), `face` (`top`, `side`, `below`), `near` (only
//! beside these blocks) and `seed`. Placed as the level is built, the same
//! every time, and baked into the world's voxels (`as = "voxels"`, the
//! default; pieces set down by a rule are not built).

use super::*;
use crate::terrain::{Rotate, ScatterAs};
use crate::vvx::{self, Reader};
use toml_edit::Item;
use toml_edit::TableLike;

/// One rule.
#[derive(Clone, Debug, PartialEq)]
pub struct Scatter {
    pub models: Vec<String>,
    /// How many on 100 by 100 voxels of the faces that fit.
    pub density: f64,
    pub on: Vec<String>,
    pub face: Face,
    pub near: Vec<String>,
    pub apart: Option<i32>,
    pub rotate: Option<Rotate>,
    pub sink: Option<i32>,
    pub seed: Option<u64>,
    pub as_: Option<ScatterAs>,
}

/// Which face of a block a rule's models stand on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Face {
    /// Its top, where the cell above is empty: standing on it.
    Top,
    /// A side where the cell beside it is empty: its back to the wall,
    /// facing out.
    Side,
    /// Its underside, where the cell below is empty: hanging, upside down.
    Below,
}

impl Face {
    const ALL: [Face; 3] = [Face::Top, Face::Side, Face::Below];

    fn word(self) -> &'static str {
        match self {
            Face::Top => "top",
            Face::Side => "side",
            Face::Below => "below",
        }
    }
}

/// Where a rule sets one of its models: which, the voxel its pivot goes to
/// (the world's, from the grid's origin), the quarter turns round the
/// upright (clockwise seen from above), and upside down.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Spot {
    pub model: usize,
    pub at: IVec3,
    pub quarters: i32,
    pub hanging: bool,
}

/// The rules of a level's `[[scatter]]` tables, every mistake with its line.
pub(super) fn read(r: &Reader, item: &Item, blocks: &[BlockEntry]) -> Result<Vec<Scatter>> {
    let mut out = Vec::new();
    for t in vvx::tables(item).ok_or_else(|| r.fail(item.span(), "scatter must be tables: [[scatter]]"))? {
        out.push(read_one(r, t, blocks)?);
    }
    Ok(out)
}

fn read_one(r: &Reader, t: &dyn TableLike, blocks: &[BlockEntry]) -> Result<Scatter> {
    r.only(t, &["model", "models", "density", "on", "face", "near", "apart", "rotate", "sink", "seed", "as"], "a scatter rule")?;
    let line = t.iter().filter_map(|(_, v)| v.span()).map(|s| vvx::line_of(r.src, s.start)).min().unwrap_or(0);
    let names = |key: &str, what: &str| -> Result<Vec<String>> {
        let Some(i) = t.get(key) else { return Ok(Vec::new()) };
        let wrong = || r.fail(i.span(), format!("{key} must be {what} in quotes, [\"a\", \"b\"]"));
        let list: Vec<String> = match (i.as_str(), i.as_array()) {
            (Some(s), _) => vec![s.to_string()],
            (None, Some(a)) => a.iter().map(|v| v.as_str().map(str::to_string)).collect::<Option<_>>().ok_or_else(wrong)?,
            _ => return Err(wrong()),
        };
        Ok(list)
    };
    let models = match (t.get("model"), t.get("models")) {
        (Some(_), Some(i)) => return Err(r.fail(i.span(), "a scatter rule has model or models, not both")),
        (None, None) => bail!("line {line}: a scatter rule has no model = \"NAME.vvx\""),
        (Some(_), None) => names("model", "a model's file")?,
        (None, Some(_)) => names("models", "models' files")?,
    };
    if models.is_empty() || models.iter().any(|m| m.trim().is_empty()) {
        bail!("line {line}: a scatter rule's models are files, not empty");
    }
    let on = names("on", "the names of blocks of [blocks]")?;
    if on.is_empty() {
        bail!("line {line}: a scatter rule says the blocks it goes on: on = [\"floor\"]");
    }
    let near = names("near", "the names of blocks of [blocks]")?;
    for name in on.iter().chain(&near) {
        if !blocks.iter().any(|b| &b.name == name) {
            let listed: Vec<&str> = blocks.iter().map(|b| b.name.as_str()).collect();
            bail!("line {line}: a scatter rule names the block '{name}', which [blocks] has not ({})", listed.join(", "));
        }
    }
    let density = match t.get("density") {
        None => bail!("line {line}: a scatter rule has no density = N (how many on 100 by 100 voxels of the faces it goes on)"),
        Some(i) => match i.as_float().or_else(|| i.as_integer().map(|v| v as f64)) {
            Some(v) if (0.0..=10_000.0).contains(&v) => v,
            _ => return Err(r.fail(i.span(), "density must be how many on 100 by 100 voxels, 0 to 10000")),
        },
    };
    let face = match t.get("face") {
        None => Face::Top,
        Some(i) => Face::ALL.into_iter().find(|f| Some(f.word()) == i.as_str()).ok_or_else(|| r.fail(i.span(), "face must be \"top\", \"side\" or \"below\""))?,
    };
    let whole = |key: &str| -> Result<Option<i32>> {
        t.get(key)
            .map(|i| match i.as_integer() {
                Some(v) if (0..=4096).contains(&v) => Ok(v as i32),
                _ => Err(r.fail(i.span(), format!("{key} must be a whole number of voxels, 0 to 4096"))),
            })
            .transpose()
    };
    let rotate = t.get("rotate").map(|i| Rotate::ALL.into_iter().filter(|w| *w != Rotate::Any).find(|w| Some(w.word()) == i.as_str()).ok_or_else(|| r.fail(i.span(), "rotate must be \"quarters\" or \"none\" (a level's voxels stay on the grid)"))).transpose()?;
    let seed = t.get("seed").map(|i| i.as_integer().filter(|v| *v >= 0).map(|v| v as u64).ok_or_else(|| r.fail(i.span(), "seed must be a whole number, 0 or more"))).transpose()?;
    let as_ = match t.get("as") {
        None => None,
        Some(i) if i.as_str() == Some("voxels") => Some(ScatterAs::Voxels),
        Some(i) if i.as_str() == Some("pieces") => return Err(r.fail(i.span(), "as = \"pieces\" is not built for a level of blocks yet: its models are baked into the level's voxels (as = \"voxels\")")),
        Some(i) => return Err(r.fail(i.span(), "as must be \"voxels\"")),
    };
    Ok(Scatter { models, density, on, face, near, apart: whole("apart")?, rotate, sink: whole("sink")?, seed, as_ })
}

/// A rule as its table writes it.
pub(super) fn text(s: &Scatter) -> String {
    let list = |v: &[String]| if v.len() == 1 { vvx::quoted(&v[0]) } else { format!("[{}]", v.iter().map(|m| vvx::quoted(m)).collect::<Vec<_>>().join(", ")) };
    let mut out = "[[scatter]]           # models over the blocks: on their tops, sides or undersides\n".to_string();
    out += &if s.models.len() == 1 { format!("model = {}\n", vvx::quoted(&s.models[0])) } else { format!("models = {}\n", list(&s.models)) };
    out += &format!("density = {}\n", if s.density.fract() == 0.0 { format!("{}", s.density as i64) } else { s.density.to_string() });
    out += &format!("on = {}\n", list(&s.on));
    if s.face != Face::Top {
        out += &format!("face = \"{}\"\n", s.face.word());
    }
    if !s.near.is_empty() {
        out += &format!("near = {}\n", list(&s.near));
    }
    for (key, v) in [("apart", s.apart), ("sink", s.sink)] {
        if let Some(v) = v {
            out += &format!("{key} = {v}\n");
        }
    }
    if let Some(r) = s.rotate {
        out += &format!("rotate = \"{}\"\n", r.word());
    }
    if let Some(seed) = s.seed {
        out += &format!("seed = {seed}\n");
    }
    if s.as_.is_some() {
        out += "as = \"voxels\"\n";
    }
    out
}

/// A hash of a few numbers (SplitMix64's finaliser over each in turn).
fn mix(values: &[u64]) -> u64 {
    let mut z: u64 = 0x9e37_79b9_7f4a_7c15;
    for &v in values {
        z = z.wrapping_add(v).wrapping_add(0x9e37_79b9_7f4a_7c15);
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^= z >> 31;
    }
    z
}

/// Where rule `k` of `level` sets its models (`models` of them), in
/// voxels from the grid's origin: on each face of a block of `on` that
/// fits (the cell past it empty, and one of `near` beside the cell where
/// it names any), as many as its density gives that face's area, at
/// places within it drawn from a hash of the rule, the cell and the count,
/// those nearer than `apart` to one set before left out.
pub fn spots(level: &GridLevel, k: usize, models: usize) -> Vec<Spot> {
    let rule = &level.scatter[k];
    let n = level.n;
    let number = |name: &String| level.blocks.iter().position(|b| &b.name == name).map(|i| i as u16 + 1);
    let on: Vec<u16> = rule.on.iter().filter_map(number).collect();
    let near: Vec<u16> = rule.near.iter().filter_map(number).collect();
    let block_at = |c: IVec3| level.index(c).map_or(0, |i| level.cells[i].block);
    let mut out: Vec<Spot> = Vec::new();
    let seed = rule.seed.unwrap_or(0);
    let per_face = rule.density * (n * n) as f64 / 10_000.0;
    for z in 0..level.size.z {
        for y in 0..level.size.y {
            for x in 0..level.size.x {
                let c = IVec3::new(x, y, z);
                if !on.contains(&block_at(c)) {
                    continue;
                }
                if !near.is_empty() && ![IVec3::X, IVec3::NEG_X, IVec3::Y, IVec3::NEG_Y].iter().any(|&d| near.contains(&block_at(c + d))) {
                    continue;
                }
                // The faces of the cell that fit: the cell past each empty.
                let ways: Vec<IVec3> = match rule.face {
                    Face::Top => vec![IVec3::Z],
                    Face::Below => vec![IVec3::NEG_Z],
                    Face::Side => vec![IVec3::Y, IVec3::NEG_Y, IVec3::X, IVec3::NEG_X],
                };
                for (w, way) in ways.into_iter().enumerate() {
                    let past = c + way;
                    if level.index(past).is_some() && block_at(past) != 0 {
                        continue;
                    }
                    let h = mix(&[seed, k as u64, x as u64, y as u64, z as u64, w as u64]);
                    let whole = per_face.floor() as u64;
                    let more = ((h >> 40) as f64 / (1u64 << 24) as f64) < per_face.fract();
                    for m in 0..whole + more as u64 {
                        let h = mix(&[h, m]);
                        let (u, v) = ((h % n as u64) as i32, ((h >> 16) % n as u64) as i32);
                        let model = ((h >> 32) % models.max(1) as u64) as usize;
                        let low = c * n;
                        let (at, quarters, hanging) = match rule.face {
                            Face::Top => (low + IVec3::new(u, v, n), ((h >> 48) % 4) as i32, false),
                            Face::Below => (low + IVec3::new(u, v, -1), ((h >> 48) % 4) as i32, true),
                            // Its back to the wall, facing out (+y its front).
                            Face::Side => {
                                let (at, q) = match (way.x, way.y) {
                                    (0, 1) => (low + IVec3::new(u, n, v), 0),
                                    (0, -1) => (low + IVec3::new(u, -1, v), 2),
                                    (1, 0) => (low + IVec3::new(n, u, v), 1),
                                    _ => (low + IVec3::new(-1, u, v), 3),
                                };
                                (at, q, false)
                            }
                        };
                        let quarters = match (rule.face, rule.rotate.unwrap_or(Rotate::Quarters)) {
                            (Face::Side, _) | (_, Rotate::Quarters) => quarters,
                            _ => 0,
                        };
                        let at = at - IVec3::Z * rule.sink.unwrap_or(0) * if hanging { -1 } else { 1 };
                        if let Some(apart) = rule.apart
                            && out.iter().any(|o| (o.at - at).as_vec3().length() < apart as f32)
                        {
                            continue;
                        }
                        out.push(Spot { model, at, quarters, hanging });
                    }
                }
            }
        }
    }
    out
}
