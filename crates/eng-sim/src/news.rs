//! What came and went. For whoever keeps something of its own about each thing, such as a picture, a sound or a path.

use crate::*;
use std::collections::{BTreeSet, VecDeque};
use std::sync::Arc;

/// The changes of this many steps are kept, so whoever looks in more seldom gets a full list.
pub const KEPT: u64 = 16;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Thing {
    Object(Box<Object>),
    Person(Person),
    Ball,
}

/// Something that began during play, or got another body then. This is all that is known of it: no scenario lists it so.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Born {
    pub name: Name,
    pub what: Thing,
    /// What its model's file says, if it has a model. A save leaves it out, for the file is still there.
    #[serde(skip)]
    pub model: Option<Arc<AssetManifest>>,
    /// What it came off.
    pub source: Option<Name>,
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

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Change {
    Came(Arc<Born>),
    /// For good.
    Went(Name),
    /// It was put away. Whatever one keeps about it can be needed again, and if it goes for good, that is told too.
    Away(Name),
    /// It is there again, wherever the frame says.
    Back(Name),
    /// It has another body from now on, also if the scenario made it. What came off it follows as things of their own.
    Changed(Arc<Born>),
}

/// See [`Frame::since`].
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct News {
    /// By step, the oldest first. A step in which nothing changed isn't here.
    recent: VecDeque<(u64, Arc<[Change]>)>,
    /// Everything born that hasn't gone, and everything made in the scenario that got another body. By name, so what came
    /// later comes later.
    there: Vec<Arc<Born>>,
    /// Everything made in the scenario that has gone.
    gone: Vec<Name>,
    /// Everything that was put away.
    away: BTreeSet<Name>,
}

/// What a reader has missed.
pub enum Since<'a> {
    /// All of it, in order.
    Changes(Vec<&'a Change>),
    /// Too much, or this is the first look. Then this is how things stand: what was born and hasn't gone, with what the
    /// scenario has but with another body, and what the scenario has but is gone. Whatever else the reader knows of has gone
    /// too. Of all that is there, `away` was put away.
    All { there: &'a [Arc<Born>], gone: &'a [Name], away: &'a BTreeSet<Name> },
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
                Change::Went(name) => {
                    went.push(*name);
                    news.away.remove(name);
                    if !name.is_born() {
                        news.gone.push(*name);
                    }
                }
                Change::Away(name) => drop(news.away.insert(*name)),
                Change::Back(name) => drop(news.away.remove(name)),
                Change::Changed(born) => match news.there.binary_search_by_key(&born.name, |other| other.name) {
                    Ok(place) => news.there[place] = born.clone(),
                    Err(place) => news.there.insert(place, born.clone()),
                },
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

    /// After loading, for a save doesn't hold them.
    pub(crate) fn find_models(
        &mut self,
        model: impl Fn(&str) -> Result<Arc<AssetManifest>, String>,
        pieces: impl Fn(Name, &mut Object) -> Result<(), String>,
    ) -> Result<(), String> {
        let find = |born: &mut Arc<Born>| {
            let name = match &born.what {
                Thing::Object(object) => object.model.as_deref(),
                Thing::Person(person) => person.model.as_deref(),
                Thing::Ball => None,
            };
            let model = name.map(&model).transpose()?;
            let born = Arc::make_mut(born);
            born.model = model;
            if let Thing::Object(object) = &mut born.what {
                pieces(born.name, object)?;
            }
            Ok::<_, String>(())
        };
        self.there.iter_mut().try_for_each(find)?;
        for (_, changes) in &mut self.recent {
            for change in Arc::make_mut(changes) {
                if let Change::Came(born) | Change::Changed(born) = change {
                    find(born)?;
                }
            }
        }
        Ok(())
    }

    pub(crate) fn there(&self) -> &[Arc<Born>] {
        &self.there
    }

    pub(crate) fn since(&self, now: u64, read: Option<u64>) -> Since<'_> {
        match read.filter(|read| *read <= now && now - *read <= KEPT) {
            Some(read) => {
                let missed = self.recent.iter().filter(|(step, _)| *step > read);
                Since::Changes(missed.flat_map(|(_, changes)| changes.iter()).collect())
            }
            None => Since::All { there: &self.there, gone: &self.gone, away: &self.away },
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
            let mut changes = vec![Change::Came(Arc::new(Born { name, what: Thing::Ball, model: None, source: None }))];
            // Each goes 3 steps after it came.
            changes.extend(step.checked_sub(4).map(|before| Change::Went(names[before as usize])));
            changes.extend((step == 5).then(|| Change::Went(Name::made("wall"))));
            News::publish(&mut news, step, changes);
        }
        let count = |read| match news.since(40, read) {
            Since::Changes(changes) => Some(changes.len()),
            Since::All { there, gone, .. } => {
                assert_eq!((there.len(), gone), (3, &[Name::made("wall")][..]));
                None
            }
        };
        assert_eq!([Some(40), Some(39), Some(24)].map(count), [Some(0), Some(2), Some(32)]);
        // Too late, from a run that was further on, and new.
        assert_eq!([Some(23), Some(41), None].map(count), [None; 3]);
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

    #[test]
    fn the_late_also_hear_what_is_away_and_what_has_another_body() {
        let mut news = Arc::new(News::default());
        let (mast, crate_) = (Name::made("mast"), Name::made("crate"));
        let other = |name| Change::Changed(Arc::new(Born { name, what: Thing::Ball, model: None, source: None }));
        let count = |news: &News| {
            let Since::All { there, gone, away } = news.since(9, None) else { panic!("nothing was read") };
            [there.len(), gone.len(), away.len()]
        };
        News::publish(&mut news, 1, vec![Change::Away(crate_), other(mast), other(crate_), other(mast)]);
        assert_eq!(count(&news), [2, 0, 1]);
        assert!(news.there.is_sorted_by_key(|born| born.name));
        News::publish(&mut news, 2, vec![Change::Back(crate_), Change::Away(mast), Change::Went(mast)]);
        assert_eq!(count(&news), [1, 1, 0]);
    }
}
