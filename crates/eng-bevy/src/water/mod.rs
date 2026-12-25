//! The ocean's picture: the simulation's waves, drawn, and kept out of ships.

mod grid;
mod hulls;
mod sea;
#[cfg(test)]
mod tests;

use crate::scene::{CurrentFrame, Origin, SceneCamera, SceneData, SceneSet, to_render};
use bevy::{
    asset::{AssetPath, RenderAssetUsages, embedded_asset, embedded_path},
    camera::{
        primitives::{Frustum, Sphere},
        visibility::NoFrustumCulling,
    },
    light::NotShadowCaster,
    mesh::MeshVertexBufferLayoutRef,
    pbr::{MaterialPipeline, MaterialPipelineKey},
    prelude::*,
    render::{
        render_resource::{AsBindGroup, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError},
        storage::ShaderBuffer,
    },
    shader::ShaderRef,
};
use eng_core::DVec3;
use hulls::{HullTerm, MAX_HULLS};
use sea::{MAX_WAVES, Swell, WaveTerm};

pub struct WaterPlugin;

/// Changes how water is drawn, to measure it. The defaults give the normal picture.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WaterChecks {
    /// Instead of a color, each water pixel holds its distance along the view direction, for
    /// [`water_depth`]. Needs an `Hdr` camera without tone mapping, bloom or anti-aliasing.
    pub show_depth: bool,
    /// Also draws the water inside ships.
    pub ignore_hulls: bool,
}

/// Reads one `[red, green, blue, alpha]` pixel of a [`WaterChecks::show_depth`] picture: metres from
/// the camera, measured along the view direction. `None` if it isn't water.
pub fn water_depth([coarse, middle, fine, marker]: [f32; 4]) -> Option<f64> {
    // Half floats only hold 11 bits, so the distance is split over three of them.
    (marker == WATER_MARKER).then(|| (coarse as f64 + (middle as f64 + fine as f64) / 32.0) * 32.0)
}

/// An alpha value nothing else ever writes. The same number is in the shader.
const WATER_MARKER: f32 = 100.0;

#[derive(Asset, AsBindGroup, TypePath, Clone)]
struct WaterMaterial {
    #[uniform(0)]
    sea: SeaTerms,
    /// Every ship's interior, see [`hulls`].
    #[storage(1, read_only)]
    interiors: Handle<ShaderBuffer>,
}

#[derive(ShaderType, Clone)]
struct SeaTerms {
    waves: [WaveTerm; MAX_WAVES],
    hulls: [HullTerm; MAX_HULLS],
    /// World position of the render origin, wrapped so the foam pattern stays exact.
    noise_origin: Vec2,
    /// See [`Swell`]: where the real waves end, then the distant ones, then the ripples.
    real_end: u32,
    distant_end: u32,
    ripple_end: u32,
    hull_count: u32,
    show_depth: u32,
    roughness: f32,
    whitecaps: f32,
    time: f32,
    finest: f32,
    coarsening: f32,
}

impl Material for WaterMaterial {
    fn vertex_shader() -> ShaderRef {
        shader()
    }
    fn fragment_shader() -> ShaderRef {
        shader()
    }
    fn prepass_vertex_shader() -> ShaderRef {
        shader()
    }
    fn prepass_fragment_shader() -> ShaderRef {
        shader()
    }
    fn alpha_mode(&self) -> AlphaMode {
        // Tells Bevy that the shader leaves pixels out. The number isn't used.
        AlphaMode::Mask(0.5)
    }
    fn specialize(
        _: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _: &MeshVertexBufferLayoutRef,
        _: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        // The surface can be seen from below too.
        descriptor.primitive.cull_mode = None;
        Ok(())
    }
}

fn shader() -> ShaderRef {
    ShaderRef::Path(AssetPath::from_path_buf(embedded_path!("water.wesl")).with_source("embedded"))
}

#[derive(Component)]
struct Water;

/// What stays the same while a scene plays.
#[derive(Resource)]
struct Prepared {
    swell: Swell,
    /// By object name.
    hulls: Vec<(String, HullTerm)>,
}

impl Plugin for WaterPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "water.wesl");
        app.add_plugins(MaterialPlugin::<WaterMaterial>::default())
            .init_resource::<WaterChecks>()
            .add_systems(Startup, spawn.run_if(resource_exists::<SceneData>))
            .add_systems(Update, update.in_set(SceneSet::Draw).run_if(resource_exists::<Prepared>));
    }
}

fn spawn(
    mut commands: Commands,
    data: Res<SceneData>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<WaterMaterial>>,
    mut buffers: ResMut<Assets<ShaderBuffer>>,
) {
    let mut interiors = Vec::new();
    let mut hulls = Vec::new();
    for object in &data.scenario.objects {
        let Some(model) = data.models.get(&object.name) else { continue };
        let Some(mask) = &model.interior_mask else { continue };
        let float = object.float.as_ref().or(model.float.as_ref());
        let waterline = float.and_then(|f| f.waterline(object.body.mass)).map(|y| y as f32);
        match hulls::pack(mask, waterline, &mut interiors) {
            Ok(hull) => hulls.push((object.name.clone(), hull)),
            Err(problem) => {
                error!("water will show inside `{}`, its interior mask is unusable: {problem}", object.name)
            }
        }
    }
    if interiors.is_empty() {
        interiors.push(Vec4::ZERO); // The GPU refuses an empty buffer.
    }
    let prepared = Prepared { swell: Swell::new(&data.sea), hulls };
    commands.spawn((
        Water,
        Mesh3d(meshes.add(grid::mesh())),
        MeshMaterial3d(materials.add(WaterMaterial {
            sea: sea_terms(
                &prepared,
                &CurrentFrame::default(),
                &Origin::default(),
                WaterChecks::default(),
                Vec3::ZERO,
                None,
            ),
            interiors: buffers.add(ShaderBuffer::new(interiors, RenderAssetUsages::RENDER_WORLD)),
        })),
        // The shader moves the mesh, so Bevy can't know where it is.
        NoFrustumCulling,
        NotShadowCaster,
    ));
    commands.insert_resource(prepared);
}

/// The foam pattern repeats after this many metres. The same number is in the shader.
const NOISE_PERIOD: f64 = 1024.0;

/// Lets Bevy see that the camera and the water are never the same entity.
type CameraOnly = (With<SceneCamera>, Without<Water>);

fn update(
    prepared: Res<Prepared>,
    frame: Res<CurrentFrame>,
    origin: Res<Origin>,
    checks: Res<WaterChecks>,
    camera: Query<(&Transform, &Projection), CameraOnly>,
    mut water: Query<(&mut Transform, &MeshMaterial3d<WaterMaterial>), With<Water>>,
    mut materials: ResMut<Assets<WaterMaterial>>,
) {
    let (eye, view) = camera.iter().next().map_or((Vec3::ZERO, None), |(place, lens)| {
        (place.translation, Some(lens.compute_frustum(&GlobalTransform::from(*place))))
    });
    let terms = sea_terms(&prepared, &frame, &origin, *checks, eye, view.as_ref());
    for (mut transform, material) in &mut water {
        let sea_level = to_render(DVec3::ZERO, &origin).y;
        transform.translation = Vec3::new(eye.x, sea_level, eye.z);
        if let Some(mut material) = materials.get_mut(&material.0) {
            material.sea = terms.clone();
        }
    }
}

/// `eye` is the camera's place in Bevy's space, `view` what it can see.
fn sea_terms(
    prepared: &Prepared,
    frame: &CurrentFrame,
    origin: &Origin,
    checks: WaterChecks,
    eye: Vec3,
    view: Option<&Frustum>,
) -> SeaTerms {
    let Prepared { swell, hulls } = prepared;
    // Ships with whether they are out of view, and how far away.
    let mut ships: Vec<(bool, f32, HullTerm)> = Vec::new();
    if !checks.ignore_hulls {
        for (name, hull) in hulls {
            let Some(object) = frame.0.objects.iter().find(|o| o.name == *name) else { continue };
            let inverse = object.value.rotation.inverse();
            let offset = inverse * (origin.0 - object.value.position);
            let mut hull = *hull;
            hull.ship_from_render = Mat4::from_rotation_translation(inverse.as_quat(), offset.as_vec3());
            let center = to_render(object.value.position, origin);
            let sphere = Sphere { center: center.into(), radius: hull.radius() };
            let unseen = view.is_some_and(|view| !view.intersects_sphere(&sphere, false));
            ships.push((unseen, center.distance(eye), hull));
        }
        ships.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
        if ships.get(MAX_HULLS).is_some_and(|(unseen, ..)| !unseen) {
            warn_once!("more than {MAX_HULLS} ships are in view, so water will show inside the furthest ones");
        }
        ships.truncate(MAX_HULLS);
    }
    let mut slots = [HullTerm::default(); MAX_HULLS];
    for (slot, (.., ship)) in slots.iter_mut().zip(&ships) {
        *slot = *ship;
    }
    let t = frame.0.time;
    SeaTerms {
        waves: swell.terms(origin.0, t),
        hulls: slots,
        noise_origin: Vec2::new(origin.0.x.rem_euclid(NOISE_PERIOD) as f32, origin.0.z.rem_euclid(NOISE_PERIOD) as f32),
        real_end: swell.real as u32,
        distant_end: swell.distant as u32,
        ripple_end: swell.count() as u32,
        hull_count: ships.len() as u32,
        show_depth: checks.show_depth as u32,
        roughness: swell.roughness,
        whitecaps: swell.whitecaps,
        time: (t % 3600.0) as f32,
        finest: grid::FINEST,
        coarsening: grid::COARSENING,
    }
}
