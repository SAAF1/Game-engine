//! Rule 4 of `docs/specs/BREAKING.md`: what is brittle cracks through where a blow lands, if that brings enough. Many
//! weaker blows do it too.

use super::*;
use crate::snapping::Stick;

/// The least energy that cracks something brittle, as a share of its strength against bending times its volume. Set between
/// a brick, a stone of 20 cm and one of 50, in a wall and on a floor: `docs/research/breaking/expected-wall.md`.
const NEEDS: f64 = 0.01;
/// No side of it counts for more than so many times its thickness, as a crack doesn't need all of something long or flat.
const COUNTS: f64 = 3.0;
/// Less than this share of it only makes dust.
const DUST: f64 = 0.1;
/// A blow with half the need counts for less than half: for its share to the power of this. So a 20 cm stone takes nine of a
/// sledge, of the one to ten that are said of it.
const COUNTED: f64 = 1.8;
/// With so many times the need it breaks twice.
const TWICE: f64 = 5.0;

/// What of a blow went into a piece that may crack.
#[derive(Clone, Copy)]
pub(super) struct Into {
    met: Met,
    energy: f64,
}

impl<P: PhysicsApi> Runner<P> {
    /// Notes what may crack once the blow is over.
    pub(super) fn may_crack(&self, thing: Sequence, struck: &[Hit], all: &Blow, found: &mut BTreeMap<u32, Into>) {
        let Some((made_of, whole, _)) = self.parts_of(thing) else { return };
        for Hit { met, outcome, .. } in struck.iter().filter(|hit| hit.whole) {
            let piece = whole.piece(met.unit);
            let brittle = whole.kit.material(piece).fails == Fails::Shatters;
            if !brittle || covers(all, whole.kit.stick(piece)) {
                continue;
            }
            // What nothing holds takes some of the blow away with it. That share doesn't break it.
            let free = whole.holds(met.unit).iter().all(|hold| made_of.lost.contains(hold));
            let mass = self.object_of(thing).map_or(0.0, |(object, _)| object.body.mass);
            let share = if free && !self.is_fixed(thing) { mass / (mass + all.mass) } else { 1.0 };
            let energy = outcome.taken * share;
            found.entry(met.unit).or_insert(Into { met: *met, energy: 0.0 }).energy += energy;
        }
    }

    /// Cracks what got enough. Gives whether anything did.
    pub(super) fn crack(
        &mut self,
        thing: Sequence,
        found: BTreeMap<u32, Into>,
        by: Option<Name>,
    ) -> Result<bool, SimError> {
        let Some(made_in) = self.made_of.get(&thing).map(|made_of| made_of.made_in) else { return Ok(false) };
        let pose = self.bodies.get(thing).map(|body| self.physics.body(*body)).transpose()?;
        let pose = pose.map_or(Pose::IDENTITY, |body| body.pose);
        let mut any = false;
        for (unit, Into { met, energy }) in found {
            let Some(whole) = self.wholes.get_mut(&made_in).filter(|whole| !whole.has_broken(unit)) else { continue };
            let (piece, (from, to)) = (whole.piece(unit), whole.reach(unit));
            let (stick, material) = (*whole.kit.stick(piece), whole.kit.material(piece).clone());
            let part = energy / needs(&material, [to - from, stick.size[1], stick.size[2]]);
            if part < DUST || whole.wear_out(unit, part.powf(COUNTED)) < 1.0 {
                continue;
            }
            let along = stick.place(met.place)[0];
            let (least, sixth) = (whole.least(unit), (to - from) / 6.0);
            let (first, last) = (from + least, to - least);
            if first > last {
                continue;
            }
            // Twice lies around the blow, or as near to it as leaves room at both ends.
            let (low, high) = (first + sixth, last - sixth);
            let places = if part < TWICE || low > high {
                vec![along.clamp(first, last)]
            } else {
                let middle = along.clamp(low, high);
                // Rounding may put it a hair too near.
                vec![(middle - sixth).max(first), (middle + sixth).min(last)]
            };
            let name = whole.name(unit);
            let flies = met.blow.velocity.normalize_or_zero();
            let way = if flies.dot(stick.axes[1]).abs() > flies.dot(stick.axes[2]).abs() { 1 } else { 2 };
            let pulled = stick.axes[way] * flies.dot(stick.axes[way]).signum();
            let how = How {
                kind: BreakKind::Crack,
                velocity: met.blow.velocity,
                pulled,
                deep: tears(material.fails) * stick.size[way],
            };
            let broke = break_at(whole, unit, &places, &how)?;
            if broke.is_empty() {
                continue;
            }
            any = true;
            // Each part flies on as it would have with the whole piece.
            let units = broke.iter().flat_map(|snapped| snapped.into).filter_map(|name| whole.unit(name));
            let units: BTreeSet<u32> = units.filter(|unit| !whole.has_broken(*unit)).collect();
            let parts: Vec<_> = units.iter().map(|unit| (whole.name(*unit), whole.weight(*unit))).collect();
            let mass: f64 = parts.iter().map(|(_, (mass, _))| mass).sum();
            let given = std::mem::take(&mut self.shoves);
            for shove in given {
                if shove.piece != name {
                    self.shoves.push(shove);
                    continue;
                }
                self.shoves.extend(parts.iter().map(|(piece, (part, center))| Shove {
                    piece: *piece,
                    push: shove.push * (part / mass),
                    place: *center,
                    energy: shove.energy.map(|energy| energy * part / mass),
                    ..shove
                }));
            }
            let of = whole.kit.list.pieces[piece as usize].of.clone();
            for snapped in broke {
                let middle = [snapped.along, stick.size[1] / 2.0, stick.size[2] / 2.0];
                let place = (0..3).map(|i| stick.axes[i] * (stick.low[i] + middle[i])).sum();
                let (place, direction) = (pose.point_to_world(place), pose.rotation * flies);
                let (of, load, stored) = (of.clone(), 0.0, Stored::default());
                self.frame.snapped.push(SnapReport { snapped, place, direction, by, of, load, stored });
            }
            self.wears.insert(thing);
            self.waits(thing);
        }
        Ok(any)
    }
}

/// J.
fn needs(material: &blows::Material, size: [f64; 3]) -> f64 {
    let thick = size.into_iter().fold(f64::INFINITY, f64::min);
    let volume: f64 = size.into_iter().map(|side| side.min(COUNTS * thick)).product();
    NEEDS * material.strength.bending * 1e6 * volume
}

/// Whether a flat front lies on most of it. Then it pushes it, and bends it nowhere.
fn covers(blow: &Blow, stick: &Stick) -> bool {
    let (edge, flies) = (blow.edge.normalize_or_zero(), blow.velocity.normalize_or_zero());
    let reach = |axis: DVec3| {
        let lies = edge.dot(axis).abs();
        blow.wide * lies + blow.high * (1.0 - lies * lies).max(0.0).sqrt()
    };
    let across = (0..3).filter(|i| flies.dot(stick.axes[*i]).abs() < 0.7);
    blow.high > 0.0 && across.into_iter().all(|i| reach(stick.axes[i]) >= stick.size[i] / 2.0)
}
