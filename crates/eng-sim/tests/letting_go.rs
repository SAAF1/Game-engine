//! Rule 10 of `docs/specs/BREAKING.md` against answers that somebody else worked out from springs and masses before this was
//! written: see `letting_go/README.md`.

use eng_sim::letting_go::{Member, Section, Swing, Way};
use serde::Deserialize;

#[derive(Deserialize)]
#[allow(non_camel_case_types)]
enum Size {
    round(f64),
    flat(f64, f64),
}

#[derive(Deserialize)]
struct Thing {
    name: String,
    size: Size,
    long_m: f64,
    way: Way,
    stiffness_gpa: f64,
    density_kg_m3: f64,
    strength_mpa: f64,
    load_share: f64,
    load_n: f64,
    gives_m: f64,
    #[serde(default)]
    stored_j: f64,
    #[serde(default)]
    end_speed_m_s: f64,
    #[serde(default)]
    swings_per_s: f64,
    #[serde(default)]
    places: Vec<(f64, f64)>,
}

impl Thing {
    fn member(&self) -> Member {
        let section = match self.size {
            Size::round(thick) => Section::Round(thick),
            Size::flat(wide, thick) => Section::Flat(wide, thick),
        };
        let (stiffness, density) = (self.stiffness_gpa * 1e9, self.density_kg_m3);
        Member { section, long: self.long_m, way: self.way, stiffness, density }
    }

    fn load(&self) -> f64 {
        self.member().load_at(self.strength_mpa * 1e6) * self.load_share.min(1.0)
    }

    fn near(&self, what: &str, is: f64, should: f64, of: f64) {
        assert!((is - should).abs() <= 0.25 * of + 1e-9, "{}: {what} is {is}, and should be {should}", self.name);
    }
}

fn read(text: &str) -> Vec<Thing> {
    ron::from_str(text).unwrap()
}

#[test]
fn what_is_stored_and_how_fast_an_end_springs_back() {
    let things = read(include_str!("letting_go/things.ron"));
    assert!(things.len() >= 12);
    for thing in things {
        let stored = thing.member().under(thing.load());
        thing.near("the load", thing.load(), thing.load_n, thing.load_n);
        thing.near("the give", stored.gave, thing.gives_m, thing.gives_m);
        thing.near("what is stored", stored.energy, thing.stored_j, thing.stored_j);
        thing.near("the speed", stored.speed, thing.end_speed_m_s, thing.end_speed_m_s);
    }
}

#[test]
fn what_loses_its_load_swings_back() {
    let things = read(include_str!("letting_go/swings.ron"));
    assert!(things.len() >= 5);
    for thing in things {
        let member = thing.member();
        let from = member.under(thing.load()).gave;
        let swing = Swing { from, to: 0.0, swings: member.swings(0.0) };
        thing.near("the give", from, thing.gives_m, thing.gives_m);
        thing.near("its swings", swing.swings, thing.swings_per_s, thing.swings_per_s);
        for (seconds, place) in &thing.places {
            thing.near(&format!("its place after {seconds} s"), swing.at(*seconds), *place, thing.gives_m);
        }
    }
}

#[test]
fn tearing_takes_its_share_first() {
    let plank = &read(include_str!("letting_go/things.ron"))[7];
    let stored = plank.member().under(plank.load());
    let left = stored.after(90.0);
    assert!((left.energy - (stored.energy - 90.0)).abs() < 1e-9 && left.speed < stored.speed && left.speed > 0.0);
    let nothing = plank.member().under(plank.load() / 4.0).after(90.0);
    assert_eq!((nothing.energy, nothing.speed), (0.0, 0.0));
}

#[test]
fn what_is_stiff_goes_straight() {
    let swing = Swing { from: 0.01, to: 0.002, swings: 40.0 };
    assert_eq!([swing.at(0.0), swing.at(0.01)], [0.01, 0.002]);
    assert!(swing.rests(0.0) && !Swing { swings: 2.0, ..swing }.rests(0.0));
}
