use crate::metrics::outline;
use crate::players::Player;
use crate::*;
use std::collections::BTreeMap;

/// The signature of [`eng_ocean::buoyancy`], so that tests can use a simpler one.
pub type Buoyancy = fn(&dyn WaterSurface, &HullFloat, f64, &Pose, DVec3, &Motion, f64, &mut Vec<ForceAt>);

/// Ocean and physics running a scenario together.
pub type Sim = Runner<World>;

/// The world ends this far below calm water and below the lowest thing that can't move.
const DEPTH: f64 = 50.0;
/// What fell out of the world goes round below its end: from this far down it starts again at the top, metres.
const DEEPEST: f64 = 1000.0;
/// Without either of those. Something has to end a fall.
const NO_GROUND: f64 = -1000.0;

/// [`Sim`] on any physics engine.
pub struct Runner<P> {
    path: PathBuf,
    pub(crate) scenario: Scenario,
    pub(crate) sea: Option<SeaState>,
    pub(crate) models: BTreeMap<String, AssetManifest>,
    ocean: Option<Box<dyn WaterSurface>>,
    buoyancy: Buoyancy,
    pub(crate) physics: P,
    pub(crate) state: State,
    /// See [`Runner::scenario_hash`]. Worked out once, because it takes long for a big map.
    pub(crate) hash: String,
    /// In scenario order.
    floats: Vec<Option<HullFloat>>,
    /// Below this height things have fallen out of the world, see [`Frame::lost`].
    bottom: f64,
    /// Only used within a step.
    forces: Vec<ForceAt>,
    /// The last step for whoever looks. The next one doesn't depend on it.
    frame: Frame,
}

/// Everything that changes as a scenario runs, except for physics. A saved game holds all of it, so whatever the next
/// step depends on belongs here and not in [`Runner`].
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct State {
    /// Steps taken. Events are compared with this, never with the time, which is rounded.
    pub tick: u64,
    /// In scenario order, like the next three.
    pub bodies: Vec<BodyId>,
    pub characters: Vec<CharacterId>,
    pub inputs: Vec<CharacterInput>,
    pub facings: Vec<Facing>,
    /// By player number.
    pub players: Vec<Player>,
    /// Everything launched so far, by projectile id.
    pub flights: Vec<Flight>,
    /// What has already fallen out of the world, by place in the scenario.
    pub lost_objects: Vec<usize>,
    pub lost_people: Vec<usize>,
}

/// What the files say, before anything has moved.
pub(crate) struct Scene {
    path: PathBuf,
    pub scenario: Scenario,
    pub sea: Option<SeaState>,
    ocean: Option<Box<dyn WaterSurface>>,
    pub models: BTreeMap<String, AssetManifest>,
    /// In scenario order, like the next one.
    pub bodies: Vec<BodyDesc>,
    floats: Vec<Option<HullFloat>>,
    bottom: f64,
    pub hash: String,
}

impl Scene {
    pub fn read(
        path: &Path,
        ocean: impl FnOnce(SeaState) -> Result<Box<dyn WaterSurface>, OceanError>,
    ) -> Result<Self, SimError> {
        let scenario = Scenario::load(path)?;
        let (sea, ocean) = match &scenario.sea {
            Some(file) => {
                let file = Scenario::beside(path, file);
                let sea: SeaState = read_ron(&file)?;
                let ocean = ocean(sea.clone());
                (Some(sea), Some(ocean.map_err(|e| SimError::Scenario { path: file, message: e.to_string() })?))
            }
            None => (None, None),
        };
        let models = load_models(path, &scenario)?;
        let (mut bodies, mut floats) = (Vec::new(), Vec::new());
        let mut lowest = sea.as_ref().map(|_| 0.0);
        for object in &scenario.objects {
            let (body, float) = with_model(object, models.get(&object.name)).map_err(|message| {
                let message = format!("object `{}`: {message}", object.name);
                SimError::Scenario { path: path.to_owned(), message }
            })?;
            if body.kind == BodyKind::Static
                && let Some((low, _)) = outline(&Shape::Compound { parts: vec![(body.pose, body.shape.clone())] })
            {
                lowest = Some(lowest.map_or(low.y, |lowest: f64| lowest.min(low.y)));
            }
            bodies.push(body);
            // On land, a boat's model is a loose thing like any other.
            floats.push(float.filter(|_| sea.is_some()));
        }
        let bottom = lowest.map_or(NO_GROUND, |lowest| lowest - DEPTH);
        let hash = hash_scenario(&scenario, &sea, &models);
        Ok(Self { path: path.to_owned(), scenario, sea, ocean, models, bodies, floats, bottom, hash })
    }
}

/// See [`Runner::scenario_hash`].
fn hash_scenario(scenario: &Scenario, sea: &Option<SeaState>, models: &BTreeMap<String, AssetManifest>) -> String {
    let Scenario { seed, objects, characters, events, .. } = scenario;
    let text = ron::to_string(&(seed, objects, characters, events, sea, models));
    save::checksum(&text.expect("a scenario that was read can be written"))
}

/// One shot, from the start to its first hit.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Flight {
    /// The step it was launched in.
    pub tick: u64,
    pub from: String,
    pub start: DVec3,
    /// World space, including the source's.
    pub velocity: DVec3,
    /// Where a path under gravity alone first meets something that isn't the source or another ball.
    pub expected: Option<Target>,
    /// What the ball itself hit first.
    pub hit: Option<Target>,
    pub(crate) radius: f64,
    /// `None` once it has sunk.
    pub(crate) body: Option<BodyId>,
}

/// A place on an object. `local` is in the object's own space, so it can be compared while the object moves.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Target {
    pub object: String,
    pub local: DVec3,
}

impl<P: PhysicsApi> Runner<P> {
    /// Loads a scenario on the given physics, ocean and buoyancy.
    ///
    /// `buoyancy` needs a sea. In a scenario without one, `float` in the scenario is an error and float data in a
    /// model is ignored.
    pub fn with(
        path: &Path,
        mut physics: P,
        ocean: impl FnOnce(SeaState) -> Result<Box<dyn WaterSurface>, OceanError>,
        buoyancy: Buoyancy,
    ) -> Result<Self, SimError> {
        let scene = Scene::read(path, ocean)?;
        let fail = |message: String| SimError::Scenario { path: path.to_owned(), message };
        let mut bodies = Vec::new();
        for (object, body) in scene.scenario.objects.iter().zip(&scene.bodies) {
            let fail = |e: PhysicsError| fail(format!("object `{}`: {e}", object.name));
            let body = physics.add_body(body).map_err(fail)?;
            for ladder in &object.ladders {
                physics.add_ladder(body, ladder).map_err(fail)?;
            }
            bodies.push(body);
        }
        let (mut characters, mut facings) = (Vec::new(), Vec::new());
        for Person { name, value, .. } in &scene.scenario.characters {
            characters.push(physics.add_character(value).map_err(|e| fail(format!("character `{name}`: {e}")))?);
        }
        for person in &scene.scenario.characters {
            let feet = person.value.position;
            let ground = physics.cast_ray(feet + DVec3::Y * 0.5, feet - DVec3::Y, &[]);
            facings.push(Facing::new(match ground {
                Some(hit) => Some((hit.body, physics.body(hit.body)?.pose.rotation)),
                None => None,
            }));
        }
        let state = State {
            tick: 0,
            inputs: vec![CharacterInput::default(); characters.len()],
            bodies,
            characters,
            facings,
            players: Vec::new(),
            flights: Vec::new(),
            lost_objects: Vec::new(),
            lost_people: Vec::new(),
        };
        Self::assemble(scene, buoyancy, physics, state)
    }

    /// Puts a scene, physics and everything else that changes together.
    pub(crate) fn assemble(scene: Scene, buoyancy: Buoyancy, physics: P, state: State) -> Result<Self, SimError> {
        let Scene { path, scenario, sea, ocean, models, bodies: _, floats, bottom, hash } = scene;
        let named = |name: &String| Named { name: name.clone(), value: Pose::IDENTITY };
        let frame = Frame {
            objects: scenario.objects.iter().map(|o| named(&o.name)).collect(),
            characters: scenario.characters.iter().map(|c| named(&c.name)).collect(),
            strides: vec![Stride::default(); scenario.characters.len()],
            ..Frame::default()
        };
        let forces = Vec::new();
        let mut runner =
            Self { path, scenario, sea, models, ocean, buoyancy, physics, state, hash, floats, bottom, forces, frame };
        runner.update_frame()?;
        Ok(runner)
    }

    pub fn physics(&self) -> &P {
        &self.physics
    }

    /// Steps taken so far.
    pub fn tick(&self) -> u64 {
        self.state.tick
    }

    /// Every shot so far, by projectile id.
    pub fn flights(&self) -> &[Flight] {
        &self.state.flights
    }

    /// Physics ids, in scenario order.
    pub fn bodies(&self) -> &[BodyId] {
        &self.state.bodies
    }

    /// Physics ids, in scenario order.
    pub fn characters(&self) -> &[CharacterId] {
        &self.state.characters
    }

    /// What each character is doing, in scenario order.
    pub fn inputs(&self) -> &[CharacterInput] {
        &self.state.inputs
    }

    /// The float data in use, from the scenario or the model, in scenario order.
    pub fn floats(&self) -> &[Option<HullFloat>] {
        &self.floats
    }

    fn time(&self) -> f64 {
        self.state.tick as f64 * DT
    }

    fn start_events(&mut self) -> Result<(), SimError> {
        let due = |at: f64| (at / DT).round() as u64 == self.state.tick;
        let mut changed = vec![false; self.state.inputs.len()];
        // A jump is one push of a button; walking lasts until told otherwise.
        for (input, changed) in self.state.inputs.iter_mut().zip(&mut changed) {
            *changed = std::mem::take(&mut input.jump);
        }
        for (number, event) in self.scenario.events.iter().enumerate() {
            match event {
                Event::Walk { at, character, input } if due(*at) => {
                    let who = self.scenario.characters.iter().position(|c| c.name == *character);
                    let who = who.ok_or(PhysicsError::NotFound)?;
                    self.state.inputs[who] = *input;
                    changed[who] = true;
                }
                Event::Launch { at, from, offset, speed, radius, mass, .. }
                | Event::LaunchAt { at, from, offset, speed, radius, mass, .. }
                    if due(*at) =>
                {
                    let source = self.object(from).ok_or(PhysicsError::NotFound)?;
                    let state = self.physics.body(self.state.bodies[source])?;
                    let start = state.pose.point_to_world(*offset);
                    let carried = state.motion.at(start, state.center_of_mass);
                    let direction = match event {
                        Event::Launch { direction, .. } => state.pose.rotation * direction.normalize(),
                        Event::LaunchAt { target: name, point, .. } => {
                            let target = self.object(name).ok_or(PhysicsError::NotFound)?;
                            let target = self.physics.body(self.state.bodies[target])?;
                            let point = target.pose.point_to_world(*point);
                            let moving = target.motion.at(point, target.center_of_mass) - carried;
                            aim(point - start, moving, *speed)
                                .ok_or_else(|| load::no_aim(&self.path, number, *at, name))?
                        }
                        Event::Walk { .. } => continue,
                    };
                    // A ball that starts in the side of what launched it would shove both away with a huge force.
                    let clear = self.physics.cast_ray(start, start + direction * (2.0 * radius), &[]);
                    if clear.is_some_and(|hit| hit.body == self.state.bodies[source]) {
                        let message = format!(
                            "event {number} (counting from 0, at {at} s): the start at `offset` {offset} is inside `{from}` \
                             or against it; move `offset` out into the open"
                        );
                        return Err(SimError::Scenario { path: self.path.clone(), message });
                    }
                    let shot = direction * *speed;
                    let velocity = shot + carried;
                    let ball = self.physics.add_body(&BodyDesc {
                        kind: BodyKind::Dynamic,
                        layer: Layer::Projectile,
                        shape: Shape::Sphere { radius: *radius as f32 },
                        pose: Pose { position: start, rotation: DQuat::IDENTITY },
                        motion: Motion { linear: velocity, angular: DVec3::ZERO },
                        mass: *mass,
                        center_of_mass: None,
                        friction: 0.5,
                        restitution: 0.1,
                        continuous: true,
                    })?;
                    if self.scenario.objects[source].body.kind == BodyKind::Dynamic {
                        let recoil = ForceAt { force: -shot * *mass, point: start };
                        self.physics.add_impulse(self.state.bodies[source], recoil)?;
                    }
                    self.state.flights.push(Flight {
                        tick: self.state.tick,
                        from: from.clone(),
                        start,
                        velocity,
                        expected: None,
                        hit: None,
                        radius: *radius,
                        body: Some(ball),
                    });
                }
                _ => {}
            }
        }
        for (i, _) in changed.iter().enumerate().filter(|(_, changed)| **changed) {
            self.physics.set_character_input(self.state.characters[i], self.state.inputs[i])?;
        }
        Ok(())
    }

    fn float_objects(&mut self) -> Result<(), SimError> {
        let Some(ocean) = &self.ocean else { return Ok(()) };
        let t = self.time();
        for (i, float) in self.floats.iter().enumerate() {
            let Some(float) = float else { continue };
            let id = self.state.bodies[i];
            let state = self.physics.body(id)?;
            let mass = self.scenario.objects[i].body.mass;
            (self.buoyancy)(
                ocean.as_ref(),
                float,
                mass,
                &state.pose,
                state.center_of_mass,
                &state.motion,
                t,
                &mut self.forces,
            );
            for force in &self.forces {
                self.physics.add_force(id, *force)?;
            }
        }
        Ok(())
    }

    /// Follows each ball's ideal path through the coming step, to know where it should hit.
    fn expect_hits(&mut self) -> Result<(), SimError> {
        let balls: Vec<BodyId> = self.state.flights.iter().filter_map(|f| f.body).collect();
        for i in 0..self.state.flights.len() {
            let flight = &self.state.flights[i];
            // Carries on after the real ball has hit: its front gets there up to a step before its middle would.
            if flight.expected.is_some() || flight.body.is_none() {
                continue;
            }
            let path = |steps: u64| {
                let t = steps as f64 * DT;
                flight.start + flight.velocity * t - DVec3::Y * (0.5 * GRAVITY * t * t)
            };
            let (from, to) = (path(self.state.tick - flight.tick), path(self.state.tick + 1 - flight.tick));
            let mut ignore = balls.clone();
            ignore.extend(self.object(&flight.from).map(|source| self.state.bodies[source]));
            let mut expected = None;
            // Look a little further than one step, because the target may be coming closer.
            if let Some(near) = self.physics.cast_ray(from, to + (to - from) * 0.1, &ignore) {
                // Seen from the moving target, the ball's path ends somewhere slightly different.
                let state = self.physics.body(near.body)?;
                let moved = state.motion.at(near.point, state.center_of_mass) * DT;
                let seen = to - moved;
                expected = self.physics.cast_ray(from, seen, &ignore).and_then(|hit| {
                    let point = touch_point(hit.point, hit.normal, (seen - from).normalize(), flight.radius);
                    self.target(hit.body, point)
                });
            }
            self.state.flights[i].expected = expected;
        }
        Ok(())
    }

    fn target(&self, body: BodyId, point: DVec3) -> Option<Target> {
        let object = self.state.bodies.iter().position(|id| *id == body)?;
        let pose = self.frame.objects[object].value;
        Some(Target { object: self.scenario.objects[object].name.clone(), local: pose.point_to_local(point) })
    }

    fn object(&self, name: &str) -> Option<usize> {
        self.scenario.objects.iter().position(|o| o.name == name)
    }

    /// What each person stands on, and where in its space. `None` in the air and on a ladder.
    fn feet(&self) -> Result<Vec<Option<(BodyId, DVec3)>>, SimError> {
        let feet = |id: &CharacterId| {
            let person = self.physics.character(*id)?;
            let Some(ground) = person.ground.filter(|_| person.ladder.is_none()) else { return Ok(None) };
            Ok(Some((ground, self.physics.body(ground)?.pose.point_to_local(person.position))))
        };
        self.state.characters.iter().map(feet).collect()
    }

    /// How the water pushes things, in a few made-up places. It tells one ocean or [`Buoyancy`] from another, which a
    /// save can't hold. Rounded, because other processors have another last digit.
    pub(crate) fn water(&self) -> String {
        let Some(ocean) = &self.ocean else { return "none".into() };
        let (mut text, mut forces) = (String::new(), Vec::new());
        for (i, float) in self.floats.iter().enumerate() {
            let Some(float) = float else { continue };
            let mass = self.scenario.objects[i].body.mass;
            for (deep, t) in [(0.0, 0.0), (0.5, 12.3), (2.0, 45.6)] {
                let pose = Pose { position: DVec3::Y * -deep, rotation: DQuat::from_xyzw(0.06, 0.0, 0.08, 0.995) };
                let motion = Motion { linear: DVec3::new(1.0, -0.5, 2.0), angular: DVec3::new(0.1, 0.05, -0.1) };
                (self.buoyancy)(ocean.as_ref(), float, mass, &pose, pose.position, &motion, t, &mut forces);
                // Lengths, because forces that cancel out leave nothing but rounding.
                let sum = |part: fn(&ForceAt) -> f64| forces.iter().map(part).sum::<f64>();
                let (all, up) = (sum(|f| f.force.length()), sum(|f| f.force.y.abs()));
                text += &format!("{all:.4e} {up:.4e} {:.4e} ", sum(|f| f.force.cross(f.point).length()));
            }
        }
        save::checksum(&text)
    }

    fn update_frame(&mut self) -> Result<(), SimError> {
        let time = self.time();
        self.frame.time = time;
        let check = |name: &str, pose: &Pose| {
            let fine = pose.position.is_finite() && pose.rotation.is_finite();
            if fine { Ok(()) } else { Err(SimError::Broken { name: name.to_owned(), time }) }
        };
        self.frame.lost.clear();
        for (i, (slot, id)) in self.frame.objects.iter_mut().zip(&self.state.bodies).enumerate() {
            slot.value = self.physics.body(*id)?.pose;
            check(&slot.name, &slot.value)?;
            if slot.value.position.y < self.bottom && !self.state.lost_objects.contains(&i) {
                self.state.lost_objects.push(i);
                self.frame.lost.push(Lost::Object(slot.name.clone()));
            }
            // It would fall for ever, and one day be too far away for physics to save.
            if slot.value.position.y < self.bottom - DEEPEST {
                slot.value.position.y = self.bottom - 1.0;
                self.physics.set_pose(*id, slot.value)?;
            }
        }
        for (i, (slot, id)) in self.frame.characters.iter_mut().zip(&self.state.characters).enumerate() {
            let person = self.physics.character(*id)?;
            slot.value.position = person.position;
            self.frame.strides[i] = person.stride;
            slot.value.rotation = self.state.facings[i].rotation();
            check(&slot.name, &slot.value)?;
            if slot.value.position.y < self.bottom && !self.state.lost_people.contains(&i) {
                self.state.lost_people.push(i);
                self.frame.lost.push(Lost::Character(slot.name.clone()));
            }
        }
        self.frame.projectiles.clear();
        for (id, flight) in self.state.flights.iter_mut().enumerate() {
            let Some(body) = flight.body else { continue };
            let pose = self.physics.body(body)?.pose;
            check(&format!("projectile {id}"), &pose)?;
            if pose.position.y < self.bottom {
                self.frame.lost.push(Lost::Projectile(id as u64));
                self.physics.remove_body(body)?;
                flight.body = None;
            } else {
                let radius = flight.radius;
                self.frame.projectiles.push(Projectile { id: id as u64, position: pose.position, radius });
            }
        }
        Ok(())
    }

    /// Turns new contacts of projectiles into impacts. `before` is each flying ball's velocity before the step.
    fn find_impacts(&mut self, before: &[(BodyId, usize, DVec3)]) {
        self.frame.impacts.clear();
        for contact in self.physics.contacts().iter().filter(|c| c.started) {
            let ball = |id| before.iter().find(|(body, ..)| *body == id);
            let (Some((_, flight, velocity)), other) = (match ball(contact.a) {
                Some(found) => (Some(found), contact.b),
                None => (ball(contact.b), contact.a),
            }) else {
                continue;
            };
            let Some(object) = self.state.bodies.iter().position(|id| *id == other) else { continue };
            let name = &self.scenario.objects[object].name;
            // Several contact points of one hit are one impact.
            let known = self.frame.impacts.iter_mut().find(|i| i.projectile == *flight as u64 && i.object == *name);
            if let Some(known) = known {
                known.impulse += contact.impulse;
                continue;
            }
            // Contact points lie on the object as it stands after the step, so that pose is the one to compare with.
            // The surface's normal, facing the ball.
            let normal = if contact.normal.dot(*velocity) > 0.0 { -contact.normal } else { contact.normal };
            let pose = self.frame.objects[object].value;
            let hit = Target { object: name.clone(), local: pose.point_to_local(contact.point) };
            self.state.flights[*flight].hit.get_or_insert(hit);
            self.frame.impacts.push(Impact {
                projectile: *flight as u64,
                object: name.clone(),
                point: contact.point,
                normal,
                impulse: contact.impulse,
            });
        }
    }
}

/// Where a ball touches a flat surface, when its middle travels along `direction` and would meet it at `point`.
fn touch_point(point: DVec3, normal: DVec3, direction: DVec3, radius: f64) -> DVec3 {
    let normal = if normal.dot(direction) > 0.0 { -normal } else { normal };
    let slope = -normal.dot(direction);
    // Grazing shots have no useful answer, and their middle still hits where the ray does.
    if slope < 0.1 { point } else { point - direction * (radius / slope) - normal * radius }
}

/// The direction to launch in to hit something `away` metres off that moves at `moving`, both seen from the start.
/// `None` if it is there already, or too far for numbers.
fn aim(away: DVec3, moving: DVec3, speed: f64) -> Option<DVec3> {
    let mut reach = away;
    // Each round corrects the flight time of the last. At these speeds two rounds are already exact to millimetres.
    for _ in 0..5 {
        let t = reach.length() / speed;
        reach = away + moving * t + DVec3::Y * (0.5 * GRAVITY * t * t);
    }
    reach.try_normalize()
}

/// Fills in what the scenario leaves to the model.
fn with_model(object: &Object, model: Option<&AssetManifest>) -> Result<(BodyDesc, Option<HullFloat>), String> {
    let mut body = object.body.clone();
    if matches!(body.shape, Shape::FromModel) {
        body.shape = model
            .and_then(|m| m.colliders.clone())
            .ok_or("its model has no `colliders`, so give it a `shape` of its own")?;
    }
    body.center_of_mass = body.center_of_mass.or(model.and_then(|m| m.center_of_mass));
    let float = object.float.clone().or(model.and_then(|m| m.float.clone()));
    let float = float.filter(|_| body.kind == BodyKind::Dynamic);
    float.as_ref().map_or(Ok(()), load::check_float)?;
    Ok((body, float))
}

impl<P: PhysicsApi + Default> SimApi for Runner<P> {
    fn load(scenario: &Path) -> Result<Self, SimError> {
        Self::with(scenario, P::default(), |sea| Ok(Box::new(GerstnerOcean::new(sea)?)), eng_ocean::buoyancy)
    }

    fn scenario(&self) -> &Scenario {
        &self.scenario
    }

    fn model(&self, object: &str) -> Option<&AssetManifest> {
        self.models.get(object)
    }

    fn sea(&self) -> Option<&SeaState> {
        self.sea.as_ref()
    }

    fn step(&mut self) -> Result<(), SimError> {
        self.start_events()?;
        self.obey()?;
        self.float_objects()?;
        self.expect_hits()?;
        let mut balls = Vec::new();
        for (i, flight) in self.state.flights.iter().enumerate() {
            if let Some(body) = flight.body {
                balls.push((body, i, self.physics.body(body)?.motion.linear));
            }
        }
        let before = self.feet()?;
        self.physics.step()?;
        self.state.tick += 1;
        self.frame.hops.clear();
        for (i, before) in before.into_iter().enumerate() {
            let person = self.physics.character(self.state.characters[i])?;
            let pose = |body| self.physics.body(body).ok().map(|body| body.pose);
            let ground = person.ground.and_then(|body| Some((body, pose(body)?.rotation)));
            let walk = self.state.inputs[i].walk;
            self.state.facings[i].step(walk, ground);
            let wanted = walk.with_y(0.0).length() * DT;
            // As seen from what they stood on, so a ship that rolls adds nothing.
            let was = before.filter(|_| person.ground.is_some() && person.ladder.is_none());
            let was = was.and_then(|(body, feet)| Some(pose(body)?.point_to_world(feet)));
            self.frame.hops.push(was.map_or(DVec3::ZERO, |was| lifts::hop(person.position - was, wanted)));
            self.turn_along(i, ground);
        }
        self.update_frame()?;
        self.find_impacts(&balls);
        Ok(())
    }

    fn frame(&self) -> &Frame {
        &self.frame
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ball_touches_beside_the_point_its_middle_heads_for() {
        // 45 degrees onto a floor: the middle stops one radius up and one radius short.
        let down = DVec3::new(1.0, -1.0, 0.0).normalize();
        let touch = touch_point(DVec3::ZERO, DVec3::Y, down, 0.1);
        assert!((touch - DVec3::new(-0.1, 0.0, 0.0)).length() < 1e-12, "{touch}");
        assert_eq!(touch, touch_point(DVec3::ZERO, DVec3::NEG_Y, down, 0.1));
        let straight = touch_point(DVec3::ZERO, DVec3::Y, DVec3::NEG_Y, 0.1);
        assert!(straight.length() < 1e-12);
    }

    #[test]
    fn aim_allows_for_gravity_and_movement() {
        let (away, moving) = (DVec3::new(300.0, 5.0, -40.0), DVec3::new(-3.0, 2.0, 8.0));
        let velocity = aim(away, moving, 400.0).unwrap() * 400.0;
        // When both have the same x.
        let t = away.x / (velocity.x - moving.x);
        let ball = velocity * t - DVec3::Y * (0.5 * GRAVITY * t * t);
        assert!((ball - (away + moving * t)).length() < 1e-3, "{ball}");
    }
}
