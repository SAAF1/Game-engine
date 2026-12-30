//! What exists. The register says that a thing is there, under a [`Name`] that is never used twice. What a thing does is
//! known only to the systems that do it, each in a [`Listed`] of its own.

use crate::*;
use std::collections::HashMap;

/// What a thing is called for good: the only thing about it that other systems, recordings and saves may keep, for its
/// place in a list and its number in physics change. The first 2 of its 64 bits say which kind it is: 0 is made in a
/// scenario, 1 is kept for what is made in a piece of land, and 2 for what is born during play.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Name(u64);

impl Name {
    /// Of something that a scenario calls `text`. It follows from the text alone (FNV-1a), so no file has to say it.
    pub fn made(text: &str) -> Self {
        let hash =
            text.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3));
        Self(hash & (u64::MAX >> 2))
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    /// It has a body in physics.
    Solid,
    /// It was taken away, and nothing brings it back.
    Gone,
}

/// What the register knows about a thing.
#[derive(Clone, Debug)]
pub struct Entry {
    pub name: Name,
    /// What the scenario, or whoever ordered it, calls it. Two things that are there never share one. Nothing for a ball.
    pub text: String,
    pub state: State,
    /// The step in which it got into this state.
    pub since: u64,
    /// Where it was then. Where a solid thing is now is in the [`Frame`].
    pub place: Pose,
    /// What holds it.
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
    /// Whose body that is, for what physics reports.
    by_body: HashMap<BodyId, (Sequence, Part)>,
    next: Sequence,
    /// How many were born.
    born: u64,
}

impl Register {
    /// Everything that was ever listed, in sequence.
    pub fn entries(&self) -> &[Entry] {
        self.entries.values()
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
        let entry = Entry { name, text, state: State::Solid, since: step, place, holder: None, source: None };
        self.entries.add(sequence, entry);
        Ok(sequence)
    }

    /// Whether something new may be called this. What was made in the scenario keeps its text for good, for pictures
    /// go on listing it. That of a born thing is free once it has gone.
    pub(crate) fn free(&self, text: &str) -> Result<(), String> {
        if self.by_text.contains_key(text) { Err(format!("something is already called `{text}`")) } else { Ok(()) }
    }

    pub(crate) fn body(&mut self, body: BodyId, of: Sequence, part: Part) {
        self.by_body.insert(body, (of, part));
    }

    pub(crate) fn whose(&self, body: BodyId) -> Option<Sequence> {
        self.by_body.get(&body).map(|(sequence, _)| *sequence)
    }

    /// The way in for a text from outside. `None` if nothing is called that, or no longer.
    pub(crate) fn find(&self, text: &str) -> Option<Sequence> {
        self.by_text.get(text).copied().filter(|sequence| !self.is_gone(*sequence))
    }

    /// The same for a name, which never means anything else.
    pub(crate) fn find_name(&self, name: Name) -> Option<Sequence> {
        self.by_name.get(&name).copied().filter(|sequence| !self.is_gone(*sequence))
    }

    /// Something that a system has in its list.
    pub(crate) fn at(&self, sequence: Sequence) -> &Entry {
        self.entries.get(sequence).expect("whatever goes leaves every list")
    }

    pub(crate) fn is_gone(&self, sequence: Sequence) -> bool {
        self.entries.get(sequence).is_none_or(|entry| entry.state == State::Gone)
    }

    /// Takes it away. Its body has to be gone from physics. Of a made thing the record keeps the name. A born one can't be
    /// found any more, and [`Self::close_up`] takes its entry out.
    pub(crate) fn remove(&mut self, sequence: Sequence, body: Option<BodyId>, place: Pose, step: u64) {
        body.and_then(|body| self.by_body.remove(&body));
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

    /// Once a step, for all that were removed since, in sequence. Born ones leave nothing. Returns which those were.
    pub(crate) fn close_up(&mut self, gone: &[Sequence]) -> Vec<Sequence> {
        let born: Vec<_> = gone.iter().copied().filter(|gone| self.at(*gone).name.is_born()).collect();
        self.entries.remove_many(&born);
        born
    }
}

/// What a system keeps for each of its things: a plain list without gaps, in sequence. It costs nothing for what isn't in it.
#[derive(Clone, Debug)]
pub(crate) struct Listed<T> {
    sequence: Vec<Sequence>,
    values: Vec<T>,
}

impl<T> Default for Listed<T> {
    fn default() -> Self {
        Self { sequence: Vec::new(), values: Vec::new() }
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

    /// Closes the list up once for all of these, which have to be in sequence. Returns the places that they had.
    pub fn remove_many(&mut self, gone: &[Sequence]) -> Vec<usize> {
        let mut last = 0;
        let places: Vec<_> = gone.iter().filter_map(|gone| self.place(&mut last, *gone)).collect();
        close_up(&mut self.sequence, &places);
        close_up(&mut self.values, &places);
        places
    }

    /// Without the sequence. Two lists of the same things go side by side.
    pub fn values(&self) -> &[T] {
        &self.values
    }

    pub fn values_mut(&mut self) -> &mut [T] {
        &mut self.values
    }

    pub fn iter(&self) -> impl Iterator<Item = (Sequence, &T)> {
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

/// Takes out what has these places, which have to rise.
pub(crate) fn close_up<T>(values: &mut Vec<T>, places: &[usize]) {
    if places.is_empty() {
        return;
    }
    let (mut place, mut gone) = (0, places.iter().peekable());
    values.retain(|_| {
        place += 1;
        gone.next_if_eq(&&(place - 1)).is_none()
    });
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
