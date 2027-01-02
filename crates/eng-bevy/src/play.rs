//! Plays a simulation: fixed steps in, smooth pictures out.

use crate::{
    models::SceneStatus,
    scene::{CurrentFrame, Hit, Hits, SceneSet},
    smoke::Smokes,
    water::LooseTrail,
};
use bevy::prelude::*;
use eng_core::{DT, DVec3, Pose};
use eng_physics::Stride;
use eng_sim::{Blown, Change, Frame, Named, Projectile, SimApi, SimError, Since, Splash};
use std::{
    collections::{HashMap, HashSet, VecDeque},
    path::PathBuf,
    sync::{Arc, Mutex},
};

/// A running simulation and the frame before the newest one.
pub struct Player<S> {
    sim: S,
    previous: Frame,
    /// Older frames, oldest first, for [`Player::play_to`].
    past: VecDeque<Frame>,
    remember: usize,
    trails: Trails,
    note: Note<S>,
}

/// Adds the loose water of the newest step to the trail: from the simulation, or as a thread that runs it noted it down.
pub type Note<S> = fn(&S, &Path, &mut LooseTrail);

/// Where every object has been, one point every [`TRAIL_STEP`] seconds, oldest first. Recorded in the fixed
/// steps, so it is the same however many pictures are drawn.
#[derive(Resource, Clone, Default, PartialEq)]
pub struct Trails(
    pub HashMap<String, VecDeque<TrailPoint>>,
    pub VecDeque<Splashed>,
    pub Path,
    pub LooseTrail,
    pub VecDeque<Blown>,
);

/// Where everything was at every fixed step of the last [`PATH_STEPS`], oldest first, for what has to be worked out
/// step by step beside the simulation.
#[derive(Clone, Debug, Default)]
pub struct Path(pub VecDeque<Arc<Passed>>);

/// One fixed step.
#[derive(Debug)]
pub struct Passed {
    pub time: f64,
    pub poses: Vec<Named<Pose>>,
}

/// 36 s.
pub const PATH_STEPS: usize = 2160;

/// Steps are only ever added at the end, so the last one tells.
impl PartialEq for Path {
    fn eq(&self, other: &Self) -> bool {
        let last = |path: &Self| path.0.back().map(|step| (step.time, step.poses.first().map(|object| object.value)));
        self.0.len() == other.0.len() && last(self) == last(other)
    }
}

impl Passed {
    pub fn pose(&self, name: &str) -> Option<Pose> {
        self.poses.iter().find(|object| object.name == name).map(|object| object.value)
    }
}

/// What met the water, and when.
#[derive(Clone, Debug, PartialEq)]
pub struct Splashed {
    pub time: f64,
    pub splash: Splash,
}

/// Seconds after which a splash is forgotten. By then its foam is gone and what it wetted is dry.
pub const SPLASH_MEMORY: f64 = 40.0;
/// Splashes kept, however many there are.
const SPLASHES: usize = 64;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TrailPoint {
    pub time: f64,
    pub pose: Pose,
    /// Metres sailed since the trail began, less those sailed astern.
    pub sailed: f64,
}

impl TrailPoint {
    /// The point after this one. Going up and down or sideways isn't sailing.
    pub fn then(&self, time: f64, pose: Pose) -> Self {
        let way = pose.position - self.pose.position;
        let ahead = pose.rotation * DVec3::NEG_Z;
        let ahead = DVec3::new(ahead.x, 0.0, ahead.z).normalize_or_zero();
        Self { time, pose, sailed: self.sailed + way.dot(ahead) }
    }
}

pub const TRAIL_STEP: f64 = 0.5;
/// Metres per second. Nothing that leaves a wake is faster, so a longer step is a jump.
pub const FASTEST: f64 = 50.0;
/// Points kept for each object.
pub const TRAIL_POINTS: usize = 72;

impl Trails {
    /// Call this with every frame of the simulation.
    pub fn record(&mut self, frame: &Frame) {
        let time = frame.time;
        self.2.0.push_back(Arc::new(Passed { time, poses: frame.objects.clone() }));
        if self.2.0.len() > PATH_STEPS {
            self.2.0.pop_front();
        }
        self.1.extend(frame.splashes.iter().map(|splash| Splashed { time, splash: splash.clone() }));
        self.1.retain(|old| old.time >= time - SPLASH_MEMORY);
        while self.1.len() > SPLASHES {
            // The faintest goes, not the oldest: in a battle many small ones follow a large one.
            let shows = |s: &Splashed| s.splash.energy * (1.0 - (time - s.time) / SPLASH_MEMORY).powi(4);
            let faintest = (0..self.1.len()).min_by(|a, b| shows(&self.1[*a]).total_cmp(&shows(&self.1[*b])));
            faintest.and_then(|i| self.1.remove(i));
        }
        self.4.extend(&frame.blown);
        // Another thing of the same name wasn't where the last one was.
        came_between(frame.step.checked_sub(1), frame).for_each(|name| drop(self.0.remove(name)));
        self.4.retain(|old| old.time >= time - Smokes::LASTS);
        // Counted in whole steps, because adding up `DT` isn't exact.
        let every = (TRAIL_STEP / DT).round() as u64;
        if !((frame.time / DT).round() as u64).is_multiple_of(every) {
            return;
        }
        // Whoever is gone and comes back later starts afresh.
        let there: HashSet<&str> = frame.objects.iter().map(|object| &*object.name).collect();
        self.0.retain(|name, _| there.contains(&**name));
        for object in &frame.objects {
            let trail = self.0.entry(object.name.clone()).or_default();
            // One that was put somewhere else didn't sail there.
            if trail
                .back()
                .is_some_and(|last| last.pose.position.distance(object.value.position) > FASTEST * TRAIL_STEP)
            {
                trail.clear();
            }
            let (time, pose) = (frame.time, object.value);
            let point = trail.back().map_or(TrailPoint { time, pose, sailed: 0.0 }, |last| last.then(time, pose));
            trail.push_back(point);
            if trail.len() > TRAIL_POINTS {
                trail.pop_front();
            }
        }
    }
}

impl<S: SimApi> Player<S> {
    pub fn new(sim: S) -> Self {
        Self::noting(sim, |sim, path, trail| trail.record(sim, path))
    }

    pub fn noting(sim: S, note: Note<S>) -> Self {
        let mut trails = Trails::default();
        trails.record(sim.frame());
        note(&sim, &trails.2, &mut trails.3);
        Self { previous: sim.frame().clone(), sim, past: VecDeque::new(), remember: 0, trails, note }
    }

    /// Keeps this many steps, so that `play_to` can also go back to them. It must be asked for before they are played.
    pub fn remembering(sim: S, steps: usize) -> Self {
        Self { remember: steps, ..Self::new(sim) }
    }

    pub fn sim(&self) -> &S {
        &self.sim
    }

    pub fn trails(&self) -> &Trails {
        &self.trails
    }

    /// One fixed step. Everything that was hit during it is added to `hits`.
    pub fn step(&mut self, hits: &mut Hits) -> Result<(), SimError> {
        let previous = std::mem::replace(&mut self.previous, self.sim.frame().clone());
        if self.remember > 0 {
            self.past.push_back(previous);
            if self.past.len() > self.remember {
                self.past.pop_front();
            }
        }
        self.sim.step()?;
        hits.0.extend(new_hits(&self.previous, self.sim.frame()));
        self.trails.record(self.sim.frame());
        (self.note)(&self.sim, &self.trails.2, &mut self.trails.3);
        Ok(())
    }

    /// Plays until `time` and returns that moment, blended if it falls between two steps. A moment before the newest
    /// step comes from what is remembered, or is the oldest there is.
    pub fn play_to(&mut self, time: f64, hits: &mut Hits) -> Result<Frame, SimError> {
        const ROUNDING: f64 = 1e-6;
        while self.sim.frame().time < time - ROUNDING {
            self.step(hits)?;
        }
        if time < self.previous.time - ROUNDING {
            let after = self.past.iter().position(|frame| frame.time >= time - ROUNDING);
            let (a, b) = match after {
                Some(0) => return Ok(self.past[0].clone()),
                Some(i) => (&self.past[i - 1], &self.past[i]),
                None => (self.past.back().unwrap_or(&self.previous), &self.previous),
            };
            let part = if b.time > a.time { (time - a.time) / (b.time - a.time) } else { 1.0 };
            return Ok(interpolate(a, b, part.clamp(0.0, 1.0)));
        }
        let left = self.sim.frame().time - time;
        Ok(self.between(if left < ROUNDING { 1.0 } else { 1.0 - left / DT }))
    }

    /// The moment `part` (0 to 1) of the way from the previous frame to the newest.
    pub fn between(&self, part: f64) -> Frame {
        interpolate(&self.previous, self.sim.frame(), part)
    }
}

/// Blends two neighbouring frames. Things that are only in one of them don't slide in from nowhere:
/// new objects appear, and new projectiles stay hidden, until `b` is reached.
pub fn interpolate(a: &Frame, b: &Frame, part: f64) -> Frame {
    if part >= 1.0 {
        return b.clone();
    }
    // One that came in between may be called like one that went, and one that came back is somewhere else.
    let came: HashSet<&str> = came_between(Some(a.step), b).collect();
    let places = |a: &[Named<Pose>], b: &[Named<Pose>]| -> Vec<Option<usize>> {
        // Both are in the same order, so the search goes on where the last one was found.
        let mut next = 0;
        let place = |new: &Named<Pose>| {
            if came.contains(&*new.name) {
                return None;
            }
            let ahead = a[next..].iter().position(|old| old.name == new.name)?;
            next += ahead + 1;
            Some(next - 1)
        };
        b.iter().map(place).collect()
    };
    let poses = |a: &[Named<Pose>], b: &[Named<Pose>], places: &[Option<usize>]| {
        let blend = |(new, place): (&Named<Pose>, &Option<usize>)| {
            let value = place.map_or(new.value, |place| Pose {
                position: a[place].value.position.lerp(new.value.position, part),
                rotation: a[place].value.rotation.slerp(new.value.rotation, part),
            });
            Named { name: new.name.clone(), value }
        };
        b.iter().zip(places).map(blend).collect()
    };
    let (objects, people) = (places(&a.objects, &b.objects), places(&a.characters, &b.characters));
    let strides = b.strides.iter().zip(&people).map(|(new, place)| {
        let old = place.and_then(|place| a.strides.get(place)).unwrap_or(new);
        Stride { distance: old.distance + (new.distance - old.distance) * part, ..*new }
    });
    let strides = strides.collect();
    let projectiles = b
        .projectiles
        .iter()
        .filter_map(|new| {
            let old = a.projectiles.iter().find(|old| old.id == new.id)?;
            Some(Projectile { position: old.position.lerp(new.position, part), ..*new })
        })
        .collect();
    Frame {
        time: a.time + (b.time - a.time) * part,
        step: b.step,
        objects: poses(&a.objects, &b.objects, &objects),
        names: b.names.clone(),
        characters: poses(&a.characters, &b.characters, &people),
        people: b.people.clone(),
        strides,
        projectiles,
        // Events, not motion: `Hits` and `Trails` collect them once per step.
        impacts: Vec::new(),
        splashes: Vec::new(),
        blown: Vec::new(),
        broken: Vec::new(),
        snapped: Vec::new(),
        lost: Vec::new(),
        gone: b.gone.clone(),
        joints: b.joints.clone(),
        strained: b.strained.clone(),
        worn: b.worn.clone(),
        remains: b.remains.clone(),
        swinging: b.swinging.clone(),
        bends: b.bends.clone(),
        news: b.news.clone(),
    }
}

/// What the things and people are called that came or came back after the step `read`. Too late to tell, it is nobody.
fn came_between(read: Option<u64>, frame: &Frame) -> impl Iterator<Item = &str> {
    let changes = match frame.since(read) {
        Since::Changes(changes) => changes,
        Since::All { .. } => Vec::new(),
    };
    changes.into_iter().filter_map(|change| match change {
        Change::Came(born) => Some(born.text()),
        Change::Back(name) => frame.text(*name),
        Change::Went(_) | Change::Away(_) | Change::Changed(_) => None,
    })
}

/// This frame's impacts, in the space of what was hit, so a mark can stay on a moving ship.
fn new_hits<'a>(before: &'a Frame, frame: &'a Frame) -> impl Iterator<Item = Hit> + 'a {
    let pose = |frame: &Frame, name: &str| frame.objects.iter().find(|o| o.name == name).map(|o| o.value);
    frame.impacts.iter().map(move |impact| {
        let object = pose(frame, &impact.object).unwrap_or_default();
        let ball = |frame: &'a Frame| frame.projectiles.iter().find(|p| p.id == impact.projectile);
        let point = object.point_to_local(impact.point);
        let normal = object.rotation.inverse() * impact.normal;
        // As seen from what was hit, which moves too. A ball fired in this very step has no place before it.
        let from =
            ball(before).zip(pose(before, &impact.object)).map(|(ball, pose)| pose.point_to_local(ball.position));
        Hit {
            time: frame.time,
            object: impact.object.clone(),
            point,
            normal,
            path: from.and_then(|from| (point - from).try_normalize()).unwrap_or(-normal),
            radius: ball(frame).or(ball(before)).map_or(0.1, |p| p.radius),
        }
    })
}

/// Runs the simulation in real time, for a window.
pub struct PlayPlugin<S: SimApi>(Mutex<Option<Player<S>>>, Hits);

impl<S: SimApi> PlayPlugin<S> {
    /// Starts at `time`, after playing everything before it at once.
    pub fn new(sim: S, time: f64) -> Result<Self, SimError> {
        Self::of(Player::new(sim), time)
    }

    pub fn of(mut player: Player<S>, time: f64) -> Result<Self, SimError> {
        let mut hits = Hits::default();
        player.play_to(time, &mut hits)?;
        Ok(Self(Mutex::new(Some(player)), hits))
    }
}

/// Set `now` to load this scenario again and play it from the beginning, or from this many seconds after it.
#[derive(Resource)]
pub struct PlayAgain {
    pub scenario: PathBuf,
    pub from: f64,
    pub now: bool,
}

/// Stops at this many seconds and closes the program, such as at the end of a replay.
#[derive(Resource)]
pub struct Until(pub f64);

#[derive(Resource)]
struct Playing<S: Send + 'static> {
    /// A `Mutex` only so the simulation doesn't have to be `Sync`.
    player: Mutex<Player<S>>,
    /// Seconds not simulated yet, always less than one step.
    waiting: f64,
}

impl<S: SimApi + Send + 'static> Plugin for PlayPlugin<S> {
    fn build(&self, app: &mut App) {
        let player = self.0.lock().unwrap().take().expect("this plugin is only added once");
        app.insert_resource(CurrentFrame(player.between(1.0)))
            .insert_resource(player.trails().clone())
            .insert_resource(self.1.clone())
            .insert_resource(Playing { player: Mutex::new(player), waiting: 0.0 })
            .add_systems(
                Update,
                (play_again::<S>.run_if(resource_exists::<PlayAgain>), advance::<S>).chain().before(SceneSet::Camera),
            );
    }
}

/// After a long pause, such as loading, the simulation continues instead of catching up.
const LONGEST_CATCH_UP: f64 = 0.1;

fn play_again<S: SimApi + Send + 'static>(
    mut again: ResMut<PlayAgain>,
    mut playing: ResMut<Playing<S>>,
    mut hits: ResMut<Hits>,
) {
    if !std::mem::take(&mut again.now) {
        return;
    }
    let note = playing.player.get_mut().unwrap().note;
    match S::load(&again.scenario).and_then(|sim| PlayPlugin::of(Player::noting(sim, note), again.from)) {
        Ok(PlayPlugin(player, before)) => {
            *playing = Playing { player: Mutex::new(player.into_inner().unwrap().unwrap()), waiting: 0.0 };
            *hits = before;
        }
        Err(problem) => error!("can't start again: {problem}"),
    }
}

fn advance<S: SimApi + Send + 'static>(
    time: Res<Time>,
    mut playing: ResMut<Playing<S>>,
    mut frame: ResMut<CurrentFrame>,
    mut hits: ResMut<Hits>,
    mut trails: ResMut<Trails>,
    (status, until): (Res<SceneStatus>, Option<Res<Until>>),
    mut exit: MessageWriter<AppExit>,
) {
    match &*status {
        SceneStatus::Ready => {}
        // Nothing should happen before it can be seen.
        SceneStatus::Loading => return,
        SceneStatus::Failed(problem) => {
            eprintln!("the scene can't be drawn: {problem}");
            exit.write(AppExit::error());
            return;
        }
    }
    let Playing { player, waiting } = &mut *playing;
    let player = player.get_mut().expect("nothing panics while holding this");
    *waiting += time.delta_secs_f64().min(LONGEST_CATCH_UP);
    while *waiting >= DT {
        if until.as_ref().is_some_and(|until| player.sim().frame().time > until.0 - DT / 2.0) {
            exit.write(AppExit::Success);
            *waiting = DT;
            break;
        }
        *waiting -= DT;
        if let Err(problem) = player.step(&mut hits) {
            error!("simulation failed at {:.3} s: {problem}", player.sim().frame().time);
            exit.write(AppExit::error());
            return;
        }
    }
    frame.0 = player.between(*waiting / DT);
    if *player.trails() != *trails {
        *trails = player.trails().clone();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eng_core::{DQuat, DVec3};
    use eng_sim::Impact;

    fn frame(time: f64, x: f64, turn: f64, balls: &[(u64, f64)]) -> Frame {
        Frame {
            time,
            objects: vec![Named {
                name: "ship".into(),
                value: Pose { position: DVec3::new(x, 0.0, 0.0), rotation: DQuat::from_rotation_y(turn) },
            }],
            projectiles: balls.iter().map(|&(id, z)| Projectile { id, position: DVec3::Z * z, radius: 0.08 }).collect(),
            ..Default::default()
        }
    }

    #[test]
    fn nothing_slides_to_where_another_of_the_same_name_is() {
        let file = concat!(env!("CARGO_MANIFEST_DIR"), "/../../scenarios/land.scenario.ron");
        let mut sim = eng_sim::Sim::load(std::path::Path::new(file)).unwrap();
        let mut thing = sim.scenario().objects[1].clone();
        let mut put = |sim: &mut eng_sim::Sim, vanish: &[&str], came: &[(&str, f64)]| {
            let at = sim.time();
            for name in vanish {
                sim.order(eng_sim::Event::Vanish { at, object: (*name).into(), drop: false }).unwrap();
            }
            for (name, x) in came {
                thing.name = (*name).into();
                thing.body.pose.position = DVec3::new(*x, 5.0, 9.0);
                sim.order(eng_sim::Event::Add { at, object: thing.clone().into(), joints: Vec::new() }).unwrap();
            }
            sim.step().unwrap();
            sim.frame().clone()
        };
        let before = put(&mut sim, &[], &[("a", 10.0), ("b", 20.0), ("c", 30.0)]);
        let after = put(&mut sim, &["a", "b"], &[("b", 40.0)]);
        let now = interpolate(&before, &after, 0.5);
        let at: Vec<_> = now.objects[3..].iter().map(|o| (&*o.name, o.value.position.x.round())).collect();
        assert_eq!(at, [("c", 30.0), ("b", 40.0)]);
        // It falls, so this one was found among those before, though it has moved up in the list.
        let height = |frame: &Frame, name| frame.objects.iter().find(|o| o.name == name).unwrap().value.position.y;
        let halfway = (height(&before, "c") + height(&after, "c")) / 2.0;
        assert!((height(&now, "c") - halfway).abs() < 1e-12 && height(&now, "b") == height(&after, "b"));

        // Put away and brought back elsewhere, one of the scenario's and one that came.
        let walker = sim.scenario().characters[0].name.clone();
        let names = [sim.scenario().objects[1].name.clone(), "c".into(), walker];
        for (i, name) in names.iter().enumerate() {
            let (at, object) = (sim.time(), eng_sim::Whom::from(name.clone()));
            let place = Pose { position: DVec3::new(50.0 + 5.0 * i as f64, 5.0, 9.0), ..Default::default() };
            sim.order(eng_sim::Event::Away { at, object: object.clone(), holder: None, place: None }).unwrap();
            sim.order(eng_sim::Event::Back { at, object, place: Some(place), motion: None }).unwrap();
        }
        sim.step().unwrap();
        let now = interpolate(&after, sim.frame(), 0.5);
        for (i, name) in names.iter().enumerate() {
            let there = now.objects.iter().chain(&now.characters).find(|there| there.name == *name).unwrap();
            assert!((there.value.position.x - 50.0 - 5.0 * i as f64).abs() < 0.1, "{name}: {:?}", there.value);
        }
    }

    #[test]
    fn halfway_is_halfway() {
        let now = interpolate(&frame(1.0, 0.0, 0.0, &[(7, 0.0)]), &frame(2.0, 4.0, 1.0, &[(7, 6.0)]), 0.5);
        assert_eq!((now.time, now.objects[0].value.position.x, now.projectiles[0].position.z), (1.5, 2.0, 3.0));
        assert!(now.objects[0].value.rotation.angle_between(DQuat::from_rotation_y(0.5)) < 1e-6);
    }

    #[test]
    fn a_moment_between_steps_comes_back_exactly() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scenarios/fake.scenario.ron");
        let load = || Player::new(eng_sim::fake::FakeSim::load(&path).unwrap());
        for time in [0.0, 1.0, 1.0 + DT * 0.3] {
            let now = load().play_to(time, &mut Hits::default()).unwrap();
            assert!((now.time - time).abs() < 1e-9, "{} instead of {time}", now.time);
            let again = load().play_to(now.time, &mut Hits::default()).unwrap();
            assert!(now.objects[0].value.position.distance(again.objects[0].value.position) < 1e-9);
        }
    }

    #[test]
    fn many_small_splashes_dont_push_out_a_large_one() {
        let mut trails = Trails::default();
        let hit = |energy: f64| Splash {
            what: eng_sim::Lost::Projectile(0),
            point: DVec3::ZERO,
            velocity: DVec3::NEG_Y,
            water: DVec3::ZERO,
            radius: 0.1,
            energy,
        };
        let energies = |trails: &Trails| trails.1.iter().map(|s| s.splash.energy).collect::<Vec<_>>();
        for step in 0..200 {
            let mut now = frame(step as f64 * 0.05, 0.0, 0.0, &[]);
            now.splashes.push(hit(if step == 3 { 4e5 } else { 100.0 }));
            trails.record(&now);
        }
        assert_eq!((trails.1.len(), energies(&trails)[0]), (SPLASHES, 4e5));
        assert!(trails.1.iter().is_sorted_by(|a, b| a.time <= b.time));
        trails.record(&frame(SPLASH_MEMORY + 1.0, 0.0, 0.0, &[]));
        assert!(!energies(&trails).contains(&4e5), "it is long gone");
    }

    #[test]
    fn a_new_ball_waits_and_a_removed_one_goes() {
        let (a, b) = (frame(0.0, 0.0, 0.0, &[(1, 0.0)]), frame(1.0, 0.0, 0.0, &[(2, 0.0)]));
        assert!(interpolate(&a, &b, 0.5).projectiles.is_empty());
        assert_eq!(interpolate(&a, &b, 1.0).projectiles[0].id, 2);
    }

    #[test]
    fn a_hit_is_remembered_in_the_space_of_the_ship() {
        let mut now = frame(0.0, 10.0, std::f64::consts::FRAC_PI_2, &[(1, 0.0)]);
        now.impacts.push(Impact {
            projectile: 1,
            object: "ship".into(),
            point: DVec3::new(10.0, 2.0, -3.0),
            normal: DVec3::NEG_Z,
            impulse: 1.0,
            piece: None,
            names: None,
        });
        let hit = new_hits(&frame(0.0, 10.0, std::f64::consts::FRAC_PI_2, &[(1, 5.0)]), &now).next().unwrap();
        assert!(hit.path.distance(DVec3::new(8.0, 2.0, 10.0).normalize()) < 1e-9, "{:?}", hit.path);
        assert!(hit.point.distance(DVec3::new(3.0, 2.0, 0.0)) < 1e-9, "{:?}", hit.point);
        assert!(hit.normal.distance(DVec3::X) < 1e-9);
        assert_eq!(hit.radius, 0.08);
    }

    #[test]
    fn the_past_can_be_drawn_again() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../scenarios/fake.scenario.ron");
        let sim = || eng_sim::fake::FakeSim::load(std::path::Path::new(path)).unwrap();
        let hits = &mut Hits::default();
        let at = |player: &mut Player<_>, time: f64, hits: &mut Hits| player.play_to(time, hits).unwrap();
        let mut fresh = Player::new(sim());
        let times = [2.0, 2.0 + DT / 3.0, 2.0 + 7.0 * DT, 2.0 + 30.5 * DT];
        let first = times.map(|time| at(&mut fresh, time, hits));
        let mut player = Player::remembering(sim(), 34);
        at(&mut player, 2.0 + 32.0 * DT, hits);
        for (time, first) in times.iter().zip(&first) {
            let again = at(&mut player, *time, hits);
            assert!((again.time - first.time).abs() < 1e-6);
            assert_eq!(again.objects.len(), first.objects.len());
            for (a, b) in again.objects.iter().zip(&first.objects) {
                assert!(a.value.position.distance(b.value.position) < 1e-6, "{} at {time}", a.name);
            }
        }
        // Before anything it remembers, it gives the oldest there is, and never guesses.
        assert!(at(&mut player, 0.0, hits).time >= 2.0 - 4.0 * DT);
    }

    #[test]
    fn a_jump_or_a_return_starts_a_new_trail() {
        let mut trails = Trails::default();
        let mut at = |step: u32, x: Option<f64>| {
            let mut now = frame(step as f64 * TRAIL_STEP, x.unwrap_or(0.0), 0.0, &[]);
            now.objects.truncate(x.is_some() as usize);
            trails.record(&now);
            trails.0.get("ship").map_or(0, |trail| trail.len())
        };
        assert_eq!([at(0, Some(0.0)), at(1, Some(7.0)), at(2, Some(14.0))], [1, 2, 3]);
        assert_eq!([at(3, Some(264.0)), at(4, Some(271.0))], [1, 2], "a jump of 250 m");
        assert_eq!([at(5, None), at(6, Some(278.0))], [0, 1], "gone and back");
    }

    /// A wake is drawn from the trail, so the trail may not depend on which pictures were asked for.
    #[test]
    fn a_trail_is_the_same_however_the_run_is_cut_up() {
        let scenario = concat!(env!("CARGO_MANIFEST_DIR"), "/../../scenarios/fake.scenario.ron");
        let run = |stops: &[f64]| {
            let mut player = Player::new(eng_sim::fake::FakeSim::load(std::path::Path::new(scenario)).unwrap());
            stops.iter().for_each(|stop| {
                player.play_to(*stop, &mut Hits::default()).unwrap();
            });
            player.trails().0.clone()
        };
        let whole = run(&[50.0]);
        assert!(whole == run(&[0.3, 7.7, 7.71, 31.0, 50.0]));
        assert_eq!(whole["hull"].len(), TRAIL_POINTS);
        assert_eq!(whole["hull"].back().unwrap().time.round(), 49.5_f64.round());
    }
}
