//! Scripted motion in place of real physics, so pictures can be built before the simulation exists.
//! Also [`stand_in`], the real [`Runner`] on fake physics.

use crate::*;
use eng_physics::fake::FakeWorld;
use std::collections::BTreeMap;

/// Plays any scenario with made-up motion: hulls rock and bob, everything else rides the first
/// hull stiffly, characters walk, and cannonballs fly. Nothing collides.
pub struct FakeSim {
    scenario: Scenario,
    sea: SeaState,
    models: BTreeMap<String, AssetManifest>,
    ticks: u64,
    walked: Vec<DVec3>,
    shots: Vec<(Projectile, DVec3)>,
    frame: Frame,
}

/// How far the made-up sea has moved a hull from where it started.
fn rocking(t: f64) -> (DVec3, DQuat) {
    let bob = DVec3::Y * 0.4 * (t * 0.9).sin();
    let roll = DQuat::from_rotation_z(5f64.to_radians() * (t * 0.7).sin());
    let pitch = DQuat::from_rotation_x(2f64.to_radians() * (t * 0.5).sin());
    (bob, roll * pitch)
}

impl FakeSim {
    fn first_hull(&self) -> Option<&Object> {
        self.scenario.objects.iter().find(|o| o.body.layer == Layer::Hull)
    }

    /// Where something that started at `start` is now, if it is fixed to the first hull.
    fn carried(&self, start: Pose, t: f64) -> Pose {
        let pivot = self.first_hull().map_or(DVec3::ZERO, |h| h.body.pose.position);
        let (bob, turn) = rocking(t);
        Pose { position: pivot + bob + turn * (start.position - pivot), rotation: turn * start.rotation }
    }

    fn build_frame(&mut self) {
        let t = self.ticks as f64 * DT;
        let objects = self
            .scenario
            .objects
            .iter()
            .map(|o| {
                let pose = match (o.body.kind, o.body.layer) {
                    (BodyKind::Static, _) => o.body.pose,
                    (_, Layer::Hull) => {
                        let (bob, turn) = rocking(t);
                        Pose { position: o.body.pose.position + bob, rotation: turn * o.body.pose.rotation }
                    }
                    _ => self.carried(o.body.pose, t),
                };
                Named { name: o.name.clone(), value: pose }
            })
            .collect();
        let characters = self
            .scenario
            .characters
            .iter()
            .zip(&self.walked)
            .map(|(c, walked)| {
                let start = Pose { position: c.value.position + *walked, ..Pose::IDENTITY };
                // People stay upright while the deck tilts.
                let pose = Pose { rotation: DQuat::IDENTITY, ..self.carried(start, t) };
                Named { name: c.name.clone(), value: pose }
            })
            .collect();
        let projectiles = self.shots.iter().map(|(p, _)| *p).collect();
        self.frame = Frame { time: t, objects, characters, projectiles, impacts: Vec::new() };
    }
}

impl SimApi for FakeSim {
    fn load(path: &Path) -> Result<Self, SimError> {
        let scenario = Scenario::load(path)?;
        let sea = read_ron(&Scenario::beside(path, &scenario.sea))?;
        let models = load_models(path, &scenario)?;
        let walked = vec![DVec3::ZERO; scenario.characters.len()];
        let mut sim = Self { scenario, sea, models, ticks: 0, walked, shots: Vec::new(), frame: Frame::default() };
        sim.build_frame();
        Ok(sim)
    }

    fn scenario(&self) -> &Scenario {
        &self.scenario
    }

    fn model(&self, object: &str) -> Option<&AssetManifest> {
        self.models.get(object)
    }

    fn sea(&self) -> &SeaState {
        &self.sea
    }

    fn step(&mut self) -> Result<(), SimError> {
        let now = self.ticks as f64 * DT;
        for (position, velocity) in self.shots.iter_mut().map(|(p, v)| (&mut p.position, v)) {
            velocity.y -= GRAVITY * DT;
            *position += *velocity * DT;
        }
        for (i, character) in self.scenario.characters.iter().enumerate() {
            let input = self.scenario.events.iter().rev().find_map(|e| match e {
                Event::Walk { at, character: who, input } if *at <= now && *who == character.name => Some(input),
                _ => None,
            });
            self.walked[i] += input.map_or(DVec3::ZERO, |i| i.walk * DT);
        }
        for event in &self.scenario.events {
            let Event::Fire { at, from, offset, direction, speed, radius, .. } = event else { continue };
            if (at / DT).round() as u64 == self.ticks
                && let Some(ship) = self.frame.objects.iter().find(|o| o.name == *from)
            {
                let position = ship.value.point_to_world(*offset);
                let velocity = ship.value.rotation * direction.normalize() * *speed;
                let id = self.shots.len() as u64;
                self.shots.push((Projectile { id, position, radius: *radius }, velocity));
            }
        }
        self.ticks += 1;
        self.build_frame();
        Ok(())
    }

    fn frame(&self) -> &Frame {
        &self.frame
    }
}

/// The real scenario runner with [`FakeWorld`], simple waves and simple buoyancy. Things fall, float
/// and fly but never touch, so nothing about contacts can be learned from it.
pub fn stand_in(scenario: &Path) -> Result<Runner<FakeWorld>, SimError> {
    Runner::with(scenario, FakeWorld::default(), |sea| Ok(Box::new(SineSea(sea))), simple_buoyancy)
}

/// Waves that only go up and down.
struct SineSea(SeaState);

impl WaterSurface for SineSea {
    fn sample(&self, x: f64, z: f64, t: f64) -> WaterSample {
        let (mut height, mut rise) = (0.0, 0.0);
        for wave in &self.0.waves {
            let (sin, cos) = wave.heading_deg.to_radians().sin_cos();
            let k = std::f64::consts::TAU / wave.wavelength;
            let speed = (GRAVITY * k).sqrt();
            let angle = k * (sin * x - cos * z) - speed * t + wave.phase;
            height += wave.amplitude * angle.sin();
            rise -= wave.amplitude * speed * angle.cos();
        }
        WaterSample { height, normal: DVec3::Y, velocity: DVec3::Y * rise }
    }
}

#[allow(clippy::too_many_arguments)]
fn simple_buoyancy(
    water: &dyn WaterSurface,
    hull: &HullFloat,
    mass: f64,
    pose: &Pose,
    center_of_mass: DVec3,
    motion: &Motion,
    t: f64,
    out: &mut Vec<ForceAt>,
) {
    out.clear();
    let share = mass / hull.columns.len() as f64;
    for column in &hull.columns {
        let bottom = pose.point_to_world(column.bottom);
        let sample = water.sample(bottom.x, bottom.z, t);
        let depth = (sample.height - bottom.y).clamp(0.0, column.height);
        if depth > 0.0 {
            let point = bottom + DVec3::Y * depth / 2.0;
            let slip = motion.at(point, center_of_mass) - sample.velocity;
            let drag = DVec3::new(hull.drag_horizontal, hull.drag_vertical, hull.drag_horizontal) * slip * share;
            let lift = DVec3::Y * WATER_DENSITY * GRAVITY * column.area * depth;
            out.push(ForceAt { force: lift - drag, point });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scenario(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scenarios").join(name)
    }

    #[test]
    fn fake_scene_has_every_kind_of_thing_and_moves() {
        let mut sim = FakeSim::load(&scenario("fake.scenario.ron")).unwrap();
        let start = sim.frame().clone();
        for _ in 0..180 {
            sim.step().unwrap();
        }
        let now = sim.frame();
        assert!((now.time - 3.0).abs() < 1e-9);
        assert_eq!((now.objects.len(), now.characters.len(), now.projectiles.len()), (12, 1, 1));
        assert_ne!(now.objects[0].value, start.objects[0].value);
        assert!(now.characters[0].value.position.z < start.characters[0].value.position.z - 2.0);
        assert!(now.projectiles[0].position.x > 300.0);
        assert!(sim.model("hull").unwrap().interior_mask.is_some());
    }

    #[test]
    fn each_shot_is_fired_once_whatever_its_time() {
        for tenth in 0..50 {
            let mut sim = FakeSim::load(&scenario("fake.scenario.ron")).unwrap();
            sim.scenario.events.retain(|e| matches!(e, Event::Fire { .. }));
            let Event::Fire { at, .. } = &mut sim.scenario.events[0] else { unreachable!() };
            *at = tenth as f64 / 10.0;
            (0..310).for_each(|_| sim.step().unwrap());
            assert_eq!(sim.frame().projectiles.len(), 1, "fired at {tenth}/10 s");
        }
    }

    #[test]
    fn example_scenario_parses() {
        FakeSim::load(&scenario("raft.scenario.ron")).unwrap();
    }

    #[test]
    fn a_missing_file_is_named_in_the_error() {
        let error = FakeSim::load(&scenario("nope.scenario.ron")).err().unwrap().to_string();
        assert!(error.contains("nope.scenario.ron"), "{error}");
    }
}
