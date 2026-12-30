//! What the simulation hands over: the loose water of every object at each of the last steps. Recorded in the fixed
//! steps, so it is the same however many pictures are drawn.

use super::{Moment, damp::sticks, field::Room};
use crate::play::{Passed, Path};
use crate::water::crossed::Crossed;
use bevy::math::Vec3;
use eng_core::{DT, DVec3, Motion, Pose};
use eng_ocean::basin::Felt;
use eng_sim::{Rise, SimApi};
use std::{collections::VecDeque, sync::Arc};

/// Steps kept: a little more than lead up to a picture. Beads that begin anew find their places in fewer.
const STEPS: usize = 40;
/// See `JOLT` in `held.rs`.
const JOLT: f64 = 40.0;

/// What holds loose water.
#[derive(Debug)]
pub struct Held {
    pub name: String,
    pub room: Room,
    /// The low corner of the cells, in the object's own space.
    pub corner: Vec3,
    /// The most pieces there ever are.
    pub slots: u32,
}

#[derive(Debug)]
pub struct Wave {
    pub held: Arc<Held>,
    pub moment: Moment,
    /// See [`sticks`].
    pub sticks: Option<Vec<(u32, u16)>>,
    /// As the object feels it, in its own space, m/s.
    pub wind: Vec3,
    /// How far the sea outside has climbed up its sides.
    pub rises: Vec<Rise>,
}

/// One fixed step.
#[derive(Debug)]
pub struct Step {
    pub time: f64,
    pub each: Vec<Wave>,
}

/// Oldest first, and the sea that came over an edge in the last seconds.
#[derive(Clone, Default)]
pub struct LooseTrail(pub VecDeque<Arc<Step>>, pub Crossed);

/// All that is drawn of one step. A thread that runs the simulation can send it along with the frame.
#[derive(Clone)]
pub struct Noted(Arc<Step>, Crossed);

/// Steps are only ever added at the end, so the last one tells.
impl PartialEq for LooseTrail {
    fn eq(&self, other: &Self) -> bool {
        match (self.0.back(), other.0.back()) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (a, b) => a.is_none() && b.is_none(),
        }
    }
}

impl LooseTrail {
    /// How many there are now, of all objects.
    pub fn pieces(&self) -> usize {
        self.0.back().map_or(0, |step| step.each.iter().map(|wave| wave.moment.pieces.len()).sum())
    }

    /// Call it after every step of `sim`, which `path` already knows of.
    pub fn record(&mut self, sim: &impl SimApi, path: &Path) {
        let last = self.0.back().cloned();
        let mut each = Vec::new();
        for object in &sim.scenario().objects {
            let name = &object.name;
            let Some(tank) = sim.loose(name) else { continue };
            let old = last.iter().flat_map(|step| &step.each).find(|old| old.held.name == *name);
            let held = old.map_or_else(
                || {
                    let (corner, slots) = (tank.cells().corner, tank.settings().most as u32);
                    Arc::new(Held { name: name.clone(), room: Room::of(tank), corner, slots })
                },
                |old| old.held.clone(),
            );
            let newest: Vec<Arc<Passed>> = path.0.iter().rev().take(3).rev().cloned().collect();
            let now = sim.frame().time;
            let pull =
                felt(&newest, name, [now, now]).unwrap_or_else(|| Felt::still(Default::default())).pull.as_vec3();
            let poses: Vec<_> = newest.iter().rev().filter_map(|step| step.pose(name)).collect();
            let wind = match poses[..] {
                [pose, before, ..] => {
                    let blows = sim.sea().and_then(|sea| sea.wind.as_ref()).map_or(DVec3::ZERO, |wind| {
                        let (sin, cos) = wind.heading_deg.to_radians().sin_cos();
                        DVec3::new(sin, 0.0, -cos) * wind.wind_speed_10m
                    });
                    pose.rotation.inverse() * (blows - (pose.position - before.position) / DT)
                }
                _ => DVec3::ZERO,
            };
            let (moment, sticks) = (Moment::of(tank, pull, DT as f32), sticks(tank.wet(), now));
            let rises = sim.rises(name).to_vec();
            each.push(Wave { held, moment, sticks, wind: wind.as_vec3(), rises });
        }
        if each.is_empty() {
            return;
        }
        self.1.record(sim);
        let step = Arc::new(Step { time: sim.frame().time, each });
        self.take(Noted(step, self.1.clone()));
    }

    /// What a trail of its own recorded at its newest step, if there is any loose water.
    pub fn newest(&self) -> Option<Noted> {
        self.0.back().map(|step| Noted(step.clone(), self.1.clone()))
    }

    /// Adds what was recorded elsewhere.
    pub fn take(&mut self, Noted(step, crossed): Noted) {
        self.1 = crossed;
        self.0.push_back(step);
        if self.0.len() > STEPS {
            self.0.pop_front();
        }
    }
}

/// How something moved from one step to the next.
fn motion(before: &Pose, after: &Pose) -> Motion {
    let turned = after.rotation * before.rotation.inverse();
    let turned = if turned.w < 0.0 { -turned } else { turned };
    Motion { linear: (after.position - before.position) / DT, angular: turned.to_scaled_axis() / DT }
}

/// What was felt in a hull over the steps between two moments, on average.
fn felt<'a>(path: impl IntoIterator<Item = &'a Arc<Passed>>, name: &str, [from, to]: [f64; 2]) -> Option<Felt> {
    let poses: Vec<Pose> = (path.into_iter())
        .filter(|step| step.time > from - 2.5 * DT && step.time < to + 0.5 * DT)
        .filter_map(|step| step.pose(name))
        .collect();
    let all: Vec<Felt> = (poses.windows(3))
        .map(|p| {
            let mut felt = Felt::between(p[2].rotation, &motion(&p[0], &p[1]), &motion(&p[1], &p[2]), DT);
            let still = Felt::still(p[2].rotation).pull;
            felt.pull = still + (felt.pull - still).clamp_length_max(JOLT);
            felt.turns_faster = felt.turns_faster.clamp_length_max(JOLT / 10.0);
            felt
        })
        .collect();
    let count = all.len() as f64;
    let mean = |of: fn(&Felt) -> DVec3| all.iter().map(of).sum::<DVec3>() / count;
    match poses.last() {
        _ if !all.is_empty() => {
            Some(Felt { pull: mean(|f| f.pull), turns: mean(|f| f.turns), turns_faster: mean(|f| f.turns_faster) })
        }
        last => last.map(|pose| Felt::still(pose.rotation)),
    }
}
