//! Plays a man's clips. He follows the simulation's clock, so the same moment always gives the same picture.

use crate::scene::{CurrentFrame, SceneSet, place_things};
use bevy::{ecs::system::SystemParam, gltf::Gltf, prelude::*, world_serialization::WorldAssetRoot};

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

/// The clip that is on, and its length. On the entity of the player.
#[derive(Component)]
pub(super) struct Playing {
    /// Whose [`Moves`] it follows.
    man: Entity,
    clip: String,
    graph: Handle<AnimationGraph>,
    node: AnimationNodeIndex,
    seconds: f64,
}

/// A man that nobody sees: whoever places him has hidden him. He stands still until he is seen again.
#[derive(SystemParam)]
pub(super) struct OutOfView<'w, 's> {
    placed: Query<'w, 's, &'static ChildOf>,
    shown: Query<'w, 's, &'static Visibility>,
}

impl OutOfView<'_, '_> {
    pub fn has(&self, man: Entity) -> bool {
        self.placed.get(man).and_then(|above| self.shown.get(above.parent())).is_ok_and(|v| *v == Visibility::Hidden)
    }
}

pub(super) fn plugin(app: &mut App) {
    app.add_systems(Update, (choose, keep_time).chain().after(place_things).in_set(SceneSet::Draw));
}

#[allow(clippy::too_many_arguments)]
pub(super) fn choose(
    mut commands: Commands,
    men: Query<(&Moves, &WorldAssetRoot)>,
    above: Query<&ChildOf>,
    mut players: Query<(Entity, &mut AnimationPlayer, Option<&Playing>)>,
    server: Res<AssetServer>,
    files: Res<Assets<Gltf>>,
    clips: Res<Assets<AnimationClip>>,
    mut graphs: ResMut<Assets<AnimationGraph>>,
) {
    for (part, mut player, playing) in &mut players {
        let man = playing.map(|playing| playing.man);
        let Some(man) = man.or_else(|| above.iter_ancestors(part).find(|man| men.contains(*man))) else { continue };
        let Ok((moves, scene)) = men.get(man) else { continue };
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
        let graph = graphs.add(graph);
        player.stop_all();
        player.play(node).pause();
        commands.entity(part).insert((
            AnimationGraphHandle(graph.clone()),
            Playing { man, clip: moves.clip.clone(), graph, node, seconds: f64::from(clip.duration()).max(1e-3) },
        ));
    }
}

fn keep_time(
    mut commands: Commands,
    frame: Res<CurrentFrame>,
    men: Query<&Moves>,
    out_of_view: OutOfView,
    mut players: Query<(Entity, &mut AnimationPlayer, &Playing, Has<AnimationGraphHandle>)>,
) {
    for (part, mut player, playing, moving) in &mut players {
        // Without its graph a player costs nothing.
        if out_of_view.has(playing.man) {
            if moving {
                commands.entity(part).remove::<AnimationGraphHandle>();
            }
            continue;
        }
        if !moving {
            commands.entity(part).insert(AnimationGraphHandle(playing.graph.clone()));
        }
        let Ok(moves) = men.get(playing.man) else { continue };
        if let Some(active) = player.animation_mut(playing.node) {
            let at = (moves.start + frame.0.time * moves.speed).rem_euclid(playing.seconds);
            active.seek_to(at as f32);
        }
    }
}
