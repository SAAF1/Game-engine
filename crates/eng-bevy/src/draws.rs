//! Who puts the scene's meshes into groups to draw.
//!
//! Bevy lets the graphics card do it: for each pair of surface and memory block, in each pass and each shadow map, the
//! processor makes two sets of links and the card runs four small programs. That pays where thousands of meshes share
//! few surfaces. Ships are the other way round: hundreds of surfaces with a few meshes each, and each by itself.

use bevy::{prelude::*, render::view::NoIndirectDrawing};

/// The picture is the same. Only new cameras notice a change.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Grouping {
    /// The processor lists what is drawn, the card only works out where it is.
    #[default]
    ByProcessor,
    /// Bevy's own way, and ours until 28 December 2026. To measure the difference.
    ByCard,
}

pub(crate) fn plugin(app: &mut App) {
    app.init_resource::<Grouping>().add_observer(
        |camera: On<Add<Camera3d>>, grouping: Res<Grouping>, mut commands: Commands| {
            if *grouping == Grouping::ByProcessor {
                commands.entity(camera.entity).insert(NoIndirectDrawing);
            }
        },
    );
}
