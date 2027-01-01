//! How a thing made of pieces falls apart: what lets go is noted at once, and a step gives only so many things their new
//! bodies. The others wait their turn.

use super::*;
use crate::pieces::{Apart, Kit};
use std::collections::btree_map::Entry;

/// A step cuts one thing of any size. More only while all of them together have no more solids than this. It counts work and
/// never time, so that every replay does the same.
const WORK: usize = 4096;

/// How much comes off one thing in a step. The work for each grows with how many there are.
const LOOSE: usize = 256;

/// What a thing with [`Object::pieces`] is made from. Which pieces it has is in its shape.
pub(super) struct MadeOf {
    kit: Arc<Kit>,
    /// The thing its pieces were made in: itself, unless it came off something.
    made_in: Name,
    /// Fastenings between its pieces, or to the ground, that no longer hold.
    lost: BTreeSet<u32>,
}

/// What a save has to say about one: what it came off, if it did, and what it lost.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Lost {
    thing: Sequence,
    made_in: Name,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    fastenings: Vec<u32>,
}

impl<P: PhysicsApi> Runner<P> {
    /// Notes what an object that is there now is made from.
    pub(super) fn list_pieces(&mut self, object: &Object, sequence: Sequence) {
        let Some(kit) = object.pieces.as_ref().and_then(|list| self.models.kits.get(list)) else { return };
        let made_in = self.register.at(sequence).name;
        self.made_of.insert(sequence, MadeOf { kit: kit.clone(), made_in, lost: BTreeSet::new() });
    }

    /// The solids that are left of a thing.
    fn parts_of(&self, thing: Sequence) -> Option<&Parts> {
        if let Shape::Parts(parts) = &self.object_of(thing)?.0.body.shape { Some(parts) } else { None }
    }

    /// Everything that holds these pieces lets go, and everything between the two of each pair.
    pub(super) fn let_go(&mut self, whom: &Whom, pieces: &[String], between: &[(String, String)]) -> Answer {
        let Some(thing) = self.register.listed(whom) else { return Answer::Gone };
        let (Some(MadeOf { kit, lost, .. }), Some(parts)) = (self.made_of.get(&thing), self.parts_of(thing)) else {
            return Answer::Refused(format!("{whom} isn't made of pieces"));
        };
        let number = |name: &String| {
            kit.number(name).ok_or_else(|| Answer::Refused(format!("{whom} never had a piece called `{name}`")))
        };
        let numbers = pieces.iter().map(number).collect::<Result<Vec<_>, _>>();
        let pairs = between.iter().map(|(a, b)| {
            let b = if b == eng_assets::GROUND { HeldBy::Ground } else { HeldBy::Piece(number(b)?) };
            Ok((number(a)?, b))
        });
        let (numbers, pairs) = match (numbers, pairs.collect::<Result<Vec<_>, _>>()) {
            (Ok(numbers), Ok(pairs)) => (numbers, pairs),
            (Err(answer), _) | (_, Err(answer)) => return answer,
        };
        if !self.register.is_solid(thing) {
            return Answer::NotNow("it is away: bring it back first".into());
        }
        let has = |piece: u32| kit.has(parts, piece);
        let fixed = self.object_of(thing).is_some_and(|(object, _)| object.body.kind == BodyKind::Static);
        let mut there = false;
        let mut go = BTreeSet::new();
        for piece in numbers.into_iter().filter(|piece| has(*piece)) {
            there = true;
            go.extend(kit.holds(piece));
        }
        for (a, b) in pairs {
            let both = has(a) && if let HeldBy::Piece(b) = b { has(b) } else { fixed };
            there |= both;
            let is_it = |number: &&u32| {
                let held = &kit.list.fastenings[**number as usize];
                (held.a == a && held.b == b) || (b == HeldBy::Piece(held.a) && held.b == HeldBy::Piece(a))
            };
            go.extend(kit.holds(a).iter().filter(|_| both).filter(is_it));
        }
        if !there {
            return Answer::Gone;
        }
        // What is fastened to something that has long gone isn't fastened.
        go.retain(|number| !lost.contains(number) && holds(kit, parts, fixed, *number));
        if !go.is_empty() {
            if let Some(made_of) = self.made_of.get_mut(&thing) {
                made_of.lost.append(&mut go);
            }
            if !self.waiting.contains(&thing) {
                self.waiting.push(thing);
            }
        }
        Answer::Done
    }

    /// Things that lost some of their hold and haven't fallen apart yet, as only so much is done in a step. In the order in
    /// which it is their turn.
    pub fn waiting(&self) -> Vec<Name> {
        self.waiting.iter().map(|thing| self.register.at(*thing).name).collect()
    }

    /// Which thing has this piece now. `None` if that is gone, and for a stretch, as nothing breaks a piece in two yet.
    pub fn holder_of(&self, piece: PieceName) -> Option<Name> {
        if piece.stretch != 0 {
            return None;
        }
        let mut made = self.made_of.iter().filter(|(_, made_of)| made_of.made_in == piece.made_in);
        let (holder, _) = made
            .find(|(thing, made_of)| self.parts_of(**thing).is_some_and(|there| made_of.kit.has(there, piece.piece)))?;
        Some(self.register.at(*holder).name)
    }

    /// The piece that a part of a thing's shape belongs to.
    pub(super) fn piece_at(&self, thing: Sequence, part: u32) -> Option<PieceName> {
        let MadeOf { kit, made_in, .. } = self.made_of.get(&thing)?;
        Some(PieceName { made_in: *made_in, piece: kit.piece_of(part)?, stretch: 0 })
    }

    /// Lets fall apart whoever's turn it is. Whatever finds no room for all that comes off it waits on.
    pub(super) fn fall_apart(&mut self) -> Result<(), SimError> {
        let mut work = 0;
        for thing in std::mem::take(&mut self.waiting) {
            if self.register.is_gone(thing) {
                continue;
            }
            let size = self.parts_of(thing).map_or(0, Parts::len);
            let now = self.register.is_solid(thing) && (work == 0 || work + size <= WORK);
            if !now || !self.break_up(thing)? {
                self.waiting.push(thing);
            }
            work += if now { size } else { 0 };
        }
        Ok(())
    }

    /// Gives a thing the body of what still hangs together, and the rest bodies of their own, as many as there is room for.
    /// False if that isn't all: the others stay where they are until a later step.
    fn break_up(&mut self, thing: Sequence) -> Result<bool, SimError> {
        let (Some(made_of), Some((object, _)), Some(parts)) =
            (self.made_of.get(&thing), self.object_of(thing), self.parts_of(thing))
        else {
            return Ok(true);
        };
        // One is for itself, and one to vanish if nothing stays. Its joints have moved on to the others by then. This comes
        // first, for finding out what hangs together takes long.
        let room = self.room_for_more().saturating_sub(2).min(self.physics.room()).min(LOOSE);
        if room == 0 {
            return Ok(false);
        }
        let MadeOf { kit, made_in, lost } = made_of;
        let (kit, made_in, lost, parts) = (kit.clone(), *made_in, lost.clone(), parts.clone());
        let fixed = object.body.kind == BodyKind::Static;
        let Apart { mut stays, mut loose } = kit.fall_apart(&parts, &lost, fixed);
        if loose.is_empty() {
            return Ok(true);
        }
        let all = loose.len() <= room;
        if !all {
            stays.extend(loose.drain(room..).flatten());
            stays.sort_unstable();
        }
        let parent = self.register.at(thing);
        let (name, text) = (parent.name, self.register.entry(made_in).unwrap_or(parent).text.clone());

        let weigh = |pieces: &[u32], kind: BodyKind| {
            let (mass, center) = kit.weigh_body(pieces.iter().copied(), kind);
            (mass, Some(center))
        };
        let mut number = self.register.parts().2;
        let (mut pieces, mut parts_of_loose) = (Vec::new(), Vec::new());
        for group in &loose {
            // Never the name of something that is or was there.
            while self.register.free(&format!("{text} {number}")).is_err() {
                number += 1;
            }
            let (mass, center_of_mass) = weigh(group, BodyKind::Dynamic);
            let parts = kit.parts.only(&kit.solids(group));
            parts_of_loose.push(parts.clone());
            let body = BodyDesc {
                kind: BodyKind::Dynamic,
                layer: Layer::Prop,
                shape: Shape::Parts(parts),
                // Its space is that of what it came off, so its pieces are where they always were.
                pose: Pose::IDENTITY,
                motion: Motion::default(),
                mass,
                center_of_mass,
                continuous: false,
                ..object.body
            };
            let object = Object {
                name: format!("{text} {number}"),
                body,
                float: None,
                model: None,
                ladders: Vec::new(),
                push: None,
                loose: None,
                paint: object.paint,
                pieces: object.pieces.clone(),
            };
            pieces.push(Piece { object, ladders: Vec::new(), joints: Vec::new() });
            number += 1;
        }
        // Whatever sits on a piece goes along with it.
        let group_at = |place: DVec3| {
            let piece = kit.nearest(&parts, place)?;
            loose.iter().position(|group| group.binary_search(&piece).is_ok())
        };
        for (ladder, LadderDesc { bottom, top, .. }) in object.ladders.iter().enumerate() {
            if let Some(group) = group_at((*bottom + *top) / 2.0) {
                pieces[group].ladders.push(ladder);
            }
        }
        for (joint, place) in self.joints_at(thing)? {
            if let Some(group) = group_at(place) {
                pieces[group].joints.push(Whom::Named(joint));
            }
        }

        // If nothing stays, it gets the first body only until it goes, so that what touched it hasn't landed on the others.
        let (mass, center_of_mass) = weigh(if stays.is_empty() { &loose[0] } else { &stays }, object.body.kind);
        // Of something big, what goes is found sooner than what stays.
        let left = if stays.is_empty() {
            parts_of_loose[0].clone()
        } else {
            parts.without(&kit.solids(&loose.concat()))
        };
        let to = NewBody {
            shape: Shape::Parts(left.clone()),
            mass,
            center_of_mass,
            float: None,
            lost_ladders: Vec::new(),
            lost_joints: Vec::new(),
            pieces,
        };
        let names = match self.change_to(thing, to)? {
            Answer::Changed(names) => names,
            Answer::Full => return Ok(false),
            answer => return Err(SimError::Input(format!("`{text}` can't fall apart: {answer:?}"))),
        };
        let still = |there: &Parts, fixed: bool| {
            lost.iter().copied().filter(|number| holds(&kit, there, fixed, *number)).collect::<BTreeSet<_>>()
        };
        for (born, parts) in names.into_iter().zip(&parts_of_loose) {
            let sequence = self.register.listed(&Whom::Named(born)).ok_or(PhysicsError::NotFound)?;
            let lost = still(parts, false);
            self.made_of.insert(sequence, MadeOf { kit: kit.clone(), made_in, lost });
        }
        if stays.is_empty() {
            self.vanish(&Whom::Named(name), true)?;
            self.remove_waiting()?;
        } else if let Entry::Occupied(mut made_of) = self.made_of.entry(thing) {
            made_of.get_mut().lost = still(&left, fixed);
        }
        Ok(all)
    }

    /// What the scenario, and what was born, doesn't say.
    pub(super) fn lost_pieces(&self) -> Vec<Lost> {
        let news = self
            .made_of
            .iter()
            .filter(|(thing, made_of)| made_of.made_in != self.register.at(**thing).name || !made_of.lost.is_empty());
        news.map(|(thing, MadeOf { made_in, lost, .. })| Lost {
            thing: *thing,
            made_in: *made_in,
            fastenings: lost.iter().copied().collect(),
        })
        .collect()
    }

    /// After loading a save, once every object is known again.
    pub(super) fn know_pieces(&mut self, lost: Vec<Lost>, waiting: Vec<Sequence>) -> Result<(), String> {
        let objects = self.register.entries_by_sequence().filter(|(_, entry)| entry.state != State::Gone);
        let objects: Vec<_> = objects.map(|(thing, _)| thing).collect();
        for thing in objects {
            if let Some((object, _)) = self.object_of(thing).filter(|(object, _)| object.pieces.is_some()) {
                let object = object.clone();
                self.list_pieces(&object, thing);
            }
        }
        for Lost { thing, made_in, fastenings } in lost {
            let made_of = self.made_of.get_mut(&thing).ok_or("something has pieces that can't")?;
            if fastenings.iter().any(|number| *number as usize >= made_of.kit.list.fastenings.len()) {
                return Err("something lost a hold that it never had".into());
            }
            (made_of.made_in, made_of.lost) = (made_in, fastenings.into_iter().collect());
        }
        if waiting.iter().any(|thing| !self.made_of.contains_key(thing)) {
            return Err("something waits to fall apart that can't".into());
        }
        self.waiting = waiting;
        Ok(())
    }
}

/// Whether both ends of a fastening are in the same thing, or it is on the ground.
fn holds(kit: &Kit, there: &Parts, fixed: bool, number: u32) -> bool {
    let held = &kit.list.fastenings[number as usize];
    kit.has(there, held.a) && if let HeldBy::Piece(b) = held.b { kit.has(there, b) } else { fixed }
}
