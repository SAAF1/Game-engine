//! What came and went. For whoever keeps something of its own about each thing, such as a picture, a sound or a path.

use crate::*;
use std::collections::VecDeque;
use std::sync::Arc;

/// The changes of this many steps are kept, so whoever looks in more seldom gets a full list.
pub const KEPT: u64 = 16;

#[derive(Clone, Debug)]
pub enum Thing {
    Object(Box<Object>),
    Person(Person),
    Ball,
}

/// Something that began during play. This is all that is known of it: no scenario lists it.
#[derive(Clone, Debug)]
pub struct Born {
    pub name: Name,
    pub what: Thing,
    /// What its model's file says, if it has a model.
    pub model: Option<Arc<AssetManifest>>,
}

impl Born {
    /// What it is called in the frame and in orders. A ball isn't called anything.
    pub fn text(&self) -> &str {
        match &self.what {
            Thing::Object(object) => &object.name,
            Thing::Person(person) => &person.name,
            Thing::Ball => "",
        }
    }
}

#[derive(Clone, Debug)]
pub enum Change {
    Came(Arc<Born>),
    Went(Name),
}

/// See [`Frame::since`].
#[derive(Clone, Debug, Default)]
pub struct News {
    /// By step, the oldest first. A step in which nothing changed isn't here.
    recent: VecDeque<(u64, Arc<[Change]>)>,
    /// Everything born that is there now, in the order in which it came.
    there: Vec<Arc<Born>>,
    /// Everything made in the scenario that has gone.
    gone: Vec<Name>,
}

/// What a reader has missed.
pub enum Since<'a> {
    /// All of it, in order.
    Changes(Vec<&'a Change>),
    /// Too much, or this is the first look. Then this is how things stand: what was born and is there, and what the scenario
    /// has but is gone. Whatever else the reader knows of has gone too.
    All { there: &'a [Arc<Born>], gone: &'a [Name] },
}

impl News {
    /// Adds what changed in `step`, and drops what is too old.
    pub(crate) fn publish(this: &mut Arc<Self>, step: u64, changes: Vec<Change>) {
        let old = |news: &Self| news.recent.front().is_some_and(|(then, _)| then + KEPT <= step);
        if changes.is_empty() && !old(this) {
            return;
        }
        let news = Arc::make_mut(this);
        while old(news) {
            news.recent.pop_front();
        }
        let mut went = Vec::new();
        for change in &changes {
            match change {
                Change::Came(born) => news.there.push(born.clone()),
                Change::Went(name) if name.is_born() => went.push(*name),
                Change::Went(name) => news.gone.push(*name),
            }
        }
        if !went.is_empty() {
            went.sort_unstable();
            news.there.retain(|born| went.binary_search(&born.name).is_err());
        }
        if !changes.is_empty() {
            news.recent.push_back((step, changes.into()));
        }
    }

    pub(crate) fn there(&self) -> &[Arc<Born>] {
        &self.there
    }

    pub(crate) fn born(&self, name: Name) -> Option<&Born> {
        // Later ones have higher names.
        self.there.binary_search_by_key(&name, |born| born.name).ok().map(|place| &*self.there[place])
    }

    pub(crate) fn since(&self, now: u64, read: Option<u64>) -> Since<'_> {
        match read.filter(|read| *read <= now && now - *read <= KEPT) {
            Some(read) => {
                let missed = self.recent.iter().filter(|(step, _)| *step > read);
                Since::Changes(missed.flat_map(|(_, changes)| changes.iter()).collect())
            }
            None => Since::All { there: &self.there, gone: &self.gone },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whoever_looks_in_time_gets_the_changes_and_the_late_a_full_list() {
        let mut register = Register::default();
        let mut news = Arc::new(News::default());
        let mut names = Vec::new();
        for step in 1..=40 {
            let (name, _) = register.bear("", Pose::IDENTITY, step).unwrap();
            names.push(name);
            let mut changes = vec![Change::Came(Arc::new(Born { name, what: Thing::Ball, model: None }))];
            // Each goes 3 steps after it came.
            changes.extend(step.checked_sub(4).map(|before| Change::Went(names[before as usize])));
            changes.extend((step == 5).then(|| Change::Went(Name::made("wall"))));
            News::publish(&mut news, step, changes);
        }
        let count = |read| match news.since(40, read) {
            Since::Changes(changes) => Some(changes.len()),
            Since::All { there, gone } => {
                assert_eq!((there.len(), gone), (3, &[Name::made("wall")][..]));
                None
            }
        };
        assert_eq!([Some(40), Some(39), Some(24)].map(count), [Some(0), Some(2), Some(32)]);
        // Too late, from a run that was further on, and new.
        assert_eq!([Some(23), Some(41), None].map(count), [None; 3]);
        assert!(news.born(names[39]).is_some() && news.born(names[36]).is_none());
        // With nothing new it is left alone, until the last change is too old.
        let before = Arc::as_ptr(&news);
        let held = news.clone();
        News::publish(&mut news, 41, Vec::new());
        assert_ne!(Arc::as_ptr(&news), before);
        for step in 42..100 {
            News::publish(&mut news, step, Vec::new());
        }
        assert!(news.recent.is_empty() && news.there.len() == 3 && held.recent.len() == 16);
    }
}
