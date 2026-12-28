//! Works out each pixel of the open sea exactly once.
//!
//! The mesh of [`super::corners`] has triangles about as big as a pixel. A graphics card works out pixels in blocks of
//! two by two for each triangle, so drawing it in color would do most pixels several times, and place every corner twice.
//! Instead only the depth prepass draws the mesh. Afterwards one triangle covers the picture, and each pixel that the
//! prepass marked as water finds its place from the depth. How far a pixel reaches over the water is then exact too, as
//! for a ray that is followed.

use super::WaterMaterial;
use bevy::{
    camera::visibility::NoFrustumCulling,
    core_pipeline::{
        core_3d::{AlphaMask3d, Opaque3d},
        prepass::{AlphaMask3dPrepass, Opaque3dPrepass},
    },
    light::NotShadowCaster,
    mesh::MeshTag,
    prelude::*,
    render::{
        Render, RenderApp, RenderSystems,
        extract_resource::{ExtractResource, ExtractResourcePlugin},
        render_phase::ViewBinnedRenderPhases,
        render_resource::{CompareFunction, RenderPipelineDescriptor},
    },
};

/// The two parts, while the sea is drawn this way.
#[derive(Resource, ExtractResource, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[extract_app(RenderApp)]
pub struct Once {
    /// The mesh, only for the depth prepass.
    pub depth: Option<Entity>,
    /// The triangles over the whole picture, only for the color: for the open sea, and for water at a shore.
    pub color: [Option<Entity>; 2],
}

/// Marks [`Once::color`]. Each shader leaves out the other's pixels. That of the open sea knows nothing of shores, and that
/// at a shore nothing of ground that shows through, or of curling waves.
#[derive(Component)]
pub struct WholePicture {
    pub ashore: bool,
}

pub type Whole =
    (Entity, &'static WholePicture, &'static mut Visibility, &'static mut MeshMaterial3d<WaterMaterial>);
/// Lets Bevy see that it is never one of the others.
pub type WholeOnly = (With<WholePicture>, Without<super::Water>);

pub struct OncePlugin;

impl Plugin for OncePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Once>().add_plugins(ExtractResourcePlugin::<Once>::default());
        let Some(render) = app.get_sub_app_mut(RenderApp) else { return };
        render.add_systems(
            Render,
            leave_out
                .run_if(resource_exists::<Once>)
                .after(RenderSystems::QueueMeshes)
                .before(RenderSystems::PhaseSort),
        );
    }
}

pub fn spawn(commands: &mut Commands, meshes: &mut Assets<Mesh>, material: Handle<WaterMaterial>, ashore: bool) {
    commands.spawn((
        WholePicture { ashore },
        MeshTag::new(0),
        Mesh3d(meshes.add(super::grid::one_triangle())),
        MeshMaterial3d(material),
        Visibility::Hidden,
        NoFrustumCulling,
        NotShadowCaster,
    ));
}

/// Bevy draws every material in both passes. It only queues what has changed, so this mostly finds nothing.
fn leave_out(
    once: Res<Once>,
    mut opaque: ResMut<ViewBinnedRenderPhases<Opaque3d>>,
    mut holes: ResMut<ViewBinnedRenderPhases<AlphaMask3d>>,
    mut opaque_depth: ResMut<ViewBinnedRenderPhases<Opaque3dPrepass>>,
    mut holes_depth: ResMut<ViewBinnedRenderPhases<AlphaMask3dPrepass>>,
) {
    if let Some(depth) = once.depth {
        opaque.values_mut().for_each(|phase| phase.remove(depth.into()));
        holes.values_mut().for_each(|phase| phase.remove(depth.into()));
    }
    for color in once.color.into_iter().flatten() {
        opaque_depth.values_mut().for_each(|phase| phase.remove(color.into()));
        holes_depth.values_mut().for_each(|phase| phase.remove(color.into()));
    }
}

/// The prepass has already sorted out what is in front.
pub fn over_everything(descriptor: &mut RenderPipelineDescriptor) {
    if let Some(depth) = &mut descriptor.depth_stencil {
        depth.depth_write_enabled = Some(false);
        depth.depth_compare = Some(CompareFunction::Always);
    }
}
