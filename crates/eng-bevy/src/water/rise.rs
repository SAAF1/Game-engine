//! Hands to the shaders how far the sea has climbed up the side of each object that stops it.
//!
//! The simulation works that out for every metre of an object's edge, and lets the same water in over it, so what is drawn
//! is what comes aboard. `rise.wesl` gives it its shape. Anything with loose water has it, whatever its hull.

use super::beads::LooseTrail;
use bevy::{prelude::*, render::render_resource::ShaderType};
use eng_sim::Rise;

/// The same as in `rise.wesl`.
const MOST: usize = 8;
const STATIONS: usize = 32;
/// Lower than this nobody can see it, metres.
const LEAST: f32 = 0.02;

#[derive(ShaderType, Clone, Copy, Debug, Default)]
pub struct RiseTerm {
    ship_from_render: Mat4,
    first: f32,
    apart: f32,
    highest: f32,
    widest: f32,
    sides: [Vec4; STATIONS],
}

#[derive(ShaderType, Clone, Copy, Debug, Default)]
pub struct RiseTerms {
    count: u32,
    each: [RiseTerm; MOST],
}

impl RiseTerms {
    /// `placed` tells how to get from Bevy's space into that of an object, by its name, and how far it is from the eye.
    pub fn new(trail: &LooseTrail, time: f64, placed: impl Fn(&str) -> Option<(Mat4, f32)>) -> Self {
        let closest = trail.0.iter().min_by(|a, b| (a.time - time).abs().total_cmp(&(b.time - time).abs()));
        let mut all: Vec<(f32, RiseTerm)> = (closest.iter().flat_map(|step| &step.each))
            .filter_map(|wave| {
                let (from_render, far) = placed(&wave.held.name)?;
                Some((far, RiseTerm::new(&wave.rises, from_render)?))
            })
            .collect();
        all.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut terms = Self { count: all.len().min(MOST) as u32, ..default() };
        terms.each.iter_mut().zip(all).for_each(|(slot, (_, term))| *slot = term);
        terms
    }
}

impl RiseTerm {
    fn new(rises: &[Rise], ship_from_render: Mat4) -> Option<Self> {
        let highest = rises.iter().map(|rise| rise.height).fold(0.0, f32::max);
        if highest < LEAST {
            return None;
        }
        let along = |pick: fn(f32, f32) -> f32| rises.iter().map(|rise| rise.place.z).reduce(pick);
        let (first, last) = along(f32::min).zip(along(f32::max))?;
        let apart = ((last - first) / (STATIONS - 1) as f32).max(0.01);
        // Between two places on the edge, both count.
        let reach = apart.max(1.1);
        let mut sides = [Vec4::ZERO; STATIONS];
        for (n, station) in sides.iter_mut().enumerate() {
            let z = first + n as f32 * apart;
            let side = |sign: f32| {
                let (mut edge, mut height, mut all) = (0.0f32, 0.0, 0.0);
                let near = rises.iter().filter(|rise| rise.place.x * sign > 0.0);
                for (rise, counts) in near.map(|rise| (rise, 1.0 - (rise.place.z - z).abs() / reach)) {
                    if counts > 0.0 {
                        edge += counts * rise.place.x.abs();
                        height += counts * rise.height;
                        all += counts;
                    }
                }
                if all > 0.0 { Vec2::new(edge, height) / all } else { Vec2::ZERO }
            };
            let (left, right) = (side(-1.0), side(1.0));
            *station = Vec4::new(left.x, left.y, right.x, right.y);
        }
        let widest = sides.iter().map(|side| side.x.max(side.z)).fold(0.0, f32::max);
        Some(Self { ship_from_render, first, apart, highest, widest, sides })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A box of 6 by 20 metres, and the sea at its one side.
    fn beside() -> Vec<Rise> {
        let edge = |n: usize| {
            let (sign, z) = (if n < 21 { -1.0 } else { 1.0 }, (n % 21) as f32 - 10.0);
            Rise { place: Vec3::new(3.0 * sign, 2.0, z), out: Vec3::X * sign, height: if n < 21 { 1.5 } else { 0.0 } }
        };
        (0..42).map(edge).collect()
    }

    #[test]
    fn each_side_has_its_own_height() {
        let term = RiseTerm::new(&beside(), Mat4::IDENTITY).unwrap();
        for side in term.sides {
            assert!((side - Vec4::new(3.0, 1.5, 3.0, 0.0)).abs().max_element() < 1e-4, "{side}");
        }
        assert!((term.first + 10.0).abs() < 1e-5 && (term.apart * 31.0 - 20.0).abs() < 1e-4);
    }

    #[test]
    fn a_calm_sea_climbs_nothing() {
        let calm: Vec<_> = beside().into_iter().map(|rise| Rise { height: 0.001, ..rise }).collect();
        assert!(RiseTerm::new(&calm, Mat4::IDENTITY).is_none());
        assert!(RiseTerm::new(&[], Mat4::IDENTITY).is_none());
    }
}
