//! One set of clouds under many heights of the sun, so that an engine can mix any hour from two neighbours. What has a
//! sharp shape around the sun is kept apart: a mix of two hours would show two of it.

use crate::{
    Scan, bearing_and_height,
    cube::{Cube, reflections},
    ktx2::{self, Format},
    lum, paint,
    painted::{self, Air, Heaped, Painted, Painter, SUNS, dust_ahead, ice_ahead},
    shore, sun_way, surround,
};
use glam::Vec3;
use serde::Deserialize;
use std::{f32::consts::PI, path::Path};

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Day {
    /// Degrees of the sun above the horizon, rising. A full moon stands opposite.
    heights: Vec<f32>,
    /// Lux of the moon outside the air. A real full one gives about 0.3.
    moon_lux: f32,
    moon_color: Vec3,
    /// What the moon's light does to clear air, compared with the sun's. Eyes and films show a night sky darker than it is.
    moonlit_air: f32,
    /// cd/m² of the sky without sun and moon.
    starlight: Vec3,
}

/// Lux of the sun outside the air.
const SUN_LUX: f32 = 128_000.0;
/// Dots around the whole sky.
const WIDTH: usize = 4096;
/// Below this height of the sun the moon counts, and its glow is the one kept apart.
const MOONRISE: f32 = -4.0;

/// A sun or a moon in the sky of one hour.
struct Shining {
    /// Its number in [`Heaped::suns`].
    n: usize,
    air: Air,
    /// Lux outside the air.
    lux: Vec3,
    clear: f32,
    /// Kept apart, because it is bright.
    apart: bool,
    sunlight: Vec3,
    above: Vec3,
    beside: Vec3,
}

/// What is the same at every hour.
#[derive(Clone, Copy, Default)]
struct Clouds {
    heaped: Heaped,
    wisps: f32,
}

#[derive(Clone, Copy, Default)]
struct Light {
    /// cd/m².
    sky: Vec3,
    /// The same, once multiplied by [`dust_ahead`].
    glow: Vec3,
}

fn light(way: Vec3, clouds: &Clouds, shining: &[Shining], stars: Vec3) -> Light {
    let up = Vec3::new(way.x, way.y.max(0.002), way.z).normalize();
    let eye = painted::eye();
    let (mut sky, mut glow) = (Vec3::ZERO, Vec3::ZERO);
    let wisps = (-0.55 * clouds.wisps).exp();
    let heaped = &clouds.heaped;
    for one in shining {
        let c = up.dot(one.air.sun);
        // From the back to the front.
        let (mut air, mut dust, _) = one.air.apart(eye, up, f32::MAX, 40);
        air *= one.clear;
        if wisps < 1.0 {
            let (before, before_dust, left) = one.air.apart(eye, up, Painter::wisps_far(up) / 1000.0, 16);
            let lit = one.air.sun_on_wisps() * ice_ahead(c) + one.above * 0.08;
            air = air * wisps + (lit * left + before * one.clear) * (1.0 - wisps);
            dust = dust * wisps + before_dust * (1.0 - wisps);
        }
        if heaped.through < 1.0 {
            let (before, before_dust, left) = one.air.apart(eye, up, heaped.far / 1000.0, 20);
            let lit = one.sunlight * heaped.suns[one.n] + one.above * heaped.above + one.beside * heaped.beside;
            air = air * heaped.through + lit * left + before * one.clear * (1.0 - heaped.through);
            dust = dust * heaped.through + before_dust * (1.0 - heaped.through);
        }
        if one.apart {
            glow += dust * one.lux;
        } else {
            air += dust * dust_ahead(c);
        }
        sky += air * one.lux;
    }
    Light { sky: sky + stars * wisps * heaped.through, glow }
}

pub fn cook(name: &str, like: &Painted, day: &Day, size: usize, to: &Path) -> Result<(), String> {
    let heights = &day.heights;
    if !heights.is_sorted() || heights.len() < 2 || heights[0] < -90.0 || heights[heights.len() - 1] > 90.0 {
        return Err("a day needs rising heights of the sun".into());
    }
    let (sun, moon) =
        (|height: f32| sun_way(height.to_radians()), |height: f32| sun_way((180.0 + height).to_radians()));
    // Every light of every hour, brightest things first.
    let mut ways = vec![];
    let hours: Vec<Vec<(usize, bool)>> = heights
        .iter()
        .map(|&height| {
            let mut lights = vec![];
            let mut add = |way: Vec3, is_moon: bool| {
                ways.push(way);
                lights.push((ways.len() - 1, is_moon));
            };
            // Later the sun reaches no air that can be seen.
            if height > -19.0 {
                add(sun(height), false);
            }
            if height < MOONRISE {
                add(moon(height), true);
            }
            lights
        })
        .collect();
    if ways.len() > SUNS {
        return Err(format!("too many heights: {} lights, but at most {SUNS}", ways.len()));
    }
    // Nothing may hang before the sun by day or the moon by night.
    let bare: Vec<Vec3> =
        (hours.iter().flatten().zip(&ways)).filter(|(_, way)| way.y > 0.0).map(|(_, way)| *way).collect();
    let painter = Painter::new(like, ways[ways.len() - 1], &bare);
    let clouds = paint(WIDTH, |way, jitter| {
        let up = Vec3::new(way.x, way.y.max(0.002), way.z).normalize();
        Clouds { heaped: painter.heaped(up, 0.25 + 0.5 * jitter, &ways), wisps: painter.wisps_at(up) }
    });
    println!("{name}: clouds are done");
    let save = |file: &str, bytes: &[u8]| {
        std::fs::create_dir_all(to.join(name)).map_err(|e| e.to_string())?;
        let path = to.join(name).join(file);
        println!("{} {:.2} MB", path.display(), bytes.len() as f32 / 1e6);
        std::fs::write(&path, bytes).map_err(|e| format!("{}: {e}", path.display()))
    };
    let around = |pixels: Vec<Vec3>| Scan { width: WIDTH, height: WIDTH / 2, pixels };
    let sample = |scan: &Scan, way: Vec3| {
        let (bearing, height) = bearing_and_height(way);
        scan.sample(PI + bearing, height)
    };
    let through =
        around(clouds.iter().map(|one| Vec3::splat(one.heaped.through * (-0.55 * one.wisps).exp())).collect());
    let through = Cube::from_fn(size, |way| if way.y > -0.01 { sample(&through, way) } else { Vec3::ZERO });
    save("through.ktx2", &ktx2::write(&[through], Format::Bc6h))?;

    let mut text = String::new();
    for (&height, lights) in heights.iter().zip(&hours) {
        let shining: Vec<Shining> = lights
            .iter()
            .map(|&(n, is_moon)| {
                let air = painter.air.under(ways[n]);
                let (sunlight, above, beside) = air.on_clouds(like);
                let lux = if is_moon { day.moon_color * day.moon_lux } else { Vec3::splat(SUN_LUX) };
                let clear = if is_moon { day.moonlit_air } else { 1.0 };
                Shining { n, air, lux, clear, apart: is_moon == (height < MOONRISE), sunlight, above, beside }
            })
            .collect();
        let mut lit = vec![Light::default(); clouds.len()];
        painted::fill(&mut lit[..WIDTH * WIDTH / 2 * 9 / 16], WIDTH, |i| {
            let way = crate::toward(
                ((i % WIDTH) as f32 + 0.5) / WIDTH as f32,
                ((i / WIDTH) as f32 + 0.5) / (WIDTH / 2) as f32,
            );
            light(way, &clouds[i], &shining, day.starlight)
        });
        let sky = around(lit.iter().map(|one| one.sky).collect());
        let glow = around(lit.iter().map(|one| one.glow).collect());
        drop(lit);
        let towards = shining.iter().find(|one| one.apart).expect("one is kept apart").air.sun;
        let full = Cube::from_fn(256, |way| {
            let way = Vec3::new(way.x, way.y.max(0.0), way.z).normalize();
            sample(&sky, way) + sample(&glow, way) * dust_ahead(way.dot(towards))
        });
        let skylight: Vec3 = full.pixels().filter(|(d, ..)| d.y > 0.0).map(|(d, area, c)| c * area * d.y).sum();
        let average = lum(skylight) / PI;
        let sunlight: Vec3 = shining.iter().map(|one| one.air.sun_on_sea() * one.lux * one.air.sun.y.max(0.0)).sum();
        let (sea, small) = surround(full, skylight + sunlight, average);
        let background = Cube::from_fn(size, |d| {
            let above = if d.y > -0.01 { sample(&sky, d) } else { Vec3::ZERO };
            sea(d).lerp(above / average, shore(d))
        });
        let glow = Cube::from_fn(256, |d| if d.y > -0.03 { sample(&glow, d) * shore(d) / average } else { Vec3::ZERO });
        let levels = small.levels();
        let part = format!("{}{:02.0}", if height < 0.0 { "below" } else { "above" }, height.abs());
        save(&format!("{part}.background.ktx2"), &ktx2::write(&[background], Format::Bc6h))?;
        save(&format!("{part}.glow.ktx2"), &ktx2::write(&[glow], Format::Bc6h))?;
        save(&format!("{part}.reflections.ktx2"), &ktx2::write(&reflections(&levels), Format::Bc6h))?;
        // For whoever wants to know on the processor what shines from where.
        save(&format!("{part}.small.ktx2"), &ktx2::write(&levels[4..5], Format::Rgb9e5))?;
        save(&format!("{part}.diffuse.ktx2"), &ktx2::write(&[levels[2].diffuse(32)], Format::Rgb9e5))?;
        text += &format!(
            "        (height: {height:.1}, lux: {:.5}, nits: {average:.6}, moonlit: {}, files: \"{part}\"),\n",
            lum(skylight),
            height < MOONRISE
        );
    }
    let steps = (-4..40).map(|i| 0.5 * i as f32).chain((10..=45).map(|i| 2.0 * i as f32));
    let sunlight: String = steps
        .map(|height| {
            let part = painter.air.under(sun(height)).sun_on_sea();
            format!("        ({height:.1}, ({:.6}, {:.6}, {:.6})),\n", part.x, part.y, part.z)
        })
        .collect();
    let moon = day.moon_color * day.moon_lux;
    let text = format!(
        "// Written by `cargo run --release -p sky-cooker -- --only {name}`. Change tools/sky-cooker/skies.ron instead.\n(\n    \
         // For each height of the sun: lux on flat ground from the sky alone, and cd/m2 for a 1 in its files. Where it is\n    \
         // moonlit, the glow kept apart is the moon's.\n    hours: [\n{text}    ],\n    \
         // Lux of the sun and the moon outside the air.\n    sun_lux: {SUN_LUX:.0},\n    moon_lux: ({:.4}, {:.4}, {:.4}),\n    \
         // What the air leaves of either at a height.\n    left: [\n{sunlight}    ],\n)\n",
        moon.x, moon.y, moon.z
    );
    let path = to.join(format!("{name}.day.ron"));
    std::fs::write(&path, text).map_err(|e| format!("{}: {e}", path.display()))
}
