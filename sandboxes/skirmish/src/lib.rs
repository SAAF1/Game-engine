//! Ships that fight each other by themselves. All of it is rules of a game, see [`eng_rules`]: the engine only steers,
//! launches, blows smoke and says what was hit.

pub mod captain;
pub mod film;
pub mod rules;

use captain::*;
use eng_core::*;
use eng_physics::PhysicsApi;
use eng_rules::{Loaded, Now, Told};
use eng_sim::{Event, Scenario, Sim, SimApi};
use rules::*;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::path::{Path, PathBuf, absolute};

/// Steps between two decisions of a captain.
const THINKS: u64 = 30;
/// A new course is ordered when it differs by this much, degrees.
const TURNS: f64 = 4.0;

/// One ship of the battle.
#[derive(Serialize, Deserialize)]
pub struct Ship {
    pub name: String,
    pub side: usize,
    pub hits: u32,
    pub fired: u32,
    pub beaten_at: Option<f64>,
    wish: Option<Wish>,
    /// The last course that was ordered, and the share of her sails.
    course: Option<DVec3>,
    share: f64,
    /// When each gun is ready, left and then right. `None` has been hit.
    guns: [Vec<Option<f64>>; 2],
    /// When the next gun of a side may fire.
    next: [f64; 2],
    burns: f64,
}

impl Ship {
    pub fn guns_left(&self) -> usize {
        self.guns.iter().flatten().flatten().count()
    }
}

/// A battle that is being fought. Everything in it comes from its files, so it goes the same way every time.
pub struct Battle<C = Plain> {
    pub ships: Vec<Ship>,
    rules: Rules,
    captains: Vec<C>,
    random: Random,
    /// Balls that have hit something.
    spent: Vec<u64>,
    /// All orders so far. With them in its `events`, the scene plays the same battle again without anybody deciding.
    pub orders: Vec<Event>,
}

/// `*.game.ron`: a battle that is ready to begin. Paths are relative to it.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Game {
    /// From [`arrange`], with the ships of the battle and no others.
    scene: PathBuf,
    battle: PathBuf,
}

/// Writes the scene of a battle as it starts, and beside it the file for [`eng_rules::Ruled::load`], whose path this gives.
/// `scene` has to lie beside the one in the battle, so that it finds the same files.
pub fn prepare(battle: &Path, seconds: f64, scene: &Path) -> Result<PathBuf, Problem> {
    let setup: Setup = read(battle)?;
    let mut arranged = arrange(read(&beside(battle, &setup.scene))?, &setup)?;
    arranged.duration = seconds;
    write(&arranged, scene)?;
    let name = scene.file_name().ok_or("the scene needs a name")?;
    let file = scene.with_file_name(name.to_string_lossy().replace(".scenario.ron", "") + ".game.ron");
    let game = Game { scene: name.into(), battle: absolute(battle)? };
    std::fs::write(&file, ron::to_string(&game)?).map_err(|e| format!("{}: {e}", file.display()))?;
    Ok(file)
}

fn beside(path: &Path, file: &Path) -> PathBuf {
    path.parent().unwrap_or(Path::new("")).join(file)
}

fn load<C: Captain + Default>(file: &Path) -> Result<Loaded<Battle<C>>, Problem> {
    let Game { scene, battle } = read(file)?;
    let (scenario, battle) = (beside(file, &scene), beside(file, &battle));
    let setup: Setup = read(&battle)?;
    let numbers = beside(&battle, &setup.rules);
    let rules: Rules = read(&numbers)?;
    let scene: Scenario = read(&scenario)?;
    if !scene.objects.iter().map(|object| &object.name).eq(setup.ships.iter().map(|ship| &ship.name)) {
        return Err(format!("{}: its objects aren't the ships of the battle", scenario.display()).into());
    }
    let guns = || vec![Some(0.0); rules.ports.len()];
    let ships = setup.ships.iter().map(|ship| Ship {
        name: ship.name.clone(),
        side: ship.side,
        hits: 0,
        fired: 0,
        beaten_at: None,
        wish: None,
        course: None,
        share: 1.0,
        guns: [guns(), guns()],
        next: [0.0; 2],
        burns: 0.0,
    });
    let ships: Vec<Ship> = ships.collect();
    let captains = ships.iter().map(|_| C::default()).collect();
    let (random, spent, orders) = (Random(setup.seed), Vec::new(), Vec::new());
    let rules = Battle { ships, rules, captains, random, spent, orders };
    let files = vec![file.into(), battle, numbers];
    Ok(Loaded { rules, scenario, files, players: Vec::new(), models: Vec::new() })
}

/// What a battle remembers, apart from its numbers.
type Kept<S, C, B, O> = (S, C, Random, B, O);

impl<C: Captain + Default + Serialize + DeserializeOwned> eng_rules::Rules for Battle<C> {
    const NAME: &'static str = "skirmish";
    const NUMBER: u32 = 1;
    /// A battle is over in minutes.
    const SHORT: bool = true;

    fn load(file: &Path) -> Result<Loaded<Self>, String> {
        load(file).map_err(|e| e.to_string())
    }

    fn step(&mut self, now: &Now, orders: &mut Vec<Event>, _: &mut Vec<Told>) {
        self.count_hits(now.sim, orders);
        let seen = self.seen(now.sim);
        if now.sim.tick().is_multiple_of(THINKS) {
            (0..self.ships.len()).for_each(|own| self.command(own, now.time(), &seen, orders));
        }
        (0..self.ships.len()).for_each(|own| self.fire(own, now.sim, &seen, orders));
        self.orders.extend(orders.iter().cloned());
    }

    fn save(&self) -> Result<String, String> {
        let kept: Kept<_, _, _, _> = (&self.ships, &self.captains, self.random, &self.spent, &self.orders);
        ron::to_string(&kept).map_err(|e| e.to_string())
    }

    fn resume(&mut self, state: &str) -> Result<(), String> {
        let kept: Kept<_, _, _, _> = ron::from_str(state).map_err(|e| e.to_string())?;
        (self.ships, self.captains, self.random, self.spent, self.orders) = kept;
        Ok(())
    }
}

fn body(sim: &Sim, ship: usize) -> (Pose, Motion) {
    // The scene holds nothing but ships, in the same order.
    let state = sim.physics().body(sim.bodies()[ship]).expect("no ship ever leaves the battle");
    (state.pose, state.motion)
}

impl<C: Captain> Battle<C> {
    /// The side that has won, once nobody else can fight.
    pub fn winner(&self) -> Option<usize> {
        let mut left = self.ships.iter().filter(|ship| ship.beaten_at.is_none()).map(|ship| ship.side);
        let first = left.next()?;
        left.all(|side| side == first).then_some(first)
    }

    pub fn seen(&self, sim: &Sim) -> Vec<Seen> {
        let ships = self.ships.iter().enumerate();
        let seen = ships.map(|(i, ship)| {
            let state = body(sim, i);
            Seen {
                side: ship.side,
                place: state.0.position,
                ahead: (state.0.rotation * DVec3::NEG_Z).with_y(0.0).normalize_or(DVec3::NEG_Z),
                velocity: state.1.linear.with_y(0.0),
                beaten: ship.beaten_at.is_some(),
            }
        });
        seen.collect()
    }

    /// Asks a captain, and passes on what is new.
    fn command(&mut self, own: usize, at: f64, seen: &[Seen], orders: &mut Vec<Event>) {
        let object = self.ships[own].name.clone();
        let ship = &mut self.ships[own];
        if ship.beaten_at.is_some() {
            return;
        }
        let ready = |side: usize| {
            let guns = &ship.guns[side];
            guns.iter().flatten().filter(|ready| **ready <= at + 4.0).count() as f64 / guns.len() as f64
        };
        let view = View { ships: seen, own, ready: [ready(0), ready(1)], range: self.rules.range };
        let wish = self.captains[own].decide(&view);
        ship.wish = Some(wish);
        let hurt = f64::from(ship.hits) / f64::from(self.rules.strength);
        let share = wish.sails.clamp(0.0, 1.0) * (1.0 - self.rules.slowed * hurt);
        let new_share = (share - ship.share).abs() > 0.02;
        let new_way = ship.course.is_none_or(|old| old.angle_between(wish.way).to_degrees() > TURNS);
        if new_share {
            ship.share = share;
            orders.push(Event::Drive { at, object: object.clone(), share });
        }
        if new_way {
            self.ships[own].course = Some(wish.way);
            let far = seen[own].place + wish.way * 5000.0;
            orders.push(Event::Steer { at, object, course: vec![(far.x, far.z)] });
        }
    }

    /// Every gun that is ready and bears fires, one after the other: at the ship the captain named, or else at another.
    fn fire(&mut self, own: usize, sim: &Sim, seen: &[Seen], orders: &mut Vec<Event>) {
        let ship = &self.ships[own];
        let Some(wish) = ship.wish.filter(|_| ship.beaten_at.is_none()) else { return };
        // Somebody who names nobody wants no shots.
        let Some(named) = wish.target else { return };
        let side = ship.side;
        let others = (0..seen.len()).filter(|i| *i != named && seen[*i].side != side);
        for target in std::iter::once(named).chain(others) {
            self.fire_at(own, target, sim, seen, orders);
        }
    }

    fn fire_at(&mut self, own: usize, target: usize, sim: &Sim, seen: &[Seen], orders: &mut Vec<Event>) {
        let (at, ship) = (sim.time(), &self.ships[own]);
        if seen[target].beaten || (seen[target].place - seen[own].place).length() > self.rules.gun.reach {
            return;
        }
        let ((pose, motion), (goal, moves)) = (body(sim, own), body(sim, target));
        let right = seen[own].ahead.cross(DVec3::Y).dot(seen[target].place - seen[own].place) > 0.0;
        let (side, out) = if right { (1, DVec3::X) } else { (0, DVec3::NEG_X) };
        if at < ship.next[side] {
            return;
        }
        let ready = |gun: &usize| ship.guns[side][*gun].is_some_and(|ready| ready <= at);
        let Some(gun) = (0..self.rules.ports.len()).find(ready) else { return };
        let Gun { mass, radius, speed, reload, gap, error_deg, turn_deg, tilt_deg, aim, smoke, .. } = self.rules.gun;
        let offset = self.rules.ports[gun] * DVec3::new(out.x, 1.0, 1.0);
        let muzzle = pose.point_to_world(offset);

        // Somewhere along her side.
        let mut random = self.random;
        let point = goal.point_to_world(DVec3::new(0.0, aim.0, random.even(-aim.1, aim.1)));
        let (away, moving) = (point - muzzle, moves.linear - motion.linear);
        let time = away.length() / speed;
        let aim = away + moving * time + DVec3::Y * (0.5 * GRAVITY * time * time);
        let direction = pose.rotation.inverse() * aim.normalize_or(DVec3::Y);
        let turned = direction.z.atan2(direction.dot(out)).to_degrees();
        let tilted = direction.y.clamp(-1.0, 1.0).asin().to_degrees();
        let friend_in_the_way = seen.iter().enumerate().any(|(i, other)| {
            let to = (other.place - muzzle).with_y(0.0);
            let along = to.dot(aim.with_y(0.0).normalize_or(DVec3::X));
            i != own
                && i != target
                && along > 0.0
                && along < away.length() + 40.0
                && to.length_squared() - along * along < 18f64.powi(2)
        });
        // The ship rolls, so what doesn't bear now may do so in a moment.
        if turned.abs() > turn_deg || tilted.abs() > tilt_deg || friend_in_the_way {
            return;
        }
        let off = (random.normal() * error_deg.to_radians(), random.normal() * error_deg.to_radians());
        let direction = DQuat::from_rotation_y(off.0) * DQuat::from_rotation_z(off.1) * direction;
        let next = at + random.even(gap.0, gap.1);
        let loaded = at + reload * random.even(0.9, 1.25);
        self.random = random;
        let ship = &mut self.ships[own];
        ship.next[side] = next;
        ship.guns[side][gun] = Some(loaded);
        ship.fired += 1;
        let from = ship.name.clone();
        orders.push(Event::Launch { at, from: from.clone(), offset, direction, speed, radius, mass });
        orders.push(Event::Smoke { at, from, offset, direction: out, smoke });
    }

    /// What the last step brought.
    fn count_hits(&mut self, sim: &Sim, orders: &mut Vec<Event>) {
        let at = sim.time();
        for impact in &sim.frame().impacts {
            let Some(hit) = self.ships.iter().position(|ship| ship.name == impact.object) else { continue };
            // A ball that bounces about on deck did its harm the first time.
            if self.spent.contains(&impact.projectile) {
                continue;
            }
            self.spent.push(impact.projectile);
            let (pose, _) = body(sim, hit);
            let place = pose.point_to_local(impact.point);
            let out = pose.rotation.inverse() * impact.normal;
            let from = self.ships[hit].name.clone();
            let smoke = self.rules.dust;
            orders.push(Event::Smoke { at, from, offset: place + out * 0.1, direction: out, smoke });

            let side = usize::from(place.x > 0.0);
            let beside = |port: &DVec3| (port.z - place.z).abs() < 1.0;
            let gun = self.rules.ports.iter().position(beside);
            let lost = self.random.even(0.0, 1.0) < self.rules.gun_lost;
            let ship = &mut self.ships[hit];
            ship.hits += 1;
            if let Some(gun) = gun.filter(|_| lost) {
                ship.guns[side][gun] = None;
            }
            if ship.hits >= self.rules.strength && ship.beaten_at.is_none() {
                ship.beaten_at = Some(at);
                ship.burns = at;
                let object = ship.name.clone();
                orders.push(Event::Drive { at, object, share: 0.0 });
            }
        }
        let Burning { every, at: place, smoke } = self.rules.burning;
        for i in 0..self.ships.len() {
            if self.ships[i].beaten_at.is_some() && self.ships[i].burns <= at {
                self.ships[i].burns = at + every;
                let offset = place + DVec3::new(self.random.even(-1.0, 1.0), 0.0, self.random.even(-3.0, 3.0));
                let from = self.ships[i].name.clone();
                orders.push(Event::Smoke { at, from, offset, direction: DVec3::Y, smoke });
            }
        }
    }

    /// The scene with everything that was ordered: any program that plays scenes can now show this battle.
    pub fn recording(&self, sim: &Sim) -> Scenario {
        let mut scene = sim.scenario().clone();
        // Nothing starts at the very end.
        let steps = (scene.duration / DT).round() as u64;
        scene.events.extend(self.orders.iter().filter(|order| order.step() < steps).cloned());
        scene
    }
}

pub fn write(scene: &Scenario, path: &Path) -> Result<(), Problem> {
    let text = ron::to_string(scene)?;
    // One thing to a line, so that it can be looked at.
    let text = text.replace("(name:", "\n(name:").replace("),Launch(", "),\nLaunch(").replace("),Smoke(", "),\nSmoke(");
    let text = text.replace("),Steer(", "),\nSteer(").replace("),Drive(", "),\nDrive(").replace("),Walk(", "),\nWalk(");
    std::fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(())
}

/// The same numbers on every machine.
#[derive(Clone, Copy, Serialize, Deserialize)]
struct Random(u64);

impl Random {
    fn even(&mut self, low: f64, high: f64) -> f64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut x = self.0;
        x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        low + (high - low) * ((x ^ (x >> 31)) >> 11) as f64 / (1u64 << 53) as f64
    }

    /// Around 0, and two in three nearer than 1.
    fn normal(&mut self) -> f64 {
        (0..12).map(|_| self.even(-0.5, 0.5)).sum()
    }
}
