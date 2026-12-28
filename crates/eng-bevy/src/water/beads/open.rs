//! How much of the sky each cell sees, and where: a hold is dark, and water in it mirrors the hold.

use super::field::Room;
use bevy::math::{IVec3, UVec3, Vec3};
use std::f32::consts::TAU;

const RAYS: usize = 32;
/// Cells after which there is nothing more in the way.
const LONG: usize = 60;

/// For each cell the share of the light of an even sky that reaches it from above, last, and how much more comes from
/// each direction, first: from a direction `way` comes about `share + dot(more, way)`.
pub fn opens(room: &Room) -> Vec<[f32; 4]> {
    let ways: Vec<Vec3> = (0..RAYS)
        .map(|i| {
            let high = (i as f32 + 0.5) / RAYS as f32;
            let (sin, cos) = (i as f32 * 0.618_034 * TAU).sin_cos();
            let wide = (1.0 - high * high).sqrt();
            Vec3::new(cos * wide, high, sin * wide)
        })
        .collect();
    let cells = room.cells.as_ivec3();
    let wall = |at: IVec3| room.solid[room.index(at.as_uvec3())];
    let sees = |from: UVec3, way: Vec3| {
        let middle = from.as_vec3() + 0.5;
        for i in 1..LONG {
            let at = (middle + way * i as f32).floor().as_ivec3();
            if at.cmplt(IVec3::ZERO).any() || at.cmpge(cells).any() {
                return true;
            }
            if wall(at) {
                return false;
            }
        }
        true
    };
    let one = |cell: usize| {
        if room.solid[cell] {
            return [0.0; 4];
        }
        let (cell, cells) = (cell as u32, room.cells);
        let from = UVec3::new(cell % cells.x, cell / cells.x % cells.y, cell / (cells.x * cells.y));
        let seen: Vec<_> = ways.iter().filter(|way| sees(from, **way)).collect();
        let share = seen.len() as f32 / RAYS as f32;
        // What the seen directions have more than all together, and three times it for the best straight line.
        let all: Vec3 = ways.iter().sum::<Vec3>() / RAYS as f32;
        let more = 3.0 * (seen.into_iter().sum::<Vec3>() / RAYS as f32 - all * share);
        [more.x, more.y, more.z, share]
    };
    let threads = std::thread::available_parallelism().map_or(1, usize::from);
    let part = room.solid.len().div_ceil(threads).max(1);
    let mut out = vec![[0.0; 4]; room.solid.len()];
    std::thread::scope(|scope| {
        for (n, to) in out.chunks_mut(part).enumerate() {
            scope.spawn(move || to.iter_mut().enumerate().for_each(|(i, to)| *to = one(n * part + i)));
        }
    });
    spread(room, &mut out);
    out
}

/// Walls take what is next to them, or the light would fade toward them.
fn spread(room: &Room, out: &mut [[f32; 4]]) {
    let old = out.to_vec();
    let cells = room.cells.as_ivec3();
    for (cell, to) in out.iter_mut().enumerate().filter(|(cell, _)| room.solid[*cell]) {
        let (n, size) = (cell as i32, cells);
        let at = IVec3::new(n % size.x, n / size.x % size.y, n / (size.x * size.y));
        // Sideways and below first: over a deck it is bright, and the room under it must not be.
        let next = [IVec3::Y, IVec3::X, IVec3::NEG_X, IVec3::Z, IVec3::NEG_Z, IVec3::NEG_Y].map(|by| at + by);
        let free = next.into_iter().filter(|at| at.cmpge(IVec3::ZERO).all() && at.cmplt(cells).all());
        if let Some(from) = free.map(|at| room.index(at.as_uvec3())).find(|cell| !room.solid[*cell]) {
            *to = old[from];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hold_is_dark_but_under_its_hatch() {
        let cells = UVec3::new(20, 20, 20);
        let solid = (0..8000u32).map(|cell| {
            let at = UVec3::new(cell % 20, cell / 20 % 20, cell / 400);
            let hatch = at.x < 5 && at.z < 5;
            at.y == 10 && !hatch || at.y < 10 && (at.x == 19 || at.z == 19 || at.x == 0 || at.z == 0)
        });
        let room = Room { cells, cell: 0.2, solid: solid.collect() };
        let all = opens(&room);
        let share = |x, y, z| all[room.index(UVec3::new(x, y, z))][3];
        assert!(share(10, 15, 10) > 0.9, "on deck");
        assert!(share(16, 2, 16) < 0.12, "in the corner");
        assert!(share(3, 8, 3) > 2.0 * share(16, 8, 16) + 0.2, "under the hatch");
        let under = all[room.index(UVec3::new(10, 6, 3))];
        assert!(under[0] < -0.02, "it comes from the hatch, {under:?}");
    }
}
