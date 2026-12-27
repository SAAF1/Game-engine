//! Makes men who share a model differ: each has his own height, build and way of holding himself, and his own choice of
//! the colours that the model offers. All of it follows from one number, so he looks the same from near and far and at
//! any moment, and he is still drawn together with the others.

use super::{gaze::chance, kinds};
use bevy::{
    app::AnimationSystems,
    camera::visibility::RenderLayers,
    ecs::{entity_disabling::Disabled, query::Allow},
    gltf::GltfMaterialExtras,
    mesh::MeshTag,
    prelude::*,
    transform::TransformSystems,
};

/// Which of the men who share a model he is. Put it beside his [`Model`](crate::models::Model), which faces -Z with its
/// origin at the feet. Without it he is as the model was made. Changing it later leaves him leaning twice.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
#[require(Transform)]
pub struct Looks {
    number: u32,
    /// His hands lie on something, such as a rail. Then he differs only where that doesn't move them.
    pub holds_on: bool,
}

/// How much taller or shorter, and wider or slimmer, than the model at most.
const HEIGHT: f32 = 0.06;
const WIDTH: f32 = 0.06;

/// Joints that lean differently from man to man: how far in the middle and how far from there at most, in degrees round
/// the axes to his right, up and back. Nothing below the spine, or his feet would leave the ground.
const LEANS: [(&str, Vec3, Vec3); 5] = [
    ("neck_01", Vec3::ZERO, Vec3::new(5.0, 2.0, 1.0)),
    ("head", Vec3::ZERO, Vec3::new(4.0, 8.0, 3.0)),
    ("spine_02", Vec3::ZERO, Vec3::new(3.0, 4.0, 1.5)),
    // Only away from his sides.
    ("upperarm_l", Vec3::new(0.0, 0.0, -3.5), Vec3::new(6.0, 0.0, 3.5)),
    ("upperarm_r", Vec3::new(0.0, 0.0, 3.5), Vec3::new(6.0, 0.0, 3.5)),
];
/// So many of them, from the first, move no hands.
const HANDS_STAY: usize = 2;

impl Looks {
    /// Every number is another man.
    pub fn new(number: u32) -> Self {
        // To the shaders 0 is a man as the model was made.
        Self { number: number.max(1), holds_on: false }
    }

    /// -1 to 1, mostly near the middle.
    fn off(self, salt: u32) -> f32 {
        chance(self.number, 0, salt) + chance(self.number, 1, salt) - 1.0
    }

    /// Never along the way he faces: his steps would no longer be as long as the ground he covers.
    fn size(self) -> Vec3 {
        let tall = if self.holds_on { 0.0 } else { HEIGHT };
        Vec3::new(1.0 + WIDTH * self.off(10), 1.0 + tall * self.off(11), 1.0)
    }

    /// Whether he is one of those who wear a thing, `from` and `to` being shares of all men, 0 to 1.
    fn wears(self, [from, to]: [f32; 2]) -> bool {
        (from..to).contains(&chance(self.number, 0, 12))
    }

    /// Heads differ less than bodies.
    fn head(self) -> f32 {
        let size = self.size();
        (size.x * size.y).sqrt().recip()
    }

    /// Of the joint with this place in [`LEANS`].
    fn lean(self, joint: usize) -> Quat {
        if self.holds_on && joint >= HANDS_STAY {
            return Quat::IDENTITY;
        }
        let (_, middle, most) = LEANS[joint];
        let salt = 20 + 3 * joint as u32;
        let turn = middle + most * Vec3::new(self.off(salt), self.off(salt + 1), self.off(salt + 2));
        Quat::from_euler(EulerRot::YXZ, turn.y.to_radians(), turn.x.to_radians(), turn.z.to_radians())
    }
}

/// A joint that leans, on top of what the clip does with it.
#[derive(Component)]
struct Leans {
    by: Quat,
    /// What it came to last time. A clip that stands still doesn't set the joint again.
    now: Option<Quat>,
}

/// A part of a model that this man goes without, such as a hat. No camera and no light sees it.
#[derive(Component)]
pub(crate) struct NotWorn;

pub(super) fn plugin(app: &mut App) {
    app.add_systems(
        PostUpdate,
        (
            (put_away, wear).chain().before(AnimationSystems),
            lean.after(AnimationSystems).before(TransformSystems::Propagate),
        )
            .chain(),
    );
}

/// What only some wear, nobody has on until [`wear`] knows better.
#[allow(clippy::type_complexity)]
fn put_away(
    mut commands: Commands,
    new: Query<(Entity, &GltfMaterialExtras), (Added<GltfMaterialExtras>, Allow<Disabled>)>,
) {
    for (part, extras) in &new {
        if kinds::read_worn(&extras.value).is_some() {
            commands.entity(part).insert((NotWorn, RenderLayers::none()));
        }
    }
}

/// Once for each man, and for parts that come later.
#[allow(clippy::type_complexity)]
fn wear(
    mut commands: Commands,
    men: Query<&Looks>,
    new: Query<Entity, Changed<Looks>>,
    new_parts: Query<Entity, (Or<(Added<Name>, Added<Mesh3d>)>, Allow<Disabled>)>,
    parts: Query<(Option<&Name>, Has<Mesh3d>, Option<&GltfMaterialExtras>), Allow<Disabled>>,
    (above, below): (Query<&ChildOf, Allow<Disabled>>, Query<&Children, Allow<Disabled>>),
    mut places: Query<&mut Transform, Allow<Disabled>>,
) {
    for man in &new {
        if let (Ok(looks), Ok(mut place)) = (men.get(man), places.get_mut(man)) {
            place.scale = looks.size();
        }
    }
    let of_new_men = new.iter().flat_map(|man| below.iter_descendants(man).map(move |part| (part, man)));
    let of_others =
        new_parts.iter().filter_map(|part| Some((part, above.iter_ancestors(part).find(|a| men.contains(*a))?)));
    for (part, man) in of_new_men.chain(of_others) {
        let (Ok(looks), Ok((name, has_mesh, extras))) = (men.get(man), parts.get(part)) else { continue };
        if has_mesh {
            commands.entity(part).insert(MeshTag::new(looks.number));
            if extras.and_then(|extras| kinds::read_worn(&extras.value)).is_some_and(|men| looks.wears(men)) {
                commands.entity(part).remove::<(NotWorn, RenderLayers)>();
            }
            continue;
        }
        let name = name.map_or("", |name| name.as_str());
        let Some(joint) = LEANS.iter().position(|(joint, ..)| *joint == name) else { continue };
        // No clip has moved him yet. How the joints above lie then says which way is up for this one.
        let turned = above
            .iter_ancestors(part)
            .take_while(|above| *above != man)
            .filter_map(|above| Some(places.get(above).ok()?.rotation))
            .fold(Quat::IDENTITY, |turned, above| above * turned);
        let by = turned.inverse() * looks.lean(joint) * turned;
        commands.entity(part).insert(Leans { by, now: None });
        if name == "head"
            && let Ok(mut head) = places.get_mut(part)
        {
            head.scale = Vec3::splat(looks.head());
        }
    }
}

fn lean(mut joints: Query<(&mut Leans, &mut Transform)>) {
    for (mut leans, mut joint) in &mut joints {
        if leans.now != Some(joint.rotation) {
            joint.rotation = leans.by * joint.rotation;
            leans.now = Some(joint.rotation);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neighbours_differ_and_nobody_is_a_giant() {
        let sizes: Vec<_> = (1..=100).map(|n| Looks::new(n).size()).collect();
        assert!(sizes.iter().all(|s| (s.x - 1.0).abs() <= WIDTH && (s.y - 1.0).abs() <= HEIGHT && s.z == 1.0));
        let tall = sizes.iter().filter(|s| s.y > 1.02).count();
        let short = sizes.iter().filter(|s| s.y < 0.98).count();
        assert!(tall > 10 && short > 10, "{tall} tall, {short} short");
        assert!(sizes.windows(2).all(|two| two[0] != two[1]));
    }

    #[test]
    fn hands_on_a_rail_stay_there() {
        let man = Looks { holds_on: true, ..Looks::new(7) };
        assert_eq!(man.size().y, 1.0);
        for (joint, (name, ..)) in LEANS.iter().enumerate() {
            assert_eq!(man.lean(joint) == Quat::IDENTITY, !matches!(*name, "neck_01" | "head"), "{name}");
        }
    }

    #[test]
    fn some_wear_hats_and_nobody_two() {
        let men = || (1..=1000).map(Looks::new);
        let hats = men().filter(|man| man.wears([0.0, 0.3])).count();
        assert!((250..350).contains(&hats), "{hats}");
        assert!(!men().any(|man| man.wears([0.0, 0.3]) && man.wears([0.3, 0.55])));

        let hat = GltfMaterialExtras { value: r#"{"kind":"cloth","worn":[0.0,0.3]}"#.into() };
        let shirt = GltfMaterialExtras { value: r#"{"kind":"cloth"}"#.into() };
        let shows = |looks: Option<Looks>, extras: &GltfMaterialExtras, late: bool| {
            let mut app = App::new();
            app.add_plugins(plugin);
            let man = app.world_mut().spawn_empty().id();
            let part = app.world_mut().spawn((Mesh3d::default(), Disabled, extras.clone(), ChildOf(man))).id();
            if late {
                app.update();
            }
            app.world_mut().entity_mut(man).insert_if_new(Transform::default());
            if let Some(looks) = looks {
                app.world_mut().entity_mut(man).insert(looks);
            }
            app.update();
            let part = app.world().entity(part);
            assert_eq!(part.contains::<NotWorn>(), part.contains::<RenderLayers>());
            !part.contains::<NotWorn>()
        };
        for late in [false, true] {
            for man in men().take(20) {
                assert_eq!(shows(Some(man), &hat, late), man.wears([0.0, 0.3]));
                assert!(shows(Some(man), &shirt, late));
            }
            assert!(!shows(None, &hat, late) && shows(None, &shirt, late));
        }
    }

    /// Whatever the order in which his parts come, and however often he is drawn.
    #[test]
    fn he_leans_once_and_all_his_meshes_carry_his_number() {
        let rest = Quat::from_rotation_y(1.0);
        let by = |late: bool, pictures: u32| {
            let mut app = App::new();
            app.add_plugins(plugin);
            let world = app.world_mut();
            let man = world.spawn(Looks::new(7)).id();
            if late {
                world.run_schedule(Main);
            }
            let spine = world.spawn((Name::new("spine_03"), Transform::from_rotation(rest), ChildOf(man))).id();
            let neck = world.spawn((Name::new("neck_01"), Transform::default(), ChildOf(spine))).id();
            let mesh = world.spawn((Mesh3d::default(), Disabled, ChildOf(man))).id();
            for _ in 0..pictures {
                app.update();
            }
            assert_eq!(app.world().get::<MeshTag>(mesh).map(|tag| tag.value), Some(7));
            rest * app.world().get::<Transform>(neck).unwrap().rotation
        };
        let once = by(false, 1);
        assert!(once.abs_diff_eq(Looks::new(7).lean(0) * rest, 1e-5));
        assert_eq!(once, by(true, 1));
        assert_eq!(once, by(false, 5));
    }
}
