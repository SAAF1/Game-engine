//! Lightning. `eng-env` says when and where, this is what one sees of it: for a moment the light of the strike takes the
//! place of the sun or the moon, so it throws real shadows and glitters on water without costing anything of its own. The
//! sky's light rises with it, the clouds around it light up (`haze.wesl`), and the bolt is a ribbon of light.
//!
//! What it doesn't do: the light worked out for rooms doesn't know of it, and under a sky without a sun, whose light comes
//! from straight above through the roofs of `roofs.rs`, it throws no shadows.

use super::{Cinema, Daylight, ScannedLight, clouds::drift_clouds, daylight, fog};
use crate::scene::{CurrentFrame, Eye, Origin, SceneSet, to_render};
use bevy::{
    anti_alias::taa::TemporalAntiAliasing,
    asset::RenderAssetUsages,
    camera::visibility::NoFrustumCulling,
    light::{EnvironmentMapLight, NotShadowCaster},
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
};
use eng_core::{DVec2, DVec3};
use eng_env::{Storm, Strike};
use std::f32::consts::PI;

/// What a look says about it.
#[derive(Clone, Copy, Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Thunderstorm {
    pub per_minute: f32,
    /// Metres from the camera at which it strikes.
    pub nearest_m: f32,
    pub farthest_m: f32,
    /// Metres up to the clouds it comes from.
    pub height_m: f32,
}

/// Candelas of a strong stroke. Real ones reach about this much for some millionths of a second and are far weaker on
/// average, but a picture lasts sixty times longer than that and an eye keeps the brightest.
const CANDELAS: f64 = 2e9;
/// How many times brighter than white paper in full light the picture may get. At night a real strike blinds: held back like
/// this, one near by and one far off still differ.
const MOST: f32 = 4.0;
/// How much more light comes from the sky at the height of a strike.
pub(super) const SKY: f32 = 3.0;
const COLOR: Vec3 = Vec3::new(0.78, 0.87, 1.0);
/// The share of the light that gets out of a cloud, when the strike stays in it.
const THROUGH_CLOUD: f64 = 0.3;

/// What `haze.rs` tells the shader.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct FlashNow {
    /// Toward it.
    pub(super) towards: Vec3,
    /// How strong it is now, from 0 to about 1.
    pub(super) much: f32,
    /// Its light on what it reaches, if it is stronger than that of the sun or the moon.
    pub(super) lux: Vec3,
}

/// What was there before the strike, to be put back.
#[derive(Resource, Default)]
struct Kept {
    sun: Option<(Entity, Transform, DirectionalLight)>,
    skies: Vec<(Entity, f32)>,
}

#[derive(Component)]
struct Bolt;

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<FlashNow>()
        .init_resource::<Kept>()
        .add_systems(PreUpdate, put_back.before(daylight::tell))
        .add_systems(
            Update,
            (strike, show_bolt)
                .chain()
                .in_set(SceneSet::Draw)
                .after(drift_clouds)
                .after(fog::drift)
                .run_if(resource_exists::<Cinema>),
        );
}

fn put_back(
    mut kept: ResMut<Kept>,
    mut lights: Query<(&mut Transform, &mut DirectionalLight)>,
    mut skies: Query<&mut EnvironmentMapLight>,
) {
    // Another look may have replaced them since.
    if let Some((entity, transform, light)) = kept.bypass_change_detection().sun.take()
        && let Ok((mut now, mut shines)) = lights.get_mut(entity)
    {
        *now = transform;
        *shines = light;
    }
    for (camera, intensity) in kept.bypass_change_detection().skies.drain(..) {
        if let Ok(mut sky) = skies.get_mut(camera) {
            sky.intensity = intensity;
        }
    }
}

/// The strongest strike of this moment, where the storm was when it struck, and how bright it is.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
struct Striking {
    strike: Strike,
    around: DVec2,
    light: f64,
}

fn strike(
    (cinema, daylight): (Res<Cinema>, Res<Daylight>),
    (frame, eye): (Option<Res<CurrentFrame>>, Option<Res<Eye>>),
    (before, mut flash, mut kept): (Option<Res<Striking>>, ResMut<FlashNow>, ResMut<Kept>),
    mut suns: Query<(Entity, &mut Transform, &mut DirectionalLight), With<ScannedLight>>,
    mut skies: Query<(Entity, &mut EnvironmentMapLight), With<Camera3d>>,
    mut smoothing: Query<&mut TemporalAntiAliasing>,
    mut commands: Commands,
) {
    let (time, eye) = (frame.map_or(0.0, |frame| frame.0.time), eye.map_or(DVec3::ZERO, |eye| eye.position));
    let storm = cinema.choice.lightning.map(|storm| Storm {
        per_minute: storm.per_minute.into(),
        nearest: storm.nearest_m.into(),
        farthest: storm.farthest_m.into(),
        height: storm.height_m.into(),
        seed: 1,
    });
    let latest = storm.and_then(|storm| storm.strikes(time).last());
    let Some(strike) = latest else {
        flash.set_if_neq(default());
        if before.is_some() {
            commands.remove_resource::<Striking>();
        }
        return;
    };
    // The storm goes along with the camera, but a bolt stays where it is.
    let same = before.as_ref().filter(|before| before.strike == strike);
    if same.is_none() {
        // Older pictures were taken in the dark. Mixed with them, a thin bolt would be over before it shows.
        smoothing.iter_mut().for_each(|mut camera| camera.reset = true);
    }
    let around = same.map_or(DVec2::new(eye.x, eye.z), |before| before.around);
    let now = Striking { strike, around, light: strike.light(time) };
    commands.insert_resource(now);

    let away = DVec3::new(around.x, 0.0, around.y) + strike.middle() - eye;
    let towards = away.normalize().as_vec3();
    let most = CANDELAS * if strike.to_ground { 1.0 } else { THROUGH_CLOUD } / away.length_squared();
    // White paper in this many lux is as bright as the picture can be.
    let white = PI * 1.2 * daylight.ev100.exp2();
    // The strike as a whole is held back, or none of its flicker would be left.
    let part = now.light as f32 / (1.0 + MOST * white / most as f32);
    let shown = part * MOST * white;
    for (camera, mut sky) in &mut skies {
        kept.skies.push((camera, sky.intensity));
        sky.intensity *= 1.0 + SKY * part;
    }
    let sun = suns.single_mut().ok().filter(|(.., light)| daylight.sun.is_some() && shown > light.illuminance);
    let lux = if sun.is_some() || daylight.sun.is_none() { COLOR * shown } else { Vec3::ZERO };
    flash.set_if_neq(FlashNow { towards, much: part, lux });
    let Some((entity, mut transform, mut light)) = sun else { return };
    kept.sun = Some((entity, *transform, *light));
    transform.look_to(-towards, Vec3::Y);
    light.illuminance = shown;
    // Opaque: no cloud hangs before it, see `drift_clouds`.
    light.color = Color::linear_rgb(COLOR.x, COLOR.y, COLOR.z);
}

#[allow(clippy::type_complexity)]
fn show_bolt(
    now: Option<Res<Striking>>,
    (eye, origin): (Option<Res<Eye>>, Option<Res<Origin>>),
    cinema: Res<Cinema>,
    mut bolts: Query<(&Mesh3d, &MeshMaterial3d<StandardMaterial>, &mut Transform), With<Bolt>>,
    (meshes, materials): (Option<ResMut<Assets<Mesh>>>, Option<ResMut<Assets<StandardMaterial>>>),
    mut drawn: Local<Option<Strike>>,
    mut commands: Commands,
) {
    let (Some(mut meshes), Some(mut materials)) = (meshes, materials) else { return };
    if cinema.choice.lightning.is_none() && bolts.is_empty() {
        return;
    }
    let Ok((mesh, material, mut transform)) = bolts.single_mut() else {
        // There from the start, too small to see: the first bolt would be over before its shader is ready.
        commands.spawn((
            Bolt,
            Name::new("bolt"),
            Mesh3d(meshes.add(ribbon(&[], DVec3::ZERO))),
            MeshMaterial3d(materials.add(StandardMaterial {
                base_color: Color::BLACK,
                unlit: true,
                cull_mode: None,
                ..default()
            })),
            Transform::default(),
            NotShadowCaster,
            NoFrustumCulling,
        ));
        return;
    };
    let now = now.filter(|now| now.strike.to_ground && now.light > 0.02);
    let Some(now) = now else {
        if drawn.take().is_some() {
            _ = meshes.insert(mesh, ribbon(&[], DVec3::ZERO));
        }
        return;
    };
    let storm = DVec3::new(now.around.x, 0.0, now.around.y);
    if *drawn != Some(now.strike) {
        *drawn = Some(now.strike);
        let eye = eye.map_or(DVec3::ZERO, |eye| eye.position);
        _ = meshes.insert(mesh, ribbon(&now.strike.channel(), eye - storm));
    }
    transform.translation = origin.map_or(Vec3::ZERO, |origin| to_render(storm, &origin));
    if let Some(mut material) = materials.get_mut(material) {
        let light = COLOR * (80.0 * now.light as f32);
        material.base_color = Color::linear_rgb(light.x, light.y, light.z);
    }
}

/// Flat bands that face `eye`. They are as wide as a dot or two from there, since a real channel, a few centimetres thick, is
/// seen by its glare alone.
fn ribbon(channels: &[eng_env::Channel], eye: DVec3) -> Mesh {
    const HALF: f64 = 0.0016;
    let (mut places, mut colors, mut corners) = (vec![], vec![], vec![]);
    for channel in channels {
        let last = channel.points.len() - 1;
        for (i, &at) in channel.points.iter().enumerate() {
            let along = channel.points[(i + 1).min(last)] - channel.points[i.saturating_sub(1)];
            let side = along.cross(eye - at).normalize_or_zero();
            // Side arms run out thin and dim.
            let left = if channel.strength < 1.0 { 1.0 - i as f64 / last as f64 } else { 1.0 };
            let half = side * at.distance(eye) * HALF * (0.45 + 0.55 * channel.strength * left);
            let light = (channel.strength * (0.15 + 0.85 * left)) as f32;
            for place in [at - half, at + half] {
                places.push(place.as_vec3());
                colors.push([light, light, light, 1.0]);
            }
            if i < last {
                let n = places.len() as u32 - 2;
                corners.extend([n, n + 1, n + 2, n + 2, n + 1, n + 3]);
            }
        }
    }
    if places.is_empty() {
        places = vec![Vec3::ZERO; 3];
        colors = vec![[0.0, 0.0, 0.0, 1.0]; 3];
        corners = vec![0, 1, 2];
    }
    let normals = vec![[0.0, 1.0, 0.0]; places.len()];
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, places)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
        .with_inserted_indices(Indices::U32(corners))
}
