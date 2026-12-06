//! Whether one point sees another over a level's solid voxels: a walk
//! along the line between them in steps of half a voxel, whole numbers
//! of steps, so every machine walks the same cells.

use glam::Vec3;

use crate::world::World;

/// Whether nothing solid of the world (its voxels, its solid pieces and
/// things) lies on the straight line from `from` to `to`; the cells of
/// the ends themselves do not count (an eye in a wall still sees out).
pub fn clear_line(world: &World, from: Vec3, to: Vec3) -> bool {
    let along = to - from;
    let steps = (along.length() * 2.0).ceil() as i32;
    let (start, end) = (from.floor().as_ivec3(), to.floor().as_ivec3());
    (1..steps).all(|i| {
        let cell = (from + along * (i as f32 / steps as f32)).floor().as_ivec3();
        cell == start || cell == end || !world.solid(cell)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::IVec3;

    /// A wall between two points stops the line; beside it, it is clear.
    #[test]
    fn a_wall_stops_the_line_of_sight() {
        let mut world = crate::sim::tests::flat_world(IVec3::new(32, 32, 16));
        for y in 0..16 {
            for z in 0..10 {
                world.set_raw(IVec3::new(16, y, z), 1);
            }
        }
        assert!(!clear_line(&world, Vec3::new(4.5, 4.5, 5.0), Vec3::new(28.5, 4.5, 5.0)), "through the wall");
        assert!(clear_line(&world, Vec3::new(4.5, 24.5, 5.0), Vec3::new(28.5, 24.5, 5.0)), "past its end");
        assert!(clear_line(&world, Vec3::new(4.5, 4.5, 12.0), Vec3::new(28.5, 4.5, 12.0)), "over its top");
    }
}
