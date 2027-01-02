//! Joints between two objects, as a scenario writes them and as a [`Frame`] shows them. See `docs/specs/JOINTS.md`.

use crate::letting_go::{Member, Section, Stored, Way};
use crate::*;
use std::collections::BTreeMap;
use std::f64::consts::PI;

/// How far apart, metres, and how far turned, radians, two ends may be and still be tied together again.
const FITS: (f64, f64) = (0.02, 2.0 * PI / 180.0);

/// Holds two objects together. At least one of them has to be loose.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Joint {
    /// No thing and no other joint is called this.
    pub name: String,
    pub a: Whom,
    pub b: Whom,
    /// Where it sits, as seen from `a`. Its place on `b` follows from how the two stand when it is made.
    pub at: DVec3,
    pub kind: Tie,
    /// How hard a hinge is to turn, N m: also its brake and its latch. It doesn't act while a drive is on.
    #[serde(default, skip_serializing_if = "is_none")]
    pub grip: f64,
    /// What turns a hinge.
    #[serde(default, skip_serializing_if = "Turns::is_off")]
    pub drive: Turns,
    /// The most the drive turns with, N m.
    #[serde(default, skip_serializing_if = "is_none")]
    pub effort: f64,
    /// Pulled or bent harder than this, on average over a step, it is gone. `None` never breaks.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub strength: Option<Strength>,
    /// Whether the two still push each other. If not said: ropes yes, all others no.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub touch: Option<bool>,
    /// What it is made of. Without it nobody knows how it springs back, and a rope gives as much as its `gives` says.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub made: Option<Made>,
}

/// What a joint is made of, for how it gives under a load and springs back once that is gone.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Made {
    /// A file in the scenario's `materials` folder, such as `hemp`.
    pub of: String,
    pub section: Section,
    /// How much of it carries the load, m. A rope is as long as it says already.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub long: Option<f64>,
    /// A rope is always pulled.
    #[serde(default, skip_serializing_if = "Way::is_pulled")]
    pub way: Way,
}

/// [`Made`] with its material looked up.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stuff {
    pub of: String,
    pub member: Member,
    /// What it takes to tear it apart, J.
    pub tearing: f64,
}

pub(crate) fn is_none(number: &f64) -> bool {
    *number == 0.0
}

/// What a joint lets its two things do. How they stand when it is made is 0.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Tie {
    /// They turn about a line.
    Hinge {
        /// As seen from `a`.
        axis: DVec3,
        /// From where to where in degrees, with 0 between them and half a turn at most each way. `None` is a wheel.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        limits: Option<(f64, f64)>,
    },
    /// They turn every way.
    Ball,
    /// They don't move at all. What never parts should be one object: that costs nothing.
    Fixed,
    /// Two places are at most so far apart, in metres. It never pushes.
    Rope {
        /// The place on `b`, as seen from there.
        to: DVec3,
        longest: f64,
        /// By how much of its length it stretches when it is about to break. One without a strength doesn't.
        #[serde(default = "a_little")]
        gives: f64,
    },
}

fn a_little() -> f64 {
    0.03
}

/// What turns a hinge: `b` as seen from `a`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Turns {
    #[default]
    Off,
    /// Degrees per second.
    Speed(f64),
    /// Goes to this many degrees as fast as it can and holds there, if its effort is enough. With little to spare it swings
    /// past by up to 6. To go slowly, send a near place in each step.
    Place(f64),
}

impl Turns {
    fn is_off(&self) -> bool {
        *self == Self::Off
    }

    pub(crate) fn is_finite(self) -> bool {
        match self {
            Self::Off => true,
            Self::Speed(number) | Self::Place(number) => number.is_finite(),
        }
    }
}

impl From<Turns> for Drive {
    fn from(turns: Turns) -> Self {
        match turns {
            Turns::Off => Self::Off,
            Turns::Speed(speed) => Self::Speed(speed.to_radians()),
            Turns::Place(angle) => Self::Place(angle.to_radians()),
        }
    }
}

/// A joint that holds, see [`Frame::joints`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Tied {
    pub name: Name,
    pub text: String,
    /// Which two things, and where on each, as seen from it. A hinge turns about the x axis of these places.
    pub ends: [(Name, Pose); 2],
    /// In radians.
    pub kind: JointKind,
    pub strength: Option<Strength>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub made: Option<Stuff>,
}

/// How a joint is doing, see [`Frame::strained`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Strained {
    /// How far a hinge is turned, radians. 0 for all others.
    pub open: f64,
    /// How hard one with a strength held.
    pub held: Held,
}

/// A joint has gone without anybody asking for it, or was cut: see [`Frame::broken`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Break {
    pub name: Name,
    pub text: String,
    /// Its two things.
    pub between: [Name; 2],
    /// In the world: on the first of them, or along a rope that was cut or that says what it is made of.
    pub place: DVec3,
    /// The way the second was pulled from the first, with length 1. 0 if nothing pulled it.
    pub direction: DVec3,
    pub held: Held,
    pub why: Why,
    /// Its material, if the joint said so.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub of: Option<String>,
    /// What was in it and is free now, without what tearing took. One without a strength isn't measured, so it has nothing.
    #[serde(default, skip_serializing_if = "Stored::is_nothing")]
    pub stored: Stored,
    /// Who or what cut it, if anybody knows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<Name>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Why {
    /// It was pulled or bent too hard.
    TooHard,
    /// See [`Event::Cut`].
    Cut,
    /// One of the two was away, and came back where the joint doesn't reach.
    Apart,
    /// Physics can't hold it any more where it is, such as too far from what is left of its thing.
    Refused(String),
}

impl Joint {
    /// For two bodies that stand like this.
    pub(crate) fn between(&self, a: (BodyId, Pose), b: (BodyId, Pose)) -> Result<JointDesc, String> {
        let &Self { at, grip, effort, strength, .. } = self;
        let drive = self.drive.into();
        let mut axis = DVec3::X;
        let kind = match self.kind {
            Tie::Hinge { axis: about, limits } => {
                axis = about.try_normalize().ok_or("`axis` needs a length, such as (0.0, 1.0, 0.0)")?;
                let limits = limits.map(|(from, to)| (from.to_radians(), to.to_radians()));
                JointKind::Hinge { limits, grip, drive, effort }
            }
            _ if grip != 0.0 || effort != 0.0 || !self.drive.is_off() => {
                return Err("only a hinge has a `grip`, a `drive` or an `effort`".into());
            }
            Tie::Ball => JointKind::Ball,
            Tie::Fixed => JointKind::Fixed,
            Tie::Rope { longest, gives, .. } => JointKind::Rope { longest, gives },
        };
        let mut ends = JointEnd::both(a, b, at, axis);
        if let Tie::Rope { to, .. } = self.kind {
            ends[1].place.position = to;
        }
        Ok(JointDesc { ends, kind, strength, touch: self.touches() })
    }

    /// What it is made of, with its material.
    pub(crate) fn stuff(&self, materials: &BTreeMap<String, blows::Material>) -> Result<Option<Stuff>, String> {
        let Some(Made { of, section, long, way }) = &self.made else { return Ok(None) };
        let material = materials.get(of).ok_or_else(|| format!("nobody knows the material `{of}`"))?;
        let long = if let Tie::Rope { longest, .. } = self.kind { Some(longest) } else { *long };
        let member = Member {
            section: *section,
            long: long.ok_or("`made` needs to say how `long` it is")?,
            way: *way,
            stiffness: material.stiffness * 1e9,
            density: material.density,
        };
        // What is pulled bears its material's strength and no more. Else a thread could hold what a rope does, and fly off
        // at any speed.
        let bears = member.load_at(material.strength.bending * 1e6);
        if let (Way::Pulled, Some(strength)) = (way, &self.strength)
            && strength.pull > bears
        {
            let (name, pull) = (&self.name, strength.pull);
            return Err(format!("joint `{name}`: {of} as thick as {section:?} bears {bears:.3} N, not {pull} N"));
        }
        Ok(Some(Stuff { of: of.clone(), member, tearing: material.toughness.across * section.area() }))
    }

    pub(crate) fn touches(&self) -> bool {
        self.touch.unwrap_or(matches!(self.kind, Tie::Rope { .. }))
    }

    /// What is wrong with it, whatever it joins. `loose` says which of the two can be pushed.
    pub(crate) fn check(&self, loose: [bool; 2], say: &mut dyn FnMut(&'static str, String)) {
        let mut wrong = |field, why: String| say(field, format!("joint `{}`: {why}", self.name));
        if self.name.is_empty() {
            wrong("name", "it needs a `name`".into());
        }
        if self.a == self.b {
            wrong("b", "`a` and `b` must be two different objects".into());
        }
        if !self.at.is_finite() {
            wrong("at", "`at` must be finite numbers".into());
            return;
        }
        if let Some(Made { section, long, way, .. }) = &self.made {
            let rope = matches!(self.kind, Tie::Rope { .. });
            let fine = |number: f64| number > 0.0 && number.is_finite();
            if !section.is_sound() {
                wrong("section", format!("nothing is as thick as {section:?}"));
            }
            if rope && (long.is_some() || *way != Way::Pulled) {
                wrong("made", "a rope is pulled, and its `longest` says how long it is".into());
            }
            if !rope && !long.is_some_and(fine) {
                wrong("made", "`made` needs to say how `long` it is, in metres".into());
            }
        }
        let stand = |body| (BodyId(body), Pose::IDENTITY);
        let desc = self.between(stand(0), stand(1));
        if let Err(why) = desc.and_then(|desc| desc.check(loose).map_err(|error| error.to_string())) {
            wrong("kind", why);
        }
    }
}

/// Whether a joint can hold two bodies that stand like this without a jerk: only what its kind holds fast is asked.
pub(crate) fn fits(desc: &JointDesc, stand: [Pose; 2]) -> bool {
    let [a, b] = [0, 1].map(|end| {
        let (pose, place) = (stand[end], desc.ends[end].place);
        (pose.point_to_world(place.position), pose.rotation * place.rotation)
    });
    let (apart, turned) = (a.0.distance(b.0), a.1.inverse() * b.1);
    let (near, alike) = FITS;
    let angle = |of: DQuat| 2.0 * of.xyz().length().atan2(of.w.abs());
    match desc.kind {
        JointKind::Hinge { limits, .. } => {
            let open = 2.0 * turned.x.atan2(turned.w);
            let open = if open.abs() > PI { open - open.signum() * 2.0 * PI } else { open };
            let within = limits.is_none_or(|(least, most)| (least - alike..=most + alike).contains(&open));
            apart <= near && (turned * DVec3::X).angle_between(DVec3::X) <= alike && within
        }
        JointKind::Ball => apart <= near,
        JointKind::Fixed => apart <= near && angle(turned) <= alike,
        JointKind::Rope { longest, gives } => {
            let gives = if desc.strength.is_some() { gives } else { 0.0 };
            apart <= longest * (1.0 + gives) + near
        }
    }
}

/// What a joint held when it let go, with nothing taken off for tearing. Its load is the one at that moment, but never more
/// than it can hold: a jerk is over before more than that is in it.
pub(crate) fn stored(kind: &JointKind, strength: Option<&Strength>, made: Option<&Stuff>, held: &Held) -> Stored {
    let Some(strength) = strength else { return Stored::default() };
    let pull = held.pull.min(strength.pull);
    match (made, kind) {
        (Some(Stuff { member, .. }), _) => {
            let bent = strength.bend.and_then(|most| member.bent_by(held.bend.min(most)));
            member.under(bent.unwrap_or(pull))
        }
        (None, JointKind::Rope { longest, gives }) => {
            let gave = longest * gives * pull / strength.pull;
            Stored { energy: pull * gave / 2.0, gave, speed: 0.0 }
        }
        _ => Stored::default(),
    }
}

/// Joints that come with a thing have to be joints of that thing.
pub(crate) fn not_on(joint: &Joint, object: &str) -> String {
    format!("the joint `{}` must have `{object}` as one of its two things, and only as one", joint.name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_a_joint_holds_fast_has_to_fit() {
        let hinge = Tie::Hinge { axis: DVec3::Y, limits: Some((-10.0, 90.0)) };
        let rope = Tie::Rope { to: DVec3::ZERO, longest: 2.0, gives: 0.03 };
        let fits = |kind, strength, to: Pose| {
            let (a, b) = (Whom::from("a"), Whom::from("b"));
            let joint = Joint {
                name: "j".into(),
                a,
                b,
                at: DVec3::X,
                kind,
                grip: 0.0,
                drive: Turns::Off,
                effort: 0.0,
                strength,
                touch: None,
                made: None,
            };
            // Both turned, so that nothing holds only for a post that stands straight.
            let post = Pose { position: DVec3::new(5.0, 1.0, 2.0), rotation: DQuat::from_rotation_z(1.0) };
            let at = |p: Pose| Pose { position: post.point_to_world(p.position), rotation: post.rotation * p.rotation };
            let before = at(Pose { position: DVec3::X, rotation: DQuat::from_rotation_x(0.3) });
            let desc = joint.between((BodyId(0), post), (BodyId(1), before)).unwrap();
            super::fits(&desc, [post, at(Pose { rotation: to.rotation * DQuat::from_rotation_x(0.3), ..to })])
        };
        let turned = |x: f64, y: f64, rotation| Pose { position: DVec3::new(x, y, 0.0), rotation };
        let about_y = |degrees: f64| DQuat::from_rotation_y(degrees.to_radians());
        let about_x = |degrees: f64| DQuat::from_rotation_x(degrees.to_radians());
        for (kind, strong, to, should) in [
            (hinge, false, turned(1.0, 0.0, about_y(85.0)), true),
            (hinge, false, turned(1.0, 0.0, about_y(-11.0)), true),
            (hinge, false, turned(1.0, 0.0, about_y(-85.0)), false),
            (hinge, false, turned(1.0, 0.0, about_x(5.0)), false),
            (hinge, false, turned(1.0, 0.03, DQuat::IDENTITY), false),
            (Tie::Ball, false, turned(1.0, 0.01, about_x(70.0)), true),
            (Tie::Ball, false, turned(1.1, 0.0, DQuat::IDENTITY), false),
            (Tie::Fixed, false, turned(1.01, 0.0, about_x(1.0)), true),
            (Tie::Fixed, false, turned(1.0, 0.0, about_x(3.0)), false),
            (rope, true, turned(1.0, 2.05, about_x(120.0)), true),
            (rope, false, turned(1.0, 2.05, about_x(120.0)), false),
        ] {
            let strength = strong.then_some(Strength { pull: 10.0, bend: None });
            assert_eq!(fits(kind, strength, to), should, "{kind:?} at {to:?}");
        }
    }
}
