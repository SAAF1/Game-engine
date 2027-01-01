//! Joints while the scene runs: their names, those that wait while one of their things is away, and those that break.
//! What a joint is, physics knows. This keeps it only while the joint waits.

use super::*;
use crate::joints::{fits, not_on};

/// In the order of their names. Only joints that are there, so what goes leaves nothing.
#[derive(Default)]
pub(super) struct Joints {
    list: BTreeMap<Name, Kept>,
    /// Those of each thing that has any.
    of: BTreeMap<Sequence, BTreeSet<Name>>,
    /// Where each is in the frame's lists.
    places: BTreeMap<JointId, usize>,
    /// Whether those have to be made anew.
    changed: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Kept {
    pub text: String,
    ends: [Sequence; 2],
    hold: Hold,
    /// Which piece of each thing it sits on, once pieces have names.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pieces: Option<[Name; 2]>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
enum Hold {
    There(JointId),
    /// One of its things is away, or both. Their bodies in here mean nothing.
    Waiting(Box<JointDesc>),
}

/// A joint in physics, and its two things.
type Tied2 = (JointId, [Sequence; 2]);

/// A joint of a thing that is on its way.
pub(super) struct Hanging {
    pub name: Name,
    joint: Joint,
    other: Sequence,
    /// Whether the thing itself is its `a`.
    first: bool,
}

impl Joints {
    /// What a save has to hold.
    pub fn list(&self) -> &BTreeMap<Name, Kept> {
        &self.list
    }

    pub fn again(list: BTreeMap<Name, Kept>) -> Self {
        let mut of = BTreeMap::<_, BTreeSet<_>>::new();
        for (name, kept) in &list {
            for end in kept.ends {
                of.entry(end).or_default().insert(*name);
            }
        }
        Self { list, of, places: BTreeMap::new(), changed: true }
    }

    fn add(&mut self, name: Name, kept: Kept) {
        for end in kept.ends {
            self.of.entry(end).or_default().insert(name);
        }
        self.list.insert(name, kept);
        self.changed = true;
    }

    fn remove(&mut self, name: Name) -> Option<Kept> {
        let kept = self.list.remove(&name)?;
        for end in kept.ends {
            if let Some(of) = self.of.get_mut(&end) {
                of.remove(&name);
                if of.is_empty() {
                    self.of.remove(&end);
                }
            }
        }
        self.changed = true;
        Some(kept)
    }

    fn on(&self, thing: Sequence) -> Vec<Name> {
        self.of.get(&thing).into_iter().flatten().copied().collect()
    }
}

impl Kept {
    fn other(&self, thing: Sequence) -> Sequence {
        if self.ends[0] == thing { self.ends[1] } else { self.ends[0] }
    }
}

fn away() -> Answer {
    Answer::NotNow("one of the two is away: bring it back first".into())
}

impl<P: PhysicsApi> Runner<P> {
    /// Those that the scenario starts with.
    pub(super) fn begin_joints(&mut self) -> Result<(), SimError> {
        let joints = std::mem::take(&mut self.scenario.joints);
        for joint in &joints {
            let made = match self.ends_of(joint) {
                Ok(ends) => self.tie_two(joint, ends)?,
                Err(answer) => Err(answer),
            };
            let named = made.and_then(|(id, ends)| -> Result<(), Answer> {
                let name = self.register.name_joint(&joint.name, true).map_err(Answer::NotNow)?;
                self.joints.add(name, Kept { text: joint.name.clone(), ends, hold: Hold::There(id), pieces: None });
                Ok(())
            });
            named.map_err(|answer| {
                let why = match answer {
                    Answer::NotNow(why) | Answer::Refused(why) => why,
                    Answer::Full => "physics has no room for it".into(),
                    other => format!("{other:?}"),
                };
                self.bad("joint", &joint.name, &why)
            })?;
        }
        self.scenario.joints = joints;
        Ok(())
    }

    /// Which joint is called this, if one is.
    pub(super) fn joint_called(&self, whom: &Whom) -> Option<Name> {
        match whom {
            Whom::Called(text) => self.register.joint(text),
            Whom::Named(name) => self.joints.list.contains_key(name).then_some(*name),
        }
    }

    /// An object with a body, or why there is none.
    fn end_of(&self, whom: &Whom) -> Result<Sequence, Answer> {
        let sequence = self.register.listed(whom).ok_or(Answer::Gone)?;
        if self.object_of(sequence).is_none() {
            return Err(Answer::Refused("only objects can be joined, no people and no balls".into()));
        }
        if self.register.is_solid(sequence) { Ok(sequence) } else { Err(away()) }
    }

    fn ends_of(&self, joint: &Joint) -> Result<[Sequence; 2], Answer> {
        Ok([self.end_of(&joint.a)?, self.end_of(&joint.b)?])
    }

    fn stand(&self, body: BodyId) -> Result<(BodyId, Pose), PhysicsError> {
        Ok((body, self.physics.body(body)?.pose))
    }

    fn body_of(&self, thing: Sequence) -> Result<BodyId, PhysicsError> {
        self.bodies.get(thing).copied().ok_or(PhysicsError::NotFound)
    }

    fn tie_two(&mut self, joint: &Joint, ends: [Sequence; 2]) -> Result<Result<Tied2, Answer>, SimError> {
        let bodies = [self.body_of(ends[0])?, self.body_of(ends[1])?];
        Ok(self.tie(joint, bodies)?.map(|id| (id, ends)))
    }

    /// Makes it in physics. The error inside is an answer, the one outside a fault of ours.
    fn tie(&mut self, joint: &Joint, [a, b]: [BodyId; 2]) -> Result<Result<JointId, Answer>, SimError> {
        let (a, b) = (self.stand(a)?, self.stand(b)?);
        let desc = match joint.between(a, b) {
            Ok(desc) => desc,
            Err(why) => return Ok(Err(Answer::Refused(why))),
        };
        if !fits(&desc, [a.1, b.1]) {
            let why = format!("the rope `{}` is too short: its two ends are farther apart", joint.name);
            return Ok(Err(Answer::NotNow(why)));
        }
        Ok(match self.physics.add_joint(&desc) {
            Ok(id) => Ok(id),
            Err(error) => Err(refusal(error)?),
        })
    }

    pub(super) fn join(&mut self, joint: &Joint) -> Result<Answer, SimError> {
        if let Err(why) = self.register.free(&joint.name) {
            return Ok(Answer::NotNow(why));
        }
        let ends = match self.ends_of(joint) {
            Ok(ends) => ends,
            Err(answer) => return Ok(answer),
        };
        if !self.one_more() {
            return Ok(Answer::Full);
        }
        let (id, ends) = match self.tie_two(joint, ends)? {
            Ok(tied) => tied,
            Err(answer) => return Ok(answer),
        };
        let name = self.register.name_joint(&joint.name, false).map_err(SimError::Input)?;
        self.joints.add(name, Kept { text: joint.name.clone(), ends, hold: Hold::There(id), pieces: None });
        Ok(Answer::Added(name))
    }

    pub(super) fn work(&mut self, whom: &Whom, work: &JointWork) -> Result<Answer, SimError> {
        let Some(name) = self.joint_called(whom) else {
            let thing = self.register.listed(whom).is_some();
            return Ok(if thing { Answer::NotNow("only a joint can be worked".into()) } else { Answer::Gone });
        };
        let Some(kept) = self.joints.list.get_mut(&name) else { return Ok(Answer::Gone) };
        let worked = match &mut kept.hold {
            Hold::There(id) => self.physics.work_joint(*id, work).and_then(|()| {
                // The others in the list stay as they are.
                if let Some(&place) = self.joints.places.get(id).filter(|_| !self.joints.changed) {
                    Arc::make_mut(&mut self.frame.joints)[place].kind = self.physics.joint(*id)?.desc.kind;
                }
                Ok(())
            }),
            Hold::Waiting(desc) => desc.kind.worked(work).map(|kind| desc.kind = kind),
        };
        if let Err(error) = worked {
            return Ok(refusal(error)?);
        }
        Ok(Answer::Done)
    }

    /// The joint that this event names where it needs a thing, for that is no thing that has gone.
    pub(super) fn joint_as_thing(&self, event: &Event) -> Option<String> {
        if self.joints.list.is_empty() {
            return None;
        }
        let text = |text: &String| self.register.joint(text).map(|_| text.clone());
        let whom = |whom: &Whom| self.joint_called(whom).map(|name| self.joints.list[&name].text.clone());
        match event {
            Event::Walk { character: name, .. }
            | Event::Launch { from: name, .. }
            | Event::Smoke { from: name, .. }
            | Event::Steer { object: name, .. }
            | Event::Drive { object: name, .. } => text(name),
            Event::LaunchAt { from, target, .. } => text(from).or_else(|| text(target)),
            Event::Turn { objects, .. } => objects.iter().find_map(text),
            Event::Away { object, holder, .. } => whom(object).or_else(|| whom(holder.as_ref()?)),
            Event::Back { object, .. }
            | Event::Change { object, .. }
            | Event::LetGo { object, .. }
            | Event::Strike { object, .. } => whom(object),
            Event::Play { person, .. } => whom(person.as_ref()?),
            Event::Join { joint, .. } => whom(&joint.a).or_else(|| whom(&joint.b)),
            Event::Add { joints, .. } => joints.iter().find_map(|joint| whom(&joint.a).or_else(|| whom(&joint.b))),
            Event::AddPerson { .. } | Event::Vanish { .. } | Event::Work { .. } => None,
        }
    }

    /// Takes it off for good.
    pub(super) fn take_off(&mut self, name: Name) -> Result<Answer, SimError> {
        let Some(kept) = self.joints.remove(name) else { return Ok(Answer::Gone) };
        self.register.forget_joint(&kept.text);
        if let Hold::There(id) = kept.hold {
            self.physics.remove_joint(id)?;
        }
        Ok(Answer::Done)
    }

    /// The thing goes for good, and its joints with it. In physics they go with its body.
    pub(super) fn forget_joints_of(&mut self, thing: Sequence) {
        for name in self.joints.on(thing) {
            if let Some(kept) = self.joints.remove(name) {
                self.register.forget_joint(&kept.text);
            }
        }
    }

    /// The thing is put away, so its joints wait. In physics they go with its body.
    pub(super) fn joints_wait(&mut self, thing: Sequence) -> Result<(), SimError> {
        for name in self.joints.on(thing) {
            let Some(kept) = self.joints.list.get_mut(&name) else { continue };
            if let Hold::There(id) = kept.hold {
                kept.hold = Hold::Waiting(Box::new(self.physics.joint(id)?.desc));
                self.joints.changed = true;
            }
        }
        Ok(())
    }

    /// Whether something that this is joined to is still on its way.
    pub(super) fn waits_for_another(&self, thing: Sequence, coming: &BTreeSet<Sequence>) -> bool {
        !coming.is_empty()
            && self.joints.on(thing).iter().any(|name| coming.contains(&self.joints.list[name].other(thing)))
    }

    /// What may be in the way when this comes back to here, because it will be joined to it without touching. Whatever its
    /// joint doesn't reach any more is as solid to it as all else.
    pub(super) fn passes_through(&self, thing: Sequence, at: Pose) -> Result<Vec<BodyId>, SimError> {
        let mut through = Vec::new();
        for name in self.joints.on(thing) {
            let kept = &self.joints.list[&name];
            let Hold::Waiting(desc) = &kept.hold else { continue };
            let other = kept.other(thing);
            if desc.touch || !self.register.is_solid(other) {
                continue;
            }
            let (body, there) = self.stand(self.body_of(other)?)?;
            if fits(desc, kept.ends.map(|end| if end == thing { at } else { there })) {
                through.push(body);
            }
        }
        Ok(through)
    }

    /// Ties what has its body again to all that is there. What doesn't fit any more goes.
    pub(super) fn tie_again(&mut self, thing: Sequence) -> Result<(), SimError> {
        for name in self.joints.on(thing) {
            let Some(Kept { ends, hold: Hold::Waiting(desc), .. }) = self.joints.list.get(&name) else { continue };
            if !ends.iter().all(|end| self.register.is_solid(*end)) {
                continue;
            }
            let (ends, mut desc) = (*ends, **desc);
            let mut stand = [Pose::IDENTITY; 2];
            for end in 0..2 {
                (desc.ends[end].body, stand[end]) = self.stand(self.body_of(ends[end])?)?;
            }
            let made = if fits(&desc, stand) { self.physics.add_joint(&desc).map(Some) } else { Ok(None) };
            match made {
                Ok(Some(id)) => self.hold(name, Hold::There(id)),
                Ok(None) => self.report(name, &desc, stand[0], Why::Apart),
                Err(error) => self.report(name, &desc, stand[0], cannot(error)?),
            }
        }
        Ok(())
    }

    fn hold(&mut self, name: Name, hold: Hold) {
        if let Some(kept) = self.joints.list.get_mut(&name) {
            kept.hold = hold;
        }
        self.joints.changed = true;
    }

    /// It has gone from physics by itself, and here is why. `at` is where its first thing stands.
    fn report(&mut self, name: Name, desc: &JointDesc, at: Pose, why: Why) {
        self.report_break(name, at.point_to_world(desc.ends[0].place.position), DVec3::ZERO, Held::default(), why);
    }

    fn report_break(&mut self, name: Name, place: DVec3, direction: DVec3, held: Held, why: Why) {
        let Some(Kept { text, ends, .. }) = self.joints.remove(name) else { return };
        self.register.forget_joint(&text);
        let between = ends.map(|end| self.register.at(end).name);
        self.frame.broken.push(Break { name, text, between, place, direction, held, why });
    }

    /// Looks up the joints of something that is still to be added.
    pub(super) fn hanging(&self, object: &Object, joints: &[Joint]) -> Result<Vec<(Sequence, bool)>, Answer> {
        let mut names = BTreeSet::from([&*object.name]);
        let is_it = |whom: &Whom| matches!(whom, Whom::Called(text) if *text == object.name);
        let mut found = Vec::with_capacity(joints.len());
        for joint in joints {
            if !names.insert(&joint.name) {
                return Err(Answer::Refused(format!("two are called `{}`", joint.name)));
            }
            self.register.free(&joint.name).map_err(Answer::NotNow)?;
            let first = is_it(&joint.a);
            if first == is_it(&joint.b) {
                return Err(Answer::Refused(not_on(joint, &object.name)));
            }
            found.push((self.end_of(if first { &joint.b } else { &joint.a })?, first));
        }
        Ok(found)
    }

    /// Whether one of these joints hangs on something that is still on its way.
    pub(super) fn hangs_on_coming(&self, joints: &[Joint], coming: &BTreeSet<Sequence>) -> bool {
        let coming = |whom| self.register.listed(whom).is_some_and(|thing| coming.contains(&thing));
        joints.iter().any(|joint| coming(&joint.a) || coming(&joint.b))
    }

    /// Gives them their names.
    pub(super) fn name_hanging(
        &mut self,
        joints: Vec<Joint>,
        ends: Vec<(Sequence, bool)>,
    ) -> Result<Vec<Hanging>, SimError> {
        let named = joints.into_iter().zip(ends).map(|(joint, (other, first))| {
            Ok(Hanging { name: self.register.name_joint(&joint.name, false)?, joint, other, first })
        });
        named.collect::<Result<_, String>>().map_err(SimError::Input)
    }

    /// What the new thing passes through.
    pub(super) fn hangs_through(&self, hanging: &[Hanging]) -> Vec<BodyId> {
        let through = hanging.iter().filter(|one| !one.joint.touches());
        through.filter_map(|one| self.bodies.get(one.other).copied()).collect()
    }

    /// All of them or, with an error, none that will stay: the body has to go then.
    pub(super) fn tie_hanging(
        &mut self,
        body: BodyId,
        hanging: &[Hanging],
    ) -> Result<Result<Vec<JointId>, Answer>, SimError> {
        let mut made = Vec::with_capacity(hanging.len());
        for Hanging { joint, other, first, .. } in hanging {
            let other = self.body_of(*other)?;
            match self.tie(joint, if *first { [body, other] } else { [other, body] })? {
                Ok(id) => made.push(id),
                Err(answer) => return Ok(Err(answer)),
            }
        }
        Ok(Ok(made))
    }

    pub(super) fn list_hanging(&mut self, thing: Sequence, hanging: Vec<Hanging>, made: Vec<JointId>) {
        for (Hanging { name, joint, other, first }, id) in hanging.into_iter().zip(made) {
            let ends = if first { [thing, other] } else { [other, thing] };
            self.joints.add(name, Kept { text: joint.name, ends, hold: Hold::There(id), pieces: None });
        }
    }

    pub(super) fn unname_hanging(&mut self, hanging: &[Hanging]) {
        hanging.iter().for_each(|one| self.register.forget_joint(&one.joint.name));
    }

    /// The joints that a cut names, for each of its pieces, and at last those that it takes off. Each only once, and all of
    /// this thing.
    pub(super) fn joints_to_move(&self, thing: Sequence, to: &NewBody) -> Result<Vec<Vec<Name>>, Answer> {
        let mut taken = BTreeSet::new();
        let mut look_up = |whom: &Whom| {
            let found = self.joint_called(whom).filter(|name| self.joints.list[name].ends.contains(&thing));
            // An earlier change may have taken it.
            let name = found.ok_or_else(|| Answer::NotNow(format!("it has no joint {whom}")))?;
            if taken.insert(name) { Ok(name) } else { Err(Answer::Refused(format!("joint {whom} is named twice"))) }
        };
        let lists = to.pieces.iter().map(|piece| &piece.joints).chain([&to.lost_joints]);
        lists.map(|list| list.iter().map(&mut look_up).collect()).collect()
    }

    /// Where each joint of a thing sits on it, in its own space.
    pub(super) fn joints_at(&self, thing: Sequence) -> Result<Vec<(Name, DVec3)>, SimError> {
        let at = |name| {
            let Kept { ends, hold, .. } = &self.joints.list[&name];
            let end = usize::from(ends[1] == thing);
            let place = match hold {
                Hold::There(id) => self.physics.joint(*id)?.desc.ends[end].place,
                Hold::Waiting(desc) => desc.ends[end].place,
            };
            Ok((name, place.position))
        };
        self.joints.on(thing).into_iter().map(at).collect()
    }

    /// What joints that go along with a piece are now, because physics may lose them when the body changes.
    pub(super) fn joints_before(&self, thing: Sequence) -> Result<BTreeMap<Name, (JointId, JointDesc)>, SimError> {
        let mut before = BTreeMap::new();
        for name in self.joints.on(thing) {
            if let Hold::There(id) = self.joints.list[&name].hold {
                before.insert(name, (id, self.physics.joint(id)?.desc));
            }
        }
        Ok(before)
    }

    /// After a cut: takes off those it names, and reports those that physics lost with the change. `at` is where the thing
    /// stands. What goes along with a piece is left alone.
    pub(super) fn joints_after(
        &mut self,
        off: &[Name],
        along: &BTreeSet<Name>,
        before: &BTreeMap<Name, (JointId, JointDesc)>,
        lost: &[JointId],
    ) -> Result<(), SimError> {
        for (name, (id, desc)) in before {
            if along.contains(name) || !lost.contains(id) {
                continue;
            }
            if off.contains(name) {
                self.hold(*name, Hold::Waiting(Box::new(*desc)));
            } else {
                let at = self.stand(desc.ends[0].body)?.1;
                self.report(*name, desc, at, Why::Refused("it is too far from what is left of its thing".into()));
            }
        }
        off.iter().try_for_each(|name| self.take_off(*name).map(std::mem::drop))
    }

    /// Hangs a joint of `from` on a piece of it, which is there by now. It keeps its place in the world.
    pub(super) fn go_along(
        &mut self,
        name: Name,
        (from, piece): (Sequence, Sequence),
        place: &Pose,
        before: Option<&(JointId, JointDesc)>,
        lost: &[JointId],
    ) -> Result<(), SimError> {
        let Some(mut kept) = self.joints.remove(name) else { return Ok(()) };
        let end = usize::from(kept.ends[1] == from);
        kept.ends[end] = piece;
        if let Hold::Waiting(desc) = &mut kept.hold {
            desc.ends[end].place = seen_from(place, &desc.ends[end].place);
        }
        self.joints.add(name, kept);
        let Some((id, mut desc)) = before.copied() else { return Ok(()) };
        let body = self.body_of(piece)?;
        let made = if lost.contains(&id) {
            desc.ends[end] = JointEnd { body, place: seen_from(place, &desc.ends[end].place) };
            self.physics.add_joint(&desc)
        } else {
            self.physics.move_joint(id, desc.ends[end].body, body).map(|()| id)
        };
        match made {
            Ok(id) => self.hold(name, Hold::There(id)),
            Err(error) => {
                let why = cannot(error)?;
                if !lost.contains(&id) {
                    self.physics.remove_joint(id)?;
                }
                let at = self.stand(desc.ends[0].body)?.1;
                self.report(name, &desc, at, why);
            }
        }
        Ok(())
    }

    /// After a step: how far each is open and how hard it held. Those that were pulled or bent too hard are gone. Only those
    /// that could move are looked at.
    pub(super) fn strain(&mut self) -> Result<(), SimError> {
        if self.joints.changed {
            self.list_joints()?;
        }
        let mut torn = Vec::new();
        for id in self.physics.joints_moved() {
            let Some(&place) = self.joints.places.get(id) else { continue };
            let state = self.physics.joint(*id)?;
            self.frame.strained[place] = Strained { open: state.open, held: state.held };
            if tears(&state) {
                torn.push((self.frame.joints[place].name, *id, state));
            }
        }
        torn.sort_unstable_by_key(|(name, ..)| *name);
        for (name, id, JointState { desc, held, .. }) in torn {
            let mut ends = [DVec3::ZERO; 2];
            for (end, at) in ends.iter_mut().zip(desc.ends) {
                *end = self.stand(at.body)?.1.point_to_world(at.place.position);
            }
            let way = if matches!(desc.kind, JointKind::Rope { .. }) { ends[1] - ends[0] } else { -held.on_second };
            self.physics.remove_joint(id)?;
            self.report_break(name, ends[0], way.normalize_or_zero(), held, Why::TooHard);
        }
        if self.joints.changed {
            self.list_joints()?;
        }
        Ok(())
    }

    /// Makes the frame's two lists anew.
    fn list_joints(&mut self) -> Result<(), SimError> {
        let mut all = Vec::with_capacity(self.joints.list.len());
        self.joints.places.clear();
        self.frame.strained.clear();
        for (name, kept) in &self.joints.list {
            let Hold::There(id) = kept.hold else { continue };
            let JointState { desc: JointDesc { ends, kind, strength, .. }, open, held, .. } = self.physics.joint(id)?;
            let ends = [0, 1].map(|end| (self.register.at(kept.ends[end]).name, ends[end].place));
            self.joints.places.insert(id, all.len());
            all.push(Tied { name: *name, text: kept.text.clone(), ends, kind, strength });
            self.frame.strained.push(Strained { open, held });
        }
        self.frame.joints = Arc::new(all);
        self.joints.changed = false;
        Ok(())
    }

    /// After loading a save, before physics is there: takes the joints in, if they fit with the rest.
    pub(super) fn know_joints(&mut self, list: BTreeMap<Name, Kept>) -> Result<(), String> {
        let not = |text: &str| format!("the joint `{text}` doesn't fit with its things");
        for (name, kept) in &list {
            let object = |end: &Sequence| !self.register.is_gone(*end) && self.object_of(*end).is_some();
            let solid = kept.ends.iter().all(|end| self.register.is_solid(*end));
            let fine = kept.ends[0] != kept.ends[1]
                && kept.ends.iter().all(object)
                && solid == matches!(kept.hold, Hold::There(_));
            if !fine {
                return Err(not(&kept.text));
            }
            self.register.know_joint(&kept.text, *name)?;
        }
        self.joints = Joints::again(list);
        Ok(())
    }

    /// The same once physics is there: whether each joint is in it, between the same two bodies.
    pub(super) fn check_joints(&self) -> Result<(), String> {
        for kept in self.joints.list.values() {
            let Hold::There(id) = kept.hold else { continue };
            let bodies = kept.ends.map(|end| self.bodies.get(end).copied());
            if self.physics.joint(id).ok().map(|joint| joint.desc.ends.map(|end| Some(end.body))) != Some(bodies) {
                return Err(format!("physics doesn't know the joint `{}`", kept.text));
            }
        }
        Ok(())
    }
}

/// While a joint settles, it holds so many times its strength. A real blow breaks it even then.
const WHILE_IT_SETTLES: f64 = 2.5;

fn tears(JointState { desc, held, settling, .. }: &JointState) -> bool {
    let times = if *settling { WHILE_IT_SETTLES } else { 1.0 };
    desc.strength.is_some_and(|most| !most.bears(held, times))
}

/// Why physics can't hold a joint, unless the fault is in here.
fn cannot(error: PhysicsError) -> Result<Why, PhysicsError> {
    match error {
        PhysicsError::Invalid(why) | PhysicsError::NotNow(why) => Ok(Why::Refused(why)),
        PhysicsError::NoRoom => Ok(Why::Refused("too many hang together".into())),
        error => Err(error),
    }
}
