//! How things come and go. Every way in and out is here, so whatever keeps something about each thing is told in one place.

use super::joints::Hanging;
use super::*;

/// How much may come and go in one step. Far beyond it physics ends the whole program.
const MOST: usize = 10_000;

/// What has come and gone since the last step, and what waits to be done together, for one at a time takes much longer.
#[derive(Default)]
pub(super) struct Traffic {
    count: usize,
    entering: Vec<Entering>,
    /// Their bodies, in the same order.
    bodies: Vec<BodyDesc>,
    /// Which of them were there before, or are asked for.
    coming: BTreeSet<Sequence>,
    /// People who came back in this step.
    pub(super) risen: BTreeSet<Sequence>,
    removing: Vec<BodyId>,
    /// Gone or away, but still in every list. In no order, and some twice.
    leaving: Vec<Sequence>,
    /// Balls that were taken away in this step. Their flights stay until it is over, so that a report can have them.
    spent: Vec<Sequence>,
    changes: Vec<Change>,
}

/// It is in the register already, but has no body yet.
struct Entering {
    /// Which order this answers, if one asked for it.
    answer: Option<usize>,
    sequence: Sequence,
    ladders: Vec<LadderDesc>,
    /// What it may be in, because it is joined to it without touching.
    within: Vec<BodyId>,
    /// `None` for what was away.
    new: Option<New>,
}

struct New {
    name: Name,
    object: Box<Object>,
    model: Option<Arc<AssetManifest>>,
    plan: Plan,
    hanging: Vec<Hanging>,
}

/// It has a body again, but isn't in the lists yet.
struct Returned {
    sequence: Sequence,
    body: BodyId,
    place: Pose,
    ladders: Vec<LadderId>,
}

/// What an object needs besides its body, worked out before anything changes.
struct Plan {
    /// Of what can't move, the height of its lowest point.
    lowest: Option<f64>,
    float: Option<HullFloat>,
    meeting: Option<Meeting>,
    holder: Option<Holder>,
    hold: Option<Hold>,
}

impl Traffic {
    /// What is left of it once a step is over: how much came or went since, and what leaves the lists in the next.
    pub fn between_steps(&self) -> Result<(usize, Vec<Sequence>), SimError> {
        let Self { count, entering, bodies, coming, risen, removing, leaving, spent, changes } = self;
        let still = entering.is_empty()
            && bodies.is_empty()
            && coming.is_empty()
            && risen.is_empty()
            && removing.is_empty()
            && spent.is_empty()
            && changes.is_empty();
        if still { Ok((*count, leaving.clone())) } else { Err(SimError::Input("the last step wasn't finished".into())) }
    }

    pub fn again((count, leaving): (usize, Vec<Sequence>)) -> Self {
        Self { count, leaving, ..Self::default() }
    }
}

impl Plan {
    fn new(object: &Object, model: Option<&AssetManifest>, sea: bool) -> Result<(BodyDesc, Self), String> {
        let (body, float) = with_model(object, model)?;
        let (mask, holes) = (model.and_then(|m| m.interior_mask.as_ref()), model.map_or(&[][..], |m| &m.holes));
        let holder = object.loose.as_ref().map(|loose| Holder::new(loose, &body.shape, mask, holes)).transpose();
        let plan = Self {
            lowest: lowest(&body),
            // On land, a boat's model is a loose thing like any other.
            float: float.filter(|_| sea),
            meeting: Meeting::of(&body),
            holder: holder.map_err(|message| format!("`loose`: {message}"))?,
            hold: mask.and_then(Hold::new),
        };
        Ok((body, plan))
    }
}

/// Of what can't move, the height of its lowest point.
fn lowest(body: &BodyDesc) -> Option<f64> {
    let still = || outline(&Shape::Compound { parts: vec![(body.pose, body.shape.clone())] });
    if body.kind == BodyKind::Static { still().map(|(low, _)| low.y) } else { None }
}

/// Where something is that is moved along by something else, and how it moves, there. All motion in here is that of the
/// place, not of the centre of mass. `own` is as seen from what carries it.
fn carried((pose, motion): &(Pose, Motion), place: &Pose, own: &Motion) -> (Pose, Motion) {
    let position = pose.point_to_world(place.position);
    let rotation = (pose.rotation * place.rotation).normalize();
    let linear = motion.at(position, pose.position) + pose.rotation * own.linear;
    let angular = motion.angular + pose.rotation * own.angular;
    (Pose { position, rotation }, Motion { linear, angular })
}

/// The same place as seen from something at `pose`.
pub(super) fn seen_from(pose: &Pose, place: &Pose) -> Pose {
    let rotation = (pose.rotation.inverse() * place.rotation).normalize();
    Pose { position: pose.point_to_local(place.position), rotation }
}

/// A body that isn't there yet, set to move so.
fn moving(mut body: BodyDesc, (pose, motion): (Pose, Motion)) -> Result<BodyDesc, PhysicsError> {
    body.pose = pose;
    body.motion = Motion::default();
    if body.kind == BodyKind::Dynamic {
        let mut linear = motion.linear;
        // Finding its centre takes a moment, and it only matters if it turns.
        if motion.angular != DVec3::ZERO {
            linear = motion.at(pose.point_to_world(center_of_mass(&body)?), pose.position);
        }
        body.motion = Motion { linear, angular: motion.angular };
    }
    Ok(body)
}

impl<P: PhysicsApi> Runner<P> {
    /// Lists all that the scenario starts with. None of it is news.
    pub(super) fn begin(&mut self) -> Result<(), SimError> {
        // Taken out only to go through them.
        let objects = std::mem::take(&mut self.scenario.objects);
        let people = std::mem::take(&mut self.scenario.characters);
        for object in &objects {
            self.begin_with(object).map_err(|message| self.bad("object", &object.name, &message))?;
        }
        for person in &people {
            let begin = |sim: &mut Self| {
                let id = sim.physics.add_character(&person.value).map_err(|e| e.to_string())?;
                let sequence = sim.register.add(&person.name, standing(person), 0)?;
                sim.list_person(person, id, sequence, false);
                Ok(())
            };
            begin(self).map_err(|message: String| self.bad("character", &person.name, &message))?;
        }
        let who: Vec<_> = self.characters.iter().map(|(sequence, _)| sequence).collect();
        who.into_iter().zip(&people).try_for_each(|(who, person)| self.face(who, person))?;
        (self.scenario.objects, self.scenario.characters) = (objects, people);
        Ok(())
    }

    fn begin_with(&mut self, object: &Object) -> Result<(), String> {
        let (body, plan) = Plan::new(object, self.models.of(&object.name), self.sea.is_some())?;
        let body = self.physics.add_body(&body).map_err(|e| e.to_string())?;
        let ladders = self.add_ladders(body, &object.ladders).map_err(|e| e.to_string())?;
        let sequence = self.register.add(&object.name, object.body.pose, 0)?;
        self.list_object(object, plan, body, ladders, sequence, false);
        Ok(())
    }

    pub(super) fn bad(&self, what: &str, name: &str, message: &str) -> SimError {
        SimError::Scenario { path: self.path.clone(), message: format!("{what} `{name}`: {message}") }
    }

    /// Puts an object with a body into every list that it belongs in.
    fn list_object(
        &mut self,
        object: &Object,
        plan: Plan,
        body: BodyId,
        ladders: Vec<LadderId>,
        sequence: Sequence,
        new: bool,
    ) {
        self.register.body(body, sequence, 0);
        self.bodies.add(sequence, body);
        self.list_pieces(object, sequence);
        if !ladders.is_empty() {
            self.ladders.add(sequence, ladders);
        }
        self.frame.objects.push(Named { name: object.name.clone(), value: object.body.pose });
        self.frame.names.push(self.register.at(sequence).name);
        // The world stays as deep when it goes, or what lies below would fall out of it.
        self.reaches_down(plan.lowest);
        if let Some(meeting) = plan.meeting {
            self.meetings.add(sequence, Falling { meeting, person: None, new });
        }
        if let Some(holder) = plan.holder {
            self.loose.add(sequence, holder);
        }
        if let Some(hold) = plan.hold {
            self.holds.add(sequence, hold);
        }
        if object.body.kind == BodyKind::Kinematic {
            self.swings.add(sequence, ());
        }
        if let Some(push) = &object.push {
            self.driven.add(sequence, Driven { push: push.clone(), next: 0, share: 1.0 });
        }
        if let Some(float) = plan.float {
            let mass = object.body.mass;
            self.floats.add(sequence, Floating { float, mass, forces: Vec::new(), pushes: Vec::new(), touched: None });
        }
    }

    /// After loading a save, everything that follows from what each object is.
    pub(super) fn know_again(&mut self) -> Result<(), String> {
        let models = &self.models;
        let mut news = self.frame.news.clone();
        Arc::make_mut(&mut news).find_models(
            |model| models.ready(model).cloned().ok_or_else(|| format!("the model `{model}` isn't ready")),
            |name, object| {
                let fits = self.fit_again(name, object);
                fits.map_err(|why| format!("`{}` isn't made of its pieces: {why}", object.name))
            },
        )?;
        self.frame.news = news;
        for born in self.frame.there() {
            let name = Whom::Named(born.name);
            let sequence = self.register.listed(&name).ok_or("its news don't fit its register")?;
            if !matches!(born.what, Thing::Ball) {
                self.about.insert(sequence, born.clone());
            }
        }
        for (sequence, body) in self.bodies.iter() {
            if self.register.is_solid(sequence) {
                self.register.body(*body, sequence, 0);
            }
        }
        for (sequence, flight) in self.flights.iter() {
            if let Some(body) = flight.body {
                self.register.body(body, sequence, 0);
            }
        }
        // Older saves don't have them.
        self.frame.people = self.characters.iter().map(|(who, _)| self.register.at(who).name).collect();
        let there: Vec<_> =
            self.register.entries_by_sequence().filter(|(_, entry)| entry.state != State::Gone).collect();
        for (sequence, entry) in there {
            let Some((object, model)) = self.object_of(sequence) else { continue };
            let (kinematic, mass) = (object.body.kind == BodyKind::Kinematic, object.body.mass);
            let (_, plan) = Plan::new(object, model.map(|model| &**model), self.sea.is_some())?;
            let away = entry.state == State::Away;
            if kinematic {
                self.swings.know(sequence, (), away);
            }
            if let Some(hold) = plan.hold {
                self.holds.know(sequence, hold, away);
            }
            if let Some(float) = plan.float {
                self.floats.know(
                    sequence,
                    Floating { float, mass, forces: Vec::new(), pushes: Vec::new(), touched: None },
                    away,
                );
            }
        }
        Ok(())
    }

    /// Physics doesn't write down the shapes of the ground, but asks for them again.
    pub(super) fn shape_of(&self, body: BodyId) -> Option<Shape> {
        let (object, model) = self.object_of(self.register.whose(body)?)?;
        Some(with_model(object, model.map(|model| &**model)).ok()?.0.shape)
    }

    fn reaches_down(&mut self, to: Option<f64>) {
        self.lowest = [self.lowest, to].into_iter().flatten().reduce(f64::min);
    }

    /// All but where they look, see [`Self::face`].
    fn list_person(&mut self, person: &Person, id: CharacterId, sequence: Sequence, new: bool) {
        self.characters.add(sequence, id);
        self.inputs.add(sequence, CharacterInput::default());
        let falling = Falling { meeting: Meeting::of_person(&person.value), person: Some(self.people), new };
        self.meetings.add(sequence, falling);
        self.people += 1;
        self.frame.characters.push(Named { name: person.name.clone(), value: standing(person) });
        self.frame.people.push(self.register.at(sequence).name);
        self.frame.strides.push(Stride::default());
    }

    /// Ahead, on what they stand on.
    fn face(&mut self, who: Sequence, person: &Person) -> Result<(), SimError> {
        let feet = person.value.position;
        let ground = self.physics.cast_ray(feet + DVec3::Y * 0.5, feet - DVec3::Y, &[]);
        let ground = match ground {
            Some(hit) => Some((hit.body, self.physics.body(hit.body)?.pose.rotation)),
            None => None,
        };
        self.facings.add(who, Facing::new(ground));
        Ok(())
    }

    /// Carries out events in the order given, and answers each.
    pub(super) fn carry_out(
        &mut self,
        events: Vec<Event>,
        changed: &mut BTreeSet<Sequence>,
    ) -> Result<Vec<Answer>, SimError> {
        let mut answers = Vec::with_capacity(events.len());
        for event in events {
            // Only neighbours of one kind wait for each other, so everything still happens in turn.
            if !matches!(event, Event::Add { .. } | Event::Back { .. }) {
                self.enter_waiting(&mut answers)?;
            }
            if !matches!(event, Event::Vanish { .. } | Event::Away { .. }) {
                self.remove_waiting()?;
            }
            let joint = self.joint_as_thing(&event);
            let answer = match event {
                Event::Add { object, joints, .. } => self.add_object(object, joints, &mut answers)?,
                Event::AddPerson { person, .. } => self.add_person(*person)?,
                Event::Vanish { object, drop, .. } => self.vanish(&object, drop)?,
                Event::Away { object, holder, place, .. } => self.put_away(&object, holder.as_ref(), place)?,
                Event::Back { object, place, motion, .. } => self.back(&object, place, motion, &mut answers)?,
                Event::Change { object, to, .. } => self.change(&object, *to)?,
                Event::LetGo { object, pieces, between, .. } => self.let_go(&object, &pieces, &between),
                Event::Strike { object, place, blow, by, .. } => self.strike_piece(&object, place, blow, by)?,
                Event::Join { joint, .. } => self.join(&joint)?,
                Event::Work { joint, drive, effort, grip, .. } => {
                    self.work(&joint, &JointWork { drive: drive.map(Drive::from), effort, grip })?
                }
                Event::Cut { joint, along, by, .. } => self.cut(&joint, along, by)?,
                event => self.happen(event, changed)?,
            };
            answers.push(match joint {
                Some(joint) if answer == Answer::Gone => {
                    Answer::NotNow(format!("`{joint}` is a joint, and this needs a thing"))
                }
                _ => answer,
            });
        }
        self.enter_waiting(&mut answers)?;
        self.remove_waiting()?;
        Ok(answers)
    }

    /// Whether one more may come or go in this step, and counts it.
    pub(super) fn one_more(&mut self) -> bool {
        self.more(1)
    }

    /// The same for several that belong together.
    fn more(&mut self, count: usize) -> bool {
        let fine = self.traffic.count + count <= MOST;
        self.traffic.count += if fine { count } else { 0 };
        fine
    }

    /// How many could still come or go in this step.
    pub(super) fn room_for_more(&self) -> usize {
        MOST.saturating_sub(self.traffic.count)
    }

    /// After physics has taken its step.
    pub(super) fn count_anew(&mut self) {
        self.traffic.count = 0;
    }

    /// Its answer can still change when it gets its body.
    fn add_object(
        &mut self,
        mut object: Box<Object>,
        joints: Vec<Joint>,
        answers: &mut [Answer],
    ) -> Result<Answer, SimError> {
        if self.hangs_on_coming(&joints, &self.traffic.coming) {
            self.enter_waiting(answers)?;
        }
        if let Err(why) = self.register.free(&object.name) {
            return Ok(Answer::NotNow(why));
        }
        if let Err(answer) = self.models.fit(&mut object) {
            return Ok(answer);
        }
        let ends = match self.hanging(&object, &joints) {
            Ok(ends) => ends,
            Err(answer) => return Ok(answer),
        };
        let model = match self.ready(&object.model) {
            Ok(model) => model,
            Err(answer) => return Ok(answer),
        };
        let (body, plan) = match Plan::new(&object, model.as_deref(), self.sea.is_some()) {
            Ok(plan) => plan,
            Err(why) => return Ok(Answer::Refused(why)),
        };
        if !self.more(1 + joints.len()) {
            return Ok(Answer::Full);
        }
        let (name, sequence) =
            self.register.bear(&object.name, object.body.pose, self.tick).map_err(SimError::Input)?;
        let hanging = self.name_hanging(joints, ends)?;
        let names: Vec<_> = hanging.iter().map(|one| one.name).collect();
        let (answer, ladders, within) = (Some(answers.len()), object.ladders.clone(), self.hangs_through(&hanging));
        let new = Some(New { name, object, model, plan, hanging });
        self.enter(Entering { answer, sequence, ladders, within, new }, body);
        Ok(if names.is_empty() { Answer::Added(name) } else { Answer::Joined(name, names) })
    }

    fn enter(&mut self, what: Entering, body: BodyDesc) {
        self.traffic.coming.insert(what.sequence);
        self.traffic.entering.push(what);
        self.traffic.bodies.push(body);
    }

    fn enter_waiting(&mut self, answers: &mut [Answer]) -> Result<(), SimError> {
        if self.traffic.entering.is_empty() {
            return Ok(());
        }
        self.traffic.coming.clear();
        let mut entering = std::mem::take(&mut self.traffic.entering);
        let descs = std::mem::take(&mut self.traffic.bodies);
        let within: Vec<_> = entering.iter_mut().map(|entering| std::mem::take(&mut entering.within)).collect();
        let bodies = self.physics.add_where_free(&descs, &within);
        let mut returned = Vec::new();
        for (Entering { answer, sequence, ladders, within: _, new }, (body, desc)) in
            entering.into_iter().zip(bodies.into_iter().zip(&descs))
        {
            let hanging = new.as_ref().map_or(&[][..], |new| &new.hanging);
            let entered = match body.and_then(|body| Ok((body, self.add_ladders(body, &ladders)?))) {
                Ok((body, ladders)) => match self.tie_hanging(body, hanging)? {
                    Ok(joints) => Ok((body, ladders, joints)),
                    Err(answer) => {
                        self.physics.remove_body(body)?;
                        Err(answer)
                    }
                },
                Err(error) => Err(refusal(error)?),
            };
            match (entered, new) {
                (Ok((body, ladders, joints)), Some(New { name, object, model, plan, hanging })) => {
                    self.list_object(&object, plan, body, ladders, sequence, true);
                    self.list_hanging(sequence, hanging, joints);
                    self.came(sequence, Born { name, model, what: Thing::Object(object), source: None });
                }
                (Ok((body, ladders, _)), None) => {
                    let place = self.physics.body(body)?.pose;
                    self.reaches_down(lowest(desc));
                    returned.push(Returned { sequence, body, place, ladders });
                    self.note(Change::Back(self.register.at(sequence).name));
                }
                (Err(why), new) => {
                    if let Some(New { object, hanging, .. }) = new {
                        self.unname_hanging(&hanging);
                        self.register.remove(sequence, None, object.body.pose, self.tick);
                        self.traffic.leaving.push(sequence);
                    }
                    if let Some(answer) = answer {
                        answers[answer] = why;
                    }
                }
            }
        }
        let back: Vec<_> = returned.iter().map(|returned| returned.sequence).collect();
        self.list_again(returned);
        back.into_iter().try_for_each(|back| self.tie_again(back))
    }

    /// If one can't be, the body goes too: not half of it.
    fn add_ladders(&mut self, body: BodyId, ladders: &[LadderDesc]) -> Result<Vec<LadderId>, PhysicsError> {
        let added: Result<_, _> = ladders.iter().map(|ladder| self.physics.add_ladder(body, ladder)).collect();
        // A body takes its ladders along.
        added.or_else(|error| self.physics.remove_body(body).and(Err(error)))
    }

    /// Something was born, and isn't a ball.
    fn came(&mut self, sequence: Sequence, born: Born) {
        let born = Arc::new(born);
        self.about.insert(sequence, born.clone());
        self.note(Change::Came(born));
    }

    /// Puts what has its body again back into its old place in every list.
    fn list_again(&mut self, mut returned: Vec<Returned>) {
        if returned.is_empty() {
            return;
        }
        // Some may have been put away in this very step.
        self.close_lists();
        returned.sort_unstable_by_key(|returned| returned.sequence);
        let back: Vec<_> = returned.iter().map(|returned| returned.sequence).collect();
        self.swings.bring_back(&back);
        self.driven.bring_back(&back);
        self.floats.bring_back(&back);
        // They come at a speed of their own.
        for sequence in &back {
            if let Some(floating) = self.floats.get_mut(*sequence) {
                floating.touched = None;
            }
        }
        self.loose.bring_back(&back);
        self.meetings.bring_back(&back);
        self.holds.bring_back(&back);
        let (mut bodies, mut ladders, mut shown) = (Vec::new(), Vec::new(), Vec::new());
        let mut made = BTreeSet::new();
        for Returned { sequence, body, place, ladders: own } in returned {
            self.register.body(body, sequence, 0);
            self.register.bring_back(sequence, place, self.tick);
            self.start_afresh(sequence);
            let entry = self.register.at(sequence);
            if let Some(kept) = self.bodies.get_mut(sequence) {
                *kept = body;
                made.insert(entry.text.clone());
            } else {
                bodies.push((sequence, body));
                shown.push((Named { name: entry.text.clone(), value: place }, entry.name));
            }
            if !own.is_empty() {
                ladders.push((sequence, own));
            }
        }
        if !made.is_empty() {
            self.frame.gone.retain(|gone| !made.contains(gone));
        }
        self.ladders.put_back(ladders);
        let places = self.bodies.put_back(bodies);
        let (objects, names) = shown.into_iter().unzip();
        open_up(&mut self.frame.objects, &places, objects);
        open_up(&mut self.frame.names, &places, names);
    }

    /// What was known of its motion and its surroundings is over.
    fn start_afresh(&mut self, sequence: Sequence) {
        if let Some(falling) = self.meetings.get_mut(sequence) {
            falling.meeting.restart();
            falling.new = true;
        }
        if let Some(holder) = self.loose.get_mut(sequence) {
            holder.restart();
        }
    }

    fn add_person(&mut self, person: Person) -> Result<Answer, SimError> {
        if let Err(why) = self.register.free(&person.name) {
            return Ok(Answer::NotNow(why));
        }
        let model = match self.ready(&person.model) {
            Ok(model) => model,
            Err(answer) => return Ok(answer),
        };
        if !self.one_more() {
            return Ok(Answer::Full);
        }
        let id = match self.physics.add_character_where_free(&person.value, DVec3::ZERO) {
            Ok(id) => id,
            Err(error) => return Ok(refusal(error)?),
        };
        let (name, sequence) =
            self.register.bear(&person.name, standing(&person), self.tick).map_err(SimError::Input)?;
        self.list_person(&person, id, sequence, true);
        self.face(sequence, &person)?;
        self.came(sequence, Born { name, model, what: Thing::Person(person), source: None });
        Ok(Answer::Added(name))
    }

    /// Of a ball that has its body. Returns its name.
    pub(super) fn list_ball(&mut self, body: BodyId, start: Pose) -> Result<(Name, Sequence), SimError> {
        let (name, sequence) = self.register.bear("", start, self.tick).map_err(SimError::Input)?;
        self.register.body(body, sequence, 0);
        self.note(Change::Came(Arc::new(Born { name, what: Thing::Ball, model: None, source: None })));
        Ok((name, sequence))
    }

    /// What is known of an object: from the scenario, or from when it was born or got another body.
    pub(super) fn object_of(&self, sequence: Sequence) -> Option<(&Object, Option<&Arc<AssetManifest>>)> {
        match self.about.get(&sequence) {
            Some(born) => match &born.what {
                Thing::Object(object) => Some((object, born.model.as_ref())),
                _ => None,
            },
            None => {
                let object = self.scenario.objects.get(sequence as usize)?;
                Some((object, self.models.shared(&object.name)))
            }
        }
    }

    pub(crate) fn person_of(&self, sequence: Sequence) -> Option<&Person> {
        match self.about.get(&sequence).map(|born| &born.what) {
            Some(Thing::Person(person)) => Some(person),
            Some(_) => None,
            None => self.scenario.characters.get((sequence as usize).checked_sub(self.scenario.objects.len())?),
        }
    }

    /// Where something is that hasn't gone, and how that place moves. What is away is wherever its holder takes it.
    fn whereabouts(&self, sequence: Sequence) -> Result<(Pose, Motion), SimError> {
        let mut held = self.register.holders(sequence);
        let last = held.pop().unwrap_or(sequence);
        let mut at = if !self.register.is_solid(last) {
            let entry = self.register.at(last);
            (entry.place, entry.motion)
        } else if let Some(id) = self.characters.get(last) {
            let person = self.physics.character(*id)?;
            let rotation = self.facings.get(last).map_or(DQuat::IDENTITY, Facing::rotation);
            let motion = Motion { linear: person.velocity, angular: DVec3::ZERO };
            (Pose { position: person.position, rotation }, motion)
        } else {
            let ball = || self.flights.get(last).and_then(|flight| flight.body);
            let body = self.bodies.get(last).copied().or_else(ball).ok_or(PhysicsError::NotFound)?;
            let state = self.physics.body(body)?;
            let linear = state.motion.at(state.pose.position, state.center_of_mass);
            (state.pose, Motion { linear, angular: state.motion.angular })
        };
        for held in held.into_iter().rev() {
            at = carried(&at, &self.register.at(held).place, &Motion::default());
        }
        Ok(at)
    }

    pub(super) fn vanish(&mut self, whom: &Whom, drop: bool) -> Result<Answer, SimError> {
        let Some(sequence) = self.register.listed(whom) else {
            return match self.joint_called(whom) {
                Some(joint) => self.take_off(joint),
                None => Ok(Answer::Gone),
            };
        };
        let held = self.register.held(sequence);
        if !self.more(1 + if drop { held.len() } else { 0 }) {
            return Ok(Answer::Full);
        }
        if drop {
            for held in &held {
                let at = self.whereabouts(*held)?;
                self.register.put_away(*held, None, at, None, self.tick);
            }
            self.end(sequence)?;
            self.remove_waiting()?;
            held.into_iter()
                .try_for_each(|held| self.bring_back(held, None, None, None, &mut []).map(std::mem::drop))?;
            // Whatever comes next may be about one of them.
            self.enter_waiting(&mut [])?;
        } else {
            let mut all = vec![sequence];
            let mut next = 0;
            while let Some(holder) = all.get(next) {
                all.extend(self.register.held(*holder));
                next += 1;
            }
            // What is held goes before its holder, so that everything is still somewhere.
            all.into_iter().rev().try_for_each(|sequence| self.end(sequence))?;
        }
        Ok(Answer::Done)
    }

    /// For good. It holds nothing any more.
    fn end(&mut self, sequence: Sequence) -> Result<(), SimError> {
        let (place, _) = self.whereabouts(sequence)?;
        let ball = self.flights.get(sequence).is_some();
        let body = self.take_body(sequence)?;
        if ball {
            self.strike(sequence, body, place);
            self.traffic.spent.push(sequence);
        } else {
            self.went(sequence, body, place);
        }
        Ok(())
    }

    /// Takes the body of something out of physics, if it has one. Returns the number of an object's or a ball's.
    fn take_body(&mut self, sequence: Sequence) -> Result<Option<BodyId>, SimError> {
        if !self.register.is_solid(sequence) {
            return Ok(None);
        }
        if let Some(id) = self.characters.get(sequence).copied() {
            self.remove_waiting()?;
            self.physics.remove_character(id)?;
            return Ok(None);
        }
        let object = self.bodies.get(sequence).copied();
        let entry = self.register.at(sequence);
        if object.is_some() && !entry.name.is_born() {
            self.frame.gone.push(entry.text.clone());
        }
        let body = object.or_else(|| self.flights.get_mut(sequence)?.body.take());
        self.traffic.removing.extend(body);
        Ok(body)
    }

    fn put_away(&mut self, whom: &Whom, holder: Option<&Whom>, place: Option<Pose>) -> Result<Answer, SimError> {
        let Some(sequence) = self.register.listed(whom) else { return Ok(Answer::Gone) };
        let holder = match holder.map(|holder| self.register.listed(holder)) {
            Some(None) => return Ok(Answer::Gone),
            holder => holder.flatten(),
        };
        if holder.into_iter().chain([sequence]).any(|which| self.flights.get(which).is_some()) {
            return Ok(Answer::NotNow("a ball can't be put away, nor hold anything".into()));
        }
        if holder.is_some_and(|holder| self.register.holders(holder).contains(&sequence)) {
            return Ok(Answer::NotNow("nothing can be held by itself, or by what it holds".into()));
        }
        if !self.one_more() {
            return Ok(Answer::Full);
        }
        let (now, motion) = self.whereabouts(sequence)?;
        let (place, motion) = match holder {
            Some(holder) => {
                let at = self.whereabouts(holder)?.0;
                (place.unwrap_or_else(|| seen_from(&at, &now)), Motion::default())
            }
            None => (place.unwrap_or(now), motion),
        };
        if self.register.is_solid(sequence) {
            self.traffic.leaving.push(sequence);
            self.note(Change::Away(self.register.at(sequence).name));
            self.joints_wait(sequence)?;
        }
        let body = self.take_body(sequence)?;
        self.register.put_away(sequence, body, (place, motion), holder, self.tick);
        Ok(Answer::Done)
    }

    /// Its answer can still change when it gets its body.
    fn back(
        &mut self,
        whom: &Whom,
        place: Option<Pose>,
        motion: Option<Motion>,
        answers: &mut [Answer],
    ) -> Result<Answer, SimError> {
        let Some(sequence) = self.register.listed(whom) else { return Ok(Answer::Gone) };
        // It hangs on something that is still on its way.
        if self.register.holders(sequence).iter().any(|which| self.traffic.coming.contains(which)) {
            self.enter_waiting(answers)?;
        }
        if self.register.is_gone(sequence) {
            return Ok(Answer::Gone);
        }
        if self.register.is_solid(sequence) {
            return Ok(Answer::NotNow("it isn't away".into()));
        }
        if !self.one_more() {
            return Ok(Answer::Full);
        }
        if self.person_of(sequence).is_some() {
            self.enter_waiting(answers)?;
        }
        self.bring_back(sequence, place, motion, Some(answers.len()), answers)
    }

    /// If there is no room, it stays away.
    fn bring_back(
        &mut self,
        sequence: Sequence,
        place: Option<Pose>,
        motion: Option<Motion>,
        answer: Option<usize>,
        answers: &mut [Answer],
    ) -> Result<Answer, SimError> {
        if self.waits_for_another(sequence, &self.traffic.coming) {
            self.enter_waiting(answers)?;
        }
        let entry = self.register.at(sequence);
        let place = place.unwrap_or(entry.place);
        let at = match self.register.holders(sequence).get(1) {
            Some(holder) => carried(&self.whereabouts(*holder)?, &place, &motion.unwrap_or_default()),
            None => (place, motion.unwrap_or(entry.motion)),
        };
        if let Some(person) = self.person_of(sequence) {
            let desc = CharacterDesc { position: at.0.position, ..person.value };
            return self.person_back(sequence, &desc, at);
        }
        let (object, model) = self.object_of(sequence).ok_or(PhysicsError::NotFound)?;
        let ladders = object.ladders.clone();
        let body = with_model(object, model.map(|model| &**model)).map_err(SimError::Input)?.0;
        match moving(body, at) {
            Ok(body) => {
                let within = self.passes_through(sequence, body.pose)?;
                self.enter(Entering { answer, sequence, ladders, within, new: None }, body);
            }
            Err(error) => return Ok(refusal(error)?),
        }
        Ok(Answer::Done)
    }

    fn person_back(
        &mut self,
        sequence: Sequence,
        desc: &CharacterDesc,
        (place, motion): (Pose, Motion),
    ) -> Result<Answer, SimError> {
        let id = match self.physics.add_character_where_free(desc, motion.linear) {
            Ok(id) => id,
            Err(error) => return Ok(refusal(error)?),
        };
        self.close_lists();
        self.register.bring_back(sequence, place, self.tick);
        let facing = Facing::towards(place.rotation);
        let places = self.characters.put_back(vec![(sequence, id)]);
        self.facings.put_back(vec![(sequence, facing)]);
        self.inputs.bring_back(&[sequence]);
        self.meetings.bring_back(&[sequence]);
        self.start_afresh(sequence);
        if let Some(input) = self.inputs.get_mut(sequence) {
            input.jump = false;
        }
        let Entry { name: lasting, text, .. } = self.register.at(sequence);
        let value = Pose { rotation: facing.rotation(), ..place };
        open_up(&mut self.frame.people, &places, vec![*lasting]);
        open_up(&mut self.frame.characters, &places, vec![Named { name: text.clone(), value }]);
        open_up(&mut self.frame.strides, &places, vec![Stride::default()]);
        self.traffic.risen.insert(sequence);
        self.note(Change::Back(self.register.at(sequence).name));
        Ok(Answer::Done)
    }

    fn change(&mut self, whom: &Whom, to: NewBody) -> Result<Answer, SimError> {
        let Some(sequence) = self.register.listed(whom) else { return Ok(Answer::Gone) };
        if self.made_of.contains_key(&sequence) {
            return Ok(Answer::Refused(format!("{whom} is made of pieces, and only `LetGo` takes them off")));
        }
        self.change_to(sequence, to)
    }

    /// Either all of it happens, or nothing.
    pub(super) fn change_to(&mut self, sequence: Sequence, to: NewBody) -> Result<Answer, SimError> {
        let not_now = |why: &str| Ok(Answer::NotNow(why.into()));
        let Some((before, model)) = self.object_of(sequence) else {
            return not_now("only an object can get another body");
        };
        if !self.register.is_solid(sequence) {
            return not_now("it is away: bring it back first");
        }
        let (mut object, model) = (before.clone(), model.cloned());
        let body = self.bodies.get(sequence).copied().ok_or(PhysicsError::NotFound)?;
        let state = self.physics.body(body)?;
        let linear = state.motion.at(state.pose.position, state.center_of_mass);
        let from = (state.pose, Motion { linear, angular: state.motion.angular });

        let mut taken = BTreeSet::new();
        let leaves = to.lost_ladders.iter().chain(to.pieces.iter().flat_map(|piece| &piece.ladders));
        for ladder in leaves {
            if !taken.insert(*ladder) {
                return Ok(Answer::Refused(format!("ladder {ladder} is named twice")));
            }
            // An earlier change may have taken it.
            if *ladder >= object.ladders.len() {
                return Ok(Answer::NotNow(format!("ladder {ladder} isn't there (the first is 0)")));
            }
        }
        let mut moves = match self.joints_to_move(sequence, &to) {
            Ok(moves) => moves,
            Err(answer) => return Ok(answer),
        };
        let off = moves.pop().unwrap_or_default();
        object.body.pose = state.pose;
        object.body.shape = to.shape;
        object.body.mass = to.mass;
        // The model's is that of what it was before.
        object.body.center_of_mass = Some(to.center_of_mass.unwrap_or_default());
        object.float = to.float.or(object.float);
        let whole = object.ladders.clone();
        object.ladders = without(&whole, &taken);
        let mut wrong = Vec::new();
        object.check(&mut |_, message| wrong.push(message));
        if !wrong.is_empty() {
            return Ok(Answer::Refused(wrong.join("; ")));
        }
        let (mut new, float) = match with_model(&object, model.as_deref()) {
            Ok(new) => new,
            Err(why) => return Ok(Answer::Refused(why)),
        };
        if to.center_of_mass.is_none() {
            new.center_of_mass = None;
        }

        let mut pieces = Vec::new();
        let (mut bodies, mut names) = (Vec::new(), BTreeSet::new());
        // Its joints are in `moves`.
        for Piece { object: mut piece, ladders, joints: _ } in to.pieces {
            if !names.insert(piece.name.clone()) {
                return Ok(Answer::Refused(format!("two pieces are called `{}`", piece.name)));
            }
            if let Err(why) = self.register.free(&piece.name) {
                return Ok(Answer::NotNow(why));
            }
            let model = match self.ready(&piece.model) {
                Ok(model) => model,
                Err(answer) => return Ok(answer),
            };
            if let Err(answer) = self.models.fit(&mut piece) {
                return Ok(answer);
            }
            let place = piece.body.pose;
            let at = carried(&from, &place, &Motion::default());
            let own = piece.body.motion;
            piece.body.pose = at.0;
            let (body, plan) = match Plan::new(&piece, model.as_deref(), self.sea.is_some()) {
                Ok(plan) => plan,
                Err(why) => return Ok(Answer::Refused(why)),
            };
            let mut body = match moving(body, at) {
                Ok(body) => body,
                Err(error) => return Ok(refusal(error)?),
            };
            if body.kind != BodyKind::Static {
                body.motion.linear += from.0.rotation * own.linear;
                body.motion.angular += from.0.rotation * own.angular;
            }
            piece.body.motion = body.motion;
            bodies.push(body);
            pieces.push((piece, model, plan, place, ladders));
        }
        if !self.more(1 + pieces.len()) {
            return Ok(Answer::Full);
        }

        let joints = self.joints_before(sequence)?;
        let mut lost_joints = Vec::new();
        let mut error = None;
        let mut added = Vec::new();
        for (body, (piece, ..)) in self.physics.add_bodies(&bodies).into_iter().zip(&pieces) {
            let ladders = body.and_then(|body| Ok((body, self.add_ladders(body, &piece.ladders)?)));
            match ladders {
                Ok(piece) => added.push(piece),
                Err(why) => error = Some(why),
            }
        }
        let bodies: Vec<_> = added.iter().map(|(body, _)| *body).collect();
        if error.is_none() {
            let shape = NewShape { shape: new.shape.clone(), mass: new.mass, center_of_mass: new.center_of_mass };
            match self.physics.change_body(body, &shape, &bodies) {
                Ok(changed) => {
                    if new.kind != BodyKind::Static {
                        new.center_of_mass = Some(changed.center_of_mass);
                    }
                    lost_joints = changed.lost_joints;
                }
                Err(why) => error = Some(why),
            }
        }
        if let Some(error) = error {
            self.physics.remove_bodies(&bodies)?;
            return Ok(refusal(error)?);
        }

        // Nothing can go wrong from here on.
        object.body.center_of_mass = new.center_of_mass;
        let ids = self.ladders.get(sequence).cloned().unwrap_or_default();
        to.lost_ladders.iter().try_for_each(|lost| self.physics.remove_ladder(ids[*lost]))?;
        for ((body, own), (piece, _, _, place, ladders)) in added.iter_mut().zip(&mut pieces) {
            for ladder in &*ladders {
                self.physics.move_ladder(ids[*ladder], *body)?;
                own.push(ids[*ladder]);
                let LadderDesc { bottom, top, facing, width } = whole[*ladder];
                let [bottom, top] = [bottom, top].map(|end| place.point_to_local(end));
                let facing = place.rotation.inverse() * facing;
                piece.ladders.push(LadderDesc { bottom, top, facing, width });
            }
        }
        let along = moves.iter().flatten().copied().collect();
        self.joints_after(&off, &along, &joints, &lost_joints)?;
        self.ladders.remove_many(&[sequence]);
        if !object.ladders.is_empty() {
            self.ladders.put_back(vec![(sequence, without(&ids, &taken))]);
        }
        if let Some(float) = float.filter(|_| self.sea.is_some()) {
            if let Some(floating) = self.floats.get_mut(sequence) {
                (floating.float, floating.mass, floating.touched) = (float, new.mass, None);
            } else {
                let floating =
                    Floating { float, mass: new.mass, forces: Vec::new(), pushes: Vec::new(), touched: None };
                self.floats.put_back(vec![(sequence, floating)]);
            }
        }
        if let Some(falling) = self.meetings.get_mut(sequence) {
            falling.meeting.reshape(&new);
        }
        self.reaches_down(lowest(&new));
        let entry = self.register.at(sequence);
        let (parent, source) = (entry.name, entry.source);
        let born = Arc::new(Born { name: parent, model, what: Thing::Object(Box::new(object)), source });
        self.about.insert(sequence, born.clone());
        self.note(Change::Changed(born));
        let mut names = Vec::new();
        let whole = sequence;
        for (((body, ladders), (piece, model, plan, seen, _)), moves) in added.into_iter().zip(pieces).zip(moves) {
            let place = piece.body.pose;
            let (name, sequence) = self.register.bear(&piece.name, place, self.tick).map_err(SimError::Input)?;
            self.register.came_from(sequence, parent);
            self.list_object(&piece, plan, body, ladders, sequence, true);
            let what = Thing::Object(Box::new(piece));
            self.came(sequence, Born { name, model, what, source: Some(parent) });
            for joint in moves {
                self.go_along(joint, (whole, sequence), &seen, joints.get(&joint), &lost_joints)?;
            }
            names.push(name);
        }
        Ok(Answer::Changed(names))
    }

    pub(super) fn remove_waiting(&mut self) -> Result<(), SimError> {
        if !self.traffic.removing.is_empty() {
            self.physics.remove_bodies(&self.traffic.removing)?;
            self.traffic.removing.clear();
        }
        Ok(())
    }

    /// Strikes out something whose body goes in this step. Nothing finds it any more, and [`Self::close_lists`] does the
    /// rest.
    pub(super) fn went(&mut self, sequence: Sequence, body: Option<BodyId>, place: Pose) {
        self.strike(sequence, body, place);
        self.traffic.leaving.push(sequence);
    }

    fn strike(&mut self, sequence: Sequence, body: Option<BodyId>, place: Pose) {
        self.forget_joints_of(sequence);
        let name = self.register.at(sequence).name;
        self.clear_remains(name);
        self.register.remove(sequence, body, place, self.tick);
        self.note(Change::Went(name));
    }

    /// Takes everything that has gone or was put away out of every list, all at once. Only the scenario's own objects keep
    /// their rows in [`Self::bodies`] and in the frame. Of what is away, each list keeps what it knows.
    pub(super) fn close_lists(&mut self) {
        if self.traffic.leaving.is_empty() {
            return;
        }
        let mut left = std::mem::take(&mut self.traffic.leaving);
        left.sort_unstable();
        left.dedup();
        let (gone, away): (Vec<_>, Vec<_>) = left.iter().partition(|left| self.register.is_gone(**left));
        self.turning.retain(|turning| left.binary_search(&turning.object).is_err());
        self.swings.leave(&gone, &away);
        self.driven.leave(&gone, &away);
        self.floats.leave(&gone, &away);
        self.loose.leave(&gone, &away);
        self.meetings.leave(&gone, &away);
        // The sea is wet again where it was dry inside.
        self.holds.leave(&gone, &away);
        self.inputs.leave(&gone, &away);
        self.flights.remove_many(&gone);
        // These have to be made anew.
        self.ladders.remove_many(&left);
        self.facings.remove_many(&left);
        let people = self.characters.remove_many(&left);
        close_up(&mut self.frame.characters, &people);
        close_up(&mut self.frame.people, &people);
        close_up(&mut self.frame.strides, &people);
        let born: Vec<_> = left.iter().copied().filter(|left| self.register.at(*left).name.is_born()).collect();
        let objects = self.bodies.remove_many(&born);
        close_up(&mut self.frame.objects, &objects);
        close_up(&mut self.frame.names, &objects);
        for left in &left {
            self.lost.remove(left);
        }
        for gone in &gone {
            self.about.remove(gone);
            self.made_of.remove(gone);
        }
        if !gone.is_empty() && !self.wholes.is_empty() {
            let left: BTreeSet<_> = self.made_of.values().map(|made_of| made_of.made_in).collect();
            self.wholes.retain(|made_in, _| left.contains(made_in));
        }
        self.waiting.retain(|thing| gone.binary_search(thing).is_err());
        self.register.close_up(&gone);
    }

    /// The one way for a change to become known outside.
    fn note(&mut self, change: Change) {
        self.traffic.changes.push(change);
    }

    /// At the end of a step.
    pub(super) fn publish(&mut self) {
        News::publish(&mut self.frame.news, self.tick, std::mem::take(&mut self.traffic.changes));
        self.traffic.leaving.append(&mut self.traffic.spent);
    }

    fn ready(&self, model: &Option<String>) -> Result<Option<Arc<AssetManifest>>, Answer> {
        let Some(model) = model else { return Ok(None) };
        self.models.ready(model).cloned().map(Some).ok_or(Answer::NotReady(model.clone()))
    }

    /// The model of something that was born.
    pub(super) fn born_model(&self, text: &str) -> Option<&AssetManifest> {
        self.about.get(&self.register.find(text)?)?.model.as_deref()
    }

    /// Reads a model, so that things with it can be added later: `<model>.model.ron` beside the scenario. That takes
    /// a while, so do it before it is needed. All that the scenario itself uses is ready from the start.
    pub fn announce(&mut self, model: &str) -> Result<(), SimError> {
        if self.models.ready(model).is_none() {
            self.models.announce(&self.path, model)?;
            self.models.announced.insert(model.to_owned(), self.tick);
        }
        Ok(())
    }
}

fn standing(person: &Person) -> Pose {
    Pose { position: person.value.position, rotation: DQuat::IDENTITY }
}

/// What physics couldn't take, unless the fault is in here.
pub(super) fn refusal(error: PhysicsError) -> Result<Answer, PhysicsError> {
    match error {
        PhysicsError::NoRoom => Ok(Answer::Full),
        PhysicsError::NotNow(why) => Ok(Answer::NotNow(why)),
        PhysicsError::Invalid(why) => Ok(Answer::Refused(why)),
        error => Err(error),
    }
}

/// All but those with these numbers.
fn without<T: Clone>(all: &[T], taken: &BTreeSet<usize>) -> Vec<T> {
    all.iter().enumerate().filter(|(n, _)| !taken.contains(n)).map(|(_, one)| one.clone()).collect()
}
