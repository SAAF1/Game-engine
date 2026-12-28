//! What the simulation hands over: the loose water of every object at each of the last steps. Recorded in the fixed
//! steps, so it is the same however many pictures are drawn.

use super::{Moment, field::Room};
use crate::water::crossed::Crossed;
use crate::{
    play::{Passed, Path},
    water::close_up::felt,
};
use bevy::math::Vec3;
use eng_core::{DT, DVec3};
use eng_ocean::basin::Felt;
use eng_sim::SimApi;
use std::{collections::VecDeque, sync::Arc};

/// Steps kept: a little more than lead up to a picture. Beads that begin anew find their places in fewer.
const STEPS: usize = 40;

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
    /// As the object feels it, in its own space, m/s.
    pub wind: Vec3,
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
            each.push(Wave { held, moment: Moment::of(tank, pull, DT as f32), wind: wind.as_vec3() });
        }
        if each.is_empty() {
            return;
        }
        self.1.record(sim);
        self.0.push_back(Arc::new(Step { time: sim.frame().time, each }));
        if self.0.len() > STEPS {
            self.0.pop_front();
        }
    }
}
