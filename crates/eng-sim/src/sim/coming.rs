//! How things come and go. Every way in and out is here, so whatever keeps something about each thing is told in one place.

use super::*;

/// How much may come and go in one step. Far beyond it physics ends the whole program.
const MOST: usize = 10_000;

/// What has come and gone since the last step, and what waits to be done together, for one at a time takes much longer.
#[derive(Default)]
pub(super) struct Traffic {
    count: usize,
    adding: Vec<Adding>,
    removing: Vec<BodyId>,
    /// Gone, but still in every list. In no order, and some twice.
    leaving: Vec<Sequence>,
    /// Balls that were taken away in this step. Their flights stay until it is over, so that a report can have them.
    spent: Vec<Sequence>,
    changes: Vec<Change>,
}

/// It has its name already, but no body yet.
struct Adding {
    /// Which order this answers.
    answer: usize,
    name: Name,
    sequence: Sequence,
    object: Box<Object>,
    model: Option<Arc<AssetManifest>>,
    plan: Plan,
}

/// All that an object needs, worked out before anything changes.
struct Plan {
    body: BodyDesc,
    /// Of what can't move, the height of its lowest point.
    lowest: Option<f64>,
    float: Option<HullFloat>,
    meeting: Option<Meeting>,
    holder: Option<Holder>,
    hold: Option<Hold>,
}

impl Plan {
    fn new(object: &Object, model: Option<&AssetManifest>, sea: bool) -> Result<Self, String> {
        let (body, float) = with_model(object, model)?;
        let still = || outline(&Shape::Compound { parts: vec![(body.pose, body.shape.clone())] });
        let lowest = if body.kind == BodyKind::Static { still().map(|(low, _)| low.y) } else { None };
        let (mask, holes) = (model.and_then(|m| m.interior_mask.as_ref()), model.map_or(&[][..], |m| &m.holes));
        let holder = object.loose.as_ref().map(|loose| Holder::new(loose, &body.shape, mask, holes)).transpose();
        Ok(Self {
            lowest,
            // On land, a boat's model is a loose thing like any other.
            float: float.filter(|_| sea),
            meeting: Meeting::of(&body),
            holder: holder.map_err(|message| format!("`loose`: {message}"))?,
            hold: mask.and_then(Hold::new),
            body,
        })
    }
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
        let plan = Plan::new(object, self.models.of(&object.name), self.sea.is_some())?;
        let body = self.physics.add_body(&plan.body).map_err(|e| e.to_string())?;
        for ladder in &object.ladders {
            self.physics.add_ladder(body, ladder).map_err(|e| e.to_string())?;
        }
        let sequence = self.register.add(&object.name, object.body.pose, 0)?;
        self.list_object(object, plan, body, sequence, false);
        Ok(())
    }

    fn bad(&self, what: &str, name: &str, message: &str) -> SimError {
        SimError::Scenario { path: self.path.clone(), message: format!("{what} `{name}`: {message}") }
    }

    /// Puts an object with a body into every list that it belongs in.
    fn list_object(&mut self, object: &Object, plan: Plan, body: BodyId, sequence: Sequence, new: bool) {
        self.register.body(body, sequence, 0);
        self.bodies.add(sequence, body);
        self.frame.objects.push(Named { name: object.name.clone(), value: object.body.pose });
        self.frame.names.push(self.register.at(sequence).name);
        // The world stays as deep when it goes, or what lies below would fall out of it.
        self.lowest = [self.lowest, plan.lowest].into_iter().flatten().reduce(f64::min);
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
            self.floats.add(sequence, Floating { float, mass, forces: Vec::new(), pushes: Vec::new() });
        }
    }

    /// All but where they look, see [`Self::face`].
    fn list_person(&mut self, person: &Person, id: CharacterId, sequence: Sequence, new: bool) {
        self.characters.add(sequence, id);
        self.inputs.add(sequence, CharacterInput::default());
        let falling = Falling { meeting: Meeting::of_person(&person.value), person: Some(self.people), new };
        self.meetings.add(sequence, falling);
        self.people += 1;
        self.frame.characters.push(Named { name: person.name.clone(), value: standing(person) });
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
            if !matches!(event, Event::Add { .. }) {
                self.add_waiting(&mut answers)?;
            }
            if !matches!(event, Event::Vanish { .. }) {
                self.remove_waiting()?;
            }
            let answer = match event {
                Event::Add { object, .. } => self.add_object(object, answers.len()),
                Event::AddPerson { person, .. } => self.add_person(*person)?,
                Event::Vanish { object, .. } => self.vanish(&object)?,
                event => self.happen(event, changed)?,
            };
            answers.push(answer);
        }
        self.add_waiting(&mut answers)?;
        self.remove_waiting()?;
        Ok(answers)
    }

    /// Whether one more may come or go in this step, and counts it.
    pub(super) fn one_more(&mut self) -> bool {
        let fine = self.traffic.count < MOST;
        self.traffic.count += usize::from(fine);
        fine
    }

    /// After physics has taken its step.
    pub(super) fn count_anew(&mut self) {
        self.traffic.count = 0;
    }

    /// Its answer can still change when it gets its body.
    fn add_object(&mut self, object: Box<Object>, answer: usize) -> Answer {
        if let Err(why) = self.register.free(&object.name) {
            return Answer::Refused(why);
        }
        let model = match self.ready(&object.model) {
            Ok(model) => model,
            Err(answer) => return answer,
        };
        let plan = match Plan::new(&object, model.as_deref(), self.sea.is_some()) {
            Ok(plan) => plan,
            Err(why) => return Answer::Refused(why),
        };
        if !self.one_more() {
            return Answer::Full;
        }
        match self.register.bear(&object.name, object.body.pose, self.tick) {
            Ok((name, sequence)) => {
                self.traffic.adding.push(Adding { answer, name, sequence, object, model, plan });
                Answer::Added(name)
            }
            Err(why) => Answer::Refused(why),
        }
    }

    fn add_waiting(&mut self, answers: &mut [Answer]) -> Result<(), SimError> {
        if self.traffic.adding.is_empty() {
            return Ok(());
        }
        let adding = std::mem::take(&mut self.traffic.adding);
        let descs: Vec<BodyDesc> = adding.iter().map(|adding| adding.plan.body.clone()).collect();
        let bodies = self.physics.add_bodies(&descs);
        for (Adding { answer, name, sequence, object, model, plan }, body) in adding.into_iter().zip(bodies) {
            let physics = &mut self.physics;
            let with_ladders = body.and_then(|body| {
                let ladders = object.ladders.iter().try_for_each(|ladder| physics.add_ladder(body, ladder).map(drop));
                // Not half of it: a body takes its ladders along.
                ladders.or_else(|error| physics.remove_body(body).and(Err(error))).map(|()| body)
            });
            match with_ladders {
                Ok(body) => {
                    self.list_object(&object, plan, body, sequence, true);
                    self.note(Change::Came(Arc::new(Born { name, model, what: Thing::Object(object) })));
                }
                Err(error) => {
                    self.register.remove(sequence, None, object.body.pose, self.tick);
                    self.traffic.leaving.push(sequence);
                    answers[answer] = refusal(error)?;
                }
            }
        }
        Ok(())
    }

    fn add_person(&mut self, person: Person) -> Result<Answer, SimError> {
        if let Err(why) = self.register.free(&person.name) {
            return Ok(Answer::Refused(why));
        }
        let model = match self.ready(&person.model) {
            Ok(model) => model,
            Err(answer) => return Ok(answer),
        };
        if !self.one_more() {
            return Ok(Answer::Full);
        }
        let id = match self.physics.add_character(&person.value) {
            Ok(id) => id,
            Err(error) => return Ok(refusal(error)?),
        };
        let (name, sequence) =
            self.register.bear(&person.name, standing(&person), self.tick).map_err(SimError::Input)?;
        self.list_person(&person, id, sequence, true);
        self.face(sequence, &person)?;
        self.note(Change::Came(Arc::new(Born { name, model, what: Thing::Person(person) })));
        Ok(Answer::Added(name))
    }

    /// Of a ball that has its body. Returns its name.
    pub(super) fn list_ball(&mut self, body: BodyId, start: Pose) -> Result<(Name, Sequence), SimError> {
        let (name, sequence) = self.register.bear("", start, self.tick).map_err(SimError::Input)?;
        self.register.body(body, sequence, 0);
        self.note(Change::Came(Arc::new(Born { name, what: Thing::Ball, model: None })));
        Ok((name, sequence))
    }

    fn vanish(&mut self, whom: &Whom) -> Result<Answer, SimError> {
        let sequence = match whom {
            Whom::Called(text) => self.register.find(text),
            Whom::Named(name) => self.register.find_name(*name),
        };
        let Some(sequence) = sequence else { return Ok(Answer::Gone) };
        if !self.one_more() {
            return Ok(Answer::Full);
        }
        if let Some(body) = self.bodies.get(sequence).copied() {
            let place = self.physics.body(body)?.pose;
            self.traffic.removing.push(body);
            let entry = self.register.at(sequence);
            if !entry.name.is_born() {
                self.frame.gone.push(entry.text.clone());
            }
            self.went(sequence, Some(body), place);
        } else if let Some(id) = self.characters.get(sequence).copied() {
            let place = Pose { position: self.physics.character(id)?.position, rotation: DQuat::IDENTITY };
            self.remove_waiting()?;
            self.physics.remove_character(id)?;
            self.went(sequence, None, place);
        } else if let Some(body) = self.flights.get_mut(sequence).and_then(|flight| flight.body.take()) {
            let place = self.physics.body(body)?.pose;
            self.traffic.removing.push(body);
            self.strike(sequence, Some(body), place);
            self.traffic.spent.push(sequence);
        }
        Ok(Answer::Done)
    }

    fn remove_waiting(&mut self) -> Result<(), SimError> {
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
        let name = self.register.at(sequence).name;
        self.register.remove(sequence, body, place, self.tick);
        self.note(Change::Went(name));
    }

    /// Takes everything that has gone out of every list, all at once. Only the scenario's own objects keep their rows in
    /// [`Self::bodies`] and in the frame.
    pub(super) fn close_lists(&mut self) {
        if self.traffic.leaving.is_empty() {
            return;
        }
        let mut gone = std::mem::take(&mut self.traffic.leaving);
        gone.sort_unstable();
        gone.dedup();
        self.turning.retain(|turning| gone.binary_search(&turning.object).is_err());
        self.swings.remove_many(&gone);
        self.driven.remove_many(&gone);
        self.floats.remove_many(&gone);
        self.loose.remove_many(&gone);
        self.meetings.remove_many(&gone);
        // The sea is wet again where it was dry inside.
        self.holds.remove_many(&gone);
        self.flights.remove_many(&gone);
        self.inputs.remove_many(&gone);
        self.facings.remove_many(&gone);
        let people = self.characters.remove_many(&gone);
        close_up(&mut self.frame.characters, &people);
        close_up(&mut self.frame.strides, &people);
        for gone in &gone {
            self.lost.remove(gone);
        }
        let born = self.register.close_up(&gone);
        let objects = self.bodies.remove_many(&born);
        close_up(&mut self.frame.objects, &objects);
        close_up(&mut self.frame.names, &objects);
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

    /// The model of something that was added.
    pub(super) fn born_model(&self, text: &str) -> Option<&AssetManifest> {
        let name = self.register.at(self.register.find(text)?).name;
        self.frame.news.born(name)?.model.as_deref()
    }

    /// Reads a model, so that things with it can be added later: `<model>.model.ron` beside the scenario. That takes
    /// a while, so do it before it is needed. All that the scenario itself uses is ready from the start.
    pub fn announce(&mut self, model: &str) -> Result<(), SimError> {
        self.models.announce(&self.path, model).map(drop)
    }
}

fn standing(person: &Person) -> Pose {
    Pose { position: person.value.position, rotation: DQuat::IDENTITY }
}

/// What physics couldn't take, unless the fault is in here.
pub(super) fn refusal(error: PhysicsError) -> Result<Answer, PhysicsError> {
    match error {
        PhysicsError::NoRoom => Ok(Answer::Full),
        PhysicsError::Invalid(why) => Ok(Answer::Refused(why)),
        error => Err(error),
    }
}
