//! Walls for the liquid out of a map seen from above: for each square a floor, or what stands there.

use bevy::math::{IVec2, Vec2, Vec3, Vec3Swizzles};

/// What stands in one square of the map.
#[derive(Clone, Debug, PartialEq)]
pub enum Column {
    /// Solid from here down. Between two such squares the floor goes on evenly.
    Floor(f32),
    /// Solid between each pair of heights, lowest first. None at all lets everything fall through.
    Parts(Vec<[f32; 2]>),
}

/// Squares in the box's own space, one row along x after another. Beyond them it is open.
#[derive(Clone, Debug)]
pub struct Columns {
    pub count: [usize; 2],
    pub side: f32,
    pub corner: Vec2,
    pub all: Vec<Column>,
}

impl Columns {
    fn get(&self, at: IVec2) -> Option<&Column> {
        let count = IVec2::new(self.count[0] as i32, self.count[1] as i32);
        (at.min_element() >= 0 && at.cmplt(count).all()).then(|| &self.all[(at.y * count.x + at.x) as usize])
    }

    fn floor(&self, at: IVec2) -> Option<f32> {
        match self.get(at) {
            Some(Column::Floor(high)) => Some(*high),
            _ => None,
        }
    }

    /// The floor's height between the middles of the squares around.
    fn level(&self, at: Vec2) -> Option<f32> {
        let low = (at - 0.5).floor();
        let part = at - 0.5 - low;
        let mut sum = Vec2::ZERO;
        for corner in [IVec2::ZERO, IVec2::X, IVec2::Y, IVec2::ONE] {
            if let Some(high) = self.floor(low.as_ivec2() + corner) {
                let share = (corner.as_vec2() - (1.0 - part)).abs();
                sum += Vec2::new(high, 1.0) * (share.x * share.y).max(1e-6);
            }
        }
        (sum.y > 0.0).then(|| sum.x / sum.y)
    }

    /// How far the nearest wall is, below zero inside one. Exact up to `reach`, never more than that.
    pub fn away(&self, place: Vec3, reach: f32) -> f32 {
        let at = (place.xz() - self.corner) / self.side;
        let own = at.floor().as_ivec2();
        let floor = self.floor(own).map(|_| self.level(at).expect("its own is there"));
        let solid = |column: Option<&Column>| match column {
            Some(Column::Floor(high)) => vec![[f32::NEG_INFINITY, *high]],
            Some(Column::Parts(parts)) => parts.clone(),
            None => Vec::new(),
        };
        let within = |parts: &[[f32; 2]]| parts.iter().any(|[low, high]| (*low..*high).contains(&place.y));
        let inside = floor.map_or_else(|| within(&solid(self.get(own))), |floor| place.y < floor);
        let mut least = floor.map_or(reach, |floor| (place.y - floor).abs().min(reach));
        let far = (reach / self.side).ceil() as i32;
        for z in -far..=far {
            for x in -far..=far {
                let to = own + IVec2::new(x, z);
                if floor.is_some() && self.floor(to).is_some() {
                    continue;
                }
                let middle = self.corner + (to.as_vec2() + 0.5) * self.side;
                let beside = ((place.xz() - middle).abs() - self.side / 2.0).max(Vec2::ZERO);
                let mut nearest = |[low, high]: [f32; 2]| {
                    let up = (low - place.y).max(place.y - high).max(0.0);
                    least = least.min(beside.extend(up).length());
                };
                let parts = solid(self.get(to));
                if inside {
                    // The way out is through what isn't solid.
                    let ends = parts.iter().flatten().copied();
                    let ends: Vec<f32> =
                        std::iter::once(f32::NEG_INFINITY).chain(ends).chain([f32::INFINITY]).collect();
                    ends.chunks_exact(2).filter(|gap| gap[0] < gap[1]).for_each(|gap| nearest([gap[0], gap[1]]));
                } else {
                    parts.into_iter().for_each(&mut nearest);
                }
            }
        }
        if inside { -least } else { least }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A floor that rises by 0.1 m a square, a hole in it, and beside it a rail 1 m high with a gap.
    #[test]
    fn distances_are_those_to_floor_hole_and_rail() {
        let row = [
            Column::Floor(1.0),
            Column::Floor(1.1),
            Column::Floor(1.2),
            Column::Parts(vec![]),
            Column::Floor(1.2),
            Column::Parts(vec![[f32::NEG_INFINITY, 1.4], [1.8, 2.2]]),
        ];
        let all = (0..9).flat_map(|_| row.clone()).collect();
        let map = Columns { count: [6, 9], side: 0.2, corner: Vec2::ZERO, all };
        let away = |x: f32, y: f32| map.away(Vec3::new(x, y, 0.9), 0.5);
        for (x, y, right) in [
            (0.2, 1.25, 0.2),
            (0.3, 1.0, -0.1),
            (0.7, 1.0, 0.1),
            (0.7, 1.24, 0.108),
            (0.58, 0.5, -0.02),
            (0.9, 1.6, 0.224),
            (1.1, 1.5, 0.1),
            (1.1, 1.3, -0.1),
            (1.1, 1.9, -0.1),
            (1.1, 2.3, 0.1),
            (1.5, 0.5, 0.3),
            (0.1, 4.0, 0.5),
        ] {
            assert!((away(x, y) - right).abs() < 0.002, "{x} {y}: {} and not {right}", away(x, y));
        }
    }
}
