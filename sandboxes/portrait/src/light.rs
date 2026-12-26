//! The lights to judge a man in. The same files go through all of them; nothing about him changes.

use bevy::{
    asset::RenderAssetUsages,
    camera::Exposure,
    light::{CascadeShadowConfigBuilder, GeneratedEnvironmentMapLight},
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat, TextureViewDescriptor, TextureViewDimension},
};
use clap::ValueEnum;

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum Rig {
    /// Low sun from the side.
    Morning,
    /// Low sun on his face, a little from his right.
    Evening,
    /// High, hard sun.
    Noon,
    /// No sun, bright grey sky.
    Overcast,
    /// Night, one lantern an arm's length away.
    Lantern,
    /// Even white light from everywhere: shows the colours alone.
    Flat,
}

struct Sky {
    /// Luminance in cd/m² straight up, at the horizon, and of the ground.
    zenith: Vec3,
    horizon: Vec3,
    ground: Vec3,
    /// Glow round the sun.
    glow: Vec3,
}

/// Direction from the man towards the sun or lantern. He faces +X.
fn towards(azimuth_deg: f32, height_deg: f32) -> Vec3 {
    let (a, h) = (azimuth_deg.to_radians(), height_deg.to_radians());
    Vec3::new(a.cos() * h.cos(), h.sin(), a.sin() * h.cos())
}

/// Lights him and returns the lamp, if there is one.
pub fn spawn(rig: Rig, commands: &mut Commands, images: &mut Assets<Image>, camera: Entity) -> Option<Entity> {
    let (sky, ev100, to_sun) = match rig {
        Rig::Morning => (
            Sky {
                zenith: Vec3::new(900., 1500., 2700.),
                horizon: Vec3::new(4200., 3700., 3300.),
                ground: Vec3::new(700., 560., 420.),
                glow: Vec3::new(9000., 5200., 2300.),
            },
            11.8,
            towards(52., 14.),
        ),
        Rig::Evening => (
            Sky {
                zenith: Vec3::new(1160., 1640., 2550.),
                horizon: Vec3::new(2900., 2600., 2250.),
                ground: Vec3::new(1000., 820., 640.),
                glow: Vec3::ZERO,
            },
            11.8,
            towards(22., 14.),
        ),
        Rig::Noon => (
            Sky {
                zenith: Vec3::new(1700., 3100., 5600.),
                horizon: Vec3::new(6500., 7600., 9000.),
                ground: Vec3::new(4200., 3700., 3000.),
                glow: Vec3::new(9000., 9000., 8000.),
            },
            14.0,
            towards(35., 62.),
        ),
        Rig::Overcast => (
            Sky {
                zenith: Vec3::new(3400., 3600., 3800.),
                horizon: Vec3::new(1500., 1600., 1700.),
                ground: Vec3::new(500., 470., 420.),
                glow: Vec3::ZERO,
            },
            10.9,
            Vec3::Y,
        ),
        Rig::Lantern => (
            Sky {
                zenith: Vec3::new(0.02, 0.03, 0.06),
                horizon: Vec3::new(0.05, 0.06, 0.09),
                ground: Vec3::new(0.03, 0.022, 0.015),
                glow: Vec3::ZERO,
            },
            2.9,
            towards(38., 6.),
        ),
        Rig::Flat => {
            let white = Vec3::splat(1000.);
            (Sky { zenith: white, horizon: white, ground: white, glow: Vec3::ZERO }, 9.0, Vec3::Y)
        }
    };
    let map = images.add(cubemap(&sky, to_sun));
    commands.entity(camera).insert((
        Exposure { ev100 },
        GeneratedEnvironmentMapLight { environment_map: map, intensity: 1.0, ..default() },
    ));
    // What stands behind him: the sky at the horizon, a little darker, so his outline reads.
    let back = sky.horizon * 0.55 / (1.2 * ev100.exp2());
    commands.insert_resource(ClearColor(Color::linear_rgb(back.x, back.y, back.z)));
    commands.insert_resource(GlobalAmbientLight::NONE);

    let sun = |lux: f32, color: Color| {
        (
            DirectionalLight {
                illuminance: lux,
                color,
                shadow_maps_enabled: true,
                // Bevy's 2 cm suits a ship. Here the wing of a nose must cast a shadow.
                shadow_depth_bias: 0.002,
                shadow_normal_bias: 0.8,
                ..default()
            },
            CascadeShadowConfigBuilder {
                num_cascades: 2,
                first_cascade_far_bound: 1.6,
                maximum_distance: 9.0,
                ..default()
            }
            .build(),
            Transform::default().looking_to(-to_sun, Vec3::Y),
        )
    };
    Some(match rig {
        Rig::Morning => commands.spawn(sun(26_000., Color::linear_rgb(1.0, 0.72, 0.44))).id(),
        Rig::Evening => commands.spawn(sun(26_000., Color::linear_rgb(1.0, 0.85, 0.68))).id(),
        Rig::Noon => commands.spawn(sun(95_000., Color::linear_rgb(1.0, 0.95, 0.87))).id(),
        Rig::Overcast | Rig::Flat => return None,
        Rig::Lantern => commands
            .spawn((
                PointLight {
                    intensity: 260.,
                    color: Color::linear_rgb(1.0, 0.50, 0.17),
                    radius: 0.03,
                    range: 12.,
                    shadow_maps_enabled: true,
                    ..default()
                },
                Transform::from_translation(Vec3::Y * 1.45 + to_sun * 1.0),
            ))
            .id(),
    })
}

fn cubemap(sky: &Sky, to_sun: Vec3) -> Image {
    const N: u32 = 64;
    let mut data = Vec::with_capacity((N * N * 6 * 8) as usize);
    for face in 0..6 {
        for y in 0..N {
            for x in 0..N {
                let (u, v) = ((x as f32 + 0.5) / N as f32 * 2. - 1., (y as f32 + 0.5) / N as f32 * 2. - 1.);
                let d = match face {
                    0 => Vec3::new(1., -v, -u),
                    1 => Vec3::new(-1., -v, u),
                    2 => Vec3::new(u, 1., v),
                    3 => Vec3::new(u, -1., -v),
                    4 => Vec3::new(u, -v, 1.),
                    _ => Vec3::new(-u, -v, -1.),
                }
                .normalize();
                // Cubemaps are left-handed.
                let d = Vec3::new(d.x, d.y, -d.z);
                let up = sky.horizon.lerp(sky.zenith, d.y.max(0.).powf(0.55));
                let land = smooth(-0.02, 0.03, -d.y);
                let glow = sky.glow * d.dot(to_sun).max(0.).powi(24);
                let c = (up + glow).lerp(sky.ground, land);
                for part in [c.x, c.y, c.z, 1.0] {
                    data.extend_from_slice(&half(part).to_le_bytes());
                }
            }
        }
    }
    let size = Extent3d { width: N, height: N, depth_or_array_layers: 6 };
    let mut image =
        Image::new(size, TextureDimension::D2, data, TextureFormat::Rgba16Float, RenderAssetUsages::default());
    image.texture_view_descriptor =
        Some(TextureViewDescriptor { dimension: Some(TextureViewDimension::Cube), ..default() });
    image
}

fn smooth(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

/// To 16-bit float. Good for the positive, ordinary numbers used here.
fn half(x: f32) -> u16 {
    if x < 6.2e-5 {
        return 0;
    }
    let bits = x.min(65000.).to_bits();
    ((((bits >> 23) as i32 - 112) << 10) as u16) | ((bits >> 13) & 0x3ff) as u16
}
