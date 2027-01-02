//! Reading scenario files. Every error names the file, the line and what was expected.

use crate::joints::not_on;
use crate::pieces::Kit;
use crate::*;
use ron::value::RawValue;
use std::collections::{BTreeMap, HashMap, HashSet};

const NO_SEA: &str = "it has `float`, but the scenario has no `sea`; add one, or leave `float` out";

impl Scenario {
    /// Reads a `*.scenario.ron` and checks that its contents make sense.
    pub fn load(path: &Path) -> Result<Self, SimError> {
        let text = read_text(path)?;
        let (scenario, unknown) = parse::<Self>(path, &text)?;
        let layout = Layout::of(&text);
        let mut problems: Vec<Problem> = unknown.iter().map(|field| Problem::unknown_field(field)).collect();
        scenario.check(&mut problems);
        report(path, problems.iter().map(|p| (layout.line(&text, p), p.message.clone())).collect())?;
        Ok(scenario)
    }

    /// Where a path or model file named in the scenario at `scenario_path` lives.
    pub fn beside(scenario_path: &Path, file: impl AsRef<Path>) -> PathBuf {
        scenario_path.parent().unwrap_or(Path::new("")).join(file)
    }

    fn check(&self, problems: &mut Vec<Problem>) {
        let mut say = |place, field, message: String| problems.push(Problem { place, field, message });
        if !(self.duration > 0.0 && self.duration.is_finite()) {
            say(Place::File, "duration", format!("`duration` must be more than 0 seconds, not {}", self.duration));
        }
        if let Some(day) = self.day {
            let sensible = (0.0..=24.0).contains(&day.hour)
                && day.latitude.abs() <= 90.0
                && (0.0..=366.0).contains(&day.day_of_year)
                && day.hours_per_minute.is_finite();
            if !sensible {
                say(
                    Place::File,
                    "day",
                    "`day` needs an `hour` from 0 to 24, a `latitude` from -90 to 90 and a `day_of_year` up to 366"
                        .into(),
                );
            }
        }

        let objects: Vec<&str> = self.objects.iter().map(|o| o.name.as_str()).collect();
        let characters: Vec<&str> = self.characters.iter().map(|c| c.name.as_str()).collect();
        let cameras: Vec<&str> = self.cameras.iter().map(|c| c.name.as_str()).collect();

        let joints: Vec<&str> = self.joints.iter().map(|j| j.name.as_str()).collect();
        let mut names = HashMap::new();
        let lists = [("objects", &objects), ("characters", &characters), ("joints", &joints)];
        let all =
            lists.into_iter().flat_map(|(list, names)| names.iter().enumerate().map(move |(i, n)| ((list, i), n)));
        for ((list, i), text) in all {
            let other = *names.entry(Name::made(text)).or_insert(*text);
            if other != *text {
                let message = format!("`{text}` and `{other}` get the same number as a name; call one something else");
                say(Place::Item(list, i), "name", message);
            }
        }

        for (i, object) in self.objects.iter().enumerate() {
            let mut say = |field, message| say(Place::Item("objects", i), field, message);
            if objects[..i].contains(&objects[i]) {
                say("name", format!("there is already an object called `{}`; names must differ", object.name));
            }
            object.check(&mut |field, message| say(field, format!("object `{}`: {message}", object.name)));
            if object.float.is_some() && self.sea.is_none() {
                say("float", format!("object `{}`: {NO_SEA}", object.name));
            }
        }

        for (i, person) in self.characters.iter().enumerate() {
            let mut say = |field, message| say(Place::Item("characters", i), field, message);
            if characters[..i].contains(&characters[i]) || objects.contains(&characters[i]) {
                say("name", format!("something is already called `{}`; names must differ", person.name));
            }
            person.check(&mut say);
        }

        for (i, joint) in self.joints.iter().enumerate() {
            let mut say = |field, message| say(Place::Item("joints", i), field, message);
            if joints[..i].iter().chain(&objects).chain(&characters).any(|name| *name == joint.name) {
                say("name", format!("something is already called `{}`; names must differ", joint.name));
            }
            let mut loose = [true; 2];
            for ((field, whom), loose) in [("a", &joint.a), ("b", &joint.b)].into_iter().zip(&mut loose) {
                match whom {
                    Whom::Called(name) => match self.objects.iter().find(|object| object.name == *name) {
                        Some(object) => *loose = object.body.kind == BodyKind::Dynamic,
                        None => say(field, missing("object", name, &objects)),
                    },
                    Whom::Named(name) if !objects.iter().any(|text| Name::made(text) == *name) => {
                        say(field, format!("no object has the name {name:?}"));
                    }
                    Whom::Named(_) => {}
                }
            }
            joint.check(loose, &mut say);
        }

        for (i, lamp) in self.lamps.iter().enumerate() {
            let mut say =
                |field, message| say(Place::Item("lamps", i), field, format!("lamp `{}`: {message}", lamp.name));
            if self.lamps[..i].iter().any(|other| other.name == lamp.name) {
                say("name", "there is already one with this name".into());
            }
            if let Follow::FollowPosition(target) | Follow::FollowPose(target) = &lamp.follow
                && !objects.contains(&target.as_str())
            {
                say("follow", missing("object", target, &objects));
            }
            if !lamp.position.is_finite() {
                say("position", "`position` must be finite numbers".into());
            }
            if let Some(hangs) = lamp.hangs
                && !(hangs.arm.is_finite() && hangs.rope >= lamp.size && hangs.rope <= 10.0)
            {
                say("hangs", "`arm` must be finite numbers, and `rope` at least `size` and at most 10".into());
            }
            for (field, number, most) in
                [("lumens", lamp.lumens, 1e6), ("size", lamp.size, 5.0), ("reach", lamp.reach, 200.0)]
            {
                if !(number > 0.0 && number <= most) {
                    say(field, format!("`{field}` must be more than 0 and at most {most}, not {number}"));
                }
            }
            if !lamp.color.iter().all(|part| (0.0..=1.0).contains(part)) || lamp.color == [0.0; 3] {
                say("color", "`color` must be three numbers from 0 to 1, and not all 0".into());
            }
        }

        let in_time = |at: f64| {
            let fine = (0.0..=self.duration).contains(&at);
            (!fine).then(|| format!("`at` must be between 0 and `duration` ({}), not {at}", self.duration))
        };
        let known = Known::of(self);
        for (i, event) in self.events.iter().enumerate() {
            let mut say = |field, message| say(Place::Item("events", i), field, message);
            self.check_event(event, &mut say);
            known.check(event, &mut say);
        }

        for (i, camera) in self.cameras.iter().enumerate() {
            let name = &camera.name;
            let mut say = |field, message| say(Place::Item("cameras", i), field, message);
            if cameras[..i].contains(&cameras[i]) {
                say("name", format!("there is already a camera called `{name}`; names must differ"));
            }
            if let Follow::FollowPosition(target) | Follow::FollowPose(target) = &camera.follow
                && !objects.contains(&target.as_str())
            {
                say("follow", missing("object", target, &objects));
            }
            if (camera.look_at - camera.position).try_normalize().is_none() {
                say("look_at", format!("camera `{name}`: `look_at` must differ from `position`, in finite numbers"));
            }
            for (n, key) in camera.path.iter().enumerate() {
                let who = format!("camera `{name}`, point {n} of its path");
                if !(key.at >= 0.0 && key.at.is_finite()) || n > 0 && key.at <= camera.path[n - 1].at {
                    say("path", format!("{who}: `at` must be at least 0 and later than the point before"));
                }
                if (key.look_at - key.position).try_normalize().is_none() {
                    say("path", format!("{who}: `look_at` must differ from `position`, in finite numbers"));
                }
                if !(1.0..180.0).contains(&key.fov_deg) {
                    say("path", format!("{who}: `fov_deg` must be from 1 to below 180, not {}", key.fov_deg));
                }
            }
            if !(1.0..180.0).contains(&camera.fov_deg) {
                say(
                    "fov_deg",
                    format!("camera `{name}`: `fov_deg` must be from 1 to below 180, not {}", camera.fov_deg),
                );
            }
        }
        for (i, enclosure) in self.enclosures.iter().enumerate() {
            for name in std::iter::once(&enclosure.of).chain(&enclosure.with) {
                if !self.objects.iter().any(|o| o.name == *name) {
                    let all: Vec<&str> = self.objects.iter().map(|o| o.name.as_str()).collect();
                    say(Place::Item("enclosures", i), "of", missing("object", name, &all));
                }
            }
        }
        for (i, shot) in self.shots.iter().enumerate() {
            let mut say = |field, message| say(Place::Item("shots", i), field, message);
            in_time(shot.at).into_iter().for_each(|m| say("at", m));
            if !cameras.contains(&shot.camera.as_str()) {
                say("camera", missing("camera", &shot.camera, &cameras));
            }
        }
    }

    fn check_new(&self, object: &Object, say: &mut dyn FnMut(&'static str, String)) {
        if object.name.is_empty() {
            say("name", "what is added needs a `name`".into());
        }
        object.check(&mut |field, message| say(field, format!("object `{}`: {message}", object.name)));
        if object.float.is_some() && self.sea.is_none() {
            say("float", format!("object `{}`: {NO_SEA}", object.name));
        }
    }

    /// What is wrong with an event, also with one that isn't in the scenario, whatever it is about.
    pub(crate) fn check_event(&self, event: &Event, say: &mut dyn FnMut(&'static str, String)) {
        // An event happens in the step that starts at its time, and no step starts at the very end.
        let last = (self.duration / DT).round() - 1.0;
        let has_step = |at: f64| {
            let fine = at >= 0.0 && (at / DT).round() <= last;
            (!fine).then(|| {
                format!("`at` must be at least 0 and before the end (`duration` is {}), not {at}", self.duration)
            })
        };
        match event {
            Event::Walk { at, input, .. } => {
                has_step(*at).into_iter().for_each(|m| say("at", m));
                if !input.walk.is_finite() {
                    say("walk", "`walk` must be finite numbers".into());
                }
            }
            Event::Launch { at, offset, speed, radius, mass, .. }
            | Event::LaunchAt { at, offset, speed, radius, mass, .. } => {
                has_step(*at).into_iter().for_each(|m| say("at", m));
                if !offset.is_finite() {
                    say("offset", "`offset` must be finite numbers".into());
                }
                for (field, number) in [("speed", *speed), ("radius", *radius), ("mass", *mass)] {
                    if !positive(number) {
                        say(field, format!("`{field}` must be more than 0, not {number}"));
                    }
                }
            }
            Event::Smoke { at, offset, smoke, .. } => {
                has_step(*at).into_iter().for_each(|m| say("at", m));
                if !offset.is_finite() {
                    say("offset", "`offset` must be finite numbers".into());
                }
                for (field, number) in [("amount", smoke.amount), ("speed", smoke.speed), ("width", smoke.width)] {
                    if !positive(number) {
                        say(field, format!("`{field}` must be more than 0, not {number}"));
                    }
                }
                for (field, number) in [("heat", smoke.heat), ("lasts", smoke.lasts)] {
                    if !(number >= 0.0 && number.is_finite()) {
                        say(field, format!("`{field}` must be at least 0, not {number}"));
                    }
                }
                if !smoke.color.iter().all(|part| (0.0..=1.0).contains(part)) {
                    say("color", format!("`color` must be shares from 0 to 1, not {:?}", smoke.color));
                }
            }
            Event::Steer { at, course, .. } => {
                has_step(*at).into_iter().for_each(|m| say("at", m));
                if course.is_empty() || !course.iter().all(|(x, z)| x.is_finite() && z.is_finite()) {
                    say("course", "`course` needs at least one point, in finite numbers".into());
                }
            }
            Event::Drive { at, share, .. } => {
                has_step(*at).into_iter().for_each(|m| say("at", m));
                if !share.is_finite() {
                    say("share", format!("`share` must be a number, not {share}"));
                }
            }
            Event::Turn { at, about, axis, degrees, takes, .. } => {
                has_step(*at).into_iter().for_each(|m| say("at", m));
                if !about.is_finite() || !degrees.is_finite() {
                    say("about", "`about` and `degrees` must be finite numbers".into());
                }
                if axis.try_normalize().is_none() {
                    say("axis", "`axis` needs a length, such as (0.0, 1.0, 0.0)".into());
                }
                if !positive(*takes) {
                    say("takes", format!("`takes` must be more than 0, not {takes}"));
                }
            }
            Event::Cut { at, along, .. } => {
                has_step(*at).into_iter().for_each(|m| say("at", m));
                if !(*along >= 0.0 && along.is_finite()) {
                    say("along", format!("`along` is how far from the first end, in metres, not {along}"));
                }
            }
            Event::Vanish { at, .. } | Event::Play { at, .. } => has_step(*at).into_iter().for_each(|m| say("at", m)),
            Event::Away { at, place, .. } => {
                has_step(*at).into_iter().for_each(|m| say("at", m));
                place.iter().for_each(|place| check_place(place, say));
            }
            Event::Back { at, place, motion, .. } => {
                has_step(*at).into_iter().for_each(|m| say("at", m));
                place.iter().for_each(|place| check_place(place, say));
                if motion.is_some_and(|motion| !(motion.linear.is_finite() && motion.angular.is_finite())) {
                    say("motion", "`motion` must be finite numbers".into());
                }
            }
            // Whether the shape suits what it is for is only known by then.
            Event::Change { at, to, .. } => {
                has_step(*at).into_iter().for_each(|m| say("at", m));
                if let Some(float) = &to.float {
                    check_float(float).unwrap_or_else(|message| say("columns", message));
                    if self.sea.is_none() {
                        say("float", NO_SEA.into());
                    }
                }
                to.pieces.iter().for_each(|piece| self.check_new(&piece.object, say));
            }
            Event::Add { at, object, joints } => {
                has_step(*at).into_iter().for_each(|m| say("at", m));
                self.check_new(object, say);
                for joint in joints {
                    joint.check([true; 2], say);
                    let is_it = |whom: &Whom| matches!(whom, Whom::Called(text) if *text == object.name);
                    if is_it(&joint.a) == is_it(&joint.b) {
                        say("joints", not_on(joint, &object.name));
                    }
                }
            }
            Event::LetGo { at, pieces, between, .. } => {
                has_step(*at).into_iter().for_each(|m| say("at", m));
                if pieces.is_empty() && between.is_empty() {
                    say("pieces", "`LetGo` needs `pieces`, or two in `between`".into());
                }
            }
            Event::Strike { at, place, .. } => {
                has_step(*at).into_iter().for_each(|m| say("at", m));
                if !place.is_finite() {
                    say("place", format!("{place} isn't a place"));
                }
            }
            // Whether one of its two can be pushed is only known by then.
            Event::Join { at, joint } => {
                has_step(*at).into_iter().for_each(|m| say("at", m));
                joint.check([true; 2], say);
            }
            Event::Work { at, drive, effort, grip, .. } => {
                has_step(*at).into_iter().for_each(|m| say("at", m));
                for (field, number) in [("effort", effort), ("grip", grip)] {
                    if number.is_some_and(|number| !(number >= 0.0 && number.is_finite())) {
                        say(field, format!("`{field}` must be at least 0"));
                    }
                }
                if drive.is_some_and(|drive| !drive.is_finite()) {
                    say("drive", "`drive` must be a finite number".into());
                }
            }
            Event::AddPerson { at, person } => {
                has_step(*at).into_iter().for_each(|m| say("at", m));
                if person.name.is_empty() {
                    say("name", "whoever is added needs a `name`".into());
                }
                person.check(say);
            }
        }
        match event {
            Event::Launch { direction, .. } | Event::Smoke { direction, .. } if direction.try_normalize().is_none() => {
                say("direction", "`direction` needs a length, such as (0.0, 0.0, -1.0)".into());
            }
            Event::LaunchAt { from, target, .. } if from == target => {
                say("target", format!("`{from}` can't launch at itself"));
            }
            Event::LaunchAt { point, .. } if !point.is_finite() => {
                say("point", "`point` must be finite numbers".into());
            }
            _ => {}
        }
    }
}

/// Whatever a scenario has at any time. Several can have one name, one after the other.
struct Known<'a> {
    objects: HashMap<&'a str, Vec<&'a Object>>,
    people: HashSet<&'a str>,
    joints: HashSet<&'a str>,
    /// In the order of the file.
    object_names: Vec<&'a str>,
    person_names: Vec<&'a str>,
    joint_names: Vec<&'a str>,
    /// What the scenario starts with.
    made: HashSet<&'a str>,
}

impl<'a> Known<'a> {
    fn of(scenario: &'a Scenario) -> Self {
        let added = scenario.events.iter().flat_map(new_objects);
        let came = scenario
            .events
            .iter()
            .filter_map(|e| if let Event::AddPerson { person, .. } = e { Some(&**person) } else { None });
        let joined = scenario.events.iter().flat_map(new_joints);
        let joint_names: Vec<&str> = scenario.joints.iter().chain(joined).map(|joint| &*joint.name).collect();
        let mut known = Self {
            objects: HashMap::new(),
            people: HashSet::new(),
            joints: joint_names.iter().copied().collect(),
            object_names: Vec::new(),
            person_names: Vec::new(),
            joint_names,
            made: scenario
                .objects
                .iter()
                .map(|o| &*o.name)
                .chain(scenario.characters.iter().map(|c| &*c.name))
                .collect(),
        };
        for object in scenario.objects.iter().chain(added) {
            let same = known.objects.entry(&object.name).or_default();
            if same.is_empty() {
                known.object_names.push(&object.name);
            }
            same.push(object);
        }
        for person in scenario.characters.iter().chain(came) {
            if known.people.insert(&person.name) {
                known.person_names.push(&person.name);
            }
        }
        known
    }

    /// What is wrong with whom an event is about. Only for the scenario's own: an order can come too late.
    fn check(&self, event: &Event, say: &mut dyn FnMut(&'static str, String)) {
        let object =
            |name: &String| self.objects.get(name.as_str()).ok_or_else(|| missing("object", name, &self.object_names));
        // Whether any that is ever called this is so, for it can't be known here which one is there by then.
        let any = |name: &String, so: &dyn Fn(&Object) -> bool| object(name).map(|all| all.iter().any(|o| so(o)));
        let mut need = |field, name| {
            let _ = object(name).map_err(|message| say(field, message));
        };
        match event {
            Event::Walk { character, .. } => {
                if !self.people.contains(character.as_str()) {
                    say("character", missing("character", character, &self.person_names));
                }
            }
            Event::Launch { from, .. } | Event::Smoke { from, .. } => need("from", from),
            Event::LaunchAt { from, target, .. } => {
                need("from", from);
                need("target", target);
            }
            Event::Steer { object: name, .. } => {
                match any(name, &|o| o.push.as_ref().is_some_and(|push| push.helm.is_some())) {
                    Ok(true) => {}
                    Ok(false) => say("object", no_helm(name)),
                    Err(message) => say("object", message),
                }
            }
            Event::Drive { object: name, .. } => match any(name, &|o| o.push.is_some()) {
                Ok(true) => {}
                Ok(false) => say("object", no_push(name)),
                Err(message) => say("object", message),
            },
            Event::Turn { objects, .. } => {
                for name in objects {
                    match any(name, &|o| o.body.kind == BodyKind::Kinematic) {
                        Ok(true) => {}
                        Ok(false) => say("objects", format!("`{name}` must be `Kinematic` to be turned")),
                        Err(message) => say("objects", message),
                    }
                }
            }
            Event::Vanish { object: Whom::Called(name), .. } if self.joints.contains(name.as_str()) => {}
            Event::Vanish { object, .. } | Event::Back { object, .. } => self.check_whom("object", object, say),
            Event::Away { object, holder, .. } => {
                self.check_whom("object", object, say);
                holder.iter().for_each(|holder| self.check_whom("holder", holder, say));
            }
            Event::Change { object, to, .. } => {
                if let Whom::Called(name) = object {
                    need("object", name);
                }
                to.pieces.iter().for_each(|piece| self.is_free(&piece.object.name, say));
                for joint in to.lost_joints.iter().chain(to.pieces.iter().flat_map(|piece| &piece.joints)) {
                    self.check_joint("joints", joint, say);
                }
            }
            Event::LetGo { object: Whom::Called(name), .. } | Event::Strike { object: Whom::Called(name), .. } => {
                need("object", name);
            }
            Event::LetGo { .. } | Event::Strike { .. } => {}
            Event::Play { person, .. } => {
                if let Some(Whom::Called(name)) = person
                    && !self.people.contains(name.as_str())
                {
                    say("person", missing("character", name, &self.person_names));
                }
            }
            Event::Add { object, joints, .. } => {
                self.is_free(&object.name, say);
                joints.iter().for_each(|joint| self.check_new_joint(joint, say));
            }
            Event::Join { joint, .. } => self.check_new_joint(joint, say),
            Event::Work { joint, .. } | Event::Cut { joint, .. } => self.check_joint("joint", joint, say),
            Event::AddPerson { person, .. } => self.is_free(&person.name, say),
        }
    }

    /// Whether the bearer of a number is there is only known by then.
    fn check_whom(&self, field: &'static str, whom: &Whom, say: &mut dyn FnMut(&'static str, String)) {
        let Whom::Called(name) = whom else { return };
        if !self.people.contains(name.as_str()) && !self.objects.contains_key(name.as_str()) {
            say(field, missing("object", name, &self.object_names));
        }
    }

    fn check_joint(&self, field: &'static str, whom: &Whom, say: &mut dyn FnMut(&'static str, String)) {
        if let Whom::Called(name) = whom
            && !self.joints.contains(name.as_str())
        {
            say(field, missing("joint", name, &self.joint_names));
        }
    }

    fn check_new_joint(&self, joint: &Joint, say: &mut dyn FnMut(&'static str, String)) {
        self.is_free(&joint.name, say);
        for (field, whom) in [("a", &joint.a), ("b", &joint.b)] {
            if let Whom::Called(name) = whom
                && !self.objects.contains_key(name.as_str())
            {
                say(field, missing("object", name, &self.object_names));
            }
        }
    }

    fn is_free(&self, name: &str, say: &mut dyn FnMut(&'static str, String)) {
        if self.made.contains(name) {
            say("name", format!("the scenario starts with something called `{name}`, which keeps that name for good"));
        }
    }
}

impl Person {
    fn check(&self, say: &mut dyn FnMut(&'static str, String)) {
        let Self { name, value, speed, .. } = self;
        if !value.position.is_finite() {
            say("position", format!("character `{name}`: `position` must be finite numbers"));
        }
        for (field, number) in [("radius", value.radius), ("mass", value.mass)] {
            if !positive(number) {
                say(field, format!("character `{name}`: `{field}` must be more than 0, not {number}"));
            }
        }
        if !(0.0..=100.0).contains(speed) {
            say("speed", format!("character `{name}`: `speed` must be 0 to 100 m/s"));
        }
        if !(value.height.is_finite() && value.height >= 2.0 * value.radius) {
            say("height", format!("character `{name}`: `height` must be at least twice the radius"));
        }
    }
}

fn check_place(pose: &Pose, say: &mut dyn FnMut(&'static str, String)) {
    if !pose.position.is_finite() {
        say("position", "`position` must be finite numbers".into());
    }
    if !(0.999..1.001).contains(&pose.rotation.length()) {
        say(
            "rotation",
            "`rotation` must be a quaternion (x, y, z, w) of length 1; (0.0, 0.0, 0.0, 1.0) is upright".into(),
        );
    }
}

/// Objects that an event brings into the world.
fn new_objects(event: &Event) -> impl Iterator<Item = &Object> {
    let (added, pieces) = match event {
        Event::Add { object, .. } => (Some(&**object), &[][..]),
        Event::Change { to, .. } => (None, &to.pieces[..]),
        _ => (None, &[][..]),
    };
    added.into_iter().chain(pieces.iter().map(|piece| &piece.object))
}

fn new_joints(event: &Event) -> &[Joint] {
    match event {
        Event::Add { joints, .. } => joints,
        Event::Join { joint, .. } => std::slice::from_ref(joint),
        _ => &[],
    }
}

impl Object {
    pub(crate) fn check(&self, say: &mut dyn FnMut(&'static str, String)) {
        let body = &self.body;
        check_place(&body.pose, say);
        if !(body.motion.linear.is_finite() && body.motion.angular.is_finite()) {
            say("motion", "`motion` must be finite numbers".into());
        }
        if body.center_of_mass.is_some_and(|c| !c.is_finite()) {
            say("center_of_mass", "`center_of_mass` must be finite numbers".into());
        }
        let filled = matches!(body.shape, Shape::Parts(_));
        if self.pieces.is_some() && !filled {
            if !matches!(body.shape, Shape::FromModel) {
                say("shape", "its `pieces` are its shape, so write `shape: FromModel`".into());
            }
            if body.kind == BodyKind::Dynamic && body.mass != 0.0 {
                say("mass", format!("its `pieces` say what it weighs, so write `mass: 0`, not {}", body.mass));
            }
            if body.center_of_mass.is_some() {
                say("center_of_mass", "its `pieces` say where its middle is, so leave out `center_of_mass`".into());
            }
        } else if body.kind == BodyKind::Dynamic && !(positive(body.mass) && body.mass <= 1e7) {
            say("mass", format!("`mass` must be more than 0 and at most 10,000,000 kg, not {}", body.mass));
        }
        if !(body.friction >= 0.0 && body.friction.is_finite()) {
            say("friction", format!("`friction` must be a number from 0 up, not {}", body.friction));
        }
        if !(0.0..=1.0).contains(&body.restitution) {
            say("restitution", format!("`restitution` must be from 0 to 1, not {}", body.restitution));
        }
        if matches!(body.shape, Shape::FromModel) && self.model.is_none() && self.pieces.is_none() {
            say("shape", "`shape: FromModel` needs a `model`".into());
        }
        if matches!(body.shape, Shape::Mesh { .. }) && body.kind != BodyKind::Static {
            say("shape", "a `Mesh` shape is only for `kind: Static`; use `Hull` or `Compound` parts".into());
        }
        if let Some(corner) = lost_corner(&body.shape) {
            say(
                "shape",
                format!("a triangle of the `Mesh` asks for vertex {corner}, which isn't there (the first is 0)"),
            );
        }
        if let Some(push) = &self.push {
            if body.kind != BodyKind::Dynamic {
                say("push", "only `kind: Dynamic` can be pushed".into());
            }
            if !(push.force.is_finite() && push.at.is_finite()) {
                say("push", "`push` must be finite numbers".into());
            }
            if let Some(helm) = &push.helm {
                let numbers = [helm.force, helm.foresight, helm.most, helm.reach];
                let points = helm.course.iter().all(|(x, z)| x.is_finite() && z.is_finite());
                if !(helm.at.is_finite() && points && numbers.iter().all(|n| *n >= 0.0 && n.is_finite())) {
                    say("helm", "`helm` must be finite numbers, and only `at` and `course` may be negative".into());
                }
                if helm.course.is_empty() {
                    say("helm", "`course` needs at least one point".into());
                }
            }
            if let Some(sails) = &push.sails {
                let good = |n: f64| n >= 0.0 && n.is_finite();
                let each = |s: &Sail| s.at.is_finite() && s.area.to_array().into_iter().all(good);
                if !(good(sails.wind) && good(sails.coefficient) && sails.each.iter().all(each)) {
                    say("sails", "`sails` must be finite numbers, and only `at` may be negative".into());
                }
            }
        }
        if let Some(loose) = &self.loose {
            if let Err(message) = loose.check() {
                say("loose", format!("`loose`: {message}"));
            }
            // It pushes back a step later. With more water than hull the two would throw each other about.
            let most = loose.settings.most as f64 * f64::from(loose.settings.piece) * 1e-6 * WATER_DENSITY;
            if body.kind == BodyKind::Dynamic && most > body.mass {
                let message =
                    format!("`loose`: all its water could weigh {most:.0} kg, more than itself; take a lower `most`");
                say("loose", message);
            }
        }
        if let Some(float) = &self.float {
            if body.kind != BodyKind::Dynamic {
                say("float", "only `kind: Dynamic` can float; use `float: None` or change the kind".into());
            }
            if let Err(message) = check_float(float) {
                say("columns", message);
            }
        }
    }
}

/// A corner of a triangle without a vertex.
fn lost_corner(shape: &Shape) -> Option<u32> {
    match shape {
        Shape::Mesh { vertices, triangles } => {
            triangles.iter().flatten().copied().find(|corner| *corner as usize >= vertices.len())
        }
        Shape::Compound { parts } => parts.iter().find_map(|(_, part)| lost_corner(part)),
        _ => None,
    }
}

/// Float data that would make forces meaningless.
pub(crate) fn check_float(float: &HullFloat) -> Result<(), String> {
    if float.columns.is_empty() {
        return Err("`float` needs at least one column".into());
    }
    if let Some(i) =
        float.columns.iter().position(|c| !(c.bottom.is_finite() && positive(c.height) && positive(c.area)))
    {
        return Err(format!("float column {i}: `height` and `area` must be more than 0 and `bottom` finite"));
    }
    if ![float.drag_vertical, float.drag_horizontal].iter().all(|drag| (0.0..DRAG_LIMIT).contains(drag)) {
        return Err(format!("float drag must be from 0 to less than {DRAG_LIMIT}"));
    }
    if let Some(problem) = float.slices.and_then(|slices| slices.problem()) {
        return Err(format!("float slices: {problem}"));
    }
    Ok(())
}

/// Why a [`Event::LaunchAt`] has no direction.
pub(crate) fn no_aim(target: &str) -> String {
    format!("there is no direction to `{target}`, because its `point` is where the ball starts, or too far away")
}

pub(crate) fn no_helm(object: &str) -> String {
    format!("`{object}` has no `helm` in its `push`, so it can't steer")
}

pub(crate) fn no_push(object: &str) -> String {
    format!("`{object}` has no `push`")
}

/// One of the scenario's own events that can't happen.
pub(crate) fn bad_event(path: &Path, number: usize, at: f64, why: &str) -> SimError {
    SimError::Scenario { path: path.to_owned(), message: format!("event {number} (counting from 0, at {at} s): {why}") }
}

fn positive(number: f64) -> bool {
    number > 0.0 && number.is_finite()
}

fn missing(what: &str, name: &str, known: &[&str]) -> String {
    let known = if known.is_empty() { "none".into() } else { known.join(", ") };
    format!("there is no {what} called `{name}`; this scenario has: {known}")
}

struct Problem {
    place: Place,
    field: &'static str,
    message: String,
}

enum Place {
    File,
    /// The numbered item of one of the scenario's lists.
    Item(&'static str, usize),
    /// A field this format doesn't have, by its last name.
    Unknown(Option<(String, usize)>, String),
}

impl Problem {
    /// `path` looks like `objects.0.body.centre_of_mass`.
    fn unknown_field(path: &str) -> Self {
        let mut parts = path.split('.');
        let (list, index) = (parts.next(), parts.next().and_then(|i| i.parse().ok()));
        let last = path.rsplit('.').next().unwrap_or(path).to_owned();
        let place = Place::Unknown(list.map(str::to_owned).zip(index), last);
        Self { place, field: "", message: unknown_message(path) }
    }
}

fn unknown_message(path: &str) -> String {
    format!("unknown field `{path}`: check the spelling, or remove it")
}

/// The source text of each item in a scenario, for finding line numbers after parsing.
#[derive(Default, Deserialize)]
struct Layout<'a> {
    #[serde(borrow)]
    objects: Vec<&'a RawValue>,
    #[serde(borrow)]
    characters: Vec<&'a RawValue>,
    #[serde(default, borrow)]
    joints: Vec<&'a RawValue>,
    #[serde(borrow)]
    events: Vec<&'a RawValue>,
    #[serde(borrow)]
    cameras: Vec<&'a RawValue>,
    #[serde(borrow)]
    shots: Vec<&'a RawValue>,
}

impl<'a> Layout<'a> {
    fn of(text: &'a str) -> Self {
        ron::from_str(text).unwrap_or_default()
    }

    fn item(&self, list: &str, index: usize) -> Option<&'a str> {
        let items = match list {
            "objects" => &self.objects,
            "characters" => &self.characters,
            "joints" => &self.joints,
            "events" => &self.events,
            "cameras" => &self.cameras,
            _ => &self.shots,
        };
        items.get(index).map(|raw| raw.trim().get_ron())
    }

    fn line(&self, text: &'a str, problem: &Problem) -> usize {
        let (item, field) = match &problem.place {
            Place::File => (None, problem.field),
            Place::Item(list, index) => (self.item(list, *index), problem.field),
            Place::Unknown(item, field) => {
                (item.as_ref().and_then(|(list, index)| self.item(list, *index)), field.as_str())
            }
        };
        let item = item.unwrap_or(text);
        // `item` is a piece of `text`, so the distance between them is where it starts.
        let start = item.as_ptr() as usize - text.as_ptr() as usize;
        line_at(text, start + find_field(item, field).unwrap_or(0))
    }
}

/// Where `field:` is written in a piece of RON.
fn find_field(text: &str, field: &str) -> Option<usize> {
    let part_of_name = |c: char| c.is_alphanumeric() || c == '_';
    text.match_indices(field)
        .map(|(i, _)| i)
        .find(|&i| !text[..i].ends_with(part_of_name) && text[i + field.len()..].trim_start().starts_with(':'))
}

fn line_at(text: &str, offset: usize) -> usize {
    text[..offset].matches('\n').count() + 1
}

/// Turns problems with line numbers into one error, or nothing if there are none.
fn report(path: &Path, mut problems: Vec<(usize, String)>) -> Result<(), SimError> {
    if problems.is_empty() {
        return Ok(());
    }
    problems.sort();
    let message = problems.iter().map(|(line, m)| format!("line {line}: {m}")).collect::<Vec<_>>().join("\n  ");
    Err(SimError::Scenario { path: path.to_owned(), message })
}

fn read_text(path: &Path) -> Result<String, SimError> {
    std::fs::read_to_string(path).map_err(|e| SimError::Scenario { path: path.to_owned(), message: e.to_string() })
}

/// Parses text, and lists the fields it has that `T` doesn't. Serde would skip those silently, so
/// a misspelt optional field would count as left out.
fn parse<T: serde::de::DeserializeOwned>(path: &Path, text: &str) -> Result<(T, Vec<String>), SimError> {
    let fail = |e: ron::error::SpannedError| SimError::Scenario {
        path: path.to_owned(),
        message: format!("line {}, column {}: {}", e.span.start.line, e.span.start.col, e.code),
    };
    let mut unknown = Vec::new();
    // Files may leave out both `Some(..)` and the line that allows it.
    let options = ron::Options::default().with_default_extension(ron::extensions::Extensions::IMPLICIT_SOME);
    let mut source = ron::Deserializer::from_str_with_options(text, &options).map_err(fail)?;
    let value = serde_ignored::deserialize(&mut source, |field| {
        // Options show up in the path as `?`.
        unknown.push(field.to_string().split('.').filter(|part| *part != "?").collect::<Vec<_>>().join("."));
    })
    .map_err(|e| fail(source.span_error(e)))?;
    source.end().map_err(|e| fail(source.span_error(e)))?;
    Ok((value, unknown))
}

/// Reads any text file, with the path and line in the error.
pub(crate) fn read_ron<T: serde::de::DeserializeOwned>(path: &Path) -> Result<T, SimError> {
    let text = read_text(path)?;
    let (value, unknown) = parse(path, &text)?;
    let line = |field: &str| {
        let last = field.rsplit('.').next().unwrap_or(field);
        line_at(&text, find_field(&text, last).unwrap_or(0))
    };
    report(path, unknown.iter().map(|field| (line(field), unknown_message(field))).collect())?;
    Ok(value)
}

/// Everything known about the models in use. A file is read once, however many use it.
#[derive(Default)]
pub(crate) struct Models {
    /// By what they are the model of, in the scenario from the start.
    of: BTreeMap<String, Arc<AssetManifest>>,
    /// By their own names. Whatever is added has to find its model here, for a file takes too long to read then.
    ready: BTreeMap<String, Arc<AssetManifest>>,
    /// By their own names, the lists of pieces that the scenario uses.
    pub kits: BTreeMap<String, Arc<Kit>>,
    /// Those that a game announced and the scenario doesn't use, with the step in which it did.
    pub announced: BTreeMap<String, u64>,
    /// Every material in the scenario's folder, as a game may join things with any of them later.
    pub materials: BTreeMap<String, blows::Material>,
}

/// The materials that a scenario's joints are made of.
fn made_of(scenario: &Scenario) -> impl Iterator<Item = (&Joint, &String)> {
    let joints = scenario.joints.iter().chain(scenario.events.iter().flat_map(new_joints));
    joints.filter_map(|joint| Some((joint, &joint.made.as_ref()?.of)))
}

impl Models {
    /// All that a scenario uses, also for what it adds later.
    pub fn load(path: &Path, scenario: &Scenario) -> Result<Self, SimError> {
        let mut models = Self::default();
        let objects = scenario.objects.iter().map(|o| (&o.name, &o.model));
        for (name, model) in objects.chain(scenario.characters.iter().map(|c| (&c.name, &c.model))) {
            if let Some(model) = model {
                let manifest = models.announce(path, model)?;
                models.of.insert(name.clone(), manifest);
            }
        }
        for model in added(scenario) {
            models.announce(path, model)?;
        }
        models.read_materials(path, scenario)?;
        let objects = scenario.objects.iter().chain(scenario.events.iter().flat_map(new_objects));
        for list in objects.filter_map(|object| object.pieces.as_ref()) {
            let Some(materials) = &scenario.materials else {
                let message =
                    format!("`{list}` needs `materials`: the folder with the files that say what each weighs");
                return Err(SimError::Scenario { path: path.to_owned(), message });
            };
            if !models.kits.contains_key(list) {
                models.kits.insert(list.clone(), Arc::new(Kit::load(path, list, materials)?));
            }
        }
        Ok(models)
    }

    /// One that no joint of the scenario uses may be missing or wrong.
    fn read_materials(&mut self, path: &Path, scenario: &Scenario) -> Result<(), SimError> {
        let folder = scenario.materials.as_ref().map(|folder| Scenario::beside(path, folder));
        let mut wrong = BTreeMap::new();
        for file in folder.iter().filter_map(|folder| std::fs::read_dir(folder).ok()).flatten().flatten() {
            let file_name = file.file_name();
            let Some(name) = file_name.to_str().and_then(|name| name.strip_suffix(".material.ron")) else { continue };
            let text = std::fs::read_to_string(file.path()).map_err(|error| error.to_string());
            match text.and_then(|text| blows::Material::read(&text)) {
                Ok(material) => _ = self.materials.insert(name.to_owned(), material),
                Err(why) => _ = wrong.insert(name.to_owned(), why),
            }
        }
        match made_of(scenario).find(|(_, of)| !self.materials.contains_key(*of)) {
            None => Ok(()),
            Some((joint, of)) => {
                let why = wrong.get(of).cloned();
                let why = why.unwrap_or_else(|| format!("the folder in `materials` has no `{of}.material.ron`"));
                let message = format!("joint `{}` is made of `{of}`: {why}", joint.name);
                Err(SimError::Scenario { path: path.to_owned(), message })
            }
        }
    }

    /// Those that the scenario's joints are made of.
    pub fn materials_of(&self, scenario: &Scenario) -> BTreeMap<String, blows::Material> {
        made_of(scenario).filter_map(|(_, of)| Some((of.clone(), self.materials.get(of)?.clone()))).collect()
    }

    /// Gives an object made of pieces its shape and its mass. Nothing changes for any other.
    pub fn fit(&self, object: &mut Object) -> Result<(), Answer> {
        let Some(list) = &object.pieces else { return Ok(()) };
        let kit = self.kits.get(list).ok_or_else(|| Answer::NotReady(list.clone()))?;
        kit.fit(&mut object.body).map_err(Answer::Refused)
    }

    /// The same for all that a scenario starts with. Also looks whether it lets go of pieces that none of them ever had.
    pub fn fit_all(&self, path: &Path, scenario: &mut Scenario) -> Result<(), SimError> {
        for object in &mut scenario.objects {
            if let Err(problem) = self.fit(object) {
                let why = if let Answer::Refused(why) = problem { why } else { format!("{problem:?}") };
                let message = format!("object `{}`: {why}", object.name);
                return Err(SimError::Scenario { path: path.to_owned(), message });
            }
        }
        for (number, event) in scenario.events.iter().enumerate() {
            for object in new_objects(event) {
                if let Err(Answer::Refused(why)) = self.fit(&mut object.clone()) {
                    return Err(bad_event(path, number, event.at(), &format!("object `{}`: {why}", object.name)));
                }
            }
            let Event::LetGo { at, object: Whom::Called(name), pieces, between } = event else { continue };
            let all = scenario.objects.iter().chain(scenario.events.iter().flat_map(new_objects));
            let kits: Vec<_> = all
                .filter(|object| object.name == *name)
                .map(|object| object.pieces.as_ref().and_then(|list| self.kits.get(list)))
                .collect();
            let named = pieces.iter().chain(between.iter().flat_map(|(a, b)| [a, b]));
            let unknown = |piece: &&String| {
                **piece != eng_assets::GROUND && kits.iter().flatten().all(|kit| kit.number(piece).is_none())
            };
            if let Some(piece) = named.into_iter().find(unknown) {
                let why = format!("`{name}` has no piece called `{piece}`");
                return Err(bad_event(path, number, *at, &why));
            }
        }
        Ok(())
    }

    /// Reads `<model>.model.ron` beside the scenario, unless that was done before.
    pub fn announce(&mut self, path: &Path, model: &str) -> Result<Arc<AssetManifest>, SimError> {
        if let Some(manifest) = self.ready.get(model) {
            return Ok(manifest.clone());
        }
        let file = Scenario::beside(path, format!("{model}.model.ron"));
        if !file.exists() {
            let message = "no such model. Models that aren't in the repo have to be made first: the notes at the \
                           top of the scenario, or tools/cooker/README.md, say how";
            return Err(SimError::Scenario { path: file, message: message.into() });
        }
        // Finds misspelt fields, which `AssetManifest::load` would skip: a hull without `float` just sinks.
        read_ron::<AssetManifest>(&file)?;
        let manifest =
            AssetManifest::load(&file).map_err(|e| SimError::Scenario { path: e.path, message: e.message })?;
        let manifest = Arc::new(manifest);
        self.ready.insert(model.to_owned(), manifest.clone());
        Ok(manifest)
    }

    /// Changes with anything in its file. `None` if it isn't ready.
    pub fn hash(&self, model: &str) -> Option<String> {
        Some(hash(&**self.ready(model)?))
    }

    pub fn ready(&self, model: &str) -> Option<&Arc<AssetManifest>> {
        self.ready.get(model)
    }

    pub fn of(&self, name: &str) -> Option<&AssetManifest> {
        self.shared(name).map(|manifest| &**manifest)
    }

    pub fn shared(&self, name: &str) -> Option<&Arc<AssetManifest>> {
        self.of.get(name)
    }

    /// All that changes how a scenario plays, each under a name of its own.
    pub fn all<'a>(&'a self, scenario: &'a Scenario) -> BTreeMap<String, &'a AssetManifest> {
        let of = self.of.iter().map(|(name, manifest)| (name.clone(), &**manifest));
        let added = added(scenario).filter_map(|model| Some((format!("{model}.model.ron"), &**self.ready(model)?)));
        of.chain(added).collect()
    }
}

/// Changes with anything in it.
pub(crate) fn hash(what: &impl Serialize) -> String {
    let text = ron::to_string(what).expect("what was read can be written");
    format!("{:016x}", checksum(&text))
}

/// FNV-1a. It finds changes and damage, not tampering.
pub(crate) fn checksum(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3))
}

/// The models of what a scenario adds later.
fn added(scenario: &Scenario) -> impl Iterator<Item = &String> {
    scenario.events.iter().flat_map(|event| {
        let person = if let Event::AddPerson { person, .. } = event { person.model.as_ref() } else { None };
        new_objects(event).filter_map(|object| object.model.as_ref()).chain(person)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const RAFT: &str = include_str!("../../../scenarios/raft.scenario.ron");

    /// Loads the example with one thing changed, and returns the error.
    fn broken(from: &str, to: &str) -> String {
        assert!(RAFT.contains(from), "{from}");
        // One file per test case, because tests run side by side.
        let hash = to.bytes().fold(7u64, |h, b| h.wrapping_mul(31).wrapping_add(b.into()));
        let path = std::env::temp_dir().join(format!("eng-sim-{}-{hash}.scenario.ron", std::process::id()));
        std::fs::write(&path, RAFT.replacen(from, to, 1)).unwrap();
        let result = Scenario::load(&path);
        std::fs::remove_file(&path).unwrap();
        result.err().unwrap_or_else(|| panic!("{to} was accepted")).to_string()
    }

    fn line_of(text: &str) -> String {
        format!("line {}", line_at(RAFT, RAFT.find(text).unwrap()))
    }

    #[test]
    fn smoke_needs_a_source_a_way_and_sizes() {
        let with = |from: &str, x: &str, smoke: &str| {
            format!(
                "events: [Smoke(at: 1.0, from: \"{from}\", offset: (0.0, 1.5, 0.0), direction: ({x}, 0.0, 0.0), smoke: ({smoke})),"
            )
        };
        let sizes = "amount: 9.0, speed: 9.0, width: 0.1";
        for (from, x, smoke, expected) in [
            ("nobody", "1.0", sizes.to_string(), "nobody"),
            ("raft", "0.0", sizes.to_string(), "`direction` needs a length"),
            ("raft", "1.0", "amount: 0.0, speed: 9.0, width: 0.1".into(), "`amount` must be more than 0"),
            ("raft", "1.0", format!("{sizes}, heat: -1.0"), "`heat` must be at least 0"),
            ("raft", "1.0", format!("{sizes}, color: (2.0, 0.0, 0.0)"), "`color` must be shares from 0 to 1"),
        ] {
            let error = broken("events: [", &with(from, x, &smoke));
            assert!(error.contains(expected), "{error}");
        }
    }

    #[test]
    fn a_lamp_needs_a_place_and_light() {
        let with = |lamp: &str| format!("lamps: [(name: \"mast\", {lamp})],\n    shots: [");
        for (lamp, expected) in [
            ("position: (0.0, 3.0, 0.0), lumens: 0.0", "lamp `mast`: `lumens` must be more than 0"),
            ("position: (0.0, 3.0, 0.0), lumens: 90.0, reach: 5000.0", "`reach` must be more than 0 and at most 200"),
            ("position: (0.0, 3.0, 0.0), lumens: 90.0, color: (0.0, 0.0, 0.0)", "`color` must be"),
            (
                "position: (0.0, 3.0, 0.0), lumens: 90.0, hangs: (rope: 0.01, arm: (0.0, 3.0, 1.0))",
                "`rope` at least `size`",
            ),
            ("follow: FollowPose(\"boat\"), position: (0.0, 3.0, 0.0), lumens: 90.0", "no object called `boat`"),
        ] {
            let error = broken("shots: [", &with(lamp));
            assert!(error.contains(expected), "{error}");
        }
        let lamp: Lamp = ron::from_str("(name: \"mast\", position: (0.0, 3.0, 0.0), lumens: 90.0)").unwrap();
        assert_eq!(lamp.burns, [Light::Night], "a day must not change");
    }

    #[test]
    fn two_names_with_the_same_number_are_refused() {
        // They were searched for. It hardly ever happens by itself.
        let (one, other) = ("4U7i08rF-Nb", "9axNL61Lzza");
        let path = std::env::temp_dir().join(format!("eng-sim-{}-names.scenario.ron", std::process::id()));
        let text = RAFT.replace("\"raft\"", &format!("\"{one}\"")).replace("\"crate\"", &format!("\"{other}\""));
        std::fs::write(&path, text).unwrap();
        let error = Scenario::load(&path).err().map(|error| error.to_string());
        std::fs::remove_file(&path).unwrap();
        let error = error.expect("they were accepted");
        assert!(error.contains(one) && error.contains(other) && error.contains("the same number"), "{error}");
    }

    #[test]
    fn mistakes_name_the_file_the_line_and_the_fix() {
        let cases = [
            // (what to change, into what, part of the error)
            ("duration: 10.0", "duration: 0.0", "more than 0 seconds"),
            ("duration: 10.0", "duration: \"long\"", "Expected float"),
            ("mass: 20.0", "mass: -20.0", "object `crate`: `mass` must be more than 0"),
            ("name: \"crate\"", "name: \"raft\"", "already an object called `raft`"),
            ("from: \"raft\"", "from: \"boat\"", "no object called `boat`; this scenario has: raft, crate"),
            // The last step starts one 60th of a second earlier.
            ("at: 2.0", "at: 10.0", "before the end (`duration` is 10), not 10"),
            ("at: 5.0", "at: 11.0", "between 0 and `duration` (10), not 11"),
            ("at: 2.0", "at: 12.0", "before the end (`duration` is 10), not 12"),
            ("direction: (0.0, 0.0, -1.0)", "direction: (0.0, 0.0, 0.0)", "`direction` needs a length"),
            ("camera: \"side\"", "camera: \"top\"", "this scenario has: side, aboard"),
            ("FollowPose(\"raft\")", "FollowPose(\"boat\")", "no object called `boat`"),
            ("kind: Dynamic", "kind: Floating", "Floating"),
            (
                "kind: Dynamic, layer: Prop, shape: Box(half: (0.4, 0.4, 0.4))",
                "kind: Static, layer: Prop, shape: Mesh(vertices: [(0.0, 0.0, 0.0)], triangles: [(0, 0, 1)])",
                "asks for vertex 1, which isn't there",
            ),
        ];
        for (from, to, expected) in cases {
            let error = broken(from, to);
            assert!(error.contains(".scenario.ron"), "{error}");
            assert!(error.contains(expected), "{error}");
            assert!(error.contains(&line_of(from)), "{from} is on {}, but: {error}", line_of(from));
        }
    }

    #[test]
    fn a_misspelt_optional_field_is_not_skipped() {
        // Both are optional, so without the check these would silently mean "left out".
        let error = broken("mass: 20.0, center_of_mass", "mass: 20.0, centre_of_mass");
        assert!(error.contains("unknown field `objects.1.body.centre_of_mass`"), "{error}");
        assert!(error.contains(&line_of("mass: 20.0")), "{error}");
        assert!(broken("float: (", "flaot: (").contains(&line_of("float: (")));
    }

    #[test]
    fn every_problem_is_listed_at_once() {
        let error = broken("mass: 20.0", "mass: 0.0");
        assert_eq!(error.matches("line ").count(), 1, "{error}");
        let error = broken("speed: 400.0, radius: 0.08", "speed: 0.0, radius: 0.0");
        assert_eq!(error.matches("line ").count(), 2, "{error}");
    }
}
