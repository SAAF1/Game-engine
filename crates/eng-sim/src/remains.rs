//! What stays when something lets go: the ends of a rope, and a stick that swings because it lost its load. Rule 10 of
//! `docs/specs/BREAKING.md`. Nothing here moves anything in the simulation.

use crate::letting_go::{Member, Section, Stored, Swing, Way};
use crate::snapping::Stick;
use crate::*;
use std::collections::HashMap;

/// So many ends of ropes and other joints stay, in the whole scene.
pub const REMAINS: usize = 200;

/// One end of a rope, or of another joint that says what it is made of, still on its thing after it broke or was cut.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Remain {
    /// What it was an end of.
    pub joint: Name,
    /// What it is on.
    pub thing: Name,
    /// Where on that, as seen from it.
    pub place: DVec3,
    /// The way it went from there when it broke, as seen from the thing, with length 1.
    pub way: DVec3,
    /// How much of it there is, m.
    pub long: f64,
    /// A rope hangs down. All else stands out as it did.
    pub hangs: bool,
    /// Its material and how thick it is, if the joint said so.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub of: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub section: Option<Section>,
    /// The step in which it broke, and how fast this end sprang back then, m/s.
    pub step: u64,
    pub speed: f64,
}

/// A long piece of something that a joint can bend, because fastenings hold it elsewhere.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bend {
    pub joint: Name,
    pub thing: Name,
    pub piece: PieceName,
    /// Along the piece and square to it, as seen from the thing, and where it begins on the first, m.
    pub(crate) axes: [DVec3; 3],
    pub(crate) low: f64,
    /// Where the joint pulls, in m along the piece, and where the nearest fastenings below and above that are.
    pub(crate) along: f64,
    pub(crate) holds: [Option<f64>; 2],
    /// Each for a push along one of the two axes square to it: how far it gives for each newton, the push that would break
    /// it, N, and how often it swings by itself, times a second.
    pub(crate) gives: [f64; 2],
    pub(crate) most: [f64; 2],
    pub(crate) swings: [f64; 2],
}

/// What is closer to its hold than this doesn't bend, m.
const CLOSE: f64 = 0.01;

impl Bend {
    /// `named` after the joint, the thing and the piece. `reach` is from where to where the piece goes, `along` where the
    /// joint is on it and `holds` where its fastenings are. `None` if nothing holds it, or only right there.
    pub(crate) fn new(
        (joint, thing, piece): (Name, Name, PieceName),
        stick: &Stick,
        reach: (f64, f64),
        along: f64,
        holds: &[f64],
        material: &blows::Material,
    ) -> Option<Self> {
        let along = along.clamp(reach.0, reach.1);
        let low = holds.iter().copied().filter(|hold| *hold <= along).reduce(f64::max);
        let high = holds.iter().copied().filter(|hold| *hold > along).reduce(f64::min);
        let arms = [low.map(|low| along - low), high.map(|high| high - along)];
        if arms.iter().flatten().any(|arm| *arm < CLOSE) {
            return None;
        }
        // A load that isn't in the middle bends it like one in the middle of something shorter. `bent` is the length that
        // gives the same stress, and `over` what else swings along.
        let (way, long, bent, over) = match arms {
            [Some(a), Some(b)] => {
                let (long, all) = (libm::cbrt(16.0 * a * a * b * b / (a + b)), a + b);
                (Way::Middle, long, 4.0 * a * b / all, (all - long) / 2.0)
            }
            [Some(arm), None] => (Way::End, arm, arm, reach.1 - along),
            [None, Some(arm)] => (Way::End, arm, arm, along - reach.0),
            [None, None] => return None,
        };
        let members = [1, 2].map(|i| Member {
            section: stick.fills[i - 1].section(stick.size[3 - i], stick.size[i]),
            long,
            way,
            stiffness: material.stiffness * 1e9,
            density: material.density,
        });
        Some(Self {
            joint,
            thing,
            piece,
            axes: stick.axes,
            low: stick.low[0],
            along,
            holds: [low, high],
            gives: members.map(|member| 1.0 / member.spring()),
            most: members.map(|member| Member { long: bent, ..member }.load_at(material.strength.bending * 1e6)),
            swings: members.map(|member| member.swings(over * member.density * member.section.area())),
        })
    }

    /// How far a place along the piece goes, as a share of how far the one goes where the joint pulls.
    fn share(&self, along: f64) -> f64 {
        match self.holds {
            [None, None] => 0.0,
            [Some(low), Some(high)] => {
                // The load is `a` from one end, and this place is `x` from the same one. Past the holds it goes on straight.
                let (x, a, b) = if along <= self.along {
                    (along - low, self.along - low, high - self.along)
                } else {
                    (high - along, high - self.along, self.along - low)
                };
                let long = a + b;
                let past = x.min(0.0) * (long * long - b * b);
                let x = x.max(0.0);
                (past + x * (long * long - b * b - x * x)) / (2.0 * a * a * b)
            }
            [hold, other] => {
                let hold = hold.or(other).unwrap_or_default();
                let arm = self.along - hold;
                let x = (along - hold) / arm;
                if x <= 0.0 {
                    0.0
                } else if x <= 1.0 {
                    x * x * (3.0 - x) / 2.0
                } else {
                    1.0 + 1.5 * (x - 1.0)
                }
            }
        }
    }

    /// How far it gives where the joint pulls, m along each of the two axes, under a force as seen from its thing.
    fn under(&self, force: DVec3) -> [f64; 2] {
        [0, 1].map(|i| self.axes[i + 1].dot(force).clamp(-self.most[i], self.most[i]) * self.gives[i])
    }
}

/// A piece that lost a load without breaking. It swings through its unloaded place and comes to rest there.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Swinging {
    pub bend: Bend,
    /// How far it was bent, like [`Bend::under`].
    pub(crate) from: [f64; 2],
    /// The step in which it lost its load.
    pub step: u64,
}

impl Swinging {
    pub(crate) fn swing(&self, i: usize) -> Swing {
        Swing { from: self.from[i], to: 0.0, swings: self.bend.swings[i] }
    }

    fn seconds(&self, time: f64) -> f64 {
        time - self.step as f64 * DT
    }

    /// Whether nobody can see it move any more.
    pub(crate) fn rests(&self, time: f64) -> bool {
        (0..2).all(|i| self.swing(i).rests(self.seconds(time)))
    }
}

/// How far a piece is bent at one moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bent {
    pub thing: Name,
    pub piece: PieceName,
    /// The joint that does it, or did.
    pub joint: Name,
    bend: Bend,
    gave: [f64; 2],
}

impl Bent {
    /// How far a place on the piece is from where the simulation has it, m. Both as seen from the thing.
    pub fn at(&self, place: DVec3) -> DVec3 {
        let Bend { axes, low, .. } = self.bend;
        (axes[1] * self.gave[0] + axes[2] * self.gave[1]) * self.bend.share(axes[0].dot(place) - low)
    }

    /// The same where the joint pulls.
    pub fn most(&self) -> DVec3 {
        self.bend.axes[1] * self.gave[0] + self.bend.axes[2] * self.gave[1]
    }
}

/// Something let go, whatever it was: see [`Frame::let_go`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LetsGo<'a> {
    /// In the world.
    pub place: DVec3,
    /// The way it was pulled or struck, in the world, with length 1. 0 if nothing did.
    pub direction: DVec3,
    /// What it was made of, if that is known.
    pub of: Option<&'a str>,
    /// What it held, N.
    pub load: f64,
    pub stored: Stored,
    pub by: Option<Name>,
}

impl Frame {
    /// Everything that broke or was cut in this step, joints and pieces alike. For sounds, dust and whatever else shouldn't
    /// ask what it was.
    pub fn let_go(&self) -> impl Iterator<Item = LetsGo<'_>> {
        let joints = self.broken.iter().map(|one| LetsGo {
            place: one.place,
            direction: one.direction,
            of: one.of.as_deref(),
            load: one.held.pull,
            stored: one.stored,
            by: one.by,
        });
        joints.chain(self.snapped.iter().map(|one| LetsGo {
            place: one.place,
            direction: one.direction,
            of: Some(&one.of),
            load: one.load,
            stored: one.stored,
            by: one.by,
        }))
    }

    /// Every piece that is bent now, once for each joint that bends it: they add up. Only to be drawn, for the simulation
    /// has all of them straight.
    pub fn bent(&self) -> Vec<Bent> {
        if self.bends.is_empty() && self.swinging.is_empty() {
            return Vec::new();
        }
        let poses: HashMap<Name, Pose> = self.names.iter().copied().zip(self.objects.iter().map(|o| o.value)).collect();
        let pulled = self.bends.iter().filter_map(|bend| Some((*bend, self.pulls(bend, &poses)?)));
        let swinging = self.swinging.iter().map(|one| {
            let seconds = one.seconds(self.time);
            (one.bend, [0, 1].map(|i| one.swing(i).at(seconds)))
        });
        let all = pulled.chain(swinging);
        all.map(|(bend, gave)| Bent { thing: bend.thing, piece: bend.piece, joint: bend.joint, bend, gave }).collect()
    }

    /// How far its joint bends it now, like [`Bend::under`].
    fn pulls(&self, bend: &Bend, poses: &HashMap<Name, Pose>) -> Option<[f64; 2]> {
        let place = self.joints.binary_search_by_key(&bend.joint, |tied| tied.name).ok()?;
        let (Tied { ends, kind, strength, .. }, held) = (&self.joints[place], self.strained.get(place)?.held);
        let most = strength.as_ref()?.pull;
        let own = usize::from(ends[1].0 == bend.thing);
        let pose = poses.get(&bend.thing)?;
        let force = if let JointKind::Rope { .. } = kind {
            let (to, at) = &ends[1 - own];
            let way = poses.get(to)?.point_to_world(at.position) - pose.point_to_world(ends[own].1.position);
            way.normalize_or_zero() * held.pull.min(most)
        } else {
            let on_second = held.on_second.clamp_length_max(most);
            if own == 1 { on_second } else { -on_second }
        };
        Some(bend.under(pose.rotation.inverse() * force))
    }

    /// The same for all of them, as [`Self::swinging`] needs it.
    pub(crate) fn pulls_of(&self, bends: &[Bend]) -> Vec<Swinging> {
        let poses = self.names.iter().copied().zip(self.objects.iter().map(|o| o.value)).collect();
        let one = |bend: &Bend| Some(Swinging { bend: *bend, from: self.pulls(bend, &poses)?, step: self.step });
        bends.iter().filter_map(one).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bend(holds: [Option<f64>; 2]) -> Bend {
        let name: Name = ron::from_str("7").unwrap();
        Bend {
            joint: name,
            thing: name,
            piece: PieceName { made_in: name, piece: 0, stretch: 0 },
            axes: [DVec3::X, DVec3::Y, DVec3::Z],
            low: 0.0,
            along: 3.0,
            holds,
            gives: [1e-3; 2],
            most: [50.0; 2],
            swings: [5.0; 2],
        }
    }

    #[test]
    fn a_bend_is_smooth_and_stays_where_it_is_held() {
        for holds in [[Some(1.0), None], [None, Some(4.0)], [Some(1.0), Some(4.0)]] {
            let bend = bend(holds);
            assert!((bend.share(3.0) - 1.0).abs() < 1e-12, "{holds:?}");
            for hold in holds.into_iter().flatten() {
                assert!(bend.share(hold).abs() < 1e-12, "{holds:?}");
            }
            // Neither a step nor a kink.
            let slope = |x: f64| (bend.share(x + 1e-4) - bend.share(x - 1e-4)) / 2e-4;
            for i in 0..1000 {
                let x = i as f64 * 0.005;
                assert!((slope(x + 0.005) - slope(x)).abs() < 0.02, "{holds:?} at {x}");
            }
        }
    }

    #[test]
    fn it_bends_no_further_than_what_would_break_it() {
        let [y, z] = bend([Some(1.0), None]).under(DVec3::new(1e6, 20.0, -1e6));
        assert!((y - 0.02).abs() < 1e-12 && (z + 0.05).abs() < 1e-12, "{y} {z}");
    }
}
