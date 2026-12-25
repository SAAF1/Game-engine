//! The slow, exact answer, to compare with.

use crate::{
    Moment, Sails,
    bvh::{Bvh, Triangle},
    matte, point,
};
use glam::Vec3;
use std::f32::consts::PI;

pub struct World<'a> {
    pub triangles: &'a [Triangle],
    pub albedos: &'a [Vec3],
    pub bvh: &'a Bvh,
    pub sails: &'a Sails,
}

impl World<'_> {
    /// Light on a surface from everywhere but the sun itself.
    pub fn light(&self, at: Vec3, normal: Vec3, moment: &Moment, rays: usize, seed: usize) -> Vec3 {
        let mut sum = Vec3::ZERO;
        for ray in 0..rays {
            let (mut from, mut facing, mut kept) = (at, normal, Vec3::ONE);
            for bounce in 0..8 {
                let along = matte(facing, point(ray, seed * 16 + bounce));
                let ship = self.bvh.hit(from, along, 1e4);
                let sail = self.sails.hit(from, along);
                let sail = sail.filter(|(_, d)| ship.is_none_or(|hit| *d < hit.distance));
                let (place, mut normal, albedo, through) = match (ship, sail) {
                    (_, Some((triangle, distance))) => {
                        let normal = self.sails.place.transform_vector3(self.sails.triangles[triangle].cross());
                        (from + along * distance, normal.normalize(), self.sails.albedo, self.sails.through)
                    }
                    (Some(hit), None) => {
                        let triangle = &self.triangles[hit.triangle as usize];
                        let albedo = self.albedos[triangle.material as usize];
                        (from + along * hit.distance, triangle.cross().normalize_or_zero(), albedo, 0.0)
                    }
                    (None, None) => {
                        sum += kept * (moment.sky)(along);
                        break;
                    }
                };
                if normal.dot(along) > 0.0 {
                    normal = -normal;
                }
                kept *= albedo;
                // Whether this path goes on behind the cloth.
                let choice = (point(ray, seed * 16 + bounce + 8).x * 0.999 + ray as f32 * 0.618_034).fract();
                let side = if choice < through { -normal } else { normal };
                let off = place + side * 0.004;
                let slope = side.dot(moment.sun);
                if slope > 0.0
                    && !self.bvh.blocked(off, moment.sun, 1e4)
                    && self.sails.hit(off, moment.sun).is_none()
                {
                    sum += kept * moment.sun_lux * slope / PI;
                }
                (from, facing) = (off, side);
                if kept.max_element() < 0.005 {
                    break;
                }
            }
        }
        sum / rays as f32
    }
}
