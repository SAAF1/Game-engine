//! What exists. The register says that a thing is there, under a [`Name`] that is never used twice. What a thing does is
//! known only to the systems that do it, each in a [`Listed`] of its own.

use crate::*;
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// What a thing is called for good: the only thing about it that other systems, recordings and saves may keep, for its
/// place in a list and its number in physics change. The first 2 of its 64 bits say which kind it is: 0 is made in a
/// scenario, 1 is kept for what is made in a piece of land, and 2 for what is born during play.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Name(u64);

impl std::fmt::Display for Name {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}

impl Name {
    /// Of something that a scenario calls `text`. It follows from the text alone (FNV-1a), so no file has to say it.
    pub fn made(text: &str) -> Self {
        Self(load::checksum(text) & (u64::MAX >> 2))
    }

    /// Of what is born as number `count` during play.
    fn born(count: u64) -> Self {
        Self(2 << 62 | count)
    }

    /// The other 62 bits. Of what was born, how many were born before it.
    pub(crate) fn count(self) -> u64 {
        self.0 & (u64::MAX >> 2)
    }

    /// Whether it was born during play. The record keeps nothing of such a thing once it has gone.
    pub fn is_born(self) -> bool {
        self.0 >> 62 == 2
    }

    pub fn number(self) -> u64 {
        self.0
    }
}

/// Which came first: the scenario's objects, then its people, then whatever is born. Every loop goes by it, for the results
/// hang on the order. A thing keeps its number as long as it is listed, and whoever comes later gets a higher one.
pub(crate) type Sequence = u64;

/// Which of the bodies of one thing. Every thing has one so far.
pub(crate) type Part = u32;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum State {
    /// It has a body in physics.
    Solid,
    /// It has none, but keeps its place, its name and all that others remember about it. It costs nothing but memory.
    Away,
    /// It was taken away, and nothing brings it back.
    Gone,
}

/// What the register knows about a thing.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    pub name: Name,
    /// What the scenario, or whoever ordered it, calls it. Two things that are there never share one. Nothing for a ball.
    pub text: String,
    pub state: State,
    /// The step in which it got into this state.
    pub since: u64,
    /// Where it was then. Where a solid thing is now is in the [`Frame`]. While something holds it, it is as seen from there.
    pub place: Pose,
    /// How it moved then, if nothing holds it. `linear` is that of `place`, not of its centre of mass.
    pub motion: Motion,
    /// What holds it while it is away.
    pub holder: Option<Name>,
    /// What it came from.
    pub source: Option<Name>,
}

/// Everything that exists, in sequence.
#[derive(Default)]
pub struct Register {
    entries: Listed<Entry>,
    /// Only for what comes in from outside. No loop looks anything up here.
    by_name: HashMap<Name, Sequence>,
    /// Apart from the names, for a born thing's name doesn't follow from its text.
    by_text: HashMap<String, Sequence>,
    /// What the joints that are there are called. They are no things, so nothing that looks for a thing finds one.
    joints: HashMap<String, Name>,
    /// Whose body that is, for what physics reports.
    by_body: HashMap<BodyId, (Sequence, Part)>,
    /// What each thing holds, for those that hold any.
    holding: BTreeMap<Sequence, BTreeSet<Sequence>>,
    next: Sequence,
    /// How many were born.
    born: u64,
}

impl Register {
    /// Everything that was ever listed, in sequence.
    pub fn entries(&self) -> &[Entry] {
        self.entries.values()
    }

    /// What a save has to hold of it. The rest follows from that.
    pub(crate) fn parts(&self) -> (&Listed<Entry>, Sequence, u64) {
        let Self { entries, by_name: _, by_text: _, by_body: _, joints: _, holding: _, next, born } = self;
        (entries, *next, *born)
    }

    /// From its parts. The bodies have to be told with [`Self::body`].
    pub(crate) fn again(entries: Listed<Entry>, next: Sequence, born: u64) -> Self {
        let mut this = Self { next, born, ..Self::default() };
        // Nothing finds what was born and has gone, though its entry stays until the next step.
        let findable = entries.iter().filter(|(_, entry)| entry.state != State::Gone || !entry.name.is_born());
        for (sequence, entry) in findable.clone() {
            this.by_name.insert(entry.name, sequence);
            if !entry.text.is_empty() {
                this.by_text.insert(entry.text.clone(), sequence);
            }
        }
        for (sequence, entry) in findable {
            if let Some(holder) = entry.holder.and_then(|holder| this.by_name.get(&holder)) {
                this.holding.entry(*holder).or_default().insert(sequence);
            }
        }
        Self { entries, ..this }
    }

    pub(crate) fn entries_by_sequence(&self) -> impl Iterator<Item = (Sequence, &Entry)> {
        self.entries.iter()
    }

    pub fn entry(&self, name: Name) -> Option<&Entry> {
        self.entries.get(*self.by_name.get(&name)?)
    }

    /// Lists something from the scenario after all others, or says why not.
    pub(crate) fn add(&mut self, text: &str, place: Pose, step: u64) -> Result<Sequence, String> {
        self.list(Name::made(text), text, place, step)
    }

    /// Lists something that is born now, and gives it its name.
    pub(crate) fn bear(&mut self, text: &str, place: Pose, step: u64) -> Result<(Name, Sequence), String> {
        let name = Name::born(self.born);
        let sequence = self.list(name, text, place, step)?;
        self.born += 1;
        Ok((name, sequence))
    }

    fn list(&mut self, name: Name, text: &str, place: Pose, step: u64) -> Result<Sequence, String> {
        self.free(text)?;
        if let Some(other) = self.entry(name) {
            return Err(format!("`{text}` and `{}` get the same number as a name", other.text));
        }
        let sequence = self.next;
        self.next += 1;
        self.by_name.insert(name, sequence);
        if !text.is_empty() {
            self.by_text.insert(text.to_owned(), sequence);
        }
        let text = text.to_owned();
        let (state, motion) = (State::Solid, Motion::default());
        let entry = Entry { name, text, state, since: step, place, motion, holder: None, source: None };
        self.entries.add(sequence, entry);
        Ok(sequence)
    }

    /// Whether something new may be called this. What was made in the scenario keeps its text for good, for pictures
    /// go on listing it. That of a born thing is free once it has gone.
    pub(crate) fn free(&self, text: &str) -> Result<(), String> {
        let taken = self.by_text.contains_key(text) || self.joints.contains_key(text);
        if taken { Err(format!("something is already called `{text}`")) } else { Ok(()) }
    }

    /// Gives a joint its name, or says why not. `made` is one from the scenario.
    pub(crate) fn name_joint(&mut self, text: &str, made: bool) -> Result<Name, String> {
        let name = if made { Name::made(text) } else { Name::born(self.born) };
        self.know_joint(text, name)?;
        self.born += u64::from(!made);
        Ok(name)
    }

    /// One that has its name already.
    pub(crate) fn know_joint(&mut self, text: &str, name: Name) -> Result<(), String> {
        self.free(text)?;
        self.joints.insert(text.to_owned(), name);
        Ok(())
    }

    pub(crate) fn joint(&self, text: &str) -> Option<Name> {
        self.joints.get(text).copied()
    }

    pub(crate) fn forget_joint(&mut self, text: &str) {
        self.joints.remove(text);
    }

    pub(crate) fn body(&mut self, body: BodyId, of: Sequence, part: Part) {
        self.by_body.insert(body, (of, part));
    }

    pub(crate) fn whose(&self, body: BodyId) -> Option<Sequence> {
        self.by_body.get(&body).map(|(sequence, _)| *sequence)
    }

    /// The way in for a text from outside. `None` if nothing is called that, no longer, or while it is away.
    pub(crate) fn find(&self, text: &str) -> Option<Sequence> {
        self.by_text.get(text).copied().filter(|sequence| self.is_solid(*sequence))
    }

    /// The same for orders that can also be about what is away.
    pub(crate) fn listed(&self, whom: &Whom) -> Option<Sequence> {
        let found = match whom {
            Whom::Called(text) => self.by_text.get(text),
            Whom::Named(name) => self.by_name.get(name),
        };
        found.copied().filter(|sequence| !self.is_gone(*sequence))
    }

    /// Something that a system has in its list.
    pub(crate) fn at(&self, sequence: Sequence) -> &Entry {
        self.entries.get(sequence).expect("whatever goes leaves every list")
    }

    pub(crate) fn is_gone(&self, sequence: Sequence) -> bool {
        self.entries.get(sequence).is_none_or(|entry| entry.state == State::Gone)
    }

    pub(crate) fn is_solid(&self, sequence: Sequence) -> bool {
        self.entries.get(sequence).is_some_and(|entry| entry.state == State::Solid)
    }

    pub(crate) fn came_from(&mut self, sequence: Sequence, source: Name) {
        if let Some(entry) = self.entries.get_mut(sequence) {
            entry.source = Some(source);
        }
    }

    /// Puts it away, or what is away somewhere else. Its body has to be gone from physics, and `holder` must not be held
    /// by it, see [`Self::holders`]. The place is as seen from the holder.
    pub(crate) fn put_away(
        &mut self,
        sequence: Sequence,
        body: Option<BodyId>,
        (place, motion): (Pose, Motion),
        holder: Option<Sequence>,
        step: u64,
    ) {
        body.and_then(|body| self.by_body.remove(&body));
        self.let_go(sequence);
        if let Some(holder) = holder {
            self.holding.entry(holder).or_default().insert(sequence);
        }
        let holder = holder.map(|holder| self.at(holder).name);
        let Some(entry) = self.entries.get_mut(sequence) else { return };
        if entry.state != State::Away {
            (entry.state, entry.since) = (State::Away, step);
        }
        (entry.place, entry.motion, entry.holder) = (place, motion, holder);
    }

    /// It has a body again. That of an object has to be told with [`Self::body`].
    pub(crate) fn bring_back(&mut self, sequence: Sequence, place: Pose, step: u64) {
        self.let_go(sequence);
        let Some(entry) = self.entries.get_mut(sequence) else { return };
        (entry.state, entry.since, entry.place, entry.motion) = (State::Solid, step, place, Motion::default());
    }

    fn let_go(&mut self, sequence: Sequence) {
        let holder = self.entries.get_mut(sequence).and_then(|entry| entry.holder.take());
        let Some(holder) = holder.and_then(|holder| self.by_name.get(&holder)) else { return };
        if let Some(held) = self.holding.get_mut(holder) {
            held.remove(&sequence);
            if held.is_empty() {
                self.holding.remove(holder);
            }
        }
    }

    /// It, what holds it, what holds that, and so on. It ends, for nothing ever holds its own holder.
    pub(crate) fn holders(&self, sequence: Sequence) -> Vec<Sequence> {
        let above = |of: &Sequence| self.by_name.get(&self.entries.get(*of)?.holder?).copied();
        std::iter::successors(Some(sequence), above).collect()
    }

    /// What it holds, in sequence.
    pub(crate) fn held(&self, sequence: Sequence) -> Vec<Sequence> {
        self.holding.get(&sequence).into_iter().flatten().copied().collect()
    }

    /// Takes it away for good, once it holds nothing. Its body has to be gone from physics. Of a made thing the record
    /// keeps the name. A born one can't be found any more, and [`Self::close_up`] takes its entry out.
    pub(crate) fn remove(&mut self, sequence: Sequence, body: Option<BodyId>, place: Pose, step: u64) {
        body.and_then(|body| self.by_body.remove(&body));
        self.let_go(sequence);
        let Some(entry) = self.entries.get_mut(sequence) else { return };
        (entry.state, entry.since, entry.place) = (State::Gone, step, place);
        if entry.name.is_born() {
            self.by_name.remove(&entry.name);
            // Something new may be called that by now.
            if self.by_text.get(&entry.text) == Some(&sequence) {
                self.by_text.remove(&entry.text);
            }
        }
    }

    /// Once a step, for all that were removed since, in sequence. Born ones leave nothing.
    pub(crate) fn close_up(&mut self, gone: &[Sequence]) {
        let born = |gone: &Sequence| self.at(*gone).name.is_born() && self.is_gone(*gone);
        let born: Vec<_> = gone.iter().copied().filter(born).collect();
        self.entries.remove_many(&born);
    }
}

/// What a system keeps for each of its things: a plain list without gaps, in sequence. It costs nothing for what isn't in it.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Listed<T> {
    sequence: Vec<Sequence>,
    values: Vec<T>,
    /// Of what is away. No loop sees it.
    away: BTreeMap<Sequence, T>,
}

impl<T> Default for Listed<T> {
    fn default() -> Self {
        Self { sequence: Vec::new(), values: Vec::new(), away: BTreeMap::new() }
    }
}

impl<T> Listed<T> {
    /// It has to come after all that are in the list.
    pub fn add(&mut self, sequence: Sequence, value: T) {
        // Out of order nothing would find it again.
        assert!(self.sequence.last().is_none_or(|last| *last < sequence), "{sequence} is out of sequence");
        self.sequence.push(sequence);
        self.values.push(value);
    }

    /// The same for what may be away.
    pub fn know(&mut self, sequence: Sequence, value: T, away: bool) {
        if away {
            self.away.insert(sequence, value);
        } else {
            self.add(sequence, value);
        }
    }

    /// Anything that it knows about, also what is away.
    pub fn any(&self) -> Option<Sequence> {
        self.sequence.first().or(self.away.keys().next()).copied()
    }

    /// Whether this is so for every row, also of what is away.
    pub fn all(&self, is_so: impl Fn(&T) -> bool) -> bool {
        self.values.iter().chain(self.away.values()).all(is_so)
    }

    /// Whether a list that was read is as [`Self::add`] and the others leave it, with nothing in it but what is `known`.
    pub fn is_whole(&self, known: impl Fn(Sequence) -> bool) -> bool {
        self.sequence.len() == self.values.len()
            && self.sequence.is_sorted_by(|a, b| a < b)
            && self.away.keys().all(|away| self.find(*away).is_none())
            && self.sequence.iter().chain(self.away.keys()).all(|sequence| known(*sequence))
    }

    /// Closes the list up once for all of these, which have to be in sequence. Returns the places that they had.
    pub fn remove_many(&mut self, gone: &[Sequence]) -> Vec<usize> {
        if !self.away.is_empty() {
            gone.iter().for_each(|gone| drop(self.away.remove(gone)));
        }
        self.take_out(gone).0
    }

    fn take_out(&mut self, gone: &[Sequence]) -> (Vec<usize>, Vec<(Sequence, T)>) {
        let mut last = 0;
        let places: Vec<_> = gone.iter().filter_map(|gone| self.place(&mut last, *gone)).collect();
        let sequence = close_up(&mut self.sequence, &places);
        let values = close_up(&mut self.values, &places);
        (places, sequence.into_iter().zip(values).collect())
    }

    /// The same, but keeps what it knows of them for [`Self::bring_back`].
    pub fn put_away(&mut self, away: &[Sequence]) {
        let (_, taken) = self.take_out(away);
        self.away.extend(taken);
    }

    /// Both at once, for what has gone and for what is away.
    pub fn leave(&mut self, gone: &[Sequence], away: &[Sequence]) {
        self.remove_many(gone);
        self.put_away(away);
    }

    /// Of these, which have to be in sequence, those that it has put away get their old places again.
    pub fn bring_back(&mut self, back: &[Sequence]) {
        let back = back.iter().filter_map(|back| Some((*back, self.away.remove(back)?))).collect();
        self.put_back(back);
    }

    /// Adds these, which have to be in sequence, wherever they belong. Returns the places that they get, for
    /// [`open_up`].
    pub fn put_back(&mut self, back: Vec<(Sequence, T)>) -> Vec<usize> {
        // Each of them moves up by one for each that comes before it.
        let before = |sequence: &Sequence| self.sequence.partition_point(|other| other < sequence);
        let places: Vec<_> = back.iter().enumerate().map(|(n, (sequence, _))| before(sequence) + n).collect();
        let (sequence, values) = back.into_iter().unzip();
        open_up(&mut self.sequence, &places, sequence);
        open_up(&mut self.values, &places, values);
        let rises = self.sequence.is_sorted_by(|a, b| a < b);
        assert!(rises, "something came back that is there");
        places
    }

    /// Without the sequence. Two lists of the same things go side by side.
    pub fn values(&self) -> &[T] {
        &self.values
    }

    pub fn values_mut(&mut self) -> &mut [T] {
        &mut self.values
    }

    pub fn iter(&self) -> impl Iterator<Item = (Sequence, &T)> + Clone {
        self.sequence.iter().copied().zip(&self.values)
    }

    pub fn iter_mut(&mut self) -> impl Iterator<Item = (Sequence, &mut T)> {
        self.sequence.iter().copied().zip(&mut self.values)
    }

    /// Which thing has this place.
    pub fn nth(&self, place: usize) -> Option<Sequence> {
        self.sequence.get(place).copied()
    }

    pub fn get(&self, sequence: Sequence) -> Option<&T> {
        self.follow(&mut 0, sequence)
    }

    /// Also of what is away.
    pub fn any_mut(&mut self, sequence: Sequence) -> Option<&mut T> {
        match self.find(sequence) {
            Some(place) => Some(&mut self.values[place]),
            None => self.away.get_mut(&sequence),
        }
    }

    pub fn get_mut(&mut self, sequence: Sequence) -> Option<&mut T> {
        self.follow_mut(&mut 0, sequence)
    }

    /// For a loop that goes through another list: `last` remembers the place, starting with 0, so that nothing has to be
    /// searched for. The numbers asked for have to rise.
    pub fn follow(&self, last: &mut usize, sequence: Sequence) -> Option<&T> {
        self.place(last, sequence).map(|place| &self.values[place])
    }

    pub fn follow_mut(&mut self, last: &mut usize, sequence: Sequence) -> Option<&mut T> {
        self.place(last, sequence).map(|place| &mut self.values[place])
    }

    /// Which place it has.
    pub fn find(&self, sequence: Sequence) -> Option<usize> {
        self.place(&mut 0, sequence)
    }

    /// Of a list of physics numbers.
    pub fn number(&self, last: &mut usize, sequence: Sequence) -> Result<T, PhysicsError>
    where
        T: Copy,
    {
        self.follow(last, sequence).copied().ok_or(PhysicsError::NotFound)
    }

    fn place(&self, last: &mut usize, sequence: Sequence) -> Option<usize> {
        let rest = self.sequence.get(*last..)?;
        // Without gaps, as in a scene in which little has come or gone, it is as many places on as its number is higher.
        // It is never further on than that.
        let most = usize::try_from(sequence.checked_sub(*rest.first()?)?).ok()?;
        let near = [0, 1, most].into_iter().find(|place| rest.get(*place) == Some(&sequence));
        let found = near.map_or_else(|| rest[..rest.len().min(most)].binary_search(&sequence), Ok);
        *last += found.unwrap_or_else(|place| place);
        found.ok().map(|_| *last)
    }
}

/// Takes out what has these places, which have to rise, and returns it.
pub(crate) fn close_up<T>(values: &mut Vec<T>, places: &[usize]) -> Vec<T> {
    if places.is_empty() {
        return Vec::new();
    }
    let (mut place, mut gone) = (0, places.iter().peekable());
    let goes = |_: &mut T| {
        place += 1;
        gone.next_if_eq(&&(place - 1)).is_some()
    };
    values.extract_if(.., goes).collect()
}

/// Puts these in, so that each then has its place. The places have to rise.
pub(crate) fn open_up<T>(values: &mut Vec<T>, places: &[usize], new: Vec<T>) {
    let Some(first) = places.first() else { return };
    let mut after = values.split_off(*first).into_iter();
    for (place, new) in places.iter().zip(new) {
        values.extend(after.by_ref().take(place - values.len()));
        values.push(new);
    }
    values.extend(after);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_what_it_will_be_in_every_save() {
        assert_eq!(Name::made("").number(), 0xcbf2_9ce4_8422_2325 & (u64::MAX >> 2));
        assert_eq!(Name::made("raft").number(), Name::made("raft").number());
        // These two were searched for.
        assert_eq!(Name::made("4U7i08rF-Nb"), Name::made("9axNL61Lzza"));
        assert_eq!(Name::made("9axNL61Lzza").number() >> 62, 0);
    }

    #[test]
    fn a_text_finds_only_its_own_thing() {
        let mut register = Register::default();
        assert_eq!([0, 1], ["raft", "9axNL61Lzza"].map(|text| register.add(text, Pose::IDENTITY, 0).unwrap()));
        assert_eq!(register.find("9axNL61Lzza"), Some(1));
        assert_eq!(register.find("4U7i08rF-Nb"), None);
        assert_eq!(register.entry(Name::made("raft")).map(|entry| entry.text.as_str()), Some("raft"));
        // That one would take over the other's name.
        assert!(register.add("4U7i08rF-Nb", Pose::IDENTITY, 0).unwrap_err().contains("9axNL61Lzza"));
        assert!(register.add("raft", Pose::IDENTITY, 0).is_err() && register.bear("raft", Pose::IDENTITY, 0).is_err());
        assert_eq!((register.find("raft"), register.entries().len()), (Some(0), 2));
    }

    #[test]
    fn what_is_born_gets_a_new_name_each_time_and_leaves_nothing() {
        let (mut register, body) = (Register::default(), BodyId(0));
        let raft = register.add("raft", Pose::IDENTITY, 0).unwrap();
        let mut names = Vec::new();
        for step in 1..4 {
            let (name, sequence) = register.bear("crate", Pose::IDENTITY, step).unwrap();
            assert!(register.bear("crate", Pose::IDENTITY, step).is_err());
            register.body(body, sequence, 0);
            assert_eq!((register.find("crate"), register.whose(body)), (Some(sequence), Some(sequence)));
            assert_eq!(register.entry(name).unwrap().since, step);
            register.remove(sequence, Some(body), Pose::IDENTITY, step);
            assert!(register.is_gone(sequence) && register.entry(name).is_none());
            // Its text is free at once, though its entry goes at the end of the step.
            assert!(register.free("crate").is_ok());
            register.close_up(&[sequence]);
            assert!(register.is_gone(sequence));
            assert_eq!((register.find("crate"), register.whose(body)), (None, None));
            names.push(name.number());
        }
        assert_eq!(names, [2 << 62, 2 << 62 | 1, 2 << 62 | 2]);
        assert_eq!([register.by_name.len(), register.by_text.len(), register.entries().len()], [1; 3]);
        // What was made stays on record, and so does what it was called.
        register.remove(raft, Some(body), Pose::IDENTITY, 9);
        register.close_up(&[raft]);
        assert_eq!((register.find("raft"), register.entry(Name::made("raft")).unwrap().state), (None, State::Gone));
        assert!(register.bear("raft", Pose::IDENTITY, 9).is_err());
    }

    #[test]
    fn a_list_finds_what_is_there_with_and_without_gaps() {
        let mut list = Listed::default();
        (0..100).for_each(|n| list.add(n, n));
        assert_eq!(list.remove_many(&[3, 98]), [3, 98]);
        assert_eq!(list.remove_many(&[0, 3, 4, 5, 50, 98, 200]), [0, 3, 4, 49]);
        assert_eq!(list.remove_many(&[3, 200]), [0; 0]);
        list.add(130, 130);
        let there: Vec<_> = list.values().to_vec();
        assert_eq!(there.len(), 95);
        for step in [1, 2, 7, 60] {
            let mut last = 0;
            for n in (0..140).step_by(step) {
                assert_eq!(list.get(n).copied(), there.contains(&n).then_some(n));
                assert_eq!(list.follow(&mut last, n).copied(), there.contains(&n).then_some(n), "{n} by {step}");
            }
        }
    }

    #[test]
    fn what_comes_back_gets_its_old_place() {
        let mut list = Listed::default();
        (0..10).for_each(|n| list.add(n, n));
        list.put_away(&[0, 4, 5, 9, 20]);
        assert_eq!(list.values(), [1, 2, 3, 6, 7, 8]);
        // One goes for good while it is away, and others come and go meanwhile.
        assert_eq!(list.remove_many(&[2, 5]), [1]);
        list.add(12, 12);
        assert_eq!(list.put_back(vec![(10, 10), (13, 13)]), [5, 7]);
        list.bring_back(&[0, 4, 5, 9]);
        assert_eq!(list.values(), [0, 1, 3, 4, 6, 7, 8, 9, 10, 12, 13]);
        assert!(list.iter().all(|(sequence, n)| sequence == *n) && list.away.is_empty());
        let mut beside = vec![1, 3];
        open_up(&mut beside, &[0, 2, 4], vec![0, 2, 4]);
        assert_eq!(beside, [0, 1, 2, 3, 4]);
    }

    #[test]
    #[should_panic(expected = "is there")]
    fn nothing_comes_back_twice() {
        let mut list = Listed::default();
        list.add(4, ());
        list.put_back(vec![(4, ())]);
    }

    #[test]
    fn what_holds_something_is_known_from_both_sides() {
        let mut register = Register::default();
        let [man, chest, cup] = ["man", "chest", "cup"].map(|text| register.add(text, Pose::IDENTITY, 0).unwrap());
        let still = (Pose::IDENTITY, Motion::default());
        register.put_away(chest, None, still, Some(man), 1);
        register.put_away(cup, None, still, Some(chest), 1);
        assert_eq!((register.holders(cup), register.held(chest)), (vec![cup, chest, man], vec![cup]));
        assert!(register.find("cup").is_none() && register.listed(&"cup".into()) == Some(cup));
        // From the chest into the hand, and then onto the table.
        register.put_away(cup, None, still, Some(man), 2);
        assert_eq!((register.held(man), register.held(chest)), (vec![chest, cup], vec![]));
        assert_eq!(register.at(cup).since, 1);
        register.bring_back(cup, Pose::IDENTITY, 3);
        assert_eq!((register.held(man), register.find("cup"), register.at(cup).holder), (vec![chest], Some(cup), None));
        register.remove(chest, None, Pose::IDENTITY, 4);
        assert!(register.holding.is_empty() && register.listed(&"chest".into()).is_none());
    }

    #[test]
    #[should_panic(expected = "out of sequence")]
    fn a_list_never_takes_anything_out_of_order() {
        let mut list = Listed::default();
        list.add(4, ());
        list.add(4, ());
    }

    #[test]
    fn a_text_is_taken_over_within_a_step() {
        let mut register = Register::default();
        let (_, first) = register.bear("crate", Pose::IDENTITY, 0).unwrap();
        register.remove(first, None, Pose::IDENTITY, 1);
        let (_, second) = register.bear("crate", Pose::IDENTITY, 1).unwrap();
        register.close_up(&[first]);
        assert_eq!((register.find("crate"), register.entries().len()), (Some(second), 1));
    }
}
