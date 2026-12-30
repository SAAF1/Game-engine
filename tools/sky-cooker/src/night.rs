//! A night sky from a formula: the moon in a veil of light, thin clouds with silver edges, and stars. Scans of real nights
//! are too noisy, and most have a town below them.

use crate::{
    Scan, lum, paint,
    painted::{Painted, Painter},
    sun_way, toward,
};
use glam::{IVec2, Vec2, Vec3};
use serde::Deserialize;
use std::f32::consts::PI;

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Night {
    /// Degrees across. The real moon has 0.53, but on a screen it looks smaller than from a deck.
    moon_size: f32,
    /// How much of the sky a thin sheet of clouds covers, from 0 to 1.
    clouds: f32,
    /// Stars above the horizon.
    stars: usize,
    /// Another number, other clouds and stars.
    seed: u32,
}

/// Brightness of the moon's disc, 1 being about the clear sky at the horizon. Little more than white in a picture, or its rim
/// has steps and its dark seas are gone. The light it gives comes from `sun_lux`.
const MOON: f32 = 34.0;
/// Almost grey, as an eye sees it, and not a blue day made dark.
const SKY: Vec3 = Vec3::new(0.78, 0.98, 1.32);
/// Dots around the whole sky, and from straight up to straight down.
const WIDTH: usize = 8192;
const HEIGHT: usize = WIDTH / 2;
/// How bright painted clouds are, compared with the clear sky here.
const MOONLIT: f32 = 24.0;
const MOONLIGHT: Vec3 = Vec3::new(0.93, 1.0, 1.1);

pub(crate) fn random(x: i32, y: i32, seed: u32) -> f32 {
    let mut h =
        (x as u32).wrapping_mul(0x8da6_b343) ^ (y as u32).wrapping_mul(0xd816_3841) ^ seed.wrapping_mul(0xcb1a_b31f);
    h = (h ^ (h >> 15)).wrapping_mul(0x2c1b_3c6d);
    h = (h ^ (h >> 12)).wrapping_mul(0x297a_2d39);
    h ^= h >> 15;
    (h >> 8) as f32 / 16_777_216.0
}

/// Smooth, from 0 to 1.
fn noise(at: Vec2, seed: u32) -> f32 {
    let cell = at.floor();
    let part = at - cell;
    let part = part * part * (3.0 - 2.0 * part);
    let IVec2 { x, y } = cell.as_ivec2();
    let row = |y: i32| random(x, y, seed) * (1.0 - part.x) + random(x + 1, y, seed) * part.x;
    row(y) * (1.0 - part.y) + row(y + 1) * part.y
}

/// About 0.5 on average.
fn billows(mut at: Vec2, seed: u32) -> f32 {
    let (mut sum, mut share) = (0.0, 0.5);
    for octave in 0..7 {
        sum += share * noise(at, seed + octave);
        // Turned a little each time, or the grid shows.
        at = Vec2::new(0.8 * at.x - 0.6 * at.y, 0.6 * at.x + 0.8 * at.y) * 2.07;
        share *= 0.5;
    }
    sum
}

fn smoothstep(low: f32, high: f32, x: f32) -> f32 {
    let x = ((x - low) / (high - low)).clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

impl Night {
    /// How thick the clouds are, 0 being none. They lie in one sheet, so they get flatter toward the horizon.
    fn thickness(&self, way: Vec3) -> f32 {
        let at = Vec2::new(way.x, way.z) / (way.y.max(0.0) + 0.16) * 1.15;
        let bend = Vec2::new(billows(at * 0.9, self.seed + 40), billows(at * 0.9, self.seed + 60)) - 0.5;
        let mass = billows(at * Vec2::new(0.8, 1.25) + 1.6 * bend, self.seed);
        let from = 0.78 - 0.5 * self.clouds;
        3.2 * smoothstep(from, from + 0.33, mass)
    }

    /// Without stars. `moon` is where it stands.
    fn color(&self, way: Vec3, moon: Vec3) -> Vec3 {
        let up = way.y.max(0.0);
        let away = way.angle_between(moon).to_degrees();
        // Air near the horizon is thicker, and so are the last traces of light in it.
        let clear = SKY * (0.17 + 2.0 * (-up / 0.2).exp());
        let halo = MOONLIGHT * (6.0 * (-away / 1.4).exp() + 4.5 * (-away / 5.0).exp() + 0.6 * (-away / 20.0).exp());
        let edge = 0.06;
        let radius = 0.5 * self.moon_size;
        let disc = smoothstep(radius + edge, radius - edge, away);
        // The dark seas on it.
        let side = Vec3::Y.cross(moon).normalize();
        let spot = Vec2::new(way.dot(side), way.dot(moon.cross(side))).to_array().map(|x| x.to_degrees() / radius);
        let seas = 1.0 - 0.62 * smoothstep(0.45, 0.62, billows(Vec2::from(spot) * 1.3 + 9.0, self.seed + 80));
        let thick = self.thickness(way);
        let through = (-1.5 * thick).exp();
        // Thin parts send the light on toward us, most of all near the moon. Thick ones are only grey.
        let silver = 2.2 * through * (1.0 - through) * (0.35 + 17.0 * (-away / 6.0).exp() + 3.4 * (-away / 22.0).exp());
        let grey = SKY.lerp(Vec3::ONE, 0.45) * 0.62 * (1.0 - through);
        clear * through.max(0.12)
            + halo * (0.25 + 0.75 * through)
            + MOONLIGHT * silver
            + grey
            + MOONLIGHT * (MOON * disc * seas * through.powf(0.6))
    }

    /// The whole sky, with the moon in the middle at `elevation` in radians, and `clouds` before it.
    pub fn scan(&self, elevation: f32, clouds: Option<&Painted>) -> Scan {
        let moon = sun_way(elevation);
        let painter = clouds.map(|clouds| Painter::new(clouds, moon, &[moon]));
        let mut pixels = paint(WIDTH, |way, _| self.color(way, moon));
        self.add_stars(&mut pixels, moon);
        if let Some(painter) = painter {
            // Half as fine, which their soft edges don't show.
            let seen = paint(WIDTH / 2, |way, jitter| {
                painter.clouds(Vec3::new(way.x, way.y.max(0.002), way.z).normalize(), jitter)
            });
            for (i, pixel) in pixels.iter_mut().enumerate() {
                let cloud = &seen[i / WIDTH / 2 * (WIDTH / 2) + i % WIDTH / 2];
                let light = Vec3::splat(lum(cloud.light)).lerp(cloud.light, 0.6) * MOONLIGHT * MOONLIT;
                *pixel = *pixel * cloud.through + light;
            }
        }
        Scan { width: WIDTH, height: HEIGHT, pixels }
    }

    fn add_stars(&self, pixels: &mut [Vec3], moon: Vec3) {
        for star in 0..self.stars as i32 {
            let pick = |what: i32| random(star, what, self.seed + 100);
            // Evenly over the dome.
            let height = pick(1).asin();
            let (x, y) = (pick(0) * WIDTH as f32, (0.5 - height / PI) * HEIGHT as f32);
            let way = toward(x / WIDTH as f32, y / HEIGHT as f32);
            // Each step fainter has three times as many. Air, clouds and the moon's light hide the faint ones.
            let bright = 2.4 * pick(2).max(4e-4).powf(-0.62) * (-0.12 / way.y.max(0.01)).exp();
            let bright = bright
                * (-2.6 * self.thickness(way)).exp()
                * smoothstep(3.0, 30.0, way.angle_between(moon).to_degrees());
            let warm = pick(3);
            let color = Vec3::new(0.75 + 0.5 * warm, 0.95, 1.3 - 0.55 * warm);
            // As small as the background can show without flicker.
            let size = 0.045f32.to_radians();
            let reach = (3.0 * size / PI * HEIGHT as f32).ceil() as i32;
            let wide = (reach as f32 / height.cos().max(0.02)).ceil().min(WIDTH as f32 / 2.0 - 1.0) as i32;
            let (row, column) = (y as i32, x as i32);
            for j in (row - reach).max(0)..=(row + reach).min(HEIGHT as i32 / 2) {
                for i in column - wide..=column + wide {
                    let far = toward((i as f32 + 0.5) / WIDTH as f32, (j as f32 + 0.5) / HEIGHT as f32);
                    let far = far.distance(way) / size;
                    let i = i.rem_euclid(WIDTH as i32) as usize;
                    pixels[j as usize * WIDTH + i] += color * bright * (-far * far).exp();
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_moon_outshines_a_dark_sky() {
        let night = Night { moon_size: 1.0, clouds: 0.5, stars: 0, seed: 7 };
        let moon = Vec3::new(0.0, 0.35f32.sin(), -0.35f32.cos());
        let light = |way: Vec3| crate::lum(night.color(way, moon));
        let overhead = light(Vec3::Y);
        assert!(light(moon) > 50.0 * overhead);
        // Far from the moon it is dark on all sides.
        assert!((0..32).all(|i| {
            let (sin, cos) = (i as f32 * 0.09 - 1.4).sin_cos();
            light(Vec3::new(sin, 0.4, cos).normalize()) < 6.0 * SKY.y
        }));
    }
}
