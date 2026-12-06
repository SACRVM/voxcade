//! The ways round walls: a field for each standing player, a breadth-first
//! walk over the level's ground in squares of `CELL` voxels from the
//! square the player stands in, made anew only when that player moves to
//! another square. Every fighter going for that player steps down it.
//! Whole numbers and a fixed order of neighbours: every machine walks the
//! same field.

use std::collections::VecDeque;

use glam::{IVec2, Vec3};

use crate::world::World;

/// The side of a square of the field, voxels.
pub const CELL: i32 = 4;

/// How far up or down one square may lie from the next to walk between
/// them, voxels (a step).
const STEP: i32 = 2;

/// Squares further than this many from the player are not walked
/// (unreached): the field reaches as far as any fighter gives up.
const NOT_REACHED: u16 = u16::MAX;

/// The neighbours of a square, in a fixed order: the four sides first,
/// then the corners.
const NEIGHBOURS: [IVec2; 8] = [IVec2::new(0, 1), IVec2::new(1, 0), IVec2::new(0, -1), IVec2::new(-1, 0), IVec2::new(1, 1), IVec2::new(1, -1), IVec2::new(-1, -1), IVec2::new(-1, 1)];

/// One player's field: how many squares from the player each square lies.
#[derive(Clone, Debug)]
pub struct Field {
    /// The square the player stood in as it was made.
    pub from: IVec2,
    size: IVec2,
    steps: Vec<u16>,
}

/// The square a point lies in.
pub fn square(at: Vec3) -> IVec2 {
    IVec2::new((at.x.floor() as i32).div_euclid(CELL), (at.y.floor() as i32).div_euclid(CELL))
}

/// A square no one walks on: uneven (a wall's foot in it).
const UNEVEN: i32 = i32::MAX / 2;

/// The level's ground in squares: each square's height where all its
/// columns stand within a step of each other, else `UNEVEN`. Made once a
/// level, and again when its voxels change (`World::changes`).
#[derive(Clone, Debug)]
pub struct Ground {
    pub changes: u64,
    size: IVec2,
    heights: Vec<i32>,
}

impl Ground {
    pub fn new(world: &World) -> Self {
        let size = IVec2::new((world.size.x + CELL - 1) / CELL, (world.size.y + CELL - 1) / CELL);
        let heights = (0..size.y)
            .flat_map(|y| (0..size.x).map(move |x| IVec2::new(x, y)))
            .map(|s| {
                let tops: Vec<i32> = (0..CELL * CELL).map(|i| IVec2::new(s.x * CELL + i % CELL, s.y * CELL + i / CELL)).filter(|c| c.x < world.size.x && c.y < world.size.y).map(|c| world.column_top(c.x, c.y)).collect();
                let (lo, hi) = tops.iter().fold((i32::MAX, i32::MIN), |(lo, hi), &t| (lo.min(t), hi.max(t)));
                if hi - lo > STEP { UNEVEN } else { hi }
            })
            .collect();
        Self { changes: world.changes(), size, heights }
    }

    fn index(&self, s: IVec2) -> Option<usize> {
        (s.x >= 0 && s.y >= 0 && s.x < self.size.x && s.y < self.size.y).then(|| (s.x + s.y * self.size.x) as usize)
    }

    /// Whether one may walk from square `a` to its neighbour `b`.
    fn walks(&self, a: usize, b: usize) -> bool {
        let (ha, hb) = (self.heights[a], self.heights[b]);
        ha != UNEVEN && hb != UNEVEN && (ha - hb).abs() <= STEP
    }
}

impl Field {
    /// The field from the square `from`, as far as `reach` voxels.
    pub fn new(ground: &Ground, from: IVec2, reach: f32) -> Self {
        let size = ground.size;
        let mut steps = vec![NOT_REACHED; ground.heights.len()];
        let most = (reach / CELL as f32).ceil().clamp(1.0, (NOT_REACHED - 1) as f32) as u16;
        let index = |s: IVec2| ground.index(s);
        let mut queue = VecDeque::new();
        if let Some(i) = index(from) {
            steps[i] = 0;
            queue.push_back(from);
        }
        while let Some(s) = queue.pop_front() {
            let i = index(s).expect("in the field");
            let next = steps[i] + 1;
            if next > most {
                continue;
            }
            for (n, way) in NEIGHBOURS.iter().enumerate() {
                let to = s + *way;
                let Some(j) = index(to) else { continue };
                if steps[j] != NOT_REACHED || !ground.walks(i, j) {
                    continue;
                }
                // A corner only where both sides beside it are open too.
                if n >= 4 {
                    let side = |d: IVec2| index(s + d).is_some_and(|k| ground.walks(i, k));
                    if !side(IVec2::new(way.x, 0)) || !side(IVec2::new(0, way.y)) {
                        continue;
                    }
                }
                steps[j] = next;
                queue.push_back(to);
            }
        }
        Self { from, size, steps }
    }

    fn steps_at(&self, s: IVec2) -> Option<u16> {
        (s.x >= 0 && s.y >= 0 && s.x < self.size.x && s.y < self.size.y).then(|| self.steps[(s.x + s.y * self.size.x) as usize]).filter(|&n| n != NOT_REACHED)
    }

    /// Where to walk from `at` to come nearer the player: the middle of
    /// the neighbouring square fewest steps from it (None: not reached, or
    /// already in the player's square).
    pub fn toward(&self, at: Vec3) -> Option<Vec3> {
        let here = square(at);
        let now = self.steps_at(here)?;
        if now == 0 {
            return None;
        }
        let best = NEIGHBOURS.iter().map(|w| here + *w).filter_map(|s| self.steps_at(s).map(|n| (n, s))).filter(|(n, _)| *n < now).min_by_key(|(n, _)| *n)?;
        let s = best.1;
        Some(Vec3::new((s.x * CELL) as f32 + CELL as f32 * 0.5, (s.y * CELL) as f32 + CELL as f32 * 0.5, at.z))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::IVec3;

    /// A wall with a gap at its end: the field leads round it, not into it.
    #[test]
    fn the_field_leads_round_a_wall() {
        let mut world = crate::sim::tests::flat_world(IVec3::new(64, 64, 16));
        for x in 0..48 {
            for z in 1..10 {
                world.set_raw(IVec3::new(x, 32, z), 1);
            }
        }
        let field = Field::new(&Ground::new(&world), square(Vec3::new(10.0, 50.0, 1.0)), 400.0);
        // From below the wall, the way leads east towards the gap first.
        let mut at = Vec3::new(10.0, 10.0, 1.0);
        let mut went_east = false;
        for _ in 0..80 {
            let Some(next) = field.toward(at) else { break };
            went_east |= next.x > 48.0;
            assert!(square(next).y != 8 || next.x >= 48.0, "never through the wall: {next}");
            at = next;
        }
        assert!(went_east && square(at) == field.from, "it arrived round the wall's end: {at}");
    }
}
