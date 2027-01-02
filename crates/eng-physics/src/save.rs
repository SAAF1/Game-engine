//! A whole world as text, to go on with later or in another process.
//!
//! The file starts with a line that names the version and a checksum of the rest, which is RON.
//! Loading builds everything again in the order that gives each body the id it had in Jolt, because
//! Jolt's results depend on those.

use crate::character::{Character, Footing};
use crate::climbing::{Hold, Ladder};
use crate::contacts::Pair;
use crate::exact::{self, JoltState};
use crate::joints::Settling;
use crate::rest::Rest;
use crate::units::*;
use crate::world::{Body, World, merges};
use crate::*;
use oxijolt::{BodySettings, PhysicsWorld};
use std::collections::{BTreeMap, BTreeSet};

/// Raise this whenever the meaning of anything in [`Saved`] changes.
const VERSION: u32 = 3;
/// The same without joints. A world that has none is still written like this, so its file is the same as ever.
const WITHOUT_JOINTS: u32 = 2;
const NAME: &str = "eng-physics save";
/// No world gives out so many ids.
const MOST_IDS: u64 = 1 << 60;
/// Jolt can't put back anything farther out.
const FARTHEST: f64 = oxijolt::limits::MAX_POSITION;
/// Longer files are refused, bytes.
const LONGEST: usize = 1 << 30;

/// A body by its number in Jolt: its place, and above that how often the place was used.
type Raw = u32;
type JoltIds = BTreeMap<Raw, oxijolt::BodyId>;
const PLACE_BITS: u32 = 23;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Saved {
    next_id: u64,
    merge_contacts: bool,
    /// The last number each of Jolt's places for a body had, and the places that are free again: the
    /// last one is used first.
    places: Vec<Raw>,
    free: Vec<Raw>,
    bodies: Vec<SavedBody>,
    /// Kinematic bodies on their way, those that arrived, and their targets.
    moving: BTreeSet<BodyId>,
    arrived: BTreeSet<BodyId>,
    targets: BTreeMap<BodyId, (Pose, bool)>,
    ladders: Vec<(LadderId, BodyId, LadderDesc)>,
    /// In the order in which Jolt has them, which its results depend on.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    joints: Vec<(JointId, JointDesc)>,
    /// How hard those with a strength held in the step before.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    held: BTreeMap<JointId, Held>,
    /// For how many more steps they settle.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    settling: BTreeMap<JointId, u8>,
    /// How many more steps they were over their strength than not.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    over: BTreeMap<JointId, u8>,
    /// Those made since the last step.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    fresh: BTreeSet<JointId>,
    characters: Vec<SavedCharacter>,
    contacts: Vec<Contact>,
    touching: Vec<([Raw; 2], [u32; 2])>,
    sleeping: Vec<([Raw; 2], [u32; 2])>,
    /// Bodies that touched when one of them got another shape.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    renewed: Vec<[Raw; 2]>,
    jolt: Option<JoltState>,
}

/// `desc` has the pose and motion of now.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SavedBody {
    id: BodyId,
    raw: Raw,
    asleep: bool,
    /// The checksum of big ground, or of a body of many parts. Its shape isn't in the save.
    ground: Option<u64>,
    /// Whether Jolt merges its contacts, if that isn't what it would do for a new body of this shape.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    merges: Option<bool>,
    desc: BodyDesc,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SavedCharacter {
    id: CharacterId,
    /// Their solid body.
    raw: Raw,
    /// With the full height, and where they are now.
    desc: CharacterDesc,
    height: f64,
    input: CharacterInput,
    up: DVec3,
    velocity: DVec3,
    carried: Option<DVec3>,
    footing: Option<SavedFooting>,
    hold: Option<SavedHold>,
    gave_up: bool,
    slope: Option<(Raw, DVec3)>,
    walls: Vec<DVec3>,
    wedge: Option<Raw>,
    skids: bool,
    slipping: bool,
    last_ground: Option<Raw>,
    hull: Option<Raw>,
    /// What it names may be gone. Then the next step isn't counted.
    strides: StrideCounter,
    still: u32,
    stuck: u32,
    rest: Option<SavedRest>,
}

/// While `braced` is false, the place in `desc` is where Jolt left them behind.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SavedRest {
    ground: BodyId,
    position: DVec3,
    up: DVec3,
    free: f64,
    settled: bool,
    tight: bool,
    braced: bool,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SavedFooting {
    /// It may be gone since the last step, here and in a hold. Someone who stood on it falls differently from
    /// someone who stood on nothing.
    body: Raw,
    point: DVec3,
    normal: DVec3,
    home: DVec3,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SavedHold {
    ladder: LadderId,
    body: Raw,
    point: DVec3,
    reached: bool,
    stuck: u32,
}

/// Jolt's places for bodies. It gives the place that came free last to the next body, with a number
/// that says how often the place was used.
#[derive(Default)]
pub struct Places {
    last: Vec<Raw>,
    free: Vec<Raw>,
}

impl Places {
    pub fn taken(&mut self, body: oxijolt::BodyId) {
        let place = body.index() as usize;
        // Either the place that came free last, or a new one.
        self.free.pop();
        if place >= self.last.len() {
            self.last.resize(place + 1, 0);
        }
        self.last[place] = body.to_raw();
    }

    pub fn left(&mut self, body: oxijolt::BodyId) {
        self.free.push(body.to_raw());
    }

    /// Fills an empty Jolt world so every place was used as often as before. `make` puts in the
    /// bodies that are still there. Also gives the ids of the bodies in `gone`.
    fn rebuild(
        self,
        world: &mut PhysicsWorld,
        gone: &BTreeSet<Raw>,
        mut make: impl FnMut(&mut PhysicsWorld, Raw) -> Result<oxijolt::BodyId, PhysicsError>,
    ) -> Result<(Self, JoltIds, JoltIds), PhysicsError> {
        let free: BTreeSet<Raw> = self.free.iter().copied().collect();
        if free.len() != self.free.len() || !free.iter().all(|raw| self.last.contains(raw)) {
            return Err(bad("its free places don't add up"));
        }
        let filler = oxijolt::Shape::new_sphere(0.1).map_err(invalid)?;
        let mut there = BTreeMap::new();
        let mut empty = BTreeMap::new();
        let mut left = BTreeMap::new();
        for wanted in &self.last {
            let stays = !free.contains(wanted);
            // The number starts again at 0 after 256 uses.
            // Bodies that never get into the world are much quicker to make.
            let uses = |raw: Raw| match raw >> PLACE_BITS & 0xff {
                0 => 256,
                uses => uses,
            };
            let place = |raw: Raw| raw & ((1 << PLACE_BITS) - 1);
            let wrapped = gone.iter().any(|raw| place(*raw) == place(*wanted) && uses(*raw) > uses(*wanted));
            let uses = uses(*wanted) + if wrapped { 256 } else { 0 };
            for _ in 1..uses {
                let body = world.create_body_detached(&filler, &BodySettings::new_static()).map_err(invalid)?;
                if gone.contains(&body.to_raw()) {
                    left.insert(body.to_raw(), body);
                }
                world.destroy_body(body).map_err(invalid)?;
            }
            let body = if stays {
                make(world, *wanted)?
            } else {
                world.create_body_detached(&filler, &BodySettings::new_static()).map_err(invalid)?
            };
            if body.to_raw() != *wanted {
                return Err(bad("a body is out of place"));
            }
            if stays { &mut there } else { &mut empty }.insert(*wanted, body);
        }
        for raw in &self.free {
            world.destroy_body(empty[raw]).map_err(invalid)?;
        }
        left.append(&mut empty);
        Ok((self, there, left))
    }
}

fn bad(why: impl std::fmt::Display) -> PhysicsError {
    invalid(format!("can't load this save: {why}"))
}

/// FNV-1a. It finds damage, not tampering.
fn checksum(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |sum, byte| (sum ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3))
}

/// RON writes these for numbers that no part of a world may have. No name in [`Saved`] contains them.
fn check_numbers(body: &str) -> Result<(), PhysicsError> {
    let odd = ["NaN", "inf"].into_iter().find(|odd| body.contains(odd));
    odd.map_or(Ok(()), |odd| Err(invalid(format!("a world with {odd} in it can't be saved or loaded"))))
}

/// Saying so now is better than a file that can't be loaded.
fn check_place(who: std::fmt::Arguments, place: DVec3) -> Result<(), PhysicsError> {
    if place.abs().max_element() <= FARTHEST {
        return Ok(());
    }
    Err(invalid(format!("{who} is too far away to be saved, at {place}: remove it first")))
}

fn kinds(joints: &[(JointId, JointDesc)]) -> Vec<JointKind> {
    joints.iter().map(|(_, desc)| desc.kind).collect()
}

impl Saved {
    fn of(world: &World) -> Result<Self, PhysicsError> {
        let raw = |id: oxijolt::BodyId| world.jolt.body(id).is_ok().then(|| id.to_raw());
        let ours: BTreeMap<oxijolt::BodyId, BodyId> = world.bodies.iter().map(|(id, body)| (body.jolt, *id)).collect();
        let pair = |pair: &Pair| (pair.bodies.map(oxijolt::BodyId::to_raw), pair.parts);
        let pairs = |set: &mut dyn Iterator<Item = &Pair>| {
            let there = set.filter(|p| p.bodies.iter().all(|id| raw(*id).is_some()));
            let mut list: Vec<_> = there.map(pair).collect();
            list.sort_unstable();
            list
        };
        let bodies = world.bodies.iter().map(|(id, body)| {
            let now = world.jolt.body(body.jolt).map_err(invalid)?;
            let mut desc = BodyDesc { pose: pose(&now), motion: motion(&now), ..body.desc.clone() };
            if desc.kind == BodyKind::Static {
                desc.mass = 0.0; // It has none, whatever number it came with.
            }
            check_place(format_args!("body {}", id.0), desc.pose.position)?;
            let asleep = desc.kind != BodyKind::Static && !now.is_active();
            let ground = if let Shape::Parts(parts) = &desc.shape { Some(parts.sum()) } else { body.ground };
            if ground.is_some() {
                desc.shape = Shape::FromModel;
            }
            let merges = (body.merges != body.usual).then_some(body.merges);
            Ok(SavedBody { id: *id, raw: body.jolt.to_raw(), asleep, ground, merges, desc })
        });
        let characters = world.characters.iter().map(|(id, who)| {
            let me = world.jolt.character(who.jolt).map_err(invalid)?;
            let input = CharacterInput {
                height: who.input.height.filter(|h| h.is_finite()),
                climb: who.input.climb.filter(|speed| speed.is_finite()),
                ..who.input
            };
            check_place(format_args!("person {}", id.0), point_out(me.position()))?;
            let footing = who.footing.as_ref().map(|f| {
                let Footing { body, point, normal, home } = *f;
                SavedFooting { body: body.to_raw(), point, normal, home }
            });
            let rest = who.rest.as_ref().map(|r| {
                let Rest { ground, position, up, free, settled, tight, braced, .. } = *r;
                SavedRest { ground, position, up, free, settled, tight, braced }
            });
            if let Some(rest) = &rest {
                check_place(format_args!("person {}", id.0), rest.position)?;
            }
            let hold = who.hold.as_ref().map(|h| {
                let Hold { ladder, body, point, reached, stuck } = *h;
                SavedHold { ladder, body: body.to_raw(), point, reached, stuck }
            });
            Ok(SavedCharacter {
                id: *id,
                raw: who.solid.to_raw(),
                desc: CharacterDesc {
                    height: who.full_height,
                    radius: who.radius,
                    mass: who.mass,
                    position: point_out(me.position()),
                },
                height: who.height,
                input,
                up: vec_out(me.up()),
                velocity: who.velocity,
                carried: who.carried,
                footing,
                hold,
                gave_up: who.gave_up,
                slope: who.slope.and_then(|(id, normal)| Some((raw(id)?, normal))),
                walls: who.walls.clone(),
                wedge: who.wedge.and_then(raw),
                skids: who.skids,
                slipping: who.slipping,
                last_ground: who.last_ground.and_then(raw),
                hull: who.hull.and_then(raw),
                strides: who.strides,
                still: who.still,
                stuck: who.stuck,
                rest,
            })
        });
        let ladders = world.ladders.iter().filter_map(|(id, l)| Some((*id, *ours.get(&l.body)?, l.desc)));
        let ids: Vec<_> = world.characters.values().map(|who| who.jolt).collect();
        let solids = world.characters.values().map(|who| who.solid);
        let everybody: Vec<_> = world.bodies.values().map(|body| body.jolt).chain(solids).collect();
        let joints = world.joints_in_order()?;
        let Settling { settling, over, fresh } = world.settling();
        Ok(Self {
            next_id: world.next,
            merge_contacts: world.merge_contacts,
            places: world.places.last.clone(),
            free: world.places.free.clone(),
            bodies: bodies.collect::<Result<_, PhysicsError>>()?,
            moving: world.moving.clone(),
            arrived: world.arrived.clone(),
            targets: world.targets.clone(),
            ladders: ladders.collect(),
            jolt: exact::export(&world.jolt, &everybody, &kinds(&joints), &ids),
            joints,
            held: world.held(),
            settling,
            over,
            fresh,
            characters: characters.collect::<Result<_, PhysicsError>>()?,
            contacts: world.contacts.list.clone(),
            touching: pairs(&mut world.contacts.touching.iter()),
            sleeping: pairs(&mut world.contacts.sleeping.iter()),
            renewed: {
                let all = world.contacts.all_renewed();
                let there = all.iter().filter_map(|[a, b]| Some([raw(*a)?, raw(*b)?]));
                let mut list: Vec<_> = there.collect();
                list.sort_unstable();
                list
            },
        })
    }

    /// Puts back the shapes of big ground and of bodies of many parts.
    fn fill_in(&mut self, ground: &dyn Fn(BodyId) -> Option<Shape>) -> Result<(), PhysicsError> {
        for body in &mut self.bodies {
            let Some(sum) = body.ground else { continue };
            body.desc.shape = ground(body.id).ok_or(PhysicsError::GroundMissing(body.id))?;
            if shape::left_out(&body.desc) != Some(sum) {
                return Err(PhysicsError::GroundChanged(body.id));
            }
        }
        Ok(())
    }

    /// Jolt cuts speeds to its limits, but rounds them to a hair above and then wouldn't take them back. The exact bits
    /// are in what it kept itself.
    fn cut_speeds(&mut self) {
        let cut = |speed: DVec3, most: f32| {
            let most = f64::from(most);
            if speed.length() < most * 1.001 { speed.clamp_length_max(most * 0.999_999) } else { speed }
        };
        for SavedBody { desc, .. } in &mut self.bodies {
            desc.motion.linear = cut(desc.motion.linear, oxijolt::limits::MAX_LINEAR_VELOCITY);
            desc.motion.angular = cut(desc.motion.angular, oxijolt::limits::MAX_ANGULAR_VELOCITY);
        }
    }

    fn build(self) -> Result<Loaded, PhysicsError> {
        let mut world = if self.merge_contacts { World::with_merged_contacts() } else { World::new() };
        let places = Places { last: self.places, free: self.free };
        let bodies: BTreeMap<Raw, &SavedBody> = self.bodies.iter().map(|body| (body.raw, body)).collect();
        let people: BTreeMap<Raw, &SavedCharacter> = self.characters.iter().map(|who| (who.raw, who)).collect();
        let ids = self.bodies.iter().map(|b| b.id.0).chain(self.characters.iter().map(|c| c.id.0));
        let ids = ids.chain(self.ladders.iter().map(|(id, ..)| id.0));
        let ids: Vec<_> = ids.chain(self.joints.iter().map(|(id, _)| id.0)).collect();
        let distinct = ids.iter().collect::<BTreeSet<_>>().len();
        if distinct != ids.len() || self.next_id > MOST_IDS || ids.iter().any(|id| *id == 0 || *id > self.next_id) {
            return Err(bad("two things have the same id, or one has an id that wasn't given out yet"));
        }
        let held = self.characters.iter().flat_map(|who| {
            [who.footing.as_ref().map(|f| f.body), who.hold.as_ref().map(|h| h.body)].into_iter().flatten()
        });
        let held: BTreeSet<Raw> = held.collect();
        let mut built = BTreeMap::new();
        let (places, there, gone) = places.rebuild(&mut world.jolt, &held, |jolt, raw| {
            if let Some(body) = bodies.get(&raw) {
                let usual = merges(&body.desc.shape, self.merge_contacts);
                let (made, shape) = World::create(jolt, body.id, &body.desc, body.merges.unwrap_or(usual))?;
                built.insert(raw, shape);
                return Ok(made);
            }
            let who = people.get(&raw).ok_or_else(|| bad("nothing is in a place that is taken"))?;
            Character::check(&who.desc, who.height)?;
            let solid = Character::create_solid(jolt, &who.desc, who.height)?;
            if who.rest.as_ref().is_some_and(|rest| !rest.braced) {
                let mut body = jolt.body_mut(solid).map_err(invalid)?;
                body.set_object_layer(layers::resting_person(), oxijolt::Activation::DontActivate).map_err(invalid)?;
                body.deactivate().map_err(invalid)?;
            }
            Ok(solid)
        })?;
        if there.len() != self.bodies.len() + self.characters.len() {
            return Err(bad("a body has no place"));
        }
        let find = |raw: Raw| there.get(&raw).copied().ok_or_else(|| bad("it names a body that isn't there"));
        let even_gone = |raw: Raw| gone.get(&raw).map_or_else(|| find(raw), |id| Ok(*id));
        let maybe = |raw: Option<Raw>| raw.map(find).transpose();
        world.next = self.next_id;
        world.places = places;
        for SavedBody { id, raw, merges: odd, desc, .. } in &self.bodies {
            let jolt = find(*raw)?;
            let usual = merges(&desc.shape, self.merge_contacts);
            let mut body = Body::new(jolt, desc, &built[raw], usual);
            body.merges = odd.unwrap_or(usual);
            world.list(*id, body);
        }
        let strong: BTreeSet<_> = self.joints.iter().filter(|(_, j)| j.strength.is_some()).map(|(id, _)| id).collect();
        let fits = |held: &Held| {
            [held.pull, held.bend].iter().all(|x| x.is_finite() && *x >= 0.0) && held.on_second.is_finite()
        };
        if !self.held.iter().all(|(id, held)| strong.contains(id) && fits(held)) {
            return Err(bad("a joint held that couldn't"));
        }
        let settling = Settling { settling: self.settling, over: self.over, fresh: self.fresh };
        world.load_joints(&self.joints, &self.held, settling).map_err(bad)?;
        // Making a joint wakes both its bodies.
        for body in self.bodies.iter().filter(|body| body.asleep) {
            world.jolt.body_mut(find(body.raw)?).map_err(invalid)?.deactivate().map_err(invalid)?;
        }
        let on_their_way = self.moving.iter().chain(&self.arrived).chain(self.targets.keys());
        for id in on_their_way {
            if world.bodies.get(id).is_none_or(|body| body.desc.kind == BodyKind::Static) {
                return Err(bad("something moves that can't"));
            }
        }
        (world.moving, world.arrived, world.targets) = (self.moving, self.arrived, self.targets);
        for (id, body, desc) in self.ladders {
            ladder::check(&desc)?;
            let body = world.bodies.get(&body).ok_or_else(|| bad("a ladder has no body"))?.jolt;
            world.ladders.insert(id, Ladder { body, desc });
        }
        for who in self.characters {
            let mut new = Character::create(&mut world.jolt, find(who.raw)?, &who.desc, who.height, who.up)?;
            new.input = who.input;
            new.velocity = who.velocity;
            new.carried = who.carried;
            new.gave_up = who.gave_up;
            new.walls = who.walls;
            new.skids = who.skids;
            new.slipping = who.slipping;
            new.wedge = maybe(who.wedge)?;
            new.last_ground = maybe(who.last_ground)?;
            new.hull = maybe(who.hull)?;
            if !who.strides.is_sound() {
                return Err(bad("someone's steps can't be counted"));
            }
            new.strides = who.strides;
            new.slope = who.slope.map(|(raw, normal)| Ok::<_, PhysicsError>((find(raw)?, normal))).transpose()?;
            if let Some(SavedFooting { body, point, normal, home }) = who.footing {
                new.footing = Some(Footing { body: even_gone(body)?, point, normal, home });
            }
            if let Some(SavedHold { ladder, body, point, reached, stuck }) = who.hold {
                new.hold = Some(Hold { ladder, body: even_gone(body)?, point, reached, stuck });
            }
            (new.still, new.stuck) = (who.still, who.stuck);
            if let Some(SavedRest { ground, position, up, free, settled, tight, braced }) = who.rest {
                let stands = new.footing.as_ref().map(|footing| footing.body);
                let there = world.bodies.get(&ground).map(|body| body.jolt);
                if there.is_none() || stands != there || (up.length() - 1.0).abs() > 1e-3 {
                    return Err(bad("someone rests on nothing"));
                }
                new.rest = Some(Rest { ground, position, up, free, settled, tight, braced, told: DVec3::ZERO });
            }
            world.characters.insert(who.id, new);
        }
        let pair = |(bodies, parts): ([Raw; 2], _)| Ok(Pair { bodies: [find(bodies[0])?, find(bodies[1])?], parts });
        world.contacts.list = self.contacts;
        world.contacts.touching = self.touching.into_iter().map(pair).collect::<Result<_, PhysicsError>>()?;
        world.contacts.sleeping = self.sleeping.into_iter().map(pair).collect::<Result<_, PhysicsError>>()?;
        let renewed = self.renewed.into_iter().map(|[a, b]| Ok([find(a)?, find(b)?]));
        world.contacts.renewed = renewed.collect::<Result<_, PhysicsError>>()?;

        let ids: Vec<_> = world.characters.values().map(|who| who.jolt).collect();
        let exact = match &self.jolt {
            Some(state) => {
                let sizes = world.bodies.values().map(|body| (body.jolt, body.size));
                let sizes: BTreeMap<_, _> = sizes.collect();
                let joints = kinds(&self.joints);
                // People's own bodies aren't in the list.
                let person = (true, 3.0);
                exact::import(&mut world.jolt, &|id| sizes.get(&id).copied().unwrap_or(person), &joints, &ids, state)?
            }
            None => false,
        };
        if !exact {
            for who in world.characters.values() {
                who.refresh(&mut world.jolt)?;
            }
        }
        Ok(Loaded { world, exact })
    }
}

/// What [`World::load`] gives.
pub struct Loaded {
    pub world: World,
    /// It goes on bit for bit like the world that was saved. Otherwise it goes on nearly the same.
    pub exact: bool,
}

impl World {
    /// Everything about this world as text. Call it between two steps: forces that were added for the
    /// next step are lost unless the save is exact.
    pub fn save(&self) -> Result<String, PhysicsError> {
        let style = ron::ser::PrettyConfig::new().depth_limit(3).new_line("\n");
        let saved = Saved::of(self)?;
        let version = if saved.joints.is_empty() { WITHOUT_JOINTS } else { VERSION };
        let body = ron::ser::to_string_pretty(&saved, style).map_err(invalid)?;
        check_numbers(&body)?;
        Ok(format!("{NAME} {version} {:016x}\n{body}", checksum(&body)))
    }

    /// Refuses a file that is damaged, cut off, of another version or makes no sense.
    ///
    /// Static meshes, height maps and [`Shape::Parts`] aren't in the file. `ground` is asked for the shape of each, by the id
    /// of its body, and must give the same one as before.
    pub fn load(text: &str, ground: &dyn Fn(BodyId) -> Option<Shape>) -> Result<Loaded, PhysicsError> {
        let (head, body) = text.split_once('\n').ok_or_else(|| bad("it isn't a save"))?;
        let words = head.strip_prefix(NAME).ok_or_else(|| bad("it isn't a save"))?;
        let (version, sum) = words.trim().split_once(' ').ok_or_else(|| bad("its first line is damaged"))?;
        if ![VERSION, WITHOUT_JOINTS].iter().any(|known| version == known.to_string()) {
            return Err(bad(format!("it has version {version}, and this is version {VERSION}")));
        }
        if body.len() > LONGEST || sum != format!("{:016x}", checksum(body)) {
            return Err(bad("it is damaged or cut off"));
        }
        check_numbers(body)?;
        let mut saved: Saved = ron::from_str(body).map_err(bad)?;
        // Numbers too big for the file format turn into infinity.
        check_numbers(&ron::to_string(&saved).map_err(bad)?)?;
        saved.fill_in(ground)?;
        saved.cut_speeds();
        saved.build()
    }
}
