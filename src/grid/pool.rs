//! Random levels from a pool of rooms (`[pool]`, the RPG world draft §6):
//! a room is a level of blocks with its doorways (`[[doorway]]`) and tags
//! (`tags = ["start"]`); a pool level names the rooms' folder, how many
//! rooms a run's path has, the tag of the first and of the last, and the
//! block that closes a doorway left over. `lay` joins rooms on one grid,
//! each turned in quarter turns, doorway to doorway, none over another,
//! from a key (the run's seed, the level, the visit): the same key, the
//! same level.

use super::*;

/// A pool level's words (`[pool]`).
#[derive(Clone, Debug, PartialEq)]
pub struct Pool {
    /// The rooms' folder in the game (`rooms/crypt`).
    pub rooms: String,
    /// How many rooms its path has, the first and the last counted: from,
    /// to.
    pub length: [u32; 2],
    /// The tag of the room it begins with and of the one it ends with.
    pub first: String,
    pub last: String,
    /// The block a doorway no room joins is closed with.
    pub closed_by: String,
}

/// A room's doorway: where its opening's lowest cell is, the way it faces
/// out, how many cells wide (along the wall: x for north and south, y for
/// east and west) and high.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Doorway {
    pub at: IVec3,
    pub facing: Way,
    pub width: i32,
    pub height: i32,
}

impl Doorway {
    /// Its opening's cells.
    fn cells(&self) -> Vec<IVec3> {
        let along = match self.facing {
            Way::North | Way::South => IVec3::X,
            Way::East | Way::West => IVec3::Y,
        };
        (0..self.height).flat_map(|z| (0..self.width).map(move |w| self.at + along * w + IVec3::Z * z)).collect()
    }
}

/// The way a doorway faces as a step of cells.
fn step(w: Way) -> IVec3 {
    match w {
        Way::North => IVec3::Y,
        Way::East => IVec3::X,
        Way::South => IVec3::NEG_Y,
        Way::West => IVec3::NEG_X,
    }
}

/// A way turned `q` quarter turns clockwise seen from above.
fn turned_way(w: Way, q: i32) -> Way {
    let i = Way::ALL.iter().position(|v| *v == w).expect("one of the four") as i32;
    Way::ALL[(i + q).rem_euclid(4) as usize]
}

/// A room of the pool as read: its name (its file's stem), its level, its
/// tags.
#[derive(Clone, Debug)]
pub struct Room {
    pub name: String,
    pub level: GridLevel,
}

/// Where a room lies in a pool level as laid: its name and tags, its low
/// corner in voxels from the level's, its bearing (clockwise seen from
/// above, quarter turns).
#[derive(Clone, Debug, PartialEq)]
pub struct RoomPlaced {
    pub name: String,
    pub tags: Vec<String>,
    pub at: IVec3,
    pub rotation: i32,
}

/// A room turned `q` quarter turns clockwise (seen from above): its cells
/// (each block turned along), its things, places, areas and doorways, in
/// its own box from 0.
fn turned_room(level: &GridLevel, q: i32) -> GridLevel {
    let q = q.rem_euclid(4);
    let mut out = level.clone();
    for _ in 0..q {
        out = quarter(&out);
    }
    out
}

/// One quarter turn clockwise: x goes to -y, y to x, about the box.
fn quarter(l: &GridLevel) -> GridLevel {
    let (w, d, h) = (l.size.x, l.size.y, l.size.z);
    let mut out = GridLevel { size: IVec3::new(d, w, h), cells: vec![Cell::default(); l.cells.len()], ..l.clone() };
    let cw = Turn::TURN.inverse();
    for z in 0..h {
        for y in 0..d {
            for x in 0..w {
                let c = l.cells[(x + y * w + z * w * d) as usize];
                let (nx, ny) = (y, w - 1 - x);
                let cell = if c.block == 0 { c } else { Cell { turn: c.turn.then(cw), ..c } };
                out.cells[(nx + ny * d + z * d * w) as usize] = cell;
            }
        }
    }
    let wv = w * l.n;
    let point = |p: [i32; 3]| [p[1], wv - 1 - p[0], p[2]];
    for t in &mut out.things {
        t.at = point(t.at);
        t.facing = t.facing.map(|f| match f {
            Facing::Way(way) => Facing::Way(turned_way(way, 1)),
            Facing::Turn(b) => Facing::Turn((b + 90.0).rem_euclid(360.0)),
        });
        // A light alone faces the world's way (one in a model turns with it).
        if t.model.is_none() {
            for light in &mut t.lights {
                light.rotation = light.rotation.map(|r| (r + 90.0).rem_euclid(360.0));
            }
        }
    }
    for p in &mut out.places {
        p.at = point(p.at);
        p.facing = p.facing.map(|[x, y]| [y, -x]);
    }
    for a in &mut out.areas {
        let far = [a.at[0] + a.size[0] - 1, a.at[1] + a.size[1] - 1, a.at[2]];
        let (p, q) = (point(a.at), point(far));
        a.at = [p[0].min(q[0]), p[1].min(q[1]), a.at[2]];
        a.size = [a.size[1], a.size[0], a.size[2]];
    }
    for door in &mut out.doorways {
        let cells: Vec<IVec3> = door.cells().into_iter().map(|c| IVec3::new(c.y, w - 1 - c.x, c.z)).collect();
        door.facing = turned_way(door.facing, 1);
        door.at = cells.iter().copied().reduce(IVec3::min).unwrap_or(door.at);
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

/// A room as laid out: which, its turn, its low cell, its box's far
/// corner (one past), the doorways (turned) a room joins.
struct Laid {
    room: usize,
    turn: i32,
    at: IVec3,
    level: GridLevel,
    joined: Vec<bool>,
}

impl Laid {
    fn far(&self) -> IVec3 {
        self.at + self.level.size
    }
}

/// Whether two boxes (low, one past high) share a cell.
fn overlap(a: (IVec3, IVec3), b: (IVec3, IVec3)) -> bool {
    a.0.cmplt(b.1).all() && b.0.cmplt(a.1).all()
}

/// The rooms' path for `key`: the first room, then rooms each joined to
/// the last one's open doorway, the last of them tagged last; None where
/// no path of that many fits after some tries.
fn path(pool: &Pool, rooms: &[Room], key: u64) -> Option<Vec<Laid>> {
    let tagged = |tag: &str| -> Vec<usize> { (0..rooms.len()).filter(|&i| rooms[i].level.tags.iter().any(|t| t == tag)).collect() };
    let (firsts, lasts) = (tagged(&pool.first), tagged(&pool.last));
    let middles: Vec<usize> = (0..rooms.len()).filter(|i| !firsts.contains(i) && !lasts.contains(i)).collect();
    let [lo, hi] = pool.length;
    let length = (lo + (mix(&[key, 1]) % (hi.saturating_sub(lo) as u64 + 1)) as u32).max(2) as usize;
    for attempt in 0..24u64 {
        let pick = |list: &[usize], n: u64| list[(mix(&[key, attempt, n]) % list.len() as u64) as usize];
        let first = pick(&firsts, 0);
        let level = rooms[first].level.clone();
        let mut laid = vec![Laid { room: first, turn: 0, at: IVec3::ZERO, joined: vec![false; level.doorways.len()], level }];
        let mut ok = true;
        for k in 1..length {
            let candidates = if k + 1 == length || middles.is_empty() { &lasts } else { &middles };
            let mut placed = None;
            'search: for t in 0..(candidates.len() * 4).max(1) {
                let h = mix(&[key, attempt, k as u64, t as u64]);
                let room = candidates[(h % candidates.len() as u64) as usize];
                let turn = ((h >> 20) % 4) as i32;
                let level = turned_room(&rooms[room].level, turn);
                let prev = laid.last().expect("the first is laid");
                let opens: Vec<usize> = (0..prev.level.doorways.len()).filter(|&d| !prev.joined[d]).collect();
                for &d in &opens {
                    let door = prev.level.doorways[d];
                    // Its cells beyond the opening, in the level's grid.
                    let beyond: Vec<IVec3> = door.cells().into_iter().map(|c| prev.at + c + step(door.facing)).collect();
                    let low = beyond.iter().copied().reduce(IVec3::min).expect("a doorway has cells");
                    for (e, other) in level.doorways.iter().enumerate() {
                        if other.facing != turned_way(door.facing, 2) || other.width != door.width || other.height != door.height {
                            continue;
                        }
                        let at = low - other.at;
                        let boxed = (at, at + level.size);
                        if laid.iter().any(|l| overlap((l.at, l.far()), boxed)) {
                            continue;
                        }
                        let mut joined = vec![false; level.doorways.len()];
                        joined[e] = true;
                        placed = Some((d, Laid { room, turn, at, level, joined }));
                        break 'search;
                    }
                }
            }
            match placed {
                Some((d, next)) => {
                    let n = laid.len();
                    laid[n - 1].joined[d] = true;
                    laid.push(next);
                }
                None => {
                    ok = false;
                    break;
                }
            }
        }
        if ok {
            return Some(laid);
        }
    }
    None
}

/// The pool level `pool` (its blocks there for `closed_by`) laid for
/// `key` from `rooms`: one level of blocks, the rooms' cells, things,
/// areas and scatter rules joined, the doorways no room joins closed; its
/// places the first room's start and the last room's; and where each room
/// lies. None where no path fits.
pub fn lay(level: &GridLevel, rooms: &[Room], key: u64) -> Option<(GridLevel, Vec<RoomPlaced>)> {
    let pool = level.pool.as_ref()?;
    let laid = path(pool, rooms, key)?;
    let low = laid.iter().map(|l| l.at).reduce(IVec3::min)?;
    let high = laid.iter().map(Laid::far).reduce(IVec3::max)?;
    let size = high - low;
    let n = level.n;
    let mut out = GridLevel { blocks: level.blocks.clone(), ..GridLevel::new(n, size) };
    let number = |out: &mut GridLevel, entry: &BlockEntry| -> u16 {
        match out.blocks.iter().position(|b| b.name == entry.name) {
            Some(i) => i as u16 + 1,
            None => {
                out.blocks.push(entry.clone());
                out.blocks.len() as u16
            }
        }
    };
    let closed = level.blocks.iter().position(|b| b.name == pool.closed_by).map(|i| i as u16 + 1);
    let mut placed = Vec::new();
    let count = laid.len();
    for (k, l) in laid.iter().enumerate() {
        let room = &rooms[l.room];
        let at = l.at - low;
        let numbers: Vec<u16> = l.level.blocks.iter().map(|b| number(&mut out, b)).collect();
        let (w, d) = (l.level.size.x, l.level.size.y);
        for (i, c) in l.level.cells.iter().enumerate() {
            if c.block == 0 {
                continue;
            }
            let p = at + IVec3::new(i as i32 % w, (i as i32 / w) % d, i as i32 / (w * d));
            if let Some(j) = out.index(p) {
                out.cells[j] = Cell { block: numbers[c.block as usize - 1], ..*c };
            }
        }
        // The doorways no room joins, closed.
        if let Some(block) = closed {
            for door in l.level.doorways.iter().zip(&l.joined).filter(|(_, joined)| !**joined).map(|(door, _)| door) {
                for c in door.cells() {
                    if let Some(j) = out.index(at + c) {
                        out.cells[j] = Cell { block, ..Cell::default() };
                    }
                }
            }
        }
        let shift = at * n;
        let moved = |p: [i32; 3]| (IVec3::from(p) + shift).to_array();
        for t in &l.level.things {
            let mut t = t.clone();
            t.at = moved(t.at);
            // (A name taken by a room before goes: no prefixes.)
            if t.name.as_ref().is_some_and(|name| out.things.iter().any(|o| o.name.as_ref() == Some(name))) {
                t.name = None;
            }
            out.things.push(t);
        }
        for p in &l.level.places {
            if (k == 0 && p.name == "start") || k + 1 == count {
                let mut p = p.clone();
                p.at = moved(p.at);
                if !out.places.iter().any(|o| o.name == p.name) {
                    out.places.push(p);
                }
            }
        }
        for a in &l.level.areas {
            if !out.areas.iter().any(|o| o.name == a.name) {
                let mut a = a.clone();
                a.at = moved(a.at);
                out.areas.push(a);
            }
        }
        for rule in &l.level.scatter {
            if !out.scatter.contains(rule) {
                out.scatter.push(rule.clone());
            }
        }
        placed.push(RoomPlaced { name: room.name.clone(), tags: room.level.tags.clone(), at: shift, rotation: l.turn * 90 });
    }
    Some((out, placed))
}
