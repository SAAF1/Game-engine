//! Draws the people of a scenario: on their feet, walking or standing at ease. The simulation says where they look.

use super::{Gaze, Looks, Moves};
use crate::scene::{CurrentFrame, SceneData, SceneSet};
use bevy::{platform::collections::HashMap, prelude::*};
use eng_physics::{STEP_LENGTH, Stride};

/// Put this beside the [`Model`](crate::models::Model) of a person, with the entity that follows the
/// simulation as parent. The model faces -Z, has its origin at the feet and the clips `stand` and `walk`.
#[derive(Component, Clone, Debug)]
#[require(Transform)]
pub struct Person(pub String);

/// Seconds from one footfall to the next in the clip `walk`. The left foot comes down as it begins.
const STEP: f64 = 0.55;

/// The clip for standing free.
const STAND: &str = "stand";

pub(super) fn plugin(app: &mut App) {
    app.add_systems(Update, lead.before(super::moves::choose).in_set(SceneSet::Draw));
}

/// Everything comes from this frame alone, so a moment looks the same whatever was drawn before it.
fn lead(
    mut commands: Commands,
    frame: Res<CurrentFrame>,
    data: Option<Res<SceneData>>,
    mut people: Query<(Entity, &Person, Option<&mut Moves>, Has<Looks>)>,
) {
    let strides: HashMap<_, _> = frame.0.characters.iter().map(|c| &c.name).zip(&frame.0.strides).collect();
    let added = || {
        frame.0.there().iter().filter_map(|born| match &born.what {
            eng_sim::Thing::Person(person) => Some(person),
            _ => None,
        })
    };
    let all = || data.iter().flat_map(|data| &data.scenario.characters).chain(added());
    let stands: HashMap<_, _> = all().filter_map(|c| Some((&c.name, c.stands.as_deref()?))).collect();
    for (entity, person, old, one_of_many) in &mut people {
        let stride = strides.get(&person.0).copied().cloned().unwrap_or_default();
        let clip = stands.get(&person.0).copied().unwrap_or(STAND);
        // Whoever has a model of his own stays as it was made.
        let shares = |model: &str| all().filter(|c| c.model.as_deref() == Some(model)).nth(1).is_some();
        let one_of_many =
            one_of_many || old.is_none() && all().any(|c| c.name == person.0 && c.model.as_deref().is_some_and(shares));
        let new = moves(&person.0, stride, clip, one_of_many);
        match old {
            Some(mut old) => drop(old.set_if_neq(new)),
            None => {
                commands.entity(entity).insert((Gaze::Idle(seed(&person.0)), new));
                if one_of_many {
                    // Any other clip was made for hands on something.
                    let mut looks = Looks::new(seed(&person.0));
                    looks.holds_on = clip != STAND;
                    commands.entity(entity).insert(looks);
                }
            }
        }
    }
}

/// A number of his own: neighbours shouldn't breathe or blink as one.
fn seed(name: &str) -> u32 {
    name.bytes().fold(0, |sum, b| sum.wrapping_mul(31).wrapping_add(b.into()))
}

/// `stands` is the clip for standing still. `one_of_many`: others have the same model.
fn moves(name: &str, stride: Stride, stands: &str, one_of_many: bool) -> Moves {
    if stride.walking {
        // The distance moves the clip on, not the clock, so feet don't slide and come down when they are heard.
        // In the air it stands still, until there is a clip for jumping (G5).
        // Of men who set off together, half begin with the other foot. Any other shift would part feet from their sound.
        let other_foot = if one_of_many { f64::from(seed(name) % 2) } else { 0.0 };
        Moves { start: (stride.distance / STEP_LENGTH + other_foot) * STEP, speed: 0.0, ..Moves::new("walk") }
    } else {
        // Neighbours shouldn't breathe as one.
        let speed = if one_of_many { 0.85 + f64::from(seed(name) % 31) * 0.01 } else { 1.0 };
        Moves { start: f64::from(seed(name) % 80) * 0.1, speed, ..Moves::new(stands) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eng_physics::CharacterDesc;
    use eng_sim::{Frame, Named, Person, SimApi, fake::FakeSim};
    use std::path::Path;

    /// What the man does after the pictures of these steps were drawn, one after another.
    fn after(steps: &[u32]) -> Moves {
        let mut app = App::new();
        app.add_systems(Update, lead);
        let man = app.world_mut().spawn(super::Person("man".into())).id();
        for step in steps {
            // He walks from step 100 to 200, faster and faster.
            let along = f64::from((*step).clamp(100, 200) - 100);
            app.insert_resource(CurrentFrame(Frame {
                time: f64::from(*step) / 60.0,
                characters: vec![Named { name: "man".into(), value: default() }],
                strides: vec![Stride {
                    walking: (100..200).contains(step),
                    distance: along * along * 1e-4,
                    ..default()
                }],
                ..default()
            }));
            app.update();
        }
        app.world().get::<Moves>(man).unwrap().clone()
    }

    #[test]
    fn a_moment_looks_the_same_whatever_was_drawn_before() {
        for step in [50, 150, 250] {
            let alone = after(&[step]);
            assert_eq!(alone, after(&[10, 120, 130, 220, step]));
            assert_eq!(alone, after(&(0..=step).collect::<Vec<_>>()));
            assert_eq!(alone.clip, if step == 150 { "walk" } else { "stand" });
        }
    }

    #[test]
    fn only_men_who_share_a_model_look_different() {
        let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scenarios/fake.scenario.ron");
        let looks = |models: [&str; 3]| {
            let mut data = SceneData::new(&FakeSim::load(&file).unwrap(), &file, true).unwrap();
            data.scenario.characters = ["a", "b", "c"]
                .into_iter()
                .zip(models)
                .map(|(name, model)| Person {
                    name: name.into(),
                    value: CharacterDesc { height: 1.8, radius: 0.3, mass: 80.0, position: default() },
                    speed: 1.4,
                    stands: (name == "b").then(|| "rail".into()),
                    model: Some(model.into()),
                })
                .collect();
            let mut app = App::new();
            app.insert_resource(data).insert_resource(CurrentFrame(default())).add_systems(Update, lead);
            let men = ["a", "b", "c"].map(|name| app.world_mut().spawn(super::Person(name.into())).id());
            app.update();
            let first = men.map(|man| app.world().get::<Moves>(man).cloned());
            app.update();
            assert_eq!(first, men.map(|man| app.world().get::<Moves>(man).cloned()));
            men.map(|man| app.world().get::<Looks>(man).copied())
        };
        let [a, b, c] = looks(["crew", "crew", "cook"]);
        assert!(a.is_some_and(|a| !a.holds_on) && b.is_some_and(|b| b.holds_on) && a != b);
        assert_eq!(c, None);
        assert_eq!(looks(["crew", "cook", "smith"]), [None; 3]);
    }
}
