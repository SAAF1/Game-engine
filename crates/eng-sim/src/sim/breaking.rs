//! How a thing made of pieces falls apart: what lets go is noted at once, and a step gives only so many things their new
//! bodies. The others wait their turn. Blows to them are here too; what a blow does is in `blows.rs`, and what a piece
//! breaks into in `snapping.rs`.

use super::*;
use crate::blows::{Bending, Blow, End, Face, Fails, Material, Outcome, Struck};
use crate::letting_go::{Member, Stored, Way};
use crate::snapping::{Apart, Fill, Flies, Knocked, Marked, Met, Pressed, Pushed, Whole, covered, is_through};
use std::collections::btree_map::Entry;

mod cracking;

/// A step cuts one thing of any size. More only while all of them together have no more solids than this. It counts work and
/// never time, so that every replay does the same.
const WORK: usize = 4096;

/// How much comes off one thing in a step. The work for each grows with how many there are.
const LOOSE: usize = 256;

/// So many bits that were knocked out of something may lie about. Then the smallest that lies still goes, or has fallen
/// out of the world.
const BITS: usize = 200;
/// How many steps lie between two looks for that: half a second.
const TIDIES: u64 = 30;
/// What moves no faster than this lies still, m/s.
const STILL: f64 = 0.05;
/// As fast as physics lets anything turn, rad/s.
pub(super) const FASTEST_TURN: f64 = 47.0;
/// What a blow leaves must be at least so deep to count, m.
const MARK: f64 = 1e-4;
/// So often at most a blow goes on to what still stands, with what the rest left it.
const ROUNDS: usize = 8;

/// What a thing with [`Object::pieces`] is made from. Which pieces it has is in its shape.
pub(super) struct MadeOf {
    /// The thing its pieces were made in: itself, unless it came off something. See [`Runner::wholes`].
    pub made_in: Name,
    /// Fastenings between its pieces, or to the ground, that no longer hold.
    pub lost: BTreeSet<u32>,
}

/// What a blow gave to a piece, in the space of its thing. It waits until that has its new body.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Shove {
    piece: PieceName,
    /// N s.
    push: DVec3,
    place: DVec3,
    /// Nothing gets faster than what struck it, m/s.
    most: f64,
    /// Nor does it get more than this, J: what the blow has left for it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    energy: Option<f64>,
}

impl Shove {
    fn new(piece: PieceName, push: DVec3, place: DVec3, by: &Blow) -> Self {
        Self { piece, push, place, most: by.velocity.length(), energy: None }
    }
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
        self.made_of.insert(sequence, MadeOf { made_in, lost: BTreeSet::new() });
        self.wholes.insert(made_in, Whole::new(kit.clone(), made_in));
    }

    /// What something made of pieces is made from, and its solids as they are once it has its new body.
    pub(super) fn parts_of(&self, thing: Sequence) -> Option<(&MadeOf, &Whole, Parts)> {
        let made_of = self.made_of.get(&thing)?;
        let whole = self.wholes.get(&made_of.made_in)?;
        let Shape::Parts(parts) = &self.object_of(thing)?.0.body.shape else { return None };
        Some((made_of, whole, whole.now(parts)))
    }

    /// Everything that holds these pieces lets go, and everything between the two of each pair.
    pub(super) fn let_go(&mut self, whom: &Whom, pieces: &[String], between: &[(String, String)]) -> Answer {
        let Some(thing) = self.register.listed(whom) else { return Answer::Gone };
        let Some((MadeOf { lost, .. }, whole, parts)) = self.parts_of(thing) else {
            return Answer::Refused(format!("{whom} isn't made of pieces"));
        };
        let called = |name: &String| {
            whole.called(name).ok_or_else(|| Answer::Refused(format!("{whom} never had a piece called `{name}`")))
        };
        let units = pieces.iter().map(called).collect::<Result<Vec<_>, _>>();
        let pairs = between
            .iter()
            .map(|(a, b)| Ok((called(a)?, if b == eng_assets::GROUND { None } else { Some(called(b)?) })));
        let (units, pairs) = match (units, pairs.collect::<Result<Vec<_>, _>>()) {
            (Ok(units), Ok(pairs)) => (units, pairs),
            (Err(answer), _) | (_, Err(answer)) => return answer,
        };
        if !self.register.is_solid(thing) {
            return Answer::NotNow("it is away: bring it back first".into());
        }
        let has = |units: &[u32]| units.iter().any(|unit| whole.has(&parts, *unit));
        let fixed = self.is_fixed(thing);
        let mut there = false;
        let mut go = BTreeSet::new();
        for unit in units.into_iter().flatten().filter(|unit| has(&[*unit])) {
            there = true;
            go.extend(whole.holds(unit));
        }
        for (a, b) in pairs {
            let both = has(&a) && b.as_ref().map_or(fixed, |b| has(b));
            there |= both;
            let is_it = |number: &&u32| {
                let (one, other) = whole.ends(**number);
                let Some(b) = &b else { return other.is_none() };
                let ends = |a: &[u32], b: &[u32]| a.contains(&one) && other.is_some_and(|other| b.contains(&other));
                ends(&a, b) || ends(b, &a)
            };
            go.extend(a.iter().flat_map(|unit| whole.holds(*unit)).filter(|_| both).filter(is_it));
        }
        if !there {
            return Answer::Gone;
        }
        // What is fastened to something that has long gone isn't fastened.
        go.retain(|number| !lost.contains(number) && whole.is_held(&parts, fixed, *number));
        if !go.is_empty() {
            if let Some(made_of) = self.made_of.get_mut(&thing) {
                made_of.lost.append(&mut go);
            }
            self.waits(thing);
        }
        Answer::Done
    }

    fn waits(&mut self, thing: Sequence) {
        self.joints.bend_anew(thing);
        if !self.waiting.contains(&thing) {
            self.waiting.push(thing);
        }
    }

    fn is_fixed(&self, thing: Sequence) -> bool {
        self.object_of(thing).is_some_and(|(object, _)| object.body.kind == BodyKind::Static)
    }

    /// Where the fastenings that still hold this piece of a thing are, in m along it.
    fn holds_of(&self, thing: Sequence, unit: u32) -> Vec<f64> {
        let Some((made_of, whole, parts)) = self.parts_of(thing) else { return Vec::new() };
        let (fixed, stick) = (self.is_fixed(thing), whole.kit.stick(whole.piece(unit)));
        let holds = whole.holds(unit).iter().copied();
        let holds = holds.filter(|number| !made_of.lost.contains(number) && whole.is_held(&parts, fixed, *number));
        holds.map(|number| stick.place(whole.kit.list.fastenings[number as usize].at)[0]).collect()
    }

    /// The same by its name. `None` if it has broken.
    pub(super) fn held_along(&self, thing: Sequence, piece: PieceName) -> Option<Vec<f64>> {
        self.whole_of(piece).map(|(_, unit)| self.holds_of(thing, unit))
    }

    /// What a joint at this place of a thing bends, if that is a long piece that is held elsewhere.
    pub(super) fn bend_at(&self, joint: Name, thing: Sequence, place: DVec3) -> Option<Bend> {
        let (_, whole, parts) = self.parts_of(thing)?;
        let unit = whole.nearest(&parts, place)?;
        let (stick, material) = (whole.kit.stick(whole.piece(unit)), whole.kit.material(whole.piece(unit)));
        if !stick.is_long() {
            return None;
        }
        let name = (joint, self.register.at(thing).name, whole.name(unit));
        Bend::new(name, stick, whole.reach(unit), stick.place(place)[0], &self.holds_of(thing, unit), material)
    }

    /// One blow to the piece nearest to a place, and to all else that its front meets there. All of it in the thing's own
    /// space.
    pub(super) fn strike_piece(
        &mut self,
        whom: &Whom,
        place: DVec3,
        blow: Blow,
        by: Option<Name>,
    ) -> Result<Answer, SimError> {
        let Some(thing) = self.register.listed(whom) else { return Ok(Answer::Gone) };
        let Some((_, whole, parts)) = self.parts_of(thing) else {
            return Ok(Answer::Refused(format!("{whom} isn't made of pieces")));
        };
        if let Err(why) = blow.check() {
            return Ok(Answer::Refused(why));
        }
        if !self.register.is_solid(thing) {
            return Ok(Answer::NotNow("it is away: bring it back first".into()));
        }
        let flies = blow.velocity.normalize_or_zero();
        // A hair further on, so that of two that touch there it is the one that is flown into.
        let Some(unit) = whole.nearest(&parts, place + flies * 1e-3) else { return Ok(Answer::Gone) };
        let met = whole.meets(&parts, unit, place, blow, false);
        let mut all: Option<Outcome> = None;
        let mut now = blow;
        let mut units: BTreeSet<u32> = met.iter().map(|met| met.unit).collect();
        let mut held = units.clone();
        let mut cracks = BTreeMap::new();
        // What held got a push in each round that something else got through.
        let mut owed = Vec::new();
        for round in 1..=ROUNDS {
            let Some((_, whole, parts)) = self.parts_of(thing) else { break };
            let Some(first) = units.get(&unit).or(units.first()).copied() else { break };
            // What the last round left standing gets all that is left.
            let mut met = whole.meets(&parts, first, place, now, round > 1);
            met.retain(|met| units.contains(&met.unit));
            let of: f64 = met.iter().map(|met| met.blow.mass).sum();
            let mut struck = Vec::new();
            let wider = blow.high > 0.0 || met.len() > 1;
            met.iter_mut().for_each(|met| met.blow.mass *= blow.mass / of);
            // A ball bends only what no part of it gets through. What it breaks that way is still before it.
            let scars: Vec<_> = met.iter().map(|met| (met.unit, whole.scars(met.unit).to_vec())).collect();
            let made_in = whole.name(first).made_in;
            let tries = if blow.is_ball() && met.len() > 1 { &[false, true][..] } else { &[true] };
            for bends in tries {
                for met in &met {
                    let might = *bends && held.contains(&met.unit);
                    struck.extend(self.strike_unit(thing, *met, &blow, might, wider, by)?);
                }
                let gets_on = struck.iter().any(|hit| !hit.whole || hit.outcome.end == End::Through);
                if *bends || gets_on || held.is_empty() {
                    break;
                }
                struck.clear();
                let Some(whole) = self.wholes.get_mut(&made_in) else { break };
                for (unit, scars) in scars.clone() {
                    whole.unmark(unit, scars);
                }
            }
            if struck.is_empty() {
                break;
            }
            let pooled = together(&struck, &now);
            self.may_crack(thing, &struck, &now, &mut cracks);
            held = struck.iter().filter(|hit| hit.whole && !hit.ahead.is_empty()).map(|hit| hit.met.unit).collect();
            // A part of it that got through pulls the rest along, so what held that meets all that is left of it.
            let pulls = blow.high == 0.0
                && round < ROUNDS
                && struck.iter().any(|hit| hit.outcome.end == End::Through)
                && pooled.velocity.dot(flies) > 0.0
                && !held.is_empty();
            if !pulls {
                held.clear();
            }
            let knocked = if pulls {
                owed.extend(
                    struck.iter().filter(|hit| hit.whole).map(|hit| (hit.met, lost_push(&hit.met.blow, &hit.outcome))),
                );
                None
            } else {
                self.knock(thing, &struck, &now)
            };
            let loose = knocked.is_some();
            let round = knocked.unwrap_or(pooled);
            now.velocity = round.velocity;
            // What a narrow blow doesn't get through stops it. A flat front takes up all that is left
            // standing. What flies off goes on before it.
            let on = struck.iter().filter(|hit| !hit.whole || pulls || blow.high > 0.0 && !loose);
            units = on.flat_map(|hit| hit.ahead.iter().copied()).collect();
            all = Some(all.map_or(round, |all| Outcome {
                end: round.end,
                depth: all.depth.max(round.depth),
                front: all.front.max(round.front),
                back: all.back.max(round.back),
                split: all.split.max(round.split),
                velocity: round.velocity,
                taken: all.taken + round.taken,
                snaps: all.snaps || round.snaps,
            }));
            if units.is_empty() || now.velocity.dot(flies) <= 0.0 {
                break;
            }
        }
        if let Some(all) = &mut all {
            self.hand_on(thing, &owed, &blow, all);
        }
        let cracked = self.crack(thing, cracks, by)?;
        Ok(all.map_or(Answer::Gone, |all| Answer::Struck(Outcome { snaps: all.snaps || cracked, ..all })))
    }

    /// One blow to one piece. What it gives to one that stays whole is left to the caller.
    /// `all` is the whole striker, and `wider` says that it meets more than this piece.
    /// What already broke before the striker rather comes off than that it breaks again, so then it doesn't bend.
    fn strike_unit(
        &mut self,
        thing: Sequence,
        blown: Met,
        all: &Blow,
        might: bool,
        wider: bool,
        by: Option<Name>,
    ) -> Result<Option<Hit>, SimError> {
        let Met { unit, place, blow } = blown;
        let Some((made_of, whole, _)) = self.parts_of(thing) else { return Ok(None) };
        let flies = blow.velocity.normalize_or_zero();
        let material = whole.kit.material(whole.piece(unit)).clone();
        let of = whole.kit.list.pieces[whole.piece(unit) as usize].of.clone();
        let stick = *whole.kit.stick(whole.piece(unit));
        let (from, to) = whole.reach(unit);
        let (low, high) = ([from, 0.0, 0.0], [to, stick.size[1], stick.size[2]]);
        let at = stick.place(place);
        let at = [0, 1, 2].map(|i| at[i].clamp(low[i], high[i]));
        // It came in through the face that is the nearest on its way back.
        let back = |i: usize| {
            let speed = flies.dot(stick.axes[i]);
            let end = if speed > 0.0 { at[i] - low[i] } else { high[i] - at[i] };
            (speed.abs() > 1e-9).then(|| (end / speed.abs(), -speed.abs(), i, -speed.signum()))
        };
        let nearest = (0..3).filter_map(back).min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
        let (_, _, way, side) = nearest.unwrap_or((0.0, 0.0, 1, 1.0));
        let face = stick.axes[way] * side;
        let struck =
            Struck { material: &material, face, thick: high[way] - low[way], grain: stick.axes[0], long: to - from };
        let made_in = made_of.made_in;
        if way == 0 {
            // On its end. That leaves no mark yet.
            return Ok(Some(Hit::whole(blown, struck.strike(&blow).map_err(SimError::Input)?)));
        }

        // How much of its edge meets the piece, and which strips of that.
        let (across, wide, thick) = (3 - way, high[3 - way], struck.thick);
        let lies = blow.edge.normalize_or_zero().dot(stick.axes[across]).abs();
        let half = if blow.high > 0.0 {
            (blow.wide * lies + blow.high * (1.0 - lies * lies).max(0.0).sqrt()) / 2.0
        } else {
            (blow.wide / 2.0 - blow.blunt).max(0.0) * lies + blow.blunt.max(5e-4)
        };
        let (begins, ends) = ((at[across] - half).max(0.0), (at[across] + half).min(wide));
        let strips = covered(begins, ends, wide);
        let (before, behind, scar) = whole.notch(unit, at[0], face);
        let along = scar.unwrap_or(at[0]);
        // An edge is straight. It rests on the strip that is the least deep, and goes on from there. Where nothing is left it
        // meets nothing, and a strip that it hardly touches doesn't count.
        let most = strips.iter().copied().fold(0.0, f64::max).min(0.5);
        let ground = behind.map(|behind| thick - behind);
        let meets: Vec<_> =
            (0..strips.len()).filter(|i| strips[*i] >= most && ground[*i] - before[*i] >= MARK).collect();
        let share = meets.iter().map(|i| strips[*i]).sum::<f64>() / strips.iter().sum::<f64>();
        let begin = meets.iter().map(|i| before[*i]).fold(f64::INFINITY, f64::min);
        let left = meets.iter().map(|i| ground[*i]).fold(0.0, f64::max) - begin;
        // What lies beside a hole counts only if there is one.
        let gone = (0..strips.len()).any(|i| strips[i] >= most && !meets.contains(&i));
        let share = if gone { share } else { 1.0 };
        let met = (blow.wide * ((ends - begins) / (2.0 * half)).min(1.0) * share).max(1e-3);
        let meets = (!meets.is_empty()).then_some(meets);
        let Some(strikes) = meets else {
            // There is a hole already.
            let (end, velocity) = (End::Through, blow.velocity);
            let nothing =
                Outcome { end, depth: 0.0, front: 0.0, back: 0.0, split: 0.0, velocity, taken: 0.0, snaps: false };
            return Ok(Some(Hit::whole(blown, nothing)));
        };
        let mut meets = Blow { wide: met, blunt: blow.blunt.min(met / 2.0), ..blow };
        if meets.high > met {
            (meets.wide, meets.high, meets.edge) = (meets.high, met, flies.cross(blow.edge.normalize_or_zero()));
        }
        // A flat front presses where it ends, and nothing bends in front of it.
        let lies = blow.edge.normalize_or_zero().dot(stick.axes[0]).abs();
        let front = (blow.wide * lies + blow.high * (1.0 - lies * lies).max(0.0).sqrt()) / 2.0;
        let front = if blow.high > 0.0 { front } else { 0.0 };
        let bends = bends(whole, unit, way, along, front, self.holds_of(thing, unit));
        let mut bending = Bending { wide, thick, fill: stick.fills[way - 1], ..bends.bending };
        // A stone in its mortar is held all along, and too short between what holds it to bend. It cracks instead.
        let is_short = material.fails == Fails::Shatters && bending.long < 2.0 * thick;
        if !might || is_short || (!stick.is_long() && material.fails != Fails::Tears) {
            // It can't break in two, so nothing may get through it that way.
            bending.lever = 0.0;
        }
        let (mut outcome, bent) =
            Struck { thick: left, ..struck }.strike_bending(&meets, all, &bending).map_err(SimError::Input)?;
        if !might && blow.high > 0.0 && outcome.end == End::Through {
            // A flat front can't get through the bits of what it broke. It carries them along, if what holds them lets it.
            let (end, taken) = (End::Stuck, blow.energy());
            outcome = Outcome { end, depth: 0.0, back: 0.0, velocity: DVec3::ZERO, taken, snaps: false, ..outcome };
        }

        let Some(whole) = self.wholes.get_mut(&made_in) else { return Ok(None) };
        let cut = outcome.end == End::Through && !bent;
        if outcome.depth >= MARK && !bent {
            let mut deep = [0.0; 8];
            for i in strikes {
                deep[i] = if cut { ground[i] } else { (begin + outcome.depth).min(ground[i]) };
            }
            whole.mark(unit, Scar { along, face, deep });
            self.wears.insert(thing);
        }
        // What is as thick as a ball takes a piece out of it, a blade only parts it.
        let torn = Torn { material: &material, left, by_bending: bent };
        let load_and_stored = if outcome.snaps { torn.sets_free(&bending, &outcome) } else { Default::default() };
        let gap = if !cut {
            0.0
        } else if blow.is_ball() {
            // As long as the ball is wide, even where the piece itself isn't, and as much wider as it breaks out behind.
            blow.wide + (outcome.back - meets.wide).max(0.0)
        } else {
            meets.thick(left + meets.blunt) * outcome.back / meets.wide
        };
        let places = match (outcome.snaps || is_through(whole.left(unit, along)), bent) {
            (false, _) => vec![],
            (true, true) => vec![bends.place],
            (true, false) if gap >= thick / 2.0 => vec![along - gap / 2.0, along + gap / 2.0],
            (true, false) => vec![along],
        };
        // Nothing breaks off that is next to nothing, so close to an end it breaks a little further in.
        let least = whole.least(unit);
        let (first, last) = (from + least, to - least);
        let mut fits: Vec<_> = places.iter().copied().filter(|place| (first..=last).contains(place)).collect();
        if fits.is_empty() && !places.is_empty() && first <= last {
            fits.push(along.clamp(first, last));
        }
        let how = How {
            kind: BreakKind::Snap,
            velocity: blow.velocity,
            pulled: if bends.far_side { -face } else { face },
            deep: strays(&material, left, wide),
        };
        let broke = break_at(whole, unit, &fits, &how)?;
        outcome.snaps = !broke.is_empty();

        // If that covers the whole width, and it was only bent, the bits are still in the way. Not in that of an edge: it is
        // in the gap.
        let covers = bent && (wider || blow.is_ball() && blow.wide >= wide);
        let bits = broke.iter().flat_map(|snapped| snapped.into).filter(|_| covers);
        let ahead: Vec<u32> = bits.filter_map(|name| whole.unit(name)).collect();
        if broke.is_empty() {
            return Ok(Some(Hit::whole(blown, outcome)));
        }
        let Some(whole) = self.wholes.get(&made_in) else { return Ok(None) };
        // The striker drives on before it what was mostly in its way, and nothing holds that any more: the striker has gone
        // where that was. The rest gets what is left of the push.
        let mut parts: Vec<u32> =
            broke.iter().flat_map(|snapped| snapped.into).filter_map(|name| whole.unit(name)).collect();
        parts.sort_unstable();
        parts.dedup();
        let in_way = |unit: &u32| {
            let (from, to) = whole.reach(*unit);
            to.min(along + gap / 2.0) - from.max(along - gap / 2.0) > (to - from) / 2.0
        };
        let (driven, beside): (Vec<u32>, Vec<u32>) = parts.into_iter().partition(in_way);
        let (push, (load, stored)) = (lost_push(&blow, &outcome), load_and_stored);
        let on = Blow { velocity: outcome.velocity, ..blow };
        let weights: Vec<_> = driven.iter().map(|unit| (whole.name(*unit), whole.weight(*unit))).collect();
        let most = weights.iter().map(|(_, (mass, _))| mass).sum::<f64>() * on.velocity.length();
        let gets = if most > 0.0 { (push.length() / most).min(1.0) } else { 0.0 };
        let carried = 0.5 * most * on.velocity.length() * gets * gets;
        let mut shoves: Vec<_> = weights
            .into_iter()
            .map(|(name, (mass, center))| Shove::new(name, on.velocity * mass * gets, center, &on))
            .collect();
        // What is driven may take all of it.
        let all = most > 0.0 && gets < 1.0;
        let push = if all { DVec3::ZERO } else { push - shoves.iter().map(|shove| shove.push).sum::<DVec3>() };
        // What has come loose flies off with all of it. What still hangs on to something gets it only if nothing came loose,
        // as it would pass it on to what holds it.
        let lost = self.made_of.get(&thing).map(|made_of| &made_of.lost);
        let is_gone = |hold: &u32| lost.is_some_and(|lost| lost.contains(hold));
        let loose: Vec<u32> = beside.iter().copied().filter(|unit| whole.holds(*unit).iter().all(is_gone)).collect();
        let hangs = loose.is_empty();
        let takers = if hangs { beside } else { loose };
        let parts = takers.len().max(1) as f64;
        let energy = (outcome.taken - torn.takes(&bending, &outcome) - stored.energy - carried).max(0.0) / parts;
        // What still hangs on may be torn off by it. Then it goes on with the striker and with what that drives before it.
        // What is still in the way is struck once more anyway.
        let heavy = blow.mass + driven.iter().map(|unit| whole.weight(*unit).0).sum::<f64>();
        let torn_off = push.try_normalize().filter(|_| hangs && ahead.is_empty()).and_then(|way| {
            let (made_of, whole, parts) = self.parts_of(thing)?;
            let after = on.velocity.dot(way);
            let (one, other) = way.any_orthonormal_pair();
            let sides = [one * blow.wide / 2.0, other * blow.wide.max(blow.high) / 2.0];
            let places: Vec<_> = takers.iter().map(|unit| Pressed { unit: *unit, place, sides }).collect();
            let pushed = Pushed { way, mass: heavy, before: after + push.length() / heavy, after };
            let knocked = whole.knock(&parts, self.is_fixed(thing), &made_of.lost, &places, &pushed);
            Some((way, after, knocked))
        });
        let mut let_go = BTreeSet::new();
        let mut flies_off = None;
        if let Some((way, after, Knocked { lost, flies })) = torn_off {
            let_go = lost;
            flies_off = flies.map(|flies| (way, after, flies));
        }
        if let Some((way, after, Flies { units, mass: flying, speed, striker, left })) = flies_off {
            let faster = way * (striker - after);
            outcome.velocity += faster;
            outcome.taken = (blow.energy() - 0.5 * blow.mass * outcome.velocity.length_squared()).max(0.0);
            let on = Blow { velocity: outcome.velocity, ..blow };
            for (shove, unit) in shoves.iter_mut().zip(&driven) {
                shove.push += faster * whole.weight(*unit).0;
                shove.most = on.velocity.length();
            }
            let speeds = Blow { velocity: way * speed, ..blow };
            shoves.extend(units.iter().map(|unit| {
                let (mass, center) = whole.weight(*unit);
                Shove::new(whole.name(*unit), way * speed * mass, center, &speeds)
            }));
            if let Some((unit, place)) = left {
                let rest = push - faster * heavy - way * speed * flying;
                shoves.push(Shove::new(whole.name(unit), rest, place, &blow));
            }
        } else {
            shoves.extend(takers.iter().map(|unit| Shove {
                energy: Some(energy),
                ..Shove::new(whole.name(*unit), push / parts, place, &blow)
            }));
        }
        let holds: Vec<u32> = driven.iter().flat_map(|unit| whole.holds(*unit).to_vec()).collect();
        self.shoves.extend(shoves.into_iter().filter(|shove| shove.push != DVec3::ZERO));
        if let Some(made_of) = self.made_of.get_mut(&thing) {
            made_of.lost.extend(holds);
            made_of.lost.extend(let_go);
        }
        self.wears.insert(thing);
        let pose = self.bodies.get(thing).map(|body| self.physics.body(*body)).transpose()?.map(|body| body.pose);
        let pose = pose.unwrap_or(Pose::IDENTITY);
        // Two breaks at once share it.
        let stored = Stored { energy: stored.energy / broke.len() as f64, ..stored };
        for snapped in broke {
            let middle = [snapped.along, stick.size[1] / 2.0, stick.size[2] / 2.0];
            let place = (0..3).map(|i| stick.axes[i] * (stick.low[i] + middle[i])).sum();
            let (place, direction) = (pose.point_to_world(place), pose.rotation * flies);
            let of = of.clone();
            self.frame.snapped.push(SnapReport { snapped, place, direction, by, of, load, stored });
        }
        self.waits(thing);
        Ok(Some(Hit { met: blown, outcome, whole: false, ahead }))
    }

    /// Gives what was struck and is still whole its push, and knocks it loose if that is enough. Then it says how the
    /// striker goes on.
    fn knock(&mut self, thing: Sequence, struck: &[Hit], blow: &Blow) -> Option<Outcome> {
        let stands: Vec<_> = struck.iter().filter(|hit| hit.whole).collect();
        let push: DVec3 = stands.iter().map(|hit| lost_push(&hit.met.blow, &hit.outcome)).sum();
        let way = push.try_normalize()?;
        let (made_of, whole, parts) = self.parts_of(thing)?;
        let mass: f64 = stands.iter().map(|hit| hit.met.blow.mass).sum();
        let after = stands.iter().map(|hit| hit.outcome.velocity.dot(way) * hit.met.blow.mass).sum::<f64>() / mass;
        let pressed = |hit: &&Hit| {
            let Met { unit, place, blow } = hit.met;
            let (edge, other) = match blow.edge.reject_from_normalized(way).try_normalize() {
                Some(edge) if !blow.is_ball() => (edge, way.cross(edge)),
                _ => way.any_orthonormal_pair(),
            };
            let high = if blow.is_ball() { blow.wide } else { blow.high };
            Pressed { unit, place, sides: [edge * blow.wide / 2.0, other * high / 2.0] }
        };
        let places: Vec<_> = stands.iter().map(pressed).collect();
        let pushed = Pushed { way, mass, before: blow.velocity.dot(way), after };
        let Knocked { lost, flies } = whole.knock(&parts, self.is_fixed(thing), &made_of.lost, &places, &pushed);

        let mut pushes = Vec::new();
        let mut outcome = None;
        if let Some(Flies { units, mass: flying, speed, striker, left }) = flies {
            let on = Blow { velocity: way * speed, ..*blow };
            for unit in &units {
                let (mass, center) = whole.weight(*unit);
                let place = if units.len() == 1 { places[0].place } else { center };
                pushes.push((whole.name(*unit), on.velocity * mass, place, on));
            }
            // What it was torn off gets the rest.
            let given = push + way * (after - striker) * mass;
            if let Some((unit, place)) = left {
                pushes.push((whole.name(unit), given - on.velocity * flying, place, *blow));
            }
            let mut all = together(struck, blow);
            all.velocity += way * (striker - after) * mass / struck.iter().map(|hit| hit.met.blow.mass).sum::<f64>();
            all.taken = (blow.energy() - 0.5 * blow.mass * all.velocity.length_squared()).max(0.0);
            outcome = Some(all);
        } else {
            self.push_on(thing, struck);
        }
        for (name, push, place, blow) in pushes {
            self.shove(name, push, place, &blow);
        }
        if !lost.is_empty() {
            self.made_of.get_mut(&thing)?.lost.extend(lost);
            self.waits(thing);
        }
        outcome
    }

    /// Gives what held the push it got while something else beside it let the striker through. If that tears it off, it goes
    /// on with the striker.
    fn hand_on(&mut self, thing: Sequence, owed: &[(Met, DVec3)], blow: &Blow, all: &mut Outcome) {
        let Some((made_of, whole, parts)) = self.parts_of(thing) else { return };
        let fixed = self.is_fixed(thing);
        let holds = |unit: &u32| {
            let held = |number: &u32| !made_of.lost.contains(number) && whole.is_held(&parts, fixed, *number);
            whole.holds(*unit).iter().any(held)
        };
        let (mut hangs, mut pushes) = (Vec::new(), Vec::new());
        for (met, push) in owed {
            // It may have broken since.
            let mut left = Vec::new();
            whole.left_of(met.unit, &mut left);
            let mass: f64 = left.iter().map(|unit| whole.weight(*unit).0).sum();
            for unit in left {
                let (part, center) = whole.weight(unit);
                let (push, place) = (*push * (part / mass), if unit == met.unit { met.place } else { center });
                if holds(&unit) { &mut hangs } else { &mut pushes }.push((unit, push, place, *blow));
            }
        }
        let push: DVec3 = hangs.iter().map(|(_, push, ..)| push).sum();
        let mut lost = BTreeSet::new();
        if let Some(way) = push.try_normalize() {
            let (one, other) = way.any_orthonormal_pair();
            let sides = [one * blow.wide / 2.0, other * blow.wide.max(blow.high) / 2.0];
            let mut places: Vec<Pressed> = Vec::new();
            for (unit, _, place, _) in &hangs {
                if places.iter().all(|pressed| pressed.unit != *unit) {
                    places.push(Pressed { unit: *unit, place: *place, sides });
                }
            }
            let after = all.velocity.dot(way);
            let pushed = Pushed { way, mass: blow.mass, before: after + push.length() / blow.mass, after };
            let knocked = whole.knock(&parts, fixed, &made_of.lost, &places, &pushed);
            lost = knocked.lost;
            if let Some(Flies { units, mass, speed, striker, left }) = knocked.flies {
                hangs.clear();
                let on = Blow { velocity: way * speed, ..*blow };
                pushes.extend(units.iter().map(|unit| {
                    let (mass, center) = whole.weight(*unit);
                    (*unit, on.velocity * mass, center, on)
                }));
                let faster = way * (striker - after);
                if let Some((unit, place)) = left {
                    pushes.push((unit, push - on.velocity * mass - faster * blow.mass, place, *blow));
                }
                all.velocity += faster;
                all.taken = (blow.energy() - 0.5 * blow.mass * all.velocity.length_squared()).max(0.0);
            }
        }
        pushes.append(&mut hangs);
        let pushes: Vec<_> =
            pushes.into_iter().map(|(unit, push, place, by)| (whole.name(unit), push, place, by)).collect();
        for (name, push, place, by) in pushes {
            self.shove(name, push, place, &by);
        }
        if let Some(made_of) = self.made_of.get_mut(&thing).filter(|_| !lost.is_empty()) {
            made_of.lost.extend(lost);
            self.waits(thing);
        }
    }

    /// Gives what was struck and is still whole its push.
    fn push_on(&mut self, thing: Sequence, struck: &[Hit]) {
        for Hit { met, outcome, .. } in struck.iter().filter(|hit| hit.whole) {
            let Some(piece) = self.parts_of(thing).map(|(_, whole, _)| whole.name(met.unit)) else { continue };
            self.shove(piece, lost_push(&met.blow, outcome), met.place, &met.blow);
        }
    }

    fn shove(&mut self, piece: PieceName, push: DVec3, place: DVec3, by: &Blow) {
        if push != DVec3::ZERO {
            self.shoves.push(Shove::new(piece, push, place, by));
        }
    }

    /// Gives what was struck its push, once it has a body of its own.
    fn push_struck(&mut self) -> Result<(), SimError> {
        for shove in std::mem::take(&mut self.shoves) {
            let Some(thing) = self.holder_of(shove.piece).and_then(|name| self.register.listed(&Whom::Named(name)))
            else {
                continue;
            };
            if self.waiting.contains(&thing) {
                self.shoves.push(shove);
                continue;
            }
            let Some(body) = self.bodies.get(thing).copied().filter(|_| self.register.is_solid(thing)) else {
                continue;
            };
            let state = self.physics.body(body)?;
            let Some(mass) = state.mass else { continue };
            // Nothing leaves faster than what struck it came, however often it was struck.
            let way = state.pose.rotation * shove.push.normalize_or_zero();
            let most = mass * (shove.most - state.motion.linear.dot(way)).max(0.0);
            let force = way * shove.push.length().min(most);
            let point = state.pose.point_to_world(shove.place);
            let (arm, eased) = (point - state.center_of_mass, self.physics.inverse_inertia(body)?);
            let force = if let Some(energy) = shove.energy {
                // Half in moving it, half the turning that goes with it.
                let turning = arm.cross(force).dot(eased * arm.cross(force));
                let brings = 0.5 * (force.length_squared() / mass + turning);
                if brings > energy { force * (energy / brings).sqrt() } else { force }
            } else {
                force
            };
            match self.physics.add_impulse(body, ForceAt { force, point }) {
                Ok(()) => {}
                // Physics takes each push for one that turns a thing the way it turns most easily. Something long and thin
                // would spin about itself far too fast by that, even if the push goes right through its middle.
                Err(PhysicsError::Invalid(_)) => {
                    let turns = eased * arm.cross(force);
                    let Motion { linear, angular } = state.motion;
                    let motion = Motion {
                        linear: linear + force / mass,
                        angular: (angular + turns).clamp_length_max(FASTEST_TURN),
                    };
                    match self.physics.set_motion(body, motion) {
                        Ok(()) | Err(PhysicsError::Invalid(_)) => {}
                        Err(error) => return Err(error.into()),
                    }
                }
                Err(error) => return Err(error.into()),
            }
        }
        Ok(())
    }

    /// Of very many bits that were knocked out of things, the smallest that lie still go.
    fn tidy(&mut self) -> Result<(), SimError> {
        let mut bits = Vec::new();
        for (thing, made_of) in &self.made_of {
            let (Some(whole), Some((object, _))) = (self.wholes.get(&made_of.made_in), self.object_of(*thing)) else {
                continue;
            };
            let Shape::Parts(parts) = &object.body.shape else { continue };
            let name = self.register.at(*thing).name;
            if name != made_of.made_in && whole.is_bit(parts) {
                bits.push((object.body.mass, name));
            }
        }
        let mut over = bits.len().saturating_sub(BITS);
        bits.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        for (_, name) in bits {
            let Some(thing) = self.register.listed(&Whom::Named(name)).filter(|_| over > 0) else { continue };
            let Some(body) = self.bodies.get(thing) else { continue };
            // What fell out of the world never lies still.
            let still = |state: BodyState| state.motion.linear.length() <= STILL || self.lost.contains(&thing);
            if self.physics.body(*body).is_ok_and(still) {
                self.vanish(&Whom::Named(name), true)?;
                over -= 1;
            }
        }
        self.remove_waiting()
    }

    /// Tells whoever draws how the pieces look that blows have marked or broken. Only of what has changed.
    pub(super) fn show_wear(&mut self) {
        self.show_pieces();
        let wears = std::mem::take(&mut self.wears);
        if wears.is_empty() {
            return;
        }
        let mut all = std::mem::take(&mut self.frame.worn);
        let worn = Arc::make_mut(&mut all);
        worn.retain(|name, _| self.register.listed(&Whom::Named(*name)).is_some());
        for thing in &wears {
            let (Some(MadeOf { made_in, .. }), Some((object, _))) = (self.made_of.get(thing), self.object_of(*thing))
            else {
                continue;
            };
            let Shape::Parts(there) = object.body.shape.clone() else { continue };
            let (name, made_in) = (self.register.at(*thing).name, *made_in);
            let Some(now) = self.wholes.get_mut(&made_in).map(|whole| whole.worn(&there, &self.bent)) else { continue };
            if now.is_empty() {
                worn.remove(&name);
            } else if worn
                .get(&name)
                .is_none_or(|before| !before.iter().map(Arc::as_ptr).eq(now.iter().map(Arc::as_ptr)))
            {
                worn.insert(name, Arc::new(now));
            }
        }
        self.frame.worn = all;
    }

    /// Tells whoever draws which pieces a thing holds. Only of what has changed.
    fn show_pieces(&mut self) {
        for thing in std::mem::take(&mut self.parted) {
            let (Some(made_of), Some((object, _))) = (self.made_of.get(&thing), self.object_of(thing)) else {
                continue;
            };
            let Shape::Parts(there) = &object.body.shape else { continue };
            let (name, whole) = (self.register.at(thing).name, self.wholes.get(&made_of.made_in));
            let Some(whole) = whole.filter(|whole| name != made_of.made_in || !whole.is_all(there)) else { continue };
            let holds = Arc::new(whole.names_in(there));
            Arc::make_mut(&mut self.frame.pieces).insert(name, holds);
        }
    }

    /// Every break of what was made in this thing, in the order in which they happened.
    pub fn breaks(&self, made_in: Name) -> Vec<Snapped> {
        self.wholes.get(&made_in).map_or_else(Vec::new, |whole| whole.breaks.clone())
    }

    /// The piece, if it is there and hasn't broken.
    fn whole_of(&self, piece: PieceName) -> Option<(&Whole, u32)> {
        let whole = self.wholes.get(&piece.made_in)?;
        Some((whole, whole.unit(piece).filter(|unit| !whole.has_broken(*unit))?))
    }

    /// From where to where a stretch goes along the whole piece, in m from its low end. `None` if it has broken, and if there
    /// is none.
    pub fn stretch(&self, piece: PieceName) -> Option<(f64, f64)> {
        self.whole_of(piece).map(|(whole, unit)| whole.reach(unit))
    }

    /// The marks that blows have left on a piece, four at most.
    pub fn scars(&self, piece: PieceName) -> Vec<Scar> {
        self.whole_of(piece).map_or_else(Vec::new, |(whole, unit)| whole.scars(unit).to_vec())
    }

    /// The share of its section that is left there, in m along the whole piece.
    pub fn left(&self, piece: PieceName, along: f64) -> Option<f64> {
        self.whole_of(piece).map(|(whole, unit)| whole.left(unit, along))
    }

    /// Where pieces, or stretches of them, are missing that this thing was made with. For light, people and water.
    pub fn openings(&self, thing: Name) -> Vec<Opening> {
        let parts = self.register.listed(&Whom::Named(thing)).and_then(|thing| self.parts_of(thing));
        let made = parts.filter(|(made_of, ..)| made_of.made_in == thing);
        made.map_or_else(Vec::new, |(_, whole, parts)| whole.openings(&parts))
    }

    /// Things that lost some of their hold and haven't fallen apart yet, as only so much is done in a step. In the order in
    /// which it is their turn.
    pub fn waiting(&self) -> Vec<Name> {
        self.waiting.iter().map(|thing| self.register.at(*thing).name).collect()
    }

    /// Which thing has this piece, or stretch of one, now. `None` if that is gone, or has broken.
    pub fn holder_of(&self, piece: PieceName) -> Option<Name> {
        let (whole, unit) = self.whole_of(piece)?;
        let part = whole.told_by(unit)?;
        let mut made = self.made_of.iter().filter(|(_, made_of)| made_of.made_in == piece.made_in);
        let has = |thing: Sequence| {
            let shape = self.object_of(thing).map(|(object, _)| &object.body.shape);
            matches!(shape, Some(Shape::Parts(there)) if there.has(part))
        };
        let (holder, _) = made.find(|(thing, _)| has(**thing))?;
        Some(self.register.at(*holder).name)
    }

    /// The piece that a part of a thing's shape belongs to.
    pub(super) fn piece_at(&self, thing: Sequence, part: u32) -> Option<PieceName> {
        let whole = self.wholes.get(&self.made_of.get(&thing)?.made_in)?;
        Some(whole.name(whole.unit_of(part)?))
    }

    /// Lets fall apart whoever's turn it is. Whatever finds no room for all that comes off it waits on.
    pub(super) fn fall_apart(&mut self) -> Result<(), SimError> {
        let mut work = 0;
        for thing in std::mem::take(&mut self.waiting) {
            if self.register.is_gone(thing) {
                continue;
            }
            let size = self.parts_of(thing).map_or(0, |(_, _, parts)| parts.len());
            let now = self.register.is_solid(thing) && (work == 0 || work + size <= WORK);
            if !now || !self.break_up(thing)? {
                self.waiting.push(thing);
            }
            work += if now { size } else { 0 };
        }
        if !self.shoves.is_empty() {
            self.push_struck()?;
        }
        // Bits come to rest some time after they were knocked out, so this looks now and then. It goes by the step, so a
        // loaded run looks in the same ones.
        if self.made_of.len() > BITS && self.tick.is_multiple_of(TIDIES) { self.tidy() } else { Ok(()) }
    }

    /// Gives a thing the body of what still hangs together, and the rest bodies of their own, as many as there is room for.
    /// False if that isn't all: the others stay where they are until a later step.
    fn break_up(&mut self, thing: Sequence) -> Result<bool, SimError> {
        let Some((object, _)) = self.object_of(thing) else { return Ok(true) };
        let Some((MadeOf { made_in, lost }, whole, parts)) = self.parts_of(thing) else { return Ok(true) };
        // One is for itself, and one to vanish if nothing stays. Its joints have moved on to the others by then. This comes
        // first, for finding out what hangs together takes long.
        let room = self.room_for_more().saturating_sub(2).min(self.physics.room()).min(LOOSE);
        if room == 0 {
            return Ok(false);
        }
        let fixed = object.body.kind == BodyKind::Static;
        let Apart { mut stays, mut loose } = whole.fall_apart(&parts, lost, fixed);
        let Shape::Parts(before) = object.body.shape.clone() else { return Ok(true) };
        let broke = before != parts;
        if loose.is_empty() && !broke {
            return Ok(true);
        }
        let wears = !whole.breaks.is_empty() || whole.has_scars();
        let all = loose.len() <= room;
        if !all {
            stays.extend(loose.drain(room..).flatten());
            stays.sort_unstable();
        }
        let parent = self.register.at(thing);
        let (name, text) = (parent.name, self.register.entry(*made_in).unwrap_or(parent).text.clone());

        let place = |pieces: &[u32], kind: BodyKind| {
            let (mass, center) = whole.weigh_body(pieces, kind);
            (whole.shape(pieces), mass, Some(center))
        };
        let mut number = self.register.parts().2;
        let (mut pieces, mut parts_of_loose) = (Vec::new(), Vec::new());
        for group in &loose {
            // Never the name of something that is or was there.
            while self.register.free(&format!("{text} {number}")).is_err() {
                number += 1;
            }
            let (parts, mass, center_of_mass) = place(group, BodyKind::Dynamic);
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
            let piece = whole.nearest(&parts, place)?;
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

        // So does what is left of joints that broke.
        let remains = self.frame.remains.iter().enumerate().filter(|(_, remain)| remain.thing == name);
        let remains: Vec<_> = remains.filter_map(|(at, remain)| Some((at, group_at(remain.place)?))).collect();

        // If nothing stays, it gets the first body only until it goes, so that what touched it hasn't landed on the others.
        let (left, mass, center_of_mass) = place(if stays.is_empty() { &loose[0] } else { &stays }, object.body.kind);
        let to = NewBody {
            shape: Shape::Parts(left.clone()),
            mass,
            center_of_mass,
            float: None,
            lost_ladders: Vec::new(),
            lost_joints: Vec::new(),
            pieces,
        };
        let left = lost.iter().copied().filter(|number| whole.is_held(&left, fixed, *number)).collect();
        // Each only asks about its own fastenings: many little ones come off a thing that has lost many.
        let still = loose.iter().zip(&parts_of_loose).map(|(group, parts)| {
            let holds = group.iter().flat_map(|unit| whole.holds(*unit)).copied();
            holds
                .filter(|number| lost.contains(number) && whole.is_held(parts, false, *number))
                .collect::<BTreeSet<_>>()
        });
        let still: Vec<_> = still.collect();
        let made_in = *made_in;
        let names = match self.change_to(thing, to)? {
            Answer::Changed(names) => names,
            Answer::Full => return Ok(false),
            answer => return Err(SimError::Input(format!("`{text}` can't fall apart: {answer:?}"))),
        };
        for (at, group) in remains {
            Arc::make_mut(&mut self.frame.remains)[at].thing = names[group];
        }
        if let Some(whole) = self.wholes.get_mut(&made_in) {
            whole.caught_up(&before);
        }
        self.joints.bend_anew(thing);
        for (born, lost) in names.into_iter().zip(still) {
            let sequence = self.register.listed(&Whom::Named(born)).ok_or(PhysicsError::NotFound)?;
            self.made_of.insert(sequence, MadeOf { made_in, lost });
            self.parted.insert(sequence);
            if wears {
                self.wears.insert(sequence);
            }
            // It is no whole of its own.
            self.wholes.remove(&born);
        }
        self.parted.insert(thing);
        if wears {
            self.wears.insert(thing);
        }
        if stays.is_empty() {
            self.vanish(&Whom::Named(name), true)?;
            self.remove_waiting()?;
        } else if let Entry::Occupied(mut made_of) = self.made_of.entry(thing) {
            made_of.get_mut().lost = left;
        }
        Ok(all)
    }

    /// What the scenario, and what was born, doesn't say.
    pub(super) fn lost_pieces(&self) -> Vec<Lost> {
        let news = self
            .made_of
            .iter()
            .filter(|(thing, made_of)| made_of.made_in != self.register.at(**thing).name || !made_of.lost.is_empty());
        news.map(|(thing, MadeOf { made_in, lost })| Lost {
            thing: *thing,
            made_in: *made_in,
            fastenings: lost.iter().copied().collect(),
        })
        .collect()
    }

    /// What broke and has scars.
    pub(super) fn marked(&self) -> Vec<Marked> {
        let list = |made_in: &Name| {
            let (thing, _) = self.made_of.iter().find(|(_, made_of)| made_of.made_in == *made_in)?;
            self.object_of(*thing)?.0.pieces.as_ref()
        };
        self.wholes.iter().filter_map(|(made_in, whole)| whole.marked(list(made_in)?)).collect()
    }

    /// After loading a save, before any object is known again: their shapes need what broke.
    pub(super) fn know_breaks(&mut self, lost: &[Lost], marked: Vec<Marked>) -> Result<(), String> {
        for marked in marked {
            let kit = self.models.kits.get(&marked.list).ok_or("something broke whose pieces nobody knows")?;
            let (made_in, whole) = Whole::again(kit.clone(), marked)?;
            self.wholes.insert(made_in, whole);
        }
        for Lost { thing, made_in, .. } in lost {
            self.made_of.insert(*thing, MadeOf { made_in: *made_in, lost: BTreeSet::new() });
        }
        Ok(())
    }

    /// Gives an object from a save its solids again.
    pub(super) fn fit_again(&self, name: Name, object: &mut Object) -> Result<(), String> {
        let thing = self.register.listed(&Whom::Named(name));
        let made_in = thing.and_then(|thing| self.made_of.get(&thing)).map_or(name, |made_of| made_of.made_in);
        if let (Some(whole), Shape::Parts(parts)) = (self.wholes.get(&made_in), &object.body.shape) {
            object.body.shape = Shape::Parts(whole.known(parts)?);
            return Ok(());
        }
        match self.models.fit(object) {
            // Old news of something that has gone. Nobody knows any more how it was cut.
            Err(_) if thing.is_none() => Ok(()),
            fits => fits.map_err(|why| format!("{why:?}")),
        }
    }

    /// After loading a save, once every object is known again.
    pub(super) fn know_pieces(&mut self, lost: Vec<Lost>, waiting: Vec<Sequence>) -> Result<(), String> {
        let objects = self.register.entries_by_sequence().filter(|(_, entry)| entry.state != State::Gone);
        let objects: Vec<_> = objects.map(|(thing, _)| thing).collect();
        for thing in objects {
            if let Some((object, _)) = self.object_of(thing).filter(|(object, _)| object.pieces.is_some()) {
                let made_in = self.register.at(thing).name;
                // Those that came off something, or broke, are known already.
                if !self.made_of.contains_key(&thing) && self.wholes.contains_key(&made_in) {
                    self.made_of.insert(thing, MadeOf { made_in, lost: BTreeSet::new() });
                } else if !self.made_of.contains_key(&thing) {
                    let object = object.clone();
                    self.list_pieces(&object, thing);
                }
            }
        }
        // Some that came off a thing that never broke are all that is left of it.
        for Lost { thing, made_in, .. } in &lost {
            if !self.wholes.contains_key(made_in) {
                let list = self.object_of(*thing).and_then(|(object, _)| object.pieces.as_ref());
                let kit = list.and_then(|list| self.models.kits.get(list)).ok_or("something has pieces that can't")?;
                self.wholes.insert(*made_in, Whole::new(kit.clone(), *made_in));
            }
        }
        for Lost { thing, made_in, fastenings } in lost {
            let made_of = self.made_of.get_mut(&thing).ok_or("something has pieces that can't")?;
            let all = self.wholes.get(&made_in).map_or(0, |whole| whole.kit.list.fastenings.len());
            if fastenings.iter().any(|number| *number as usize >= all) {
                return Err("something lost a hold that it never had".into());
            }
            (made_of.made_in, made_of.lost) = (made_in, fastenings.into_iter().collect());
        }
        if waiting.iter().any(|thing| !self.made_of.contains_key(thing)) {
            return Err("something waits to fall apart that can't".into());
        }
        self.waiting = waiting;
        let mut wholes = std::mem::take(&mut self.wholes);
        for (made_in, whole) in wholes.iter_mut().filter(|(_, whole)| whole.has_broken_any()) {
            let things = self.made_of.iter().filter(|(_, made_of)| made_of.made_in == *made_in);
            let shapes = things.filter_map(|(thing, _)| Some(&self.object_of(*thing)?.0.body.shape));
            let shapes = shapes.filter_map(|shape| if let Shape::Parts(there) = shape { Some(there) } else { None });
            whole.still_has(&shapes.collect::<Vec<_>>());
        }
        self.wholes = wholes;
        self.wears = self.made_of.keys().copied().collect();
        self.parted = self.wears.clone();
        self.show_wear();
        Ok(())
    }
}

/// A blow that broke a piece.
struct Torn<'a> {
    material: &'a blows::Material,
    /// How thick it still was there, m.
    left: f64,
    /// Whether all of that was torn. Otherwise some of it was cut.
    by_bending: bool,
}

impl Torn<'_> {
    /// The push at which it broke, N, and what the bend sets free once tearing has taken its part.
    fn sets_free(&self, bending: &Bending, outcome: &Outcome) -> (f64, Stored) {
        let material = self.material;
        let Bending { wide, thick, lever, long, bears, fill } = *bending;
        let share = self.share(bending, outcome);
        if lever <= 0.0 || share < blows::LEAST {
            return Default::default();
        }
        // The same bend as in a stick that is held at one end, but it may go on to the other side.
        let member = Member {
            section: fill.section(wide, thick),
            long: lever,
            way: Way::End,
            stiffness: material.stiffness * 1e9,
            density: material.density,
        };
        let load = member.load_at(material.strength.bending * 1e6) * bears;
        let Stored { energy, gave, speed } = member.under(load);
        let energy = (energy * long / lever * share).min(outcome.taken);
        let stored = Stored { energy, gave: gave * long / lever, speed };
        (load * share, stored.after(self.takes(bending, outcome)))
    }

    /// What tearing it took, J. Not what cutting it took.
    fn takes(&self, bending: &Bending, outcome: &Outcome) -> f64 {
        self.material.toughness.across * bending.wide * self.left * self.share(bending, outcome) * bending.fill.area
    }

    /// How much of it tore. What a blow cuts through holds nothing by then.
    fn share(&self, bending: &Bending, outcome: &Outcome) -> f64 {
        if self.by_bending { 1.0 } else { (1.0 - outcome.front / bending.wide).max(0.0) }
    }
}

/// How a piece breaks, whatever did it.
struct How {
    kind: BreakKind,
    velocity: DVec3,
    /// The side that was pulled.
    pulled: DVec3,
    /// How far it splinters, where there is room, m.
    deep: f64,
}

/// How far the ends of what broke are uneven, m. `thick` is what tore, and `wide` how far the break goes across.
fn strays(material: &Material, thick: f64, wide: f64) -> f64 {
    let times = match material.fails {
        Fails::Splits => 3.0,
        Fails::Tears => 1.0,
        Fails::Dents => 0.2,
        // A crack in a pane wanders across all of it, however thin that is.
        Fails::Shatters if material.inside.face == Face::Shards => return 0.12 * thick.max(wide),
        Fails::Shatters => 0.1,
    };
    times * thick
}

/// Breaks a piece at some places along it, the lowest first. Gives the breaks that there was room for.
fn break_at(whole: &mut Whole, unit: u32, places: &[f64], how: &How) -> Result<Vec<Snapped>, SimError> {
    let (mut next, mut broke) = (unit, Vec::new());
    for &along in places {
        let (from, to) = whole.reach(next);
        let seed = load::checksum(&format!("{:?} {along:?} {:?}", whole.name(next), how.velocity));
        let snapped = Snapped {
            kind: how.kind,
            piece: whole.name(next),
            into: [whole.name(next); 2],
            along,
            slant: ((seed % 1000) as f64 / 999.0 - 0.5) * 0.6,
            pulled: how.pulled,
            splinters: how.deep.min((along - from).min(to - along).max(0.0) / 2.0),
            seed,
            notches: [None; 2],
        };
        if let Some([_, above]) = whole.snap(next, snapped).map_err(SimError::Input)? {
            broke.extend(whole.breaks.last().copied());
            next = whole.unit(above).unwrap_or(next);
        }
    }
    Ok(broke)
}

/// What a striker lost to what it struck, N s.
fn lost_push(blow: &Blow, outcome: &Outcome) -> DVec3 {
    (blow.velocity - outcome.velocity) * blow.mass
}

/// How a striker goes on that met several pieces at once, each with a part of it. Its parts hang together.
fn together(struck: &[Hit], blow: &Blow) -> Outcome {
    if let [hit] = struck {
        return hit.outcome;
    }
    let most = |of: fn(&Outcome) -> f64| struck.iter().map(|hit| of(&hit.outcome)).fold(0.0, f64::max);
    let mass: f64 = struck.iter().map(|hit| hit.met.blow.mass).sum();
    let velocity = struck.iter().map(|hit| hit.outcome.velocity * hit.met.blow.mass).sum::<DVec3>() / mass;
    let holds = struck.iter().map(|hit| hit.outcome.end).find(|end| *end != End::Through);
    Outcome {
        end: holds.unwrap_or(End::Through),
        depth: most(|outcome| outcome.depth),
        front: most(|outcome| outcome.front),
        back: most(|outcome| outcome.back),
        split: most(|outcome| outcome.split),
        velocity,
        taken: (blow.energy() - 0.5 * blow.mass * velocity.length_squared()).max(0.0),
        snaps: struck.iter().any(|hit| hit.outcome.snaps),
    }
}

/// What a blow did to one piece.
struct Hit {
    met: Met,
    outcome: Outcome,
    whole: bool,
    /// What of it the striker still has before it.
    ahead: Vec<u32>,
}

impl Hit {
    fn whole(met: Met, outcome: Outcome) -> Self {
        let ahead = if outcome.end == End::Through { vec![] } else { vec![met.unit] };
        Self { met, outcome, whole: true, ahead }
    }
}

/// How a push at a place bends a piece, and where that would break it.
struct Bends {
    bending: Bending,
    place: f64,
    /// Whether the side away from the push is pulled there.
    far_side: bool,
}

/// `along` is where the push is, `front` how far it reaches to both sides, and `hold` what holds the piece.
fn bends(whole: &Whole, unit: u32, way: usize, along: f64, front: f64, hold: Vec<f64>) -> Bends {
    let (from, to) = whole.reach(unit);
    let below = hold.iter().copied().filter(|hold| *hold <= along).reduce(f64::max);
    let above = hold.iter().copied().filter(|hold| *hold > along).reduce(f64::min);
    let arm = |far: f64| (far - front).max(0.0);
    let lever =
        |a: f64, b: f64| if front > 0.0 { arm(a) * arm(b) / (arm(a) + arm(b)).max(1e-9) } else { a * b / (a + b) };
    // Held on both sides it bends most at the push. Held by nothing, its own weight holds it back. Held on one side, it
    // bends most where it is held.
    let (ends, most, one) = match (below, above) {
        (Some(a), Some(b)) => ((a, b), lever(along - a, b - along), None),
        (None, None) => ((from, to), lever(along - from, to - along) / 2.0, None),
        (Some(a), None) => ((a, along), arm(along - a), Some(a)),
        (None, Some(b)) => ((along, b), arm(b - along), Some(b)),
    };
    let moment = |at: f64| {
        let arm = if one.is_some() || at > along { ends.1 - along } else { along - ends.0 };
        let arm = if let Some(hold) = one { (along - hold).abs() } else { arm };
        if !(ends.0..=ends.1).contains(&at) || arm <= 0.0 {
            return 0.0;
        }
        let near = 1.0 - (at - along).abs() / arm;
        most * if one.is_some() { 1.0 - near } else { near }
    };
    let weakest = |place: f64| (moment(place), whole.bears(unit, place, way).max(1e-6), place);
    let places = whole.scars(unit).iter().map(|scar| scar.along);
    let all = [one.unwrap_or(along)].into_iter().chain(places).map(weakest);
    let worst = all.reduce(|a, b| if b.0 / b.1 > a.0 / a.1 { b } else { a });
    let (lever, bears, place) = worst.unwrap_or((0.0, 1.0, along));
    let bending = Bending { wide: 0.0, thick: 0.0, lever, long: ends.1 - ends.0, bears, fill: Fill::BOX };
    Bends { bending, place, far_side: one.is_none() }
}
