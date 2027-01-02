//! What is bent by a load or swings because it lost one, and the ends that stay where something broke. Rule 10 of
//! `docs/specs/BREAKING.md`. The simulation has every piece straight; here they are only drawn with their bend.

use crate::ropes::{PIECES, RADIUS, Ropes, tube};
use crate::scene::{CurrentFrame, Origin, to_render};
use crate::torn::Tear;
use bevy::{mesh::VertexAttributeValues, platform::collections::HashMap, prelude::*};
use eng_core::{DT, DVec3, GRAVITY, Pose};
use eng_sim::{Bent, Frame, Name, PieceName, Remain};

/// What moved less than this isn't drawn anew, m.
const MOVED: f64 = 1e-4;
/// A joint may be fastened so far outside of the piece that it bends, m.
const BESIDE: f64 = 0.05;
/// How much of its swinging a hanging rope loses, as a share of what would stop it at once.
const LOSES: f64 = 0.15;

/// How every piece is bent in this picture.
#[derive(Resource, Default)]
pub(crate) struct Bends(HashMap<Name, Vec<Bent>>);

impl Bends {
    fn of(&self, thing: Name, piece: PieceName) -> impl Iterator<Item = &Bent> {
        self.0.get(&thing).into_iter().flatten().filter(move |bent| bent.piece == piece)
    }

    /// How far a place on a thing is from where the simulation has it, both as seen from that thing, m.
    pub(crate) fn moved(&self, frame: &Frame, thing: Name, place: DVec3) -> DVec3 {
        if !self.0.contains_key(&thing) {
            return DVec3::ZERO;
        }
        let Some(pieces) = frame.worn.get(&thing) else { return DVec3::ZERO };
        let beside = pieces.iter().filter(|worn| worn.bends).map(|worn| {
            let out = |i: usize| {
                let (at, low, size) = (worn.axes[i].dot(place), worn.low[i], worn.size[i]);
                let (low, high) = if i == 0 { (low + worn.reach[0], low + worn.reach[1]) } else { (low, low + size) };
                (low - at).max(at - high).max(0.0)
            };
            (out(0).max(out(1)).max(out(2)), worn.piece)
        });
        match beside.min_by(|a, b| a.0.total_cmp(&b.0)) {
            Some((far, piece)) if far < BESIDE => self.of(thing, piece).map(|bent| bent.at(place)).sum(),
            _ => DVec3::ZERO,
        }
    }
}

pub(crate) fn read_bends(frame: Res<CurrentFrame>, mut bends: ResMut<Bends>) {
    let now = frame.0.bent();
    if now.is_empty() && bends.0.is_empty() {
        return;
    }
    bends.0.clear();
    for bent in now {
        bends.0.entry(bent.thing).or_default().push(bent);
    }
}

/// Bends what is drawn of a piece, but only if its bend has changed.
pub(crate) fn bend(bends: Res<Bends>, mut tears: Query<(&mut Tear, &Mesh3d)>, mut meshes: ResMut<Assets<Mesh>>) {
    for (mut tear, mesh) in &mut tears {
        if tear.straight.is_empty() {
            continue;
        }
        let (now, most): (Vec<&Bent>, Vec<DVec3>) =
            bends.of(tear.thing, tear.piece).map(|bent| (bent, bent.most())).unzip();
        let same = |(a, b): (&DVec3, &DVec3)| a.distance(*b) < MOVED;
        if most.len() == tear.bent.len() && most.iter().zip(&tear.bent).all(same) {
            continue;
        }
        let Some(mut mesh) = meshes.get_mut(&mesh.0) else { continue };
        let place = |at: &[f32; 3]| {
            let at = Vec3::from(*at).as_dvec3();
            (at + now.iter().map(|bent| bent.at(at)).sum::<DVec3>()).as_vec3().to_array()
        };
        let places: Vec<_> = tear.straight.iter().map(place).collect();
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, VertexAttributeValues::Float32x3(places));
        mesh.compute_flat_normals();
        tear.bent = most;
    }
}

/// An end that is drawn.
pub(crate) struct Left {
    entity: Entity,
    mesh: Handle<Mesh>,
    /// How far it is from hanging down, at its top and at its end, radians. Nothing for what stands out.
    turned: Option<[f64; 2]>,
    at: Transform,
}

#[derive(Resource, Default)]
pub(crate) struct Ends(HashMap<(Name, u64, bool), Left>);

/// A rope that hangs from one end and swings, `seconds` after it was let go. How far from straight down each of its places
/// points, if it pointed `from` there then, radians. The lower ones come later.
fn hangs(from: f64, long: f64, seconds: f64) -> impl Fn(f64) -> f64 {
    let quick = (1.5 * GRAVITY / long).sqrt();
    move |share| {
        let seconds = (seconds - share * 0.6 / quick).max(0.0) * quick;
        let slower = (1.0 - LOSES * LOSES).sqrt();
        let (sin, cos) = (slower * seconds).sin_cos();
        from * (-LOSES * seconds).exp() * (cos + LOSES / slower * sin)
    }
}

/// Every end of a rope or another joint that stays on its thing. Ropes hang down, and go through what is below them.
pub(crate) fn place_ends(
    mut commands: Commands,
    (frame, origin, bends): (Res<CurrentFrame>, Res<Origin>, Res<Bends>),
    (mut ends, mut ropes): (ResMut<Ends>, ResMut<Ropes>),
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let frame = &frame.0;
    if frame.remains.is_empty() && ends.0.is_empty() {
        return;
    }
    let all = frame.names.iter().copied().zip(&frame.objects).filter(|(_, now)| !frame.gone.contains(&now.name));
    let things: HashMap<Name, Pose> = all.map(|(name, now)| (name, now.value)).collect();
    let mut there: HashMap<(Name, u64, bool), (&Remain, Pose)> = HashMap::default();
    for remain in frame.remains.iter().filter(|remain| remain.long > 1e-3) {
        let Some(pose) = things.get(&remain.thing) else { continue };
        let first = (remain.joint, remain.step, false);
        let key = if there.contains_key(&first) { (remain.joint, remain.step, true) } else { first };
        there.insert(key, (remain, *pose));
    }
    ends.0.retain(|key, left| {
        let stays = there.contains_key(key);
        if !stays {
            commands.entity(left.entity).despawn();
        }
        stays
    });
    for (key, (remain, pose)) in there {
        let place = remain.place + bends.moved(frame, remain.thing, remain.place);
        let way = pose.rotation * remain.way;
        let radius = remain.section.map_or(RADIUS, |section| section.radius() as f32);
        let mut at = Transform::from_translation(to_render(pose.point_to_world(place), &origin));
        let aside = DVec3::new(way.x, 0.0, way.z).try_normalize().unwrap_or(DVec3::X);
        let swings =
            hangs(way.dot(DVec3::NEG_Y).clamp(-1.0, 1.0).acos(), remain.long, frame.time - remain.step as f64 * DT);
        let turned = remain.hangs.then(|| [swings(0.0), swings(1.0)]);
        if !remain.hangs {
            at.rotation = pose.rotation.as_quat();
        }
        let before = ends.0.get_mut(&key);
        // How far it points aside turns with its thing too, but a rope at rest doesn't show it.
        let same = |before: Option<[f64; 2]>| match (before, turned) {
            (Some(a), Some(b)) => a.iter().zip(b).all(|(a, b)| (a - b).abs() * remain.long < 10.0 * MOVED),
            (before, now) => before.is_none() == now.is_none(),
        };
        if let Some(before) = before {
            if before.at != at {
                before.at = at;
                commands.entity(before.entity).insert(at);
            }
            if same(before.turned) {
                continue;
            }
        }
        let points: Vec<DVec3> = if remain.hangs {
            let step = remain.long / PIECES as f64;
            let mut point = DVec3::ZERO;
            let next = (0..PIECES).map(|i| {
                let (sin, cos) = swings((i as f64 + 0.5) / PIECES as f64).sin_cos();
                point += (aside * sin + DVec3::NEG_Y * cos) * step;
                point
            });
            [DVec3::ZERO].into_iter().chain(next).collect()
        } else {
            vec![DVec3::ZERO, remain.way * remain.long]
        };
        let side = if remain.hangs { DVec3::new(-aside.z, 0.0, aside.x) } else { remain.way.any_orthonormal_vector() };
        let drawn = tube(&points, side.as_vec3(), radius);
        if let Some(before) = ends.0.get_mut(&key) {
            before.turned = turned;
            // It may have been taken away on purpose.
            let _ = meshes.insert(&before.mesh, drawn);
            continue;
        }
        let mesh = meshes.add(drawn);
        let look = MeshMaterial3d(ropes.look(&mut materials));
        let entity = commands.spawn((Mesh3d(mesh.clone()), look, at)).id();
        ends.0.insert(key, Left { entity, mesh, turned, at });
    }
}

/// So many rings more a piece gets along it if something can bend it.
pub(crate) const RINGS: usize = 24;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rope_end_starts_where_it_was_and_comes_to_hang() {
        let at = |seconds: f64, share: f64| hangs(2.0, 3.0, seconds)(share);
        assert_eq!((at(0.0, 0.0), at(0.0, 1.0)), (2.0, 2.0));
        assert!((0..100).any(|i| at(i as f64 * 0.05, 0.0) < -0.2), "it swings past");
        assert!(at(30.0, 1.0).abs() < 1e-3);
        // No jumps.
        for i in 0..1000 {
            let time = i as f64 * 0.005;
            assert!((at(time + 0.005, 1.0) - at(time, 1.0)).abs() < 0.03);
        }
    }
}
