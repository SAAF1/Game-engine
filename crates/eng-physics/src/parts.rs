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
/// Parts that are cut from others while one plays come after the full list, see [`Parts::with`].
///
/// As text it says only which parts are there, and a checksum. [`Parts::known_as`] turns that into real ones again.
#[derive(Clone, Serialize, Deserialize)]
#[serde(into = "Written", try_from = "Written")]
pub struct Parts {
    kept: Arc<Kept>,
    /// Their numbers begin with a group of their own.
    cut: Arc<Cut>,
    /// Of those of `cut` that are there, a checksum. 0 if none is.
    cut_sum: u64,
    /// [`GROUP`] parts each, in order. Those nobody has touched are shared by all copies.
    groups: Vec<Arc<Group>>,
    /// Groups in which any part is there. Every contact asks for them.
    whole: Arc<[u32]>,
    len: usize,
}

/// Some parts that [`Parts::by_place`] gives together.
#[derive(Clone, Copy, Debug)]
pub struct Near {
    /// The corners of a box around them.
    pub low: DVec3,
    pub high: DVec3,
    /// From corner to corner of the box around the biggest of them, m.
    pub biggest: f64,
}

/// The full list.
struct Kept {
    /// Empty if it was only read from text.
    all: Vec<(Pose, Shape)>,
    built: Vec<Arc<Built>>,
    /// A checksum of `all`.
    sum: u64,
}

/// What came later. Longer and longer lists of the same thing begin alike, so a number means the same in each.
#[derive(Default)]
struct Cut {
    all: Vec<(Pose, Shape)>,
    built: Vec<Arc<Built>>,
    /// A checksum of each.
    sums: Vec<u64>,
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
    /// From corner to corner of the box around the biggest of them.
    biggest: f64,
    /// Of all of them together, and that times the middle of their weight.
    volume: f64,
    lever: DVec3,
    shape: OnceLock<Result<oxijolt::Shape, String>>,
}

/// See [`Parts`].
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename = "Parts", deny_unknown_fields)]
struct Written {
    of: u64,
    /// From which number to which, both of them too.
    there: Vec<(u32, u32)>,
    #[serde(default, skip_serializing_if = "is_none")]
    cut: u64,
}

fn is_none(sum: &u64) -> bool {
    *sum == 0
}

impl From<Parts> for Written {
    fn from(parts: Parts) -> Self {
        Self { of: parts.kept.sum, there: parts.runs(), cut: parts.cut_sum }
    }
}

impl TryFrom<Written> for Parts {
    type Error = String;

    fn try_from(Written { of, there, cut }: Written) -> Result<Self, String> {
        let fine = there.iter().all(|(from, to)| from <= to) && there.windows(2).all(|pair| pair[0].1 < pair[1].0);
        let most = there.last().map_or(0, |(_, to)| *to as usize + 1);
        if !fine || most > MOST {
            return Err("the numbers of its parts aren't in order, or too high".into());
        }
        let kept = Arc::new(Kept { all: Vec::new(), built: Vec::new(), sum: of });
        let mut masks = vec![0; most.div_ceil(GROUP)];
        there.iter().flat_map(|(from, to)| *from..=*to).for_each(|part| masks[group(part)] |= bit(part));
        let groups = masks.into_iter().map(|there| Arc::new(Group::known_by(there, &[]))).collect();
        Ok(Self { cut_sum: cut, ..Self::of(kept, Arc::default(), groups) })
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
            && self.cut_sum == other.cut_sum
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

/// A mask of the first so many places.
fn first(count: usize) -> u64 {
    if count == 0 { 0 } else { u64::MAX >> (GROUP - count) }
}

/// Jolt's shapes of them. The first has this number.
fn build_all(all: &[(Pose, Shape)], number: usize) -> Result<Vec<Arc<Built>>, PhysicsError> {
    let built = all.iter().enumerate().map(|(i, (pose, part))| {
        let wrong = |problem: PhysicsError| invalid(format!("part {}: {problem}", number + i));
        if matches!(part, Shape::Parts(_)) {
            return Err(wrong(invalid("it can't be made of parts itself")));
        }
        let shape = shape::convert(part, BodyKind::Dynamic).map_err(wrong)?;
        let volume = f64::from(shape.mass_properties().mass) / DENSITY;
        Ok(Arc::new(Built {
            position: vec_in(pose.position),
            rotation: rotation_in(pose.rotation).map_err(wrong)?,
            bounds: shape::placed(pose, shape::bounds(part)),
            reach: pose.position.length() + shape::size(part).1,
            volume,
            center: pose.point_to_world(vec_out(shape.center_of_mass())),
            shape,
        }))
    });
    built.collect()
}

fn together<'a>(parts: impl Iterator<Item = &'a Arc<Built>>) -> Result<oxijolt::Shape, String> {
    let children = parts.map(|part| oxijolt::CompoundChild {
        shape: &part.shape,
        position: part.position,
        rotation: part.rotation,
        user_data: 0,
    });
    oxijolt::Shape::new_compound(&children.collect::<Vec<_>>()).map_err(|problem| problem.to_string())
}

/// Nearly the smallest of the three moments when that is far smaller than the others, and never more than it.
pub(crate) fn least_moment(inertia: DMat3) -> f64 {
    let (x, y, z) = (inertia.x_axis, inertia.y_axis, inertia.z_axis);
    let by_twos = (x.x * y.y - x.y * x.y) + (x.x * z.z - x.z * x.z) + (y.y * z.z - y.z * y.z);
    if by_twos > 0.0 { (inertia.determinant() / by_twos).max(0.0) } else { 0.0 }
}

impl Group {
    /// `built` are those of the full group.
    fn known_by(there: u64, built: &[Arc<Built>]) -> Self {
        let (bounds, lever, shape) = (None, DVec3::ZERO, OnceLock::new());
        let mut all = Self { there, bounds, reach: 0.0, biggest: 0.0, volume: 0.0, lever, shape };
        for part in bits(there).filter_map(|place| built.get(place)) {
            let (low, high) = all.bounds.unwrap_or(part.bounds);
            all.bounds = Some((low.min(part.bounds.0), high.max(part.bounds.1)));
            all.reach = all.reach.max(part.reach);
            all.biggest = all.biggest.max(part.bounds.0.distance(part.bounds.1));
            all.volume += part.volume;
            all.lever += part.volume * part.center;
        }
        all
    }

    fn shape(&self, built: &[Arc<Built>]) -> Result<&oxijolt::Shape, PhysicsError> {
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
        let built = build_all(&all, 0)?;
        let sum = shape::checksum(&all);
        let full = |built: &[Arc<Built>]| Arc::new(Group::known_by(first(built.len()), built));
        let groups = built.chunks(GROUP).map(full).collect();
        Ok(Self::of(Arc::new(Kept { all, built, sum }), Arc::default(), groups))
    }

    /// With more parts, which all are there. Returns the number of the first. What is made from that and from this can still
    /// be compared: the numbers so far mean what they did.
    pub fn with(&self, more: Vec<(Pose, Shape)>) -> Result<(Self, u32), PhysicsError> {
        let (begins, old) = (self.begins(), self.cut.all.len());
        let number = begins * GROUP + old;
        if number + more.len() > MOST {
            return Err(invalid(format!("{} parts are too many, {MOST} fit", number + more.len())));
        }
        let built = [&self.cut.built[..], &build_all(&more, number)?].concat();
        let sums = self.cut.sums.iter().copied();
        let sums = sums.chain(more.iter().map(|part| shape::checksum(std::slice::from_ref(part)))).collect();
        let all = [&self.cut.all[..], &more].concat();
        let mut groups = self.groups.clone();
        for (i, built) in built.chunks(GROUP).enumerate().skip(old / GROUP) {
            let before = if i == old / GROUP { first(old % GROUP) } else { 0 };
            let there = self.mask(begins + i) | (first(built.len()) & !before);
            groups.resize_with(groups.len().max(begins + i + 1), || Arc::new(Group::known_by(0, &[])));
            groups[begins + i] = Arc::new(Group::known_by(there, built));
        }
        Ok((Self::of(self.kept.clone(), Arc::new(Cut { all, built, sums }), groups), number as u32))
    }

    /// The first group of what was cut.
    fn begins(&self) -> usize {
        self.kept.all.len().div_ceil(GROUP)
    }

    fn of(kept: Arc<Kept>, cut: Arc<Cut>, groups: Vec<Arc<Group>>) -> Self {
        let whole = groups.iter().enumerate().filter(|(_, group)| group.there != 0).map(|(i, _)| i as u32).collect();
        let len = groups.iter().map(|group| group.there.count_ones() as usize).sum();
        let mut all = Self { kept, cut, cut_sum: 0, groups, whole, len };
        let begins = all.begins();
        if !all.cut.all.is_empty() && all.groups.len() > begins {
            let mut sum = shape::Sum::default();
            for (i, group) in all.groups[begins..].iter().enumerate() {
                for number in bits(group.there).map(|place| i * GROUP + place) {
                    let part = all.cut.sums[number];
                    [number as u32, part as u32, (part >> 32) as u32].into_iter().for_each(|word| sum.add(word));
                    all.cut_sum = sum.0.max(1);
                }
            }
        }
        all
    }

    /// Without these. A number that isn't there is nothing new.
    pub fn without(&self, gone: &[u32]) -> Self {
        self.masked(&self.masks_of(gone), |there, gone| there & !gone)
    }

    /// Those of these that are there.
    pub fn only(&self, these: &[u32]) -> Self {
        self.masked(&self.masks_of(these), |there, these| there & these)
    }

    /// This without `gone`, and with `more` of a full list that has both. Groups in which nothing changes keep their shape.
    pub fn swapped(&self, full: &Self, gone: &[u32], more: &[u32]) -> Self {
        let (gone, more) = (full.masks_of(gone), full.masks_of(more));
        let groups = full.groups.iter().enumerate().map(|(i, all)| {
            let before = self.mask(i);
            let there = (before & !gone[i] | more[i]) & all.there;
            match self.groups.get(i) {
                Some(group) if there == before => group.clone(),
                _ if there == all.there => all.clone(),
                _ => Arc::new(Group::known_by(there, full.built(i))),
            }
        });
        Self::of(full.kept.clone(), full.cut.clone(), groups.collect())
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
        Self::of(self.kept.clone(), self.cut.clone(), groups.collect())
    }

    /// The kept shapes of a full group.
    fn built(&self, group: usize) -> &[Arc<Built>] {
        let begins = self.begins();
        let (built, group) = if group < begins { (&self.kept.built, group) } else { (&self.cut.built, group - begins) };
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

    /// The same, some at a time. Whoever looks for something in a place can pass over most.
    pub fn by_place(&self) -> impl Iterator<Item = (Near, impl Iterator<Item = u32>)> {
        self.whole_groups().filter_map(|(i, group)| {
            let (low, high) = group.bounds?;
            let numbers = bits(group.there).map(move |at| (i * GROUP + at) as u32);
            Some((Near { low, high, biggest: group.biggest }, numbers))
        })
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

    /// The full list as it was made, also those that are gone. Without what was cut since.
    pub fn all(&self) -> &[(Pose, Shape)] {
        &self.kept.all
    }

    /// Those that are there, each with its place.
    pub fn there(&self) -> impl Iterator<Item = &(Pose, Shape)> {
        self.numbers().filter_map(|part| self.solid(part))
    }

    /// Of all there ever were, also of what was cut.
    pub fn solid(&self, part: u32) -> Option<&(Pose, Shape)> {
        match (part as usize).checked_sub(self.begins() * GROUP) {
            Some(cut) => self.cut.all.get(cut),
            None => self.kept.all.get(part as usize),
        }
    }

    /// Whether it knows its shapes. What was read from text doesn't until [`Self::known_as`].
    pub fn is_known(&self) -> bool {
        !self.kept.all.is_empty()
    }

    fn one(&self, part: u32) -> &Arc<Built> {
        &self.built(group(part))[part as usize % GROUP]
    }

    /// m3, also of one that is gone.
    ///
    /// # Panics
    /// If the full list has no such part, and so for the next two.
    pub fn volume(&self, part: u32) -> f64 {
        self.one(part).volume
    }

    /// The middle of its weight.
    pub fn center(&self, part: u32) -> DVec3 {
        self.one(part).center
    }

    /// The low and high corner of the box around it.
    pub fn bounds_of(&self, part: u32) -> (DVec3, DVec3) {
        self.one(part).bounds
    }

    /// The low and high corner of a box around all that are there. `None` if none is.
    pub fn bounds(&self) -> Option<(DVec3, DVec3)> {
        let each = self.groups.iter().filter_map(|group| group.bounds);
        each.reduce(|a, b| (a.0.min(b.0), a.1.max(b.1)))
    }

    /// Whether it surely doesn't turn about any line through its middle more easily than this share of the hardest. To ask
    /// Jolt takes a look at every part. This counts each group as a point, which makes it only easier to turn.
    pub(crate) fn is_stout(&self, share: f64) -> bool {
        let Some((low, high)) = self.bounds() else { return false };
        let groups = self.groups.iter().filter(|group| group.volume > 0.0);
        let (volume, lever) = groups
            .clone()
            .fold((0.0, DVec3::ZERO), |(volume, lever), group| (volume + group.volume, lever + group.lever));
        let middle = lever / volume;
        let inertia = groups.fold(DMat3::ZERO, |sum, group| {
            let arm = group.lever / group.volume - middle;
            let across = DMat3::from_cols(arm * arm.x, arm * arm.y, arm * arm.z);
            sum + (DMat3::from_diagonal(DVec3::splat(arm.length_squared())) - across) * group.volume
        });
        let farthest = (middle - low).abs().max((high - middle).abs()).length_squared();
        least_moment(inertia) >= share * 3f64.sqrt() * volume * farthest
    }

    /// Whether both are some of the same full list, whatever was cut from it since.
    pub fn is_of(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.kept, &other.kept) || self.kept.sum == other.kept.sum
    }

    /// Of a full list, those that this text named. Refuses another list than the one it was written from.
    pub fn known_as(&self, full: &Self) -> Result<Self, String> {
        let fits = (0..self.groups.len()).all(|group| self.mask(group) & !full.mask(group) == 0);
        if !self.is_of(full) || !fits {
            return Err("its parts are of another list".into());
        }
        let real = full.only(&self.numbers().collect::<Vec<_>>());
        if real.cut_sum != self.cut_sum {
            return Err("its parts were cut another way".into());
        }
        Ok(real)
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
        if self.cut_sum != 0 {
            sum.add(self.cut_sum as u32);
            sum.add((self.cut_sum >> 32) as u32);
        }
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
            return together(self.numbers().map(|part| self.one(part))).map_err(invalid);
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
            let built = if self.built(i).len() < other.built(i).len() { other.built(i) } else { self.built(i) };
            let differ = Group::known_by(self.mask(i) ^ other.mask(i), built);
            if differ.there.count_ones() > 4 {
                boxes.extend(differ.bounds);
            } else {
                boxes.extend(bits(differ.there).map(|place| built[place].bounds));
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
                (0, _) => {
                    // It would have to go in between.
                    if self.now.whole.last().is_some_and(|last| *last as usize > i) {
                        return None;
                    }
                    self.groups.add_shape(&in_place(parts.groups[i].shape(parts.built(i)).ok()?)).ok()?;
                }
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

    /// The quick answer may only say yes when Jolt's own, which looks at every part, does too.
    #[test]
    fn what_is_called_stout_is_so() {
        let of = |step: DVec3, wide: u32| {
            let place = |i: u32| step * f64::from(i / wide) + DVec3::new(0.0, -1.0, 1.0) * f64::from(i % wide);
            let all = (0..1300).map(|i| (Pose { position: place(i), ..Pose::IDENTITY }, half()));
            let parts = Parts::new(all.collect()).unwrap();
            let rows = parts.build().unwrap().mass_properties().inertia;
            let inertia = DMat3::from_cols_array_2d(&rows.map(|row| row.map(f64::from)));
            let size = inertia.to_cols_array().iter().map(|value| value * value).sum::<f64>().sqrt();
            (parts, least_moment(inertia) / size)
        };
        let mut said = [0, 0];
        for wide in [1, 2, 5, 20, 100] {
            let (parts, real) = of(DVec3::new(1.0, 1.0, 1.0), wide);
            for share in [1e-5, 1e-4, 1e-3, 1e-2, 0.1] {
                let is_stout = parts.is_stout(share);
                assert!(!is_stout || real >= share, "{wide} wide: {real}, and called more than {share}");
                said[usize::from(is_stout)] += 1;
            }
        }
        assert!(said.iter().all(|times| *times > 3), "{said:?}");
        assert!(of(DVec3::new(1.0, 1.0, 1.0), 100).0.is_stout(6e-4), "a broad sheet");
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
        // Parts cut from others come at the end, in one group and then in a second.
        for i in 0..70 {
            let at = Pose { position: DVec3::Y * f64::from(i), ..Pose::IDENTITY };
            let (more, number) = parts.with(vec![(at, half())]).unwrap();
            assert_eq!(number, 1344 + i);
            parts = more.without(&[200 + i, number - 1]);
            let [kept, new] = [editor.build(&parts).unwrap(), parts.build().unwrap()];
            assert_eq!(kept.center_of_mass(), new.center_of_mass());
            assert_eq!(kept.local_bounds(), new.local_bounds());
            assert_eq!(kept.mass_properties().inertia, new.mass_properties().inertia);
        }
        assert!(parts.has(1413) && !parts.has(1412));
        // What was gone comes back only the long way.
        assert!(editor.build(&whole).is_none());
    }

    #[test]
    fn what_was_cut_is_known_again_only_from_the_same_cut() {
        let at = |x: f64| (Pose { position: DVec3::X * x, ..Pose::IDENTITY }, half());
        let whole = Parts::new((0..3).map(|i| at(f64::from(i))).collect()).unwrap();
        let (cut, number) = whole.with(vec![at(5.0), at(6.0)]).unwrap();
        assert_eq!((number, cut.len(), cut.there().count(), cut.all().len()), (64, 5, 5, 3));
        let some = cut.only(&[1, 65]);
        assert_eq!(some.there().map(|(pose, _)| pose.position.x).collect::<Vec<_>>(), [1.0, 6.0]);
        // A longer list knows the same ones.
        let (longer, _) = cut.with(vec![at(7.0)]).unwrap();
        assert_eq!(some, longer.only(&[1, 65]));
        assert_eq!(some.changed(&longer.only(&[1, 65, 66])).len(), 1);
        let read = Parts::try_from(Written::from(some.clone())).unwrap();
        assert_eq!(read.known_as(&longer), Ok(some.clone()));
        let (other, _) = whole.with(vec![at(5.0), at(6.5)]).unwrap();
        assert!(read.known_as(&other).is_err() && read.known_as(&whole).is_err());
        assert!(some != other.only(&[1, 65]) && some.sum() != other.only(&[1, 65]).sum());
        assert_eq!(Written::from(cut.only(&[0])).cut, 0);
    }

    fn half() -> Shape {
        Shape::Box { half: Vec3::splat(0.4) }
    }
}
