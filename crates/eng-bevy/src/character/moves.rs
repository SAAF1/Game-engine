//! Plays a man's clips. He follows the simulation's clock, so the same moment always gives the same picture.

use crate::scene::{CurrentFrame, SceneSet};
use bevy::{gltf::Gltf, prelude::*, world_serialization::WorldAssetRoot};

/// Which clip a man plays, over and over. Put it on the entity of his [`Model`](crate::models::Model).
#[derive(Component, Clone, Debug, PartialEq)]
pub struct Moves {
    pub clip: String,
    /// Seconds into the clip when the clock starts, so that men side by side don't move as one.
    pub start: f64,
    /// 1 is as recorded.
    pub speed: f64,
}

impl Moves {
    pub fn new(clip: impl Into<String>) -> Self {
        Self { clip: clip.into(), start: 0.0, speed: 1.0 }
    }
}

/// The clip that is on, and its length.
#[derive(Component)]
pub(super) struct Playing {
    clip: String,
    node: AnimationNodeIndex,
    seconds: f64,
}

pub(super) fn plugin(app: &mut App) {
    app.add_systems(Update, (choose, keep_time).chain().in_set(SceneSet::Draw));
}

#[allow(clippy::too_many_arguments)]
pub(super) fn choose(
    mut commands: Commands,
    men: Query<(Entity, &Moves, &WorldAssetRoot)>,
    children: Query<&Children>,
    mut players: Query<(&mut AnimationPlayer, Option<&Playing>)>,
    server: Res<AssetServer>,
    files: Res<Assets<Gltf>>,
    clips: Res<Assets<AnimationClip>>,
    mut graphs: ResMut<Assets<AnimationGraph>>,
) {
    for (man, moves, scene) in &men {
        for part in children.iter_descendants(man) {
            let Ok((mut player, playing)) = players.get_mut(part) else { continue };
            if playing.is_some_and(|p| p.clip == moves.clip) {
                continue;
            }
            let file = server.get_path(&scene.0).and_then(|path| server.get_handle::<Gltf>(path.without_label()));
            let Some(file) = file.and_then(|file| files.get(&file)) else { continue };
            let Some(handle) = file.named_animations.get(moves.clip.as_str()) else {
                error_once!("a man has no clip called `{}`", moves.clip);
                continue;
            };
            let Some(clip) = clips.get(handle) else { continue };
            let (graph, node) = AnimationGraph::from_clip(handle.clone());
            player.stop_all();
            player.play(node).pause();
            commands.entity(part).insert((
                AnimationGraphHandle(graphs.add(graph)),
                Playing { clip: moves.clip.clone(), node, seconds: f64::from(clip.duration()).max(1e-3) },
            ));
        }
    }
}

fn keep_time(
    frame: Res<CurrentFrame>,
    men: Query<(Entity, &Moves)>,
    children: Query<&Children>,
    mut players: Query<(&mut AnimationPlayer, &Playing)>,
) {
    for (man, moves) in &men {
        for part in children.iter_descendants(man) {
            let Ok((mut player, playing)) = players.get_mut(part) else { continue };
            if let Some(active) = player.animation_mut(playing.node) {
                let at = (moves.start + frame.0.time * moves.speed).rem_euclid(playing.seconds);
                active.seek_to(at as f32);
            }
        }
    }
}
