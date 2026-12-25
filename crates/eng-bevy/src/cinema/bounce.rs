//! Trial of bounced light for the ship, see `eng-light`. On with the environment variable `ENG_BOUNCE=1`.

use super::{Cinema, turn_to_sun};
use crate::{
    look::{Look, sun_direction},
    scene::{SceneData, Thing},
};
use bevy::{
    asset::RenderAssetUsages,
    image::ImageSampler,
    light::{EnvironmentMapLight, IrradianceVolume, LightProbe},
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
use eng_light::{Baked, FACES, Grid, Lamp, Moment, Sails, bake, bvh::Bvh, matte, model::Model, point, sky::Sky};
use eng_sim::Scenario;
use std::time::Instant;

pub(super) struct BouncePlugin;

impl Plugin for BouncePlugin {
    fn build(&self, app: &mut App) {
        let on = resource_exists::<Cinema>.and_then(|| std::env::var_os("ENG_BOUNCE").is_some());
        app.add_systems(PostStartup, prepare.run_if(on))
            .add_systems(PostUpdate, light.run_if(resource_exists::<Bounce>));
    }
}

#[derive(Resource)]
struct Bounce {
    ship: Entity,
    lamp: Lamp<'static>,
    sails: Sails,
    sky: Sky,
    voxels: Handle<Image>,
    count: usize,
}

fn volume(size: [usize; 3], light: &[[Vec3; 6]]) -> Image {
    let [x, y, z] = size;
    let mut data = vec![0u8; x * y * z * 48];
    fill(&mut data, size, light);
    let extent = Extent3d { width: x as u32, height: y as u32 * 2, depth_or_array_layers: z as u32 * 3 };
    let usage = RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD;
    let mut image = Image::new(extent, TextureDimension::D3, data, TextureFormat::Rgba16Float, usage);
    image.sampler = ImageSampler::linear();
    image
}

/// Bevy's order, from its shader: X, Y and Z behind each other, and in each the positive way of facing first.
fn fill(data: &mut [u8], [x, y, z]: [usize; 3], light: &[[Vec3; 6]]) {
    for (i, faces) in light.iter().enumerate() {
        let (a, b, c) = (i % x, i / x % y, i / x / y);
        for (face, light) in faces.iter().enumerate() {
            let (row, slice) = (b + if face < 3 { y } else { 0 }, c + face % 3 * z);
            let at = ((slice * y * 2 + row) * x + a) * 8;
            for (k, value) in [light.x, light.y, light.z, 1.0].into_iter().enumerate() {
                data[at + k * 2..at + k * 2 + 2].copy_from_slice(&half::f16::from_f32(value).to_le_bytes());
            }
        }
    }
}

fn prepare(
    mut commands: Commands,
    cinema: Res<Cinema>,
    look: Res<Look>,
    data: Res<SceneData>,
    things: Query<(Entity, &Thing)>,
    sky_maps: Res<super::Sky>,
    mut images: ResMut<Assets<Image>>,
) {
    let sky = Sky::load(&cinema.sky.reflections, 2).expect("the sky can be read");
    // Everything outside the ship's own volume: the plain sky, as before. Bevy gives surfaces outside every volume
    // no sky light at all. A huge falloff makes this one weigh almost nothing where the ship's reaches.
    let turn = turn_to_sun(sun_direction(look.light)).inverse();
    let plain = FACES.map(|face| {
        (0..4096).map(|i| sky.at(turn * matte(face, point(i, 0)))).sum::<Vec3>() / 4096.0 * cinema.sky.nits
    });
    commands.spawn((
        LightProbe { falloff: Vec3::splat(1000.0) },
        IrradianceVolume { voxels: images.add(volume([1; 3], &[plain])), intensity: 1.0, ..default() },
        Transform::from_scale(Vec3::splat(20_000.0)),
    ));

    for (ship, thing) in &things {
        let Thing::Object(name) = thing else { continue };
        let Some(file) = data.files.get(name) else { continue };
        let file = Scenario::beside(file, data.models[name].gltf_for(true));
        let Ok(model) = Model::load(&file) else { continue };
        if model.sails.is_empty() {
            continue;
        }
        let began = Instant::now();
        let (mut low, mut high) = (Vec3::MAX, Vec3::MIN);
        for corner in model.triangles.iter().flat_map(|t| t.corners).filter(|c| c.y < 3.5 && c.x.abs() < 5.0) {
            (low, high) = (low.min(corner), high.max(corner));
        }
        (low, high) = (low.max(Vec3::splat(-17.0)) - 0.5, high.min(Vec3::splat(17.0)) + 0.5);
        // Up to where hardly anything is left that needs it, with a soft end: it shows on the sails otherwise.
        high.y = 9.0;
        let bvh: &'static Bvh = Box::leak(Box::new(Bvh::new(&model.triangles)));
        let grid = Grid::around(low, high, 0.5);
        let baked: &'static Baked = Box::leak(Box::new(bake(&model.triangles, &model.albedos, bvh, grid, &default())));
        println!("baked bounced light for `{name}` in {:.1} s: {:?}", began.elapsed().as_secs_f32(), grid.size);
        let voxels = images.add(volume(grid.size, &vec![[Vec3::ZERO; 6]; grid.count()]));
        commands.spawn((
            LightProbe { falloff: Vec3::new(0.05, 0.25, 0.05) },
            IrradianceVolume { voxels: voxels.clone(), intensity: 1.0, ..default() },
            Transform::from_translation(low + grid.extent() / 2.0).with_scale(grid.extent()),
            ChildOf(ship),
        ));
        // Below deck hardly any sky is there to be mirrored. Light in the middle of the hold, against the open sky,
        // says how much.
        let boxes = (0..grid.count()).filter(|&i| {
            let at = grid.middle(i);
            at.x.abs() < 2.0 && at.z.abs() < 10.0 && (-0.4..1.2).contains(&at.y)
        });
        let shares: Vec<f32> =
            boxes.flat_map(|i| &baked.from_box[i * 6..i * 6 + 6]).map(|s| s.open.iter().map(|o| o.1).sum()).collect();
        let share = shares.iter().sum::<f32>() / shares.len().max(1) as f32;
        println!("the hold mirrors {:.1}% of the sky", share * 100.0);
        let (low, high) = (Vec3::new(-4.0, -3.0, -13.5), Vec3::new(4.0, 1.42, 13.5));
        commands.spawn((
            LightProbe { falloff: Vec3::new(0.02, 0.02, 0.02) },
            EnvironmentMapLight {
                diffuse_map: sky_maps.diffuse.clone(),
                specular_map: sky_maps.reflections.clone(),
                intensity: cinema.sky.nits * share,
                rotation: turn_to_sun(sun_direction(look.light)),
                ..default()
            },
            Transform::from_translation((low + high) / 2.0).with_scale(high - low),
            ChildOf(ship),
        ));
        let sails = Sails::new(model.sails, Vec3::new(0.699, 0.631, 0.519), 0.42);
        commands.insert_resource(Bounce { ship, lamp: Lamp::new(baked, bvh), sails, sky, voxels, count: 0 });
        return;
    }
}

fn light(
    mut bounce: ResMut<Bounce>,
    cinema: Res<Cinema>,
    look: Res<Look>,
    places: Query<&Transform>,
    mut images: ResMut<Assets<Image>>,
) {
    let Bounce { ship, lamp, sails, sky, voxels, count } = &mut *bounce;
    let Ok(place) = places.get(*ship) else { return };
    let to_sun = -sun_direction(look.light).normalize();
    let turn = turn_to_sun(sun_direction(look.light)).inverse();
    let lux = cinema.sky.sun.as_ref().map_or(Vec3::ZERO, |sun| sun.color * sun.lux);
    let see = |along: Vec3| sky.at(turn * (place.rotation * along)) * cinema.sky.nits;
    let moment = Moment { sun: place.rotation.inverse() * to_sun, sun_lux: lux, sky: &see };
    let began = Instant::now();
    let mut lit = lamp.light(&moment, sails);
    if *count == 0 {
        for _ in 0..6 {
            lit = lamp.light(&moment, sails);
        }
    }
    *count += 1;
    if *count == 20 {
        println!("bounced light takes {:.0} ms on the processor", began.elapsed().as_secs_f32() * 1000.0);
    }
    if let Some(mut image) = images.get_mut(&*voxels)
        && let Some(data) = &mut image.data
    {
        fill(data, lamp.baked.grid.size, &lit);
    }
}
