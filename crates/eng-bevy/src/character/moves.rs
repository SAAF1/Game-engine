//! Plays a man's clips. He follows the simulation's clock, so the same moment always gives the same picture, but for men
//! too small to tell: they take turns, see [`turns`].

use super::aside::Still;
use crate::{
    models::{CameraCut, Model},
    scene::{Crowd, CurrentFrame, SceneSet, place_things},
};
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
    /// How often he moves, and which time this is.
    turn: (Option<f64>, i64),
}

/// How often a man this small moves, if not in every picture. A hand goes about his height in a second, so what it skips
/// is a pixel or two at 1440 lines. Moving all sixty joints of hundreds of men is most of what they cost the processor.
fn turns(height: f32) -> Option<f64> {
    match height {
        _ if height > 0.05 => None,
        _ if height > 0.02 => Some(30.0),
        _ => Some(15.0),
    }
}

/// A man that nobody sees: whoever places him has hidden him. He stands still until he is seen again.
#[derive(SystemParam)]
pub(super) struct OutOfView<'w, 's> {
    placed: Query<'w, 's, &'static ChildOf>,
    shown: Query<'w, 's, &'static Visibility>,
    still: Query<'w, 's, (), With<Still>>,
}

impl OutOfView<'_, '_> {
    pub fn has(&self, man: Entity) -> bool {
        self.still.contains(man)
            || self
                .placed
                .get(man)
                .and_then(|above| self.shown.get(above.parent()))
                .is_ok_and(|v| *v == Visibility::Hidden)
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
            Playing {
                man,
                clip: moves.clip.clone(),
                graph,
                node,
                seconds: f64::from(clip.duration()).max(1e-3),
                turn: (None, 0),
            },
        ));
    }
}

fn keep_time(
    mut commands: Commands,
    frame: Res<CurrentFrame>,
    (crowd, cut): (Option<Res<Crowd>>, Option<Res<CameraCut>>),
    men: Query<(&Moves, Option<&Model>)>,
    out_of_view: OutOfView,
    mut players: Query<(Entity, &mut AnimationPlayer, &mut Playing, Option<&mut AnimationGraphHandle>)>,
) {
    let all = crowd.is_some_and(|crowd| matches!(*crowd, Crowd::SmallToo | Crowd::AllUpToDate))
        || cut.is_some_and(|cut| cut.0);
    for (part, mut player, mut playing, graph) in &mut players {
        // Without its graph a player costs nothing.
        if out_of_view.has(playing.man) {
            if graph.is_some() {
                commands.entity(part).remove::<AnimationGraphHandle>();
            }
            continue;
        }
        let Ok((moves, model)) = men.get(playing.man) else { continue };
        // Neighbours take turns.
        let often = model.and_then(Model::height).filter(|_| !all).and_then(turns);
        let own = f64::from(part.index_u32() % 16) / 16.0;
        let turn = (often, often.map_or(0, |often| (frame.0.time * often + own).floor() as i64));
        let same = std::mem::replace(&mut playing.turn, turn) == turn;
        match graph {
            None => _ = commands.entity(part).insert(AnimationGraphHandle(playing.graph.clone())),
            // Without the real one he stays as he is.
            Some(graph) if often.is_some() && same => {
                _ = graph.map_unchanged(|graph| &mut graph.0).set_if_neq(Handle::default());
                continue;
            }
            Some(graph) => _ = graph.map_unchanged(|graph| &mut graph.0).set_if_neq(playing.graph.clone()),
        }
        if let Some(active) = player.animation_mut(playing.node) {
            let at = (moves.start + frame.0.time * moves.speed).rem_euclid(playing.seconds);
            active.seek_to(at as f32);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::ecs::system::RunSystemOnce;

    /// In how many of 60 pictures in a second a man of this height in the picture moves.
    fn moved(height: f32, crowd: Crowd) -> usize {
        let mut world = World::new();
        world.insert_resource(crowd);
        let above = world.spawn(Visibility::Inherited).id();
        let man = world.spawn((Moves::new("stand"), Model::of_height(height), ChildOf(above))).id();
        let graph = Handle::from(bevy::asset::uuid::Uuid::from_u128(1));
        let node = AnimationNodeIndex::new(1);
        let playing = Playing { man, clip: "stand".into(), graph: graph.clone(), node, seconds: 5.0, turn: (None, 0) };
        let mut player = AnimationPlayer::default();
        player.play(node).pause();
        let part = world.spawn((player, playing, AnimationGraphHandle(graph.clone()))).id();
        let moves = |picture: usize| {
            let time = picture as f64 / 60.0;
            world.insert_resource(CurrentFrame(eng_sim::Frame { time, ..default() }));
            world.run_system_once(keep_time).unwrap();
            let on = world.get::<AnimationGraphHandle>(part).unwrap().0 == graph;
            if on {
                let at = world.get::<AnimationPlayer>(part).unwrap().animation(node).unwrap().seek_time();
                assert!((f64::from(at) - time).abs() < 1e-3, "he is where he is due when he moves");
            }
            on
        };
        (0..60).map(moves).filter(|moves| *moves).count()
    }

    #[test]
    fn men_too_small_to_tell_take_turns() {
        assert_eq!(moved(0.3, Crowd::OnlySeen), 60);
        assert!((29..=32).contains(&moved(0.04, Crowd::OnlySeen)));
        assert!((14..=17).contains(&moved(0.01, Crowd::OnlySeen)));
        assert_eq!(moved(0.01, Crowd::SmallToo), 60);
    }

    /// He stood still behind planks for four seconds. In the picture that shows him again he is where he is due.
    #[test]
    fn whoever_comes_into_sight_has_the_right_pose_at_once() {
        let mut world = World::new();
        let above = world.spawn(Visibility::Inherited).id();
        let man = world.spawn((Moves::new("stand"), Model::of_height(0.01), ChildOf(above))).id();
        let graph = Handle::from(bevy::asset::uuid::Uuid::from_u128(1));
        let node = AnimationNodeIndex::new(1);
        let playing = Playing { man, clip: "stand".into(), graph: graph.clone(), node, seconds: 5.0, turn: (None, 0) };
        let mut player = AnimationPlayer::default();
        player.play(node).pause();
        let part = world.spawn((player, playing, AnimationGraphHandle(graph.clone()))).id();
        for (shown, time) in [(true, 0.0), (false, 0.1), (false, 4.0), (true, 4.1)] {
            world.entity_mut(above).insert(if shown { Visibility::Inherited } else { Visibility::Hidden });
            world.insert_resource(CurrentFrame(eng_sim::Frame { time, ..default() }));
            world.run_system_once(keep_time).unwrap();
            assert_eq!(world.get::<AnimationGraphHandle>(part).is_some_and(|now| now.0 == graph), shown, "at {time}");
            let at = world.get::<AnimationPlayer>(part).unwrap().animation(node).unwrap().seek_time();
            assert!(!shown || (f64::from(at) - time).abs() < 1e-3, "at {time} he is as he was at {at}");
        }
    }
}
