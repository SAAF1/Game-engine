//! Scripted motion in place of real physics, so pictures can be built before the simulation exists.

use crate::facing::Facing;
use crate::*;
use eng_ocean::pieces::Tank;

/// Plays any scenario with made-up motion: hulls rock, bob and keep the speed they start with, everything else rides
/// the first hull stiffly, characters walk, and launched balls fly. Nothing collides, but balls splash where calm water
/// would be.
pub struct FakeSim {
    path: PathBuf,
    scenario: Scenario,
    sea: Option<SeaState>,
    models: Models,
    ticks: u64,
    walked: Vec<DVec3>,
    facings: Vec<Facing>,
    strides: Vec<StrideCounter>,
    /// Each with its velocity and mass.
    shots: Vec<(Projectile, DVec3, f64)>,
    frame: Frame,
}

/// How far the made-up sea has moved a hull from where it started.
fn rocking(t: f64, sea: bool) -> (DVec3, DQuat) {
    if !sea {
        return (DVec3::ZERO, DQuat::IDENTITY);
    }
    let bob = DVec3::Y * 0.4 * (t * 0.9).sin();
    let roll = DQuat::from_rotation_z(5f64.to_radians() * (t * 0.7).sin());
    let pitch = DQuat::from_rotation_x(2f64.to_radians() * (t * 0.5).sin());
    (bob, roll * pitch)
}

impl FakeSim {
    fn first_hull(&self) -> Option<&Object> {
        self.scenario.objects.iter().find(|o| o.body.layer == Layer::Hull)
    }

    /// What people stand on. Without a hull, the ground.
    fn floor(&self) -> Option<(BodyId, Pose)> {
        let Some(hull) = self.first_hull() else { return Some((BodyId(0), Pose::IDENTITY)) };
        let name = &hull.name;
        self.frame.objects.iter().find(|o| o.name == *name).map(|o| (BodyId(0), o.value))
    }

    /// Where something that started at `start` is now, if it is fixed to the first hull.
    fn carried(&self, start: Pose, t: f64) -> Pose {
        let pivot = self.first_hull().map_or(DVec3::ZERO, |h| h.body.pose.position);
        let (bob, turn) = rocking(t, self.sea.is_some());
        let sailed = self.first_hull().map_or(DVec3::ZERO, |h| h.body.motion.linear * t);
        Pose { position: pivot + sailed + bob + turn * (start.position - pivot), rotation: turn * start.rotation }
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
                        let (bob, turn) = rocking(t, self.sea.is_some());
                        Pose {
                            position: o.body.pose.position + o.body.motion.linear * t + bob,
                            rotation: turn * o.body.pose.rotation,
                        }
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
            .zip(self.walked.iter().zip(&self.facings))
            .map(|(c, (walked, facing))| {
                let start = Pose { position: c.value.position + *walked, ..Pose::IDENTITY };
                // People stay upright while the deck tilts.
                let pose = Pose { rotation: facing.rotation(), ..self.carried(start, t) };
                Named { name: c.name.clone(), value: pose }
            })
            .collect();
        let projectiles = self.shots.iter().map(|(p, ..)| *p).collect();
        let strides = self.strides.iter().map(|counter| counter.stride.clone()).collect();
        let names = self.scenario.objects.iter().map(|o| Name::made(&o.name)).collect();
        let people = self.scenario.characters.iter().map(|c| Name::made(&c.name)).collect();
        let (time, step) = (t, self.ticks);
        self.frame = Frame { time, step, objects, names, characters, people, strides, projectiles, ..Frame::default() };
    }
}

impl SimApi for FakeSim {
    fn load(path: &Path) -> Result<Self, SimError> {
        let scenario = Scenario::load(path)?;
        let sea = scenario.sea.as_ref().map(|sea| read_ron(&Scenario::beside(path, sea))).transpose()?;
        let models = Models::load(path, &scenario)?;
        let people = scenario.characters.len();
        let walked = vec![DVec3::ZERO; people];
        let mut sim = Self {
            path: path.to_owned(),
            scenario,
            sea,
            models,
            ticks: 0,
            walked,
            facings: Vec::new(),
            strides: vec![StrideCounter::default(); people],
            shots: Vec::new(),
            frame: Frame::default(),
        };
        sim.build_frame();
        sim.facings =
            vec![Facing::new(sim.floor().map(|(id, pose)| (id, pose.rotation))); sim.scenario.characters.len()];
        sim.build_frame();
        Ok(sim)
    }

    fn scenario(&self) -> &Scenario {
        &self.scenario
    }

    fn model(&self, object: &str) -> Option<&AssetManifest> {
        self.models.of(object)
    }

    fn sea(&self) -> Option<&SeaState> {
        self.sea.as_ref()
    }

    fn loose(&self, _object: &str) -> Option<&Tank> {
        None
    }

    fn came(&self, _object: &str) -> &[Came] {
        &[]
    }

    fn rises(&self, _object: &str) -> &[Rise] {
        &[]
    }

    fn flying(&self) -> &[Flying] {
        &[]
    }

    fn step(&mut self) -> Result<(), SimError> {
        let mut splashes = Vec::new();
        for (Projectile { id, position, radius }, velocity, mass) in &mut self.shots {
            let above = position.y > 0.0;
            velocity.y -= GRAVITY * DT;
            *position += *velocity * DT;
            if self.sea.is_some() && above && position.y <= 0.0 {
                splashes.push(Splash {
                    what: Lost::Projectile(*id),
                    point: DVec3::new(position.x, 0.0, position.z),
                    velocity: *velocity,
                    water: DVec3::ZERO,
                    radius: *radius,
                    energy: 0.5 * *mass * velocity.length_squared(),
                });
            }
        }
        let hull = self.floor();
        for (i, character) in self.scenario.characters.iter().enumerate() {
            // The latest, wherever it stands in the file. Of two at once, the lower one.
            let told = self.scenario.events.iter().filter_map(|e| match e {
                Event::Walk { at, character: who, input } if *who == character.name => {
                    Some(((at / DT).round() as u64, input.walk)).filter(|(tick, _)| *tick <= self.ticks)
                }
                _ => None,
            });
            let walk = told.max_by_key(|(tick, _)| *tick).map_or(DVec3::ZERO, |(_, walk)| walk);
            self.walked[i] += walk * DT;
            self.facings[i].step(walk, hull.map(|(id, pose)| (id, pose.rotation)));
            let feet = self.frame.characters[i].value.position;
            self.strides[i].step(walk, feet, hull.map(|(id, _)| id), |_| hull.map(|(_, pose)| pose));
        }
        let place = |name: &str| self.frame.objects.iter().find(|o| o.name == name).map(|o| o.value);
        for (number, event) in self.scenario.events.iter().enumerate() {
            let (at, from, offset, speed, radius, mass) = match event {
                Event::Walk { .. } | Event::Smoke { .. } | Event::Steer { .. } | Event::Drive { .. } => continue,
                // Nothing swings, comes or goes in made-up motion.
                Event::Turn { .. }
                | Event::Vanish { .. }
                | Event::Away { .. }
                | Event::Back { .. }
                | Event::Change { .. }
                | Event::LetGo { .. }
                | Event::Strike { .. }
                | Event::Join { .. }
                | Event::Work { .. }
                | Event::Cut { .. }
                | Event::Play { .. }
                | Event::Add { .. }
                | Event::AddPerson { .. } => continue,
                Event::Launch { at, from, offset, speed, radius, mass, .. }
                | Event::LaunchAt { at, from, offset, speed, radius, mass, .. } => {
                    (at, from, offset, speed, radius, mass)
                }
            };
            if (at / DT).round() as u64 == self.ticks
                && let Some(source) = place(from)
            {
                let position = source.point_to_world(*offset);
                let aim = match event {
                    Event::Launch { direction, .. } => source.rotation * *direction,
                    Event::LaunchAt { target, point, .. } => {
                        place(target).unwrap_or_default().point_to_world(*point) - position
                    }
                    _ => continue,
                };
                let direction = aim.try_normalize().ok_or_else(|| match event {
                    Event::LaunchAt { target, .. } => load::bad_event(&self.path, number, *at, &load::no_aim(target)),
                    _ => PhysicsError::Invalid("a launch needs a direction".into()).into(),
                })?;
                let velocity = direction * *speed;
                let id = self.shots.len() as u64;
                self.shots.push((Projectile { id, position, radius: *radius }, velocity, *mass));
            }
        }
        let blown = self.scenario.events.iter().filter_map(|event| {
            let Event::Smoke { at, from, offset, direction, smoke } = event else { return None };
            let source = place(from).filter(|_| (at / DT).round() as u64 == self.ticks)?;
            Some(Blown {
                time: self.ticks as f64 * DT,
                place: source.point_to_world(*offset),
                direction: source.rotation * direction.normalize(),
                velocity: DVec3::ZERO,
                from: (Name::made(from), *offset),
                smoke: *smoke,
            })
        });
        let blown = blown.collect();
        self.ticks += 1;
        self.build_frame();
        self.frame.splashes = splashes;
        self.frame.blown = blown;
        Ok(())
    }

    fn frame(&self) -> &Frame {
        &self.frame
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
        let mut splashes = Vec::new();
        for _ in 0..180 {
            sim.step().unwrap();
            splashes.extend(sim.frame().splashes.iter().map(|splash| splash.point));
        }
        let now = sim.frame();
        assert!((now.time - 3.0).abs() < 1e-9);
        assert_eq!((now.objects.len(), now.characters.len(), now.projectiles.len()), (13, 1, 2));
        assert_ne!(now.objects[0].value, start.objects[0].value);
        assert!(now.characters[0].value.position.z < start.characters[0].value.position.z - 2.0);
        assert!(now.projectiles.iter().any(|ball| ball.position.x > 300.0));
        assert_eq!(splashes.len(), 1, "{splashes:?}");
        assert!(sim.model("hull").unwrap().interior_mask.is_some());
    }

    #[test]
    fn each_launch_happens_once_whatever_its_time() {
        for tenth in 0..50 {
            let mut sim = FakeSim::load(&scenario("fake.scenario.ron")).unwrap();
            sim.scenario.events.retain(|e| matches!(e, Event::Launch { .. }));
            sim.scenario.events.truncate(1);
            let Event::Launch { at, .. } = &mut sim.scenario.events[0] else { unreachable!() };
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
