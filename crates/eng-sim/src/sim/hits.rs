//! What is slow and heavy strikes through the contacts that physics reports. Physics has stopped it by then, so when
//! something broke, both get back the speed they had, less what the breaking cost. Otherwise a mast would halt at every rail.

use super::breaking::FASTEST_TURN;
use super::*;
use crate::blows::Blow;

/// What comes more slowly than this only leans on things, m/s.
const LEANS: f64 = 1.0;
/// A hit with less than this changes nothing, J.
const LEAST: f64 = 1.0;
/// So many hits at most strike in a step, the hardest first. The rest only bounce.
const HITS: usize = 16;
/// How wide a corner or an edge is that hits, m. Nothing is as sharp as physics draws it.
const CORNER: f64 = 0.02;
/// Physics holds up what passes something closer than this, m. So a wide front takes along what stands that close beside
/// it, but no more than this part of its own width. Holes are ragged anyway.
const BESIDE: f64 = 0.02;
const PART: f64 = 0.05;
/// Places belong to one hit if they face the same way as far as this, as the cosine.
const SAME_WAY: f64 = 0.7;

/// One thing that another one came down on, in all places where they touch.
struct Heavy {
    thing: Sequence,
    by: BodyId,
    /// Of the thing that is struck, kg. The lighter one of two comes first, as both could break.
    weighs: f64,
    energy: f64,
    /// In world space, at the middle of where they touch.
    point: DVec3,
    blow: Blow,
    /// It only comes close by an edge. See [`Runner::squared`].
    passes: bool,
    /// Which ways physics pushed it, in world space.
    pushed: Vec<DVec3>,
}

impl<P: PhysicsApi> Runner<P> {
    /// Costs nothing as long as nothing has pieces. Call it right after physics.
    pub(super) fn strike_hits(&mut self, balls: &[(BodyId, usize, DVec3)]) -> Result<(), SimError> {
        if self.made_of.is_empty() {
            return Ok(());
        }
        let mut touches: BTreeMap<(Sequence, BodyId), Vec<Contact>> = BTreeMap::new();
        for contact in self.physics.contacts() {
            let is_made = |body| self.register.whose(body).is_some_and(|thing| self.made_of.contains_key(&thing));
            if !is_made(contact.a) && !is_made(contact.b) {
                continue;
            }
            // Something can still press on, if only some of what was before it broke, or that waits to fall apart.
            let speed = if contact.started { contact.speed } else { self.came_at(contact)? };
            let contact = &Contact { speed, ..*contact };
            // As seen from the first one of the two.
            let turned = Contact {
                a: contact.b,
                b: contact.a,
                normal: -contact.normal,
                speed: -contact.speed,
                parts: [contact.parts[1], contact.parts[0]],
                ..*contact
            };
            for contact in [*contact, turned] {
                let thing = self.register.whose(contact.a).filter(|thing| self.made_of.contains_key(thing));
                let Some(thing) = thing.filter(|_| -contact.speed.dot(contact.normal) > LEANS) else { continue };
                if !balls.iter().any(|(ball, ..)| *ball == contact.b) {
                    touches.entry((thing, contact.b)).or_default().push(contact);
                }
            }
        }
        if touches.is_empty() {
            return Ok(());
        }
        let mut heavy = Vec::new();
        for ((thing, by), places) in touches {
            heavy.extend(self.heavy(thing, by, &places)?);
        }
        heavy.sort_by(|a, b| b.energy.total_cmp(&a.energy).then(a.weighs.total_cmp(&b.weighs)));
        heavy.truncate(HITS);
        let (mut broke, mut given_back) = (Vec::new(), BTreeMap::new());
        let mut passed = Vec::new();
        for Heavy { thing, by, point, blow, passes, pushed, .. } in heavy {
            let Some(body) = self.bodies.get(thing).copied() else { continue };
            if passes {
                passed.push((body, by, point, pushed));
                continue;
            }
            // What already broke the other one has given its blow.
            if broke.contains(&(by, body)) {
                continue;
            }
            let (whom, pose) = (Whom::Named(self.register.at(thing).name), self.physics.body(body)?.pose);
            let inside = pose.rotation.inverse();
            let (velocity, edge) = (inside * blow.velocity, inside * blow.edge);
            let whose = self.register.whose(by).map(|by| self.register.at(by).name);
            let before = self.broken_so_far(thing);
            let blow = Blow { velocity, edge, ..blow };
            let Answer::Struck(outcome) = self.strike_piece(&whom, pose.point_to_local(point), blow, whose)? else {
                continue;
            };
            if outcome.velocity == blow.velocity {
                passed.push((body, by, point, pushed));
            }
            if self.broken_so_far(thing) == before {
                continue;
            }
            broke.push((body, by));
            let push = pose.rotation * (blow.velocity - outcome.velocity) * blow.mass;
            self.give_back(body, by, point, push, &mut given_back)?;
        }
        for (body, by, point, pushed) in passed {
            if !given_back.contains_key(&by) && !given_back.contains_key(&body) {
                self.pass(body, by, point, &pushed)?;
            }
        }
        Ok(())
    }

    /// Nothing was in the way, so what came by goes on as fast.
    fn pass(&mut self, body: BodyId, by: BodyId, point: DVec3, pushed: &[DVec3]) -> Result<(), SimError> {
        let now = self.physics.body(by)?;
        let Some((mass, before)) = now.mass.zip(self.physics.motion_before(by)) else { return Ok(()) };
        let mut linear = now.motion.linear;
        for way in pushed {
            linear -= *way * (linear - before.linear).dot(*way).max(0.0);
        }
        self.set_motion(by, Motion { linear, angular: before.angular })?;
        self.shove_at(body, point, (now.motion.linear - linear) * mass)
    }

    /// As fast as physics lets it turn.
    fn set_motion(&mut self, body: BodyId, Motion { linear, angular }: Motion) -> Result<(), SimError> {
        Ok(self.physics.set_motion(body, Motion { linear, angular: angular.clamp_length_max(FASTEST_TURN) })?)
    }

    fn broken_so_far(&self, thing: Sequence) -> (usize, usize) {
        (self.made_of.get(&thing).map_or(0, |made_of| made_of.lost.len()), self.frame.snapped.len())
    }

    /// Lets the striker go on as fast as it came, less the push that it gave, and takes back what physics made of that
    /// for the thing that was struck. The pieces that were struck get that push. The ground goes nowhere, and holds.
    fn give_back(
        &mut self,
        body: BodyId,
        by: BodyId,
        point: DVec3,
        push: DVec3,
        given_back: &mut BTreeMap<BodyId, Motion>,
    ) -> Result<(), SimError> {
        let now = self.physics.body(by)?;
        let Some((mass, before)) = now.mass.zip(self.physics.motion_before(by)) else { return Ok(()) };
        let lost = given_back.get(&by).copied().unwrap_or_else(|| Motion {
            linear: before.linear - now.motion.linear,
            angular: before.angular - now.motion.angular,
        });
        // Physics may have stopped it at many things at once, and this one only has its part of that to give back.
        let struck = self.physics.body(body)?;
        let share = match struck.mass.zip(self.physics.motion_before(body)) {
            _ if given_back.contains_key(&body) || lost.linear == DVec3::ZERO => 0.0,
            Some((weighs, came)) => {
                let got = (struck.motion.linear - came.linear) * weighs;
                (got.dot(lost.linear) / (lost.linear.length_squared() * mass)).clamp(0.0, 1.0)
            }
            None if struck.mass.is_some() => 0.0,
            None => 1.0,
        };
        let Motion { linear, angular } = now.motion;
        let back = Motion { linear: lost.linear * share, angular: lost.angular * share };
        given_back.insert(by, Motion { linear: lost.linear - back.linear, angular: lost.angular - back.angular });
        self.set_motion(by, Motion { linear: linear + back.linear, angular: angular + back.angular })?;
        self.shove_at(by, point, -push)?;
        self.shove_at(body, point, -back.linear * mass)
    }

    /// Changes how a body moves as a push at this place does.
    fn shove_at(&mut self, body: BodyId, point: DVec3, push: DVec3) -> Result<(), SimError> {
        let state = self.physics.body(body)?;
        let Some(mass) = state.mass else { return Ok(()) };
        let turns = self.physics.inverse_inertia(body)? * (point - state.center_of_mass).cross(push);
        let Motion { linear, angular } = state.motion;
        self.set_motion(body, Motion { linear: linear + push / mass, angular: angular + turns })
    }

    /// How the second of two that touch came at the place as seen from the first, before physics changed that, m/s.
    fn came_at(&self, contact: &Contact) -> Result<DVec3, SimError> {
        let speed = |body: BodyId| -> Result<DVec3, SimError> {
            let Some(Motion { linear, angular }) = self.physics.motion_before(body) else { return Ok(DVec3::ZERO) };
            Ok(linear + angular.cross(contact.point - self.physics.body(body)?.center_of_mass))
        };
        Ok(speed(contact.b)? - speed(contact.a)?)
    }

    /// The side of one of the two that faces most the way of the normal. Physics rounds all edges, so what only passes close
    /// by one would push it aside.
    fn squared(&self, thing: Sequence, by: BodyId, contact: &Contact, normal: DVec3) -> Result<DVec3, SimError> {
        let whose = self.register.whose(by).and_then(|by| self.object_of(by));
        let Some((own, solid)) = whose.and_then(|(object, _)| solid_at(&object.body.shape, contact.parts[1])) else {
            return Ok(normal);
        };
        let turned = self.physics.body(by)?.pose.rotation * own.rotation;
        let sides = match solid {
            Shape::Box { .. } => DMat3::from_quat(turned).to_cols_array_2d().map(DVec3::from).to_vec(),
            Shape::Hull { .. } => vec![],
            _ => return Ok(normal),
        };
        let whole = self.made_of.get(&thing).and_then(|made_of| self.wholes.get(&made_of.made_in));
        let Some((whole, unit)) = whole.and_then(|whole| Some((whole, whole.unit_of(contact.parts[0])?))) else {
            return Ok(normal);
        };
        let lies = self.physics.body(contact.a)?.pose.rotation;
        let all = sides.into_iter().chain(whole.sides_of(unit).map(|side| lies * side));
        let faces = all.map(|side| side * side.dot(normal).signum());
        let nearest = faces.reduce(|a, b| if b.dot(normal) > a.dot(normal) + 1e-9 { b } else { a });
        Ok(nearest.unwrap_or(normal))
    }

    /// The corners of the flat face that a striker comes with, in world space. Physics leaves out what only just touches.
    /// None if it comes with something else, such as its edge.
    fn foremost(&self, by: BodyId, contact: &Contact, normal: DVec3) -> Result<Vec<DVec3>, SimError> {
        let Some((object, _)) = self.register.whose(by).and_then(|by| self.object_of(by)) else { return Ok(vec![]) };
        let solid = solid_at(&object.body.shape, contact.parts[1]);
        let Some((own, solid @ (Shape::Box { .. } | Shape::Hull { .. }))) = solid else { return Ok(vec![]) };
        let pose = self.physics.body(by)?.pose;
        let mut corners = crate::snapping::corners(solid);
        corners.iter_mut().for_each(|corner| *corner = pose.point_to_world(own.point_to_world(*corner)));
        let first = corners.iter().map(|corner| corner.dot(normal)).fold(f64::INFINITY, f64::min);
        corners.retain(|corner| corner.dot(normal) < first + CORNER);
        // Something long that lies across another one has its end foremost, far from where they touch.
        let around = |way: DVec3| {
            let on = corners.iter().map(|corner| (*corner - contact.point).dot(way));
            let (low, high) =
                on.fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), at| (low.min(at), high.max(at)));
            low <= CORNER && high >= -CORNER
        };
        let (one, other) = normal.any_orthonormal_pair();
        let is_there = [one, other, (one + other).normalize(), (one - other).normalize()].into_iter().all(around);
        Ok(if is_there { corners } else { vec![] })
    }

    /// All the places where two touch as one blow. `None` if that is too little to change anything.
    fn heavy(&self, thing: Sequence, by: BodyId, places: &[Contact]) -> Result<Option<Heavy>, SimError> {
        let Some(hardest) = places.iter().min_by(|a, b| a.speed.dot(a.normal).total_cmp(&b.speed.dot(b.normal))) else {
            return Ok(None);
        };
        let pushed = places.iter().map(|place| place.normal).collect();
        let places: Vec<_> = places.iter().filter(|place| place.normal.dot(hardest.normal) > SAME_WAY).collect();
        let normal = places.iter().map(|place| place.normal).sum::<DVec3>().normalize();
        let normal = self.squared(thing, by, hardest, normal)?;
        let closes = places.iter().map(|place| -place.speed.dot(normal)).sum::<f64>() / places.len() as f64;
        let (point, edge, wide, high) = front(&places, normal, &self.foremost(by, hardest, normal)?);

        // How much weight is behind it there: a far end gives way, as the thing turns.
        let gives = |body: BodyId| -> Result<(f64, f64), SimError> {
            let state = self.physics.body(body)?;
            let Some(mass) = state.mass else { return Ok((0.0, f64::INFINITY)) };
            let lever = point - state.center_of_mass;
            let turns = self.physics.inverse_inertia(body)? * lever.cross(normal);
            Ok((1.0 / mass + turns.cross(lever).dot(normal), mass))
        };
        let Some(struck) = self.bodies.get(thing) else { return Ok(None) };
        let ((one, _), (other, weighs)) = (gives(by)?, gives(*struck)?);
        if one + other <= 0.0 {
            return Ok(None);
        }
        let mass = 1.0 / (one + other);
        let round = self.register.whose(by).and_then(|by| self.object_of(by)).map(|(object, _)| &object.body.shape);
        let blow = if let Some(Shape::Sphere { radius }) = round {
            let radius = f64::from(*radius);
            Blow { wide: 2.0 * radius, blunt: radius, edge: DVec3::ZERO, high: 0.0, velocity: -normal * closes, mass }
        } else {
            let [wide, high] = [wide, high].map(|size| size + 2.0 * BESIDE.min(PART * size));
            Blow { wide, blunt: 0.0, edge, high, velocity: -normal * closes, mass }
        };
        let energy = blow.energy();
        let passes = closes <= LEANS;
        Ok((passes || energy >= LEAST).then_some(Heavy { thing, by, weighs, energy, point, blow, passes, pushed }))
    }
}

/// The part with this number, and where it is in its body.
fn solid_at(shape: &Shape, part: u32) -> Option<(Pose, &Shape)> {
    match shape {
        Shape::Parts(parts) => parts.solid(part).map(|(pose, shape)| (*pose, shape)),
        Shape::Compound { parts } => parts.get(part as usize).map(|(pose, shape)| (*pose, shape)),
        whole => Some((Pose::IDENTITY, whole)),
    }
}

/// The smallest rectangle around all that touches, and around the face of the striker: its middle, which way it is long, and how long and how wide.
fn front(places: &[&Contact], normal: DVec3, face: &[DVec3]) -> (DVec3, DVec3, f64, f64) {
    let corners: Vec<DVec3> = places
        .iter()
        .flat_map(|place| {
            let [long, wide] = place.patch;
            [long + wide, long - wide, wide - long, -long - wide].map(|corner| place.point + corner)
        })
        .chain(face.iter().copied())
        .collect();
    let first = corners[0];
    let farthest = corners.iter().map(|corner| *corner - first).max_by(|a, b| a.length().total_cmp(&b.length()));
    let sides = face.iter().enumerate().flat_map(|(i, one)| face[..i].iter().map(move |other| *one - *other));
    let ways = places.iter().flat_map(|place| place.patch).chain(sides).chain(farthest);
    let ways = ways.filter_map(|way| way.reject_from_normalized(normal).try_normalize());
    let around = |along: DVec3| {
        let across = normal.cross(along);
        let reach = |way: DVec3| {
            let on = corners.iter().map(|corner| (*corner - first).dot(way));
            on.fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), at| (low.min(at), high.max(at)))
        };
        let ((a, b), (c, d)) = (reach(along), reach(across));
        let middle = first + along * (a + b) / 2.0 + across * (c + d) / 2.0;
        let (long, wide) = ((b - a).max(CORNER), (d - c).max(CORNER));
        if long < wide { (middle, across, wide, long) } else { (middle, along, long, wide) }
    };
    let start = normal.any_orthonormal_vector();
    let area = |front: &(DVec3, DVec3, f64, f64)| front.2 * front.3;
    // Of two alike the first, whatever rounding says.
    let smaller = |a, b| if area(&b) < area(&a) * (1.0 - 1e-6) { b } else { a };
    ways.map(around).reduce(smaller).unwrap_or_else(|| around(start))
}
