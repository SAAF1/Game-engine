//! A body of very many parts, of which some go while one plays. Jolt's shape of each part is made once and kept, so a cut
//! only puts them together again, and only in the groups it touches.

use crate::units::*;
use crate::*;
use std::sync::{Arc, OnceLock};

/// From so many groups on, a body keeps an [`Editor`].
const WORTH_KEEPING: usize = 8;
/// How many parts Jolt gets in one group.
const GROUP: usize = 64;
/// As many as Jolt takes in one shape, groups included.
const MOST: usize = 1 << 19;
/// What Jolt gives a shape that says nothing of its weight, kg/m3.
const DENSITY: f64 = 1000.0;

/// Numbered parts, of which some may be gone. A part's number is its place in the full list, for good. Copies share the
/// full list, so they take next to no room, and a part that came off something uses the same kept shape as before.
///
/// As text it says only which parts are there, and a checksum. [`Parts::known_as`] turns that into real ones again.
#[derive(Clone, Serialize, Deserialize)]
#[serde(into = "Written", try_from = "Written")]
pub struct Parts {
    kept: Arc<Kept>,
    /// [`GROUP`] parts each, in order. Those nobody has touched are shared by all copies.
    groups: Vec<Arc<Group>>,
    /// Groups in which any part is there. Every contact asks for them.
    whole: Arc<[u32]>,
    len: usize,
}

/// The full list.
struct Kept {
    /// Empty if it was only read from text.
    all: Vec<(Pose, Shape)>,
    built: Vec<Built>,
    /// A checksum of `all`.
    sum: u64,
}

struct Built {
    shape: oxijolt::Shape,
    position: oxijolt::Vec3,
    rotation: oxijolt::Quat,
    bounds: (DVec3, DVec3),
    reach: f64,
    volume: f64,
    center: DVec3,
}

struct Group {
    /// One bit for each part that is there, the first one lowest.
    there: u64,
    /// The corners of a box around them, and how far they reach from the origin.
    bounds: Option<(DVec3, DVec3)>,
    reach: f64,
    shape: OnceLock<Result<oxijolt::Shape, String>>,
}

/// See [`Parts`].
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename = "Parts", deny_unknown_fields)]
struct Written {
    of: u64,
    /// From which number to which, both of them too.
    there: Vec<(u32, u32)>,
}

impl From<Parts> for Written {
    fn from(parts: Parts) -> Self {
        Self { of: parts.kept.sum, there: parts.runs() }
    }
}

impl TryFrom<Written> for Parts {
    type Error = String;

    fn try_from(Written { of, there }: Written) -> Result<Self, String> {
        let fine = there.iter().all(|(from, to)| from <= to) && there.windows(2).all(|pair| pair[0].1 < pair[1].0);
        let most = there.last().map_or(0, |(_, to)| *to as usize + 1);
        if !fine || most > MOST {
            return Err("the numbers of its parts aren't in order, or too high".into());
        }
        let kept = Arc::new(Kept { all: Vec::new(), built: Vec::new(), sum: of });
        let mut masks = vec![0; most.div_ceil(GROUP)];
        there.iter().flat_map(|(from, to)| *from..=*to).for_each(|part| masks[group(part)] |= bit(part));
        Ok(Self::of(kept, masks.into_iter().map(|there| Arc::new(Group::known_by(there, &[]))).collect()))
    }
}

impl std::fmt::Debug for Parts {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Parts").field("of", &self.kept.sum).field("there", &self.runs()).finish()
    }
}

/// The same parts of the same list.
impl PartialEq for Parts {
    fn eq(&self, other: &Self) -> bool {
        self.is_of(other)
            && (0..self.groups.len().max(other.groups.len())).all(|group| self.mask(group) == other.mask(group))
    }
}

fn group(part: u32) -> usize {
    part as usize / GROUP
}

fn bit(part: u32) -> u64 {
    1 << (part as usize % GROUP)
}

/// The places of the bits that are set.
fn bits(mut mask: u64) -> impl Iterator<Item = usize> {
    std::iter::from_fn(move || {
        let next = (mask != 0).then(|| mask.trailing_zeros() as usize);
        mask &= mask.wrapping_sub(1);
        next
    })
}

/// How many bits of a place Jolt needs to say which of so many children it means.
fn width(count: u32) -> u32 {
    u32::BITS - count.saturating_sub(1).leading_zeros()
}

/// Which child of a shape with so many of them a place in it is in, and the place in that child.
pub(crate) fn child(raw: u32, count: u32) -> (u32, u32) {
    let width = width(count);
    (raw & ((1 << width) - 1), raw >> width)
}

fn together<'a>(parts: impl Iterator<Item = &'a Built>) -> Result<oxijolt::Shape, String> {
    let children = parts.map(|Built { shape, position, rotation, .. }| oxijolt::CompoundChild {
        shape,
        position: *position,
        rotation: *rotation,
        user_data: 0,
    });
    oxijolt::Shape::new_compound(&children.collect::<Vec<_>>()).map_err(|problem| problem.to_string())
}

impl Group {
    /// `built` are those of the full group.
    fn known_by(there: u64, built: &[Built]) -> Self {
        let mut all = Self { there, bounds: None, reach: 0.0, shape: OnceLock::new() };
        for part in bits(there).filter_map(|place| built.get(place)) {
            let (low, high) = all.bounds.unwrap_or(part.bounds);
            all.bounds = Some((low.min(part.bounds.0), high.max(part.bounds.1)));
            all.reach = all.reach.max(part.reach);
        }
        all
    }

    fn shape(&self, built: &[Built]) -> Result<&oxijolt::Shape, PhysicsError> {
        let make = || together(bits(self.there).map(|place| &built[place]));
        self.shape.get_or_init(make).as_ref().map_err(invalid)
    }
}

impl Parts {
    /// All of them are there. Each is solid, so no mesh and no ground.
    pub fn new(all: Vec<(Pose, Shape)>) -> Result<Self, PhysicsError> {
        if all.len() > MOST {
            return Err(invalid(format!("{} parts are too many, {MOST} fit", all.len())));
        }
        let built = all.iter().enumerate().map(|(number, (pose, part))| {
            let wrong = |problem: PhysicsError| invalid(format!("part {number}: {problem}"));
            if matches!(part, Shape::Parts(_)) {
                return Err(wrong(invalid("it can't be made of parts itself")));
            }
            let shape = shape::convert(part, BodyKind::Dynamic).map_err(wrong)?;
            let volume = f64::from(shape.mass_properties().mass) / DENSITY;
            Ok(Built {
                position: vec_in(pose.position),
                rotation: rotation_in(pose.rotation).map_err(wrong)?,
                bounds: shape::placed(pose, shape::bounds(part)),
                reach: pose.position.length() + shape::size(part).1,
                volume,
                center: pose.point_to_world(vec_out(shape.center_of_mass())),
                shape,
            })
        });
        let built = built.collect::<Result<Vec<_>, PhysicsError>>()?;
        let sum = shape::checksum(&all);
        let full = |built: &[Built]| Arc::new(Group::known_by(u64::MAX >> (GROUP - built.len()), built));
        let groups = built.chunks(GROUP).map(full).collect();
        Ok(Self::of(Arc::new(Kept { all, built, sum }), groups))
    }

    fn of(kept: Arc<Kept>, groups: Vec<Arc<Group>>) -> Self {
        let whole = groups.iter().enumerate().filter(|(_, group)| group.there != 0).map(|(i, _)| i as u32).collect();
        let len = groups.iter().map(|group| group.there.count_ones() as usize).sum();
        Self { kept, groups, whole, len }
    }

    /// Without these. A number that isn't there is nothing new.
    pub fn without(&self, gone: &[u32]) -> Self {
        self.masked(&self.masks_of(gone), |there, gone| there & !gone)
    }

    /// Those of these that are there.
    pub fn only(&self, these: &[u32]) -> Self {
        self.masked(&self.masks_of(these), |there, these| there & these)
    }

    fn masks_of(&self, parts: &[u32]) -> Vec<u64> {
        let mut masks = vec![0; self.groups.len()];
        for part in parts {
            if let Some(mask) = masks.get_mut(group(*part)) {
                *mask |= bit(*part);
            }
        }
        masks
    }

    fn masked(&self, masks: &[u64], put: impl Fn(u64, u64) -> u64) -> Self {
        let groups = self.groups.iter().zip(masks).enumerate().map(|(i, (group, mask))| {
            let there = put(group.there, *mask);
            if there == group.there { group.clone() } else { Arc::new(Group::known_by(there, self.built(i))) }
        });
        Self::of(self.kept.clone(), groups.collect())
    }

    /// The kept shapes of a full group.
    fn built(&self, group: usize) -> &[Built] {
        let built = &self.kept.built;
        &built[(group * GROUP).min(built.len())..((group + 1) * GROUP).min(built.len())]
    }

    fn mask(&self, group: usize) -> u64 {
        self.groups.get(group).map_or(0, |group| group.there)
    }

    pub fn has(&self, part: u32) -> bool {
        self.mask(group(part)) & bit(part) != 0
    }

    /// How many are there.
    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Those that are there, in order.
    pub fn numbers(&self) -> impl Iterator<Item = u32> {
        self.groups.iter().enumerate().flat_map(|(i, group)| bits(group.there).map(move |at| (i * GROUP + at) as u32))
    }

    /// Those that are there, from which number to which.
    fn runs(&self) -> Vec<(u32, u32)> {
        let mut runs: Vec<(u32, u32)> = Vec::new();
        for part in self.numbers() {
            match runs.last_mut() {
                Some((_, last)) if *last + 1 == part => *last = part,
                _ => runs.push((part, part)),
            }
        }
        runs
    }

    /// The full list, also those that are gone.
    pub fn all(&self) -> &[(Pose, Shape)] {
        &self.kept.all
    }

    /// Those that are there, each with its place.
    pub fn there(&self) -> impl Iterator<Item = &(Pose, Shape)> {
        self.numbers().filter_map(|part| self.kept.all.get(part as usize))
    }

    /// m3, also of one that is gone.
    ///
    /// # Panics
    /// If the full list has no such part, and so for the next two.
    pub fn volume(&self, part: u32) -> f64 {
        self.kept.built[part as usize].volume
    }

    /// The middle of its weight.
    pub fn center(&self, part: u32) -> DVec3 {
        self.kept.built[part as usize].center
    }

    /// The low and high corner of the box around it.
    pub fn bounds_of(&self, part: u32) -> (DVec3, DVec3) {
        self.kept.built[part as usize].bounds
    }

    /// The low and high corner of a box around all that are there. `None` if none is.
    pub fn bounds(&self) -> Option<(DVec3, DVec3)> {
        let each = self.groups.iter().filter_map(|group| group.bounds);
        each.reduce(|a, b| (a.0.min(b.0), a.1.max(b.1)))
    }

    /// Whether both are some of the same full list.
    pub fn is_of(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.kept, &other.kept) || self.kept.sum == other.kept.sum
    }

    /// Of a full list, those that this text named. Refuses another list than the one it was written from.
    pub fn known_as(&self, full: &Self) -> Result<Self, String> {
        let fits = (0..self.groups.len()).all(|group| self.mask(group) & !full.mask(group) == 0);
        if !self.is_of(full) || !fits {
            return Err("its parts are of another list".into());
        }
        Ok(full.only(&self.numbers().collect::<Vec<_>>()))
    }

    /// How far they reach from the origin, metres.
    pub(crate) fn reach(&self) -> f64 {
        self.groups.iter().map(|group| group.reach).fold(0.0, f64::max)
    }

    /// Changes with each part, and with which are there.
    pub(crate) fn sum(&self) -> u64 {
        let mut sum = shape::Sum::default();
        sum.add(self.kept.sum as u32);
        sum.add((self.kept.sum >> 32) as u32);
        for (i, group) in self.whole_groups() {
            [i as u32, group.there as u32, (group.there >> 32) as u32].into_iter().for_each(|word| sum.add(word));
        }
        sum.0
    }

    /// So few that they need no groups.
    fn is_small(&self) -> bool {
        self.len <= GROUP
    }

    /// Groups in which any is there, with their numbers.
    fn whole_groups(&self) -> impl Iterator<Item = (usize, &Group)> {
        self.whole.iter().map(|i| (*i as usize, &*self.groups[*i as usize]))
    }

    /// How it is put together follows from what is there and never from how it came to be, so a loaded world has the same.
    pub(crate) fn build(&self) -> Result<oxijolt::Shape, PhysicsError> {
        if self.is_empty() {
            return Err(invalid("none of its parts is there"));
        }
        if self.kept.all.is_empty() {
            return Err(invalid("nobody has said yet what its parts are"));
        }
        if self.is_small() {
            return together(self.numbers().map(|part| &self.kept.built[part as usize])).map_err(invalid);
        }
        let groups = self.whole_groups().map(|(i, group)| group.shape(self.built(i)));
        let groups = groups.collect::<Result<Vec<_>, PhysicsError>>()?;
        oxijolt::Shape::new_compound(&groups.into_iter().map(in_place).collect::<Vec<_>>()).map_err(invalid)
    }

    /// Which part a place in the shape from [`Self::build`] is in.
    pub(crate) fn part(&self, raw: u32) -> u32 {
        if self.is_small() {
            return self.numbers().nth(child(raw, self.len() as u32).0 as usize).unwrap_or(0);
        }
        let (which, rest) = child(raw, self.whole.len() as u32);
        let Some(i) = self.whole.get(which as usize) else { return 0 };
        let there = self.mask(*i as usize);
        let (place, _) = child(rest, there.count_ones());
        let place = if there == u64::MAX { Some(place as usize) } else { bits(there).nth(place as usize) };
        i * GROUP as u32 + place.unwrap_or(0) as u32
    }

    /// Boxes around what only one of two has. Where a lot of a group differs, one box around all of that.
    pub(crate) fn changed(&self, other: &Self) -> Vec<(DVec3, DVec3)> {
        let mut boxes = Vec::new();
        for i in 0..self.groups.len().max(other.groups.len()) {
            let differ = Group::known_by(self.mask(i) ^ other.mask(i), self.built(i));
            if differ.there.count_ones() > 4 {
                boxes.extend(differ.bounds);
            } else {
                boxes.extend(bits(differ.there).map(|place| self.built(i)[place].bounds));
            }
        }
        boxes
    }
}

fn in_place(shape: &oxijolt::Shape) -> oxijolt::CompoundChild<'_> {
    let (position, rotation) = (oxijolt::Vec3::ZERO, oxijolt::Quat::IDENTITY);
    oxijolt::CompoundChild { shape, position, rotation, user_data: 0 }
}

/// The groups of a big body, kept to put them together again quickly: [`Parts::build`] looks at every single part each time.
/// It gives the very same shape.
pub(crate) struct Editor {
    groups: oxijolt::MutableCompound,
    /// What is in them.
    now: Parts,
}

impl Editor {
    /// `None` for what isn't big.
    pub fn of(shape: &Shape) -> Option<Self> {
        let Shape::Parts(now) = shape else { return None };
        let groups = now.whole_groups().map(|(i, group)| group.shape(now.built(i)).map(in_place));
        let groups = groups.collect::<Result<Vec<_>, _>>().ok().filter(|groups| groups.len() >= WORTH_KEEPING)?;
        Some(Self { groups: oxijolt::MutableCompound::from_children(&groups).ok()?, now: now.clone() })
    }

    /// The shape of these parts. `None` if it can't be had from here. Then this is of no more use either.
    pub fn build(&mut self, parts: &Parts) -> Option<oxijolt::Shape> {
        if !parts.is_of(&self.now) || parts.is_small() {
            return None;
        }
        let mut place = 0;
        for i in 0..self.now.groups.len().max(parts.groups.len()) {
            match (self.now.mask(i), parts.mask(i)) {
                (0, 0) => continue,
                // It would have to go in between.
                (0, _) => return None,
                (_, 0) => {
                    self.groups.remove_shape(place).ok()?;
                    continue;
                }
                (before, now) if before == now => {}
                _ => {
                    let oxijolt::CompoundChild { shape, position, rotation, .. } =
                        in_place(parts.groups[i].shape(parts.built(i)).ok()?);
                    self.groups.modify_shape(place, position, rotation, Some(shape)).ok()?;
                }
            }
            place += 1;
        }
        self.now = parts.clone();
        self.groups.to_shape().ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_leads_to_its_part() {
        assert_eq!([1, 2, 3, 4, 5, 64, 65].map(width), [0, 1, 2, 2, 3, 6, 7]);
        let all = (0..200).map(|i| (Pose { position: DVec3::X * f64::from(i), ..Pose::IDENTITY }, half()));
        let parts = Parts::new(all.collect()).unwrap();
        // Of the second group none is left, of the third one only.
        let gone: Vec<u32> = (64..128).chain(129..192).chain([3, 199]).collect();
        let parts = parts.without(&gone);
        assert_eq!(parts.len(), 63 + 1 + 7);
        // Three groups need two bits, 63 places six, one place none, and seven places three.
        assert_eq!([0, 3 << 2, 62 << 2, 1, 2, 2 | 6 << 2].map(|raw| parts.part(raw)), [0, 4, 63, 128, 192, 198]);
        // 64 and fewer are in one list.
        let few = parts.without(&[1, 2, 128, 4, 5, 6, 7]);
        assert_eq!([0, 1, 56, 57, 63].map(|raw| few.part(raw)), [0, 8, 63, 192, 198]);
    }

    /// Or a loaded world would go on with another shape than the one that was cut.
    #[test]
    fn a_body_cut_many_times_is_put_together_like_a_new_one() {
        let place = |i: u32| DVec3::new(f64::from(i % 30), f64::from(i / 30 % 7), f64::from(i / 210));
        let all = (0..1300).map(|i| (Pose { position: place(i), ..Pose::IDENTITY }, half()));
        let whole = Parts::new(all.collect()).unwrap();
        let mut editor = Editor::of(&Shape::Parts(whole.clone())).unwrap();
        let mut parts = whole.clone();
        for gone in [vec![70], (128..192).collect(), vec![71, 1299, 400], (0..64).collect(), (1280..1300).collect()] {
            parts = parts.without(&gone);
            let [kept, new] = [editor.build(&parts).unwrap(), parts.build().unwrap()];
            assert_eq!(kept.center_of_mass(), new.center_of_mass());
            assert_eq!(kept.local_bounds(), new.local_bounds());
            let [kept, new] = [kept, new].map(|shape| shape.mass_properties());
            assert_eq!((kept.mass, kept.inertia), (new.mass, new.inertia));
        }
        // What was gone comes back only the long way.
        assert!(editor.build(&whole).is_none());
    }

    fn half() -> Shape {
        Shape::Box { half: Vec3::splat(0.4) }
    }
}
