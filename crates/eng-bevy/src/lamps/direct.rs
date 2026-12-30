//! What a lamp's shadow shows is chosen here on the processor (`models.rs`), not on the graphics card. Bevy 0.20.1 loses it
//! on the card: of the six sides that a lamp's shadow has, all but the last stay empty, and the lamp shines through floors
//! and walls. The sun's shadows and the picture itself aren't touched.

use bevy::{
    pbr::{ExtractedPointLight, LightEntity, Shadow, prepare_lights},
    prelude::*,
    render::{
        Render, RenderApp, RenderSystems,
        batching::gpu_preprocessing::{GpuPreprocessingMode, GpuPreprocessingSupport},
        render_phase::ViewBinnedRenderPhases,
        sync_world::MainEntity,
        view::{NoIndirectDrawing, RetainedViewEntity},
    },
};

pub(super) fn add(app: &mut App) {
    // There is none without graphics, as in tests.
    let Some(render) = app.get_sub_app_mut(RenderApp) else { return };
    render.add_systems(
        Render,
        (lists.before(prepare_lights), views.after(prepare_lights)).in_set(RenderSystems::CreateViews),
    );
}

/// Bevy keeps the lists of what is drawn for as long as the light has shadows, so those made here first stay.
fn lists(
    lights: Query<(&MainEntity, &ExtractedPointLight)>,
    support: Res<GpuPreprocessingSupport>,
    mut lists: ResMut<ViewBinnedRenderPhases<Shadow>>,
) {
    let mode = support.min(GpuPreprocessingMode::PreprocessingOnly);
    for (light, extracted) in lights.iter().filter(|(_, light)| light.shadow_maps_enabled) {
        let sides = if extracted.spot_light_angles.is_some() { 1 } else { 6 };
        for side in 0..sides {
            lists.prepare_for_new_frame(RetainedViewEntity::new(*light, None, side), mode);
        }
    }
}

fn views(mut commands: Commands, views: Query<(Entity, &LightEntity), Without<NoIndirectDrawing>>) {
    for (view, light) in &views {
        if !matches!(light, LightEntity::Directional { .. }) {
            commands.entity(view).insert(NoIndirectDrawing);
        }
    }
}
