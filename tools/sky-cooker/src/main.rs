//! Turns scanned skies, and ones made from formulas, into what the engine needs: a sharp background, a set of ever blurrier reflections and
//! the light for matte surfaces, all without the sun, and the sun's own strength and color as numbers.

mod bc6h;
mod cube;
mod day;
mod ktx2;
mod night;
mod painted;

use clap::Parser;
use cube::{Cube, bearing_and_height, reflections};
use glam::Vec3;
use ktx2::Format;
use serde::Deserialize;
use std::{f32::consts::PI, path::PathBuf, process::ExitCode};

#[derive(Parser)]
struct Args {
    /// The list of skies.
    #[arg(long, default_value = "tools/sky-cooker/skies.ron")]
    list: PathBuf,
    /// Where the downloaded `.hdr` files are.
    #[arg(long, default_value = "out/skies")]
    from: PathBuf,
    #[arg(long, default_value = "assets/skies")]
    to: PathBuf,
    /// Only this sky.
    #[arg(long)]
    only: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Recipe {
    name: String,
    /// Where the scan comes from. The file must have the same name. Left out for one made here.
    #[serde(default)]
    source: String,
    /// Makes one instead of reading a scan. Needs `sun_elevation`, for the moon.
    night: Option<night::Night>,
    /// The same for a day, or for the clouds before a night.
    painted: Option<painted::Painted>,
    /// With `painted`: the same clouds at every hour, for a sun that moves.
    day: Option<day::Day>,
    /// How high the simulation's sun stands, in degrees. The sky is stretched a little to match.
    sun_elevation: Option<f32>,
    /// Sunlight on a surface facing it, and light from the sky alone on flat ground. Scans don't know either:
    /// cameras clip the sun, and nothing in a picture says how bright a 1 is.
    #[serde(default)]
    sun_lux: f32,
    #[serde(default)]
    sky_lux: f32,
    /// Instead of the scan's own, when a cloud hides the sun.
    sun_color: Option<[f32; 3]>,
    /// For what a camera made flat or tinted. Above 1 makes dark clouds darker and bright ones brighter.
    #[serde(default = "one")]
    cloud_contrast: f32,
    /// 0 is gray, 1 the scan's own colors.
    #[serde(default = "one")]
    color: f32,
    #[serde(default = "white")]
    tint: [f32; 3],
    /// Pixels along one side of the background's six faces.
    size: usize,
}

fn one() -> f32 {
    1.0
}

fn white() -> [f32; 3] {
    [1.0; 3]
}

struct Scan {
    width: usize,
    height: usize,
    pixels: Vec<Vec3>,
}

impl Scan {
    fn load(path: &std::path::Path) -> Result<Self, String> {
        let image = image::ImageReader::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let mut image = image;
        image.no_limits();
        let image = image.decode().map_err(|e| format!("{}: {e}", path.display()))?.into_rgb32f();
        let (width, height) = (image.width() as usize, image.height() as usize);
        let pixels = image.as_raw().as_chunks::<3>().0.iter().map(|c| Vec3::from_array(*c)).collect();
        Ok(Self { width, height, pixels })
    }

    /// `right` counts from the left edge.
    fn sample(&self, right: f32, elevation: f32) -> Vec3 {
        let x = (right / (2.0 * PI)).rem_euclid(1.0) * self.width as f32 - 0.5;
        let y = ((0.5 - elevation / PI) * self.height as f32 - 0.5).clamp(0.0, self.height as f32 - 1.0);
        let (x0, y0) = (x.floor(), y.floor());
        let pixel = |dx: f32, dy: f32| {
            let column = (x0 + dx).rem_euclid(self.width as f32) as usize % self.width;
            self.pixels[((y0 + dy) as usize).min(self.height - 1) * self.width + column]
        };
        pixel(0.0, 0.0).lerp(pixel(1.0, 0.0), x - x0).lerp(pixel(0.0, 1.0).lerp(pixel(1.0, 1.0), x - x0), y - y0)
    }

    fn develop(&mut self, recipe: &Recipe) {
        if (recipe.cloud_contrast, recipe.color, recipe.tint) == (1.0, 1.0, white()) {
            return;
        }
        let above = &self.pixels[..self.pixels.len() / 2];
        // The middle in steps of light, which the few brightest pixels don't pull up.
        let middle = (above.iter().map(|c| lum(*c).max(1e-6).ln()).sum::<f32>() / above.len() as f32).exp();
        let tint = Vec3::from_array(recipe.tint);
        for pixel in &mut self.pixels {
            let light = lum(*pixel).max(1e-6);
            let gray = Vec3::splat(light);
            *pixel = gray.lerp(*pixel, recipe.color) * tint * (light / middle).powf(recipe.cloud_contrast - 1.0);
        }
    }

    /// Bearing and elevation of the brightest spot.
    fn sun(&self) -> (f32, f32) {
        let brightest = (0..self.pixels.len()).max_by(|a, b| lum(self.pixels[*a]).total_cmp(&lum(self.pixels[*b])));
        let i = brightest.expect("not empty");
        let (x, y) = ((i % self.width) as f32 + 0.5, (i / self.width) as f32 + 0.5);
        (x / self.width as f32 * 2.0 * PI, (0.5 - y / self.height as f32) * PI)
    }
}

/// Asks for each direction of a painted sky, `width` of them around, down to a bit below the horizon for what blends into
/// it. The second number is random, from 0 to 1.
fn paint<T: Clone + Default + Send>(width: usize, one: impl Fn(Vec3, f32) -> T + Sync) -> Vec<T> {
    let height = width / 2;
    let mut all = vec![T::default(); width * height];
    painted::fill(&mut all[..height * 9 / 16 * width], width, |i| {
        let (x, y) = (i % width, i / width);
        let way = toward((x as f32 + 0.5) / width as f32, (y as f32 + 0.5) / height as f32);
        one(way, night::random(x as i32, y as i32, 3))
    });
    all
}

/// The direction of a place in a painted sky, counted from its upper left corner, each way from 0 to 1.
fn toward(x: f32, y: f32) -> Vec3 {
    let (bearing, height) = ((x - 0.5) * 2.0 * PI, (0.5 - y) * PI);
    Vec3::new(bearing.sin() * height.cos(), height.sin(), -bearing.cos() * height.cos())
}

/// Painted skies have their sun or moon there, in their middle.
fn sun_way(elevation: f32) -> Vec3 {
    Vec3::new(0.0, elevation.sin(), -elevation.cos())
}

/// A night is so dark that one digit after the point says nothing.
fn nits_text(nits: f32) -> String {
    if nits < 10.0 { format!("{nits:.5}") } else { format!("{nits:.1}") }
}

fn lum(c: Vec3) -> f32 {
    c.dot(Vec3::new(0.2126, 0.7152, 0.0722))
}

/// Where in the scan to look for `elevation`, so that the scan's sun ends up at the wanted height. The horizon,
/// what is just above it, and the point overhead stay as they are.
fn stretched(elevation: f32, scan_sun: f32, wanted: f32) -> f32 {
    let share = if elevation <= wanted {
        (elevation / wanted).max(0.0)
    } else {
        ((PI / 2.0 - elevation) / (PI / 2.0 - wanted)).max(0.0)
    };
    elevation + (scan_sun - wanted) * share * share * (3.0 - 2.0 * share)
}

/// Sine of the height at which the haze lets a third of the sky through.
const HAZE: f32 = 0.05;

/// More than this visibly squashes clouds.
const MOST_STRETCH: f32 = 16.0;

fn cook(recipe: &Recipe, args: &Args) -> Result<(), String> {
    recipe.painted.as_ref().map_or(Ok(()), |painted| painted.check())?;
    if let Some(day) = &recipe.day {
        let clouds = recipe.painted.as_ref().ok_or("a day needs `painted` clouds")?;
        return day::cook(&recipe.name, clouds, day, recipe.size, &args.to);
    }
    let mut scan = match (&recipe.night, &recipe.painted, recipe.sun_elevation) {
        (Some(night), clouds, Some(elevation)) => night.scan(elevation.to_radians(), clouds.as_ref()),
        (None, Some(painted), Some(elevation)) => painted.scan(elevation.to_radians()),
        (Some(_), ..) | (_, Some(_), _) => return Err("it needs a sun_elevation, for its sun or moon".into()),
        (None, None, _) => {
            let file = recipe.source.rsplit('/').next().unwrap_or_default();
            let path = args.from.join(file);
            Scan::load(&path).map_err(|e| {
                format!("{e}\ndownload it with: curl --create-dirs -o {} {}", path.display(), recipe.source)
            })?
        }
    };
    // A moon has dark spots, so its brightest point isn't its middle. Where a night puts it is known.
    let made_here = recipe.night.is_some() || recipe.painted.is_some();
    let (turn, scan_sun) = match recipe.sun_elevation {
        Some(elevation) if made_here => (PI, elevation.to_radians()),
        _ => scan.sun(),
    };
    scan.develop(recipe);
    let wanted = recipe.sun_elevation.map(f32::to_radians);
    if let Some(wanted) = wanted
        && (wanted - scan_sun).abs().to_degrees() > MOST_STRETCH
    {
        return Err(format!(
            "its sun is at {:.1} degrees, too far from {:.1}",
            scan_sun.to_degrees(),
            wanted.to_degrees()
        ));
    }
    // From here on the sun is straight ahead, at -z.
    let clear = |d: Vec3| {
        let (bearing, elevation) = bearing_and_height(d);
        let elevation = wanted.map_or(elevation, |wanted| stretched(elevation, scan_sun, wanted));
        scan.sample(turn + bearing, elevation)
    };
    // Sky-only scans have their lowest degrees painted in, often with streaks. Over the sea haze lies there.
    let ring: Vec<Vec3> = (0..64)
        .map(|i| {
            let bearing = |j: i32| (i as f32 + j as f32 / 4.0) / 64.0 * 2.0 * PI;
            let near = (-12..=12).map(|j| {
                let (sin, cos) = bearing(j).sin_cos();
                clear(Vec3::new(sin, HAZE * 2.0, -cos).normalize())
            });
            near.sum::<Vec3>() / 25.0
        })
        .collect();
    let sky = |d: Vec3| {
        let at = bearing_and_height(d).0.rem_euclid(2.0 * PI) / (2.0 * PI) * 64.0;
        let i = at as usize;
        let haze = ring[i % 64].lerp(ring[(i + 1) % 64], at.fract());
        clear(d).lerp(haze, (-(d.y.max(0.0) / HAZE).powi(2)).exp())
    };
    let sharp = Cube::from_fn(recipe.size, |d| if d.y > -0.02 { sky(d) } else { Vec3::ZERO });
    let sun_way = wanted.map(sun_way);

    // What is brighter than the glow around the sun is the sun. It becomes a light, which casts shadows.
    let glow = sun_way.map(|sun| {
        let near =
            sharp.pixels().filter(|(d, ..)| d.y > 0.0 && (4.0..7.0).contains(&d.angle_between(sun).to_degrees()));
        let (sum, area) = near.fold((0.0, 0.0), |(sum, all), (_, area, c)| (sum + lum(c) * area, all + area));
        1.5 * sum / area
    });
    let without_sun = |c: Vec3| glow.map_or(c, |most| c * (most / lum(c).max(1e-9)).min(1.0));
    let mut sunlight = Vec3::ZERO;
    let mut skylight = Vec3::ZERO;
    for (d, area, c) in sharp.pixels().filter(|(d, ..)| d.y > 0.0) {
        sunlight += (c - without_sun(c)) * area;
        skylight += without_sun(c) * area * d.y;
    }
    // Candelas per square metre for a 1 in the scan.
    let nits = recipe.sky_lux / lum(skylight);
    // The scan says which color the sun has, the recipe how strong it is.
    let sunlight = recipe.sun_color.map_or(sunlight, Vec3::from_array);
    let sunlight = sunlight * (recipe.sun_lux / nits / lum(sunlight).max(1e-9));
    // Files hold brightness compared with the average sky.
    let average = lum(skylight) / PI;

    let small = Cube::from_fn(256, |d| without_sun(sharp.sample(Vec3::new(d.x, d.y.max(0.0), d.z).normalize())));
    let from_above = skylight + sun_way.map_or(Vec3::ZERO, |sun| sunlight * sun.y);
    let (sea, light) = surround(small, from_above, average);
    let whole = |d: Vec3, above: Vec3| above.lerp(sea(d) * average, 1.0 - shore(d)) / average;
    // The eye and the lens only need a sun that is far too bright. The real one would drown the picture.
    let most = 400.0 * average;
    let background = Cube::from_fn(recipe.size, |d| {
        let above = if d.y > -0.01 { sky(d) } else { Vec3::ZERO };
        whole(d, above * (most / lum(above).max(1e-9)).min(1.0))
    });
    let levels = light.levels();
    let reflected = reflections(&levels);
    let diffuse = levels[2].diffuse(32);

    let numbers = |v: Vec3| format!("({:.4}, {:.4}, {:.4})", v.x, v.y, v.z);
    let sun_color = sunlight / lum(sunlight).max(1e-9);
    let sun = recipe.sun_elevation.map_or("None".to_string(), |elevation| {
        format!("Some((elevation: {elevation:.2}, lux: {}, color: {}))", recipe.sun_lux, numbers(sun_color))
    });
    let text = format!(
        "// Written by `cargo run --release -p sky-cooker`. Change tools/sky-cooker/skies.ron instead.\n(\n    \
         source: \"{}\",\n    \
         // Lux on flat ground from the sky alone: {}. The scan's brightest spot was at {:.1} degrees.\n    \
         sun: {sun},\n    \
         // cd/m2 for a 1 in the files.\n    nits: {},\n    \
         background: \"{name}.background.ktx2\",\n    reflections: \"{name}.reflections.ktx2\",\n    \
         diffuse: \"{name}.diffuse.ktx2\",\n)\n",
        if made_here { "made by tools/sky-cooker" } else { &recipe.source },
        recipe.sky_lux,
        scan_sun.to_degrees(),
        nits_text(average * nits),
        name = recipe.name,
    );
    let save = |kind: &str, bytes: &[u8]| {
        let path = args.to.join(format!("{}.{kind}", recipe.name));
        println!("{} {:.2} MB", path.display(), bytes.len() as f32 / 1e6);
        std::fs::write(&path, bytes).map_err(|e| format!("{}: {e}", path.display()))
    };
    save("background.ktx2", &ktx2::write(&background.levels(), Format::Bc6h))?;
    save("reflections.ktx2", &ktx2::write(&reflected, Format::Rgb9e5))?;
    save("diffuse.ktx2", &ktx2::write(&[diffuse], Format::Rgb9e5))?;
    save("sky.ron", text.as_bytes())
}

/// How much of the sky, and not of the sea, a direction shows.
fn shore(d: Vec3) -> f32 {
    (d.y / 0.004 + 1.0).clamp(0.0, 1.0)
}

/// The sea below a sky whose lower half was filled from its horizon: a dim body, lit by `from_above`, and a mirror that is
/// better the flatter one looks. And both together. All of it compared with `average`.
fn surround(sky: Cube, from_above: Vec3, average: f32) -> (impl Fn(Vec3) -> Vec3 + Sync, Cube) {
    let levels = sky.levels();
    let blurred = reflections(&levels).into_iter().nth(4).expect("256 has 9 levels");
    let deep = Vec3::new(0.006, 0.03, 0.042);
    let sea = move |d: Vec3| {
        let facing = (-d.y).max(0.0) * 0.85 + 0.15;
        let mirror = 0.02 + 0.98 * (1.0 - facing).powi(5);
        let up = Vec3::new(d.x, -d.y + 0.12, d.z).normalize();
        (blurred.sample(up) * mirror + deep * from_above / PI * (1.0 - mirror)) / average
    };
    let both = Cube::from_fn(levels[0].size, |d| (levels[0].sample(d) / average).lerp(sea(d), 1.0 - shore(d)));
    (sea, both)
}

fn run(args: &Args) -> Result<(), String> {
    let text = std::fs::read_to_string(&args.list).map_err(|e| format!("{}: {e}", args.list.display()))?;
    let options = ron::Options::default().with_default_extension(ron::extensions::Extensions::IMPLICIT_SOME);
    let list: Vec<Recipe> = options.from_str(&text).map_err(|e| format!("{}: {e}", args.list.display()))?;
    let wanted = |r: &&Recipe| args.only.as_ref().is_none_or(|only| r.name == *only);
    list.iter().filter(wanted).try_for_each(|recipe| cook(recipe, args).map_err(|e| format!("{}: {e}", recipe.name)))
}

fn main() -> ExitCode {
    match run(&Args::parse()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(problem) => {
            eprintln!("{problem}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stretching_moves_only_the_sun() {
        let (scan, wanted) = (48f32.to_radians(), 63f32.to_radians());
        assert!((stretched(wanted, scan, wanted) - scan).abs() < 1e-5);
        assert_eq!(stretched(-0.3, scan, wanted), -0.3);
        assert!((stretched(PI / 2.0, scan, wanted) - PI / 2.0).abs() < 1e-5);
        let steps: Vec<f32> = (0..90).map(|d| stretched((d as f32).to_radians(), scan, wanted)).collect();
        assert!(steps.windows(2).all(|w| w[1] > w[0]));
    }
}
