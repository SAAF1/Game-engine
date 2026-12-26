//! The limits of the physics gates in `docs/specs/SPEC-M1-sea-legs-and-iron.md`, for the scenes in `scenarios/`.
//! Loosening one needs its own pull request, approved by the owner (AGENTS.md, rule 6).

use eng_sim::{Report, Sim, SimApi, SimError};
use std::path::PathBuf;

mod lifted;
pub mod sound;

/// The scene of a gate.
pub fn scene(name: &str) -> PathBuf {
    [env!("CARGO_MANIFEST_DIR"), "scenarios", &format!("{name}.scenario.ron")].iter().collect()
}

/// One scene and what its report must show.
pub struct Gate {
    /// `scenarios/<name>.scenario.ron`.
    pub name: &'static str,
    /// What went wrong, one line each. Empty means passed.
    pub check: fn(&Report) -> Vec<String>,
    /// Why a gate that doesn't pass yet doesn't stop `cargo xtask sim`. It is still played, measured and
    /// printed as failed. Remove the reason when the gate passes.
    pub known_failure: Option<&'static str>,
    /// How long the gate has to run to count, simulated seconds. `cargo xtask sim` says so when a run was shorter.
    pub needs_s: f64,
    /// Waves only lift her, as before they also pushed: see `lifted.rs`.
    pub only_lifted: bool,
}

impl Gate {
    /// The scene, ready to play.
    pub fn load(&self) -> Result<Sim, SimError> {
        if self.only_lifted { lifted::load(&scene(self.name)) } else { Sim::load(&scene(self.name)) }
    }
}

const fn gate(name: &'static str, check: fn(&Report) -> Vec<String>) -> Gate {
    Gate { name, check, known_failure: None, needs_s: 0.0, only_lifted: false }
}

/// Gate 4 asks for 10 minutes. `cargo xtask check` plays less.
const fn ten_minutes(gate: Gate) -> Gate {
    Gate { needs_s: 600.0, ..gate }
}

/// The old scenes, which test what they always did: the deck moves exactly as before waves pushed ships.
const fn lifted(gate: Gate) -> Gate {
    Gate { only_lifted: true, ..gate }
}

pub const GATES: [Gate; 26] = [
    ten_minutes(gate("calm", calm)),
    gate("heel", heel),
    ten_minutes(gate("waves_1", waves)),
    ten_minutes(gate("waves_2", waves)),
    ten_minutes(gate("waves_3", waves)),
    ten_minutes(gate("waves_4", waves)),
    gate("volley", volley),
    gate("people", people),
    gate("people_leaned_on_1", people_leaned_on),
    gate("people_leaned_on_2", people_leaned_on),
    gate("people_leaned_on_3", people_leaned_on),
    gate("people_leaned_on_4", people_leaned_on),
    gate("people_knocked_1", people_knocked),
    gate("people_knocked_2", people_knocked),
    lifted(ten_minutes(gate("lifted_waves_1", waves))),
    lifted(ten_minutes(gate("lifted_waves_2", waves))),
    lifted(ten_minutes(gate("lifted_waves_3", waves))),
    lifted(ten_minutes(gate("lifted_waves_4", waves))),
    lifted(gate("lifted_volley", volley)),
    lifted(gate("lifted_people", people)),
    lifted(gate("lifted_people_leaned_on_1", people_leaned_on)),
    lifted(gate("lifted_people_leaned_on_2", people_leaned_on)),
    lifted(gate("lifted_people_leaned_on_3", people_leaned_on)),
    lifted(gate("lifted_people_leaned_on_4", people_leaned_on)),
    lifted(gate("lifted_people_knocked_1", people_knocked)),
    lifted(gate("lifted_people_knocked_2", people_knocked)),
];

pub fn find(name: &str) -> Option<&'static Gate> {
    GATES.iter().find(|gate| gate.name == name)
}

/// Collects the checks that failed.
#[derive(Default)]
struct Failures(Vec<String>);

impl Failures {
    /// Fails if `value` is above `limit`, or missing.
    fn at_most(&mut self, what: &str, value: impl Into<Option<f64>>, limit: f64) {
        match value.into() {
            Some(value) if value <= limit => {}
            Some(value) => self.0.push(format!("{what} is {value:.4}, above the limit of {limit}")),
            None => self.0.push(format!("{what} wasn't measured")),
        }
    }

    fn require(&mut self, fine: bool, message: impl FnOnce() -> String) {
        if !fine {
            self.0.push(message());
        }
    }

    /// The hulls a scene is about are there and afloat. Without this, a scene whose hull has no float data
    /// would have nothing to check, and pass while she sinks.
    fn afloat(&mut self, report: &Report, names: &[&str]) {
        let found: Vec<&str> = report.floats.iter().map(|hull| hull.name.as_str()).collect();
        self.require(found == names, || format!("floating hulls are {found:?}, not {names:?}"));
        for hull in &report.floats {
            // The spec gives no numbers for "bounded". The waves add up to 3.8 m, and a hull this size
            // that heels past 45 degrees or leaves the water by half its draft is out of control.
            self.at_most(&format!("{}: height above or below calm, m", hull.name), hull.max_error_m, 4.0);
            self.at_most(&format!("{}: heel, degrees", hull.name), hull.max_heel_deg, 45.0);
        }
    }

    /// The sea really moves the hulls. 3 degrees is our own number; the seas here roll them to about 12.
    fn rolling(&mut self, report: &Report) {
        for hull in &report.floats {
            self.require(hull.max_heel_deg.is_some_and(|heel| heel >= 3.0), || {
                format!("{}: heeled at most {:?} degrees, so she hardly moved", hull.name, hull.max_heel_deg)
            });
        }
    }

    /// Gate 6 in every scene with crates: none goes through the deck or the side.
    fn nothing_passes_through(&mut self, report: &Report) {
        self.require(report.props.len() == 10, || format!("{} crates, not 10", report.props.len()));
        for prop in &report.props {
            // A crate's centre is 0.4 m up when it rests. A tumbling one may dip for an instant, which the
            // overlap limit covers, but its centre never gets below the deck's surface.
            self.require(prop.lowest > 0.0, || {
                format!("{} went through the deck, down to {:.2} m", prop.name, prop.lowest)
            });
            if let Some(gone) = prop.fell_off.filter(|gone| gone.through_the_side) {
                self.0.push(format!(
                    "{} went through the side at {:.1} s, {:.2} m up",
                    prop.name, gone.at_s, gone.height
                ));
            }
        }
    }

    /// Gate 6 where crates must stay aboard: overlaps stay short too, and none goes over the side.
    fn crates_stay_on_deck(&mut self, report: &Report) {
        self.nothing_passes_through(report);
        self.at_most("99th percentile of overlap once settled, mm", report.prop_contacts.settled.p99_mm, 5.0);
        self.at_most("longest overlap above 20 mm, s", report.prop_contacts.longest_over_20mm_s, 0.25);
        for prop in report.props.iter().filter(|prop| prop.fell_off.is_some()) {
            self.0.push(format!("{} went overboard", prop.name));
        }
    }
}

/// Gate 4: rests at the calculated waterline. Gate 6: crates stay still.
fn calm(report: &Report) -> Vec<String> {
    let mut failures = Failures::default();
    failures.afloat(report, &["hull"]);
    for hull in &report.floats {
        failures.at_most(
            &format!("{}: distance from the calculated waterline, m", hull.name),
            hull.mean_error_m.map(f64::abs),
            0.15,
        );
        failures.at_most(&format!("{}: final heel, degrees", hull.name), hull.final_heel_deg, 1.0);
    }
    failures.crates_stay_on_deck(report);
    for prop in &report.props {
        failures.at_most(&format!("{}: speed across the deck, m/s", prop.name), prop.max_speed, 0.005);
    }
    failures.0
}

/// Task S2: a 20 degree heel in calm sea returns to within 1 degree of level.
fn heel(report: &Report) -> Vec<String> {
    let mut failures = Failures::default();
    failures.afloat(report, &["hull"]);
    for hull in &report.floats {
        failures.require(hull.max_heel_from_start_deg >= 19.5, || {
            format!("{}: only ever heeled {:.1} degrees, not 20", hull.name, hull.max_heel_from_start_deg)
        });
        failures.at_most(&format!("{}: final heel, degrees", hull.name), hull.final_heel_deg, 1.0);
    }
    failures.0
}

/// Gate 4: stays bounded in the test sea. A run stops by itself at the first NaN. Gate 6: no crate is lost.
fn waves(report: &Report) -> Vec<String> {
    let mut failures = Failures::default();
    failures.afloat(report, &["hull"]);
    failures.rolling(report);
    failures.crates_stay_on_deck(report);
    failures.at_most("99th percentile of overlap of moving crates, mm", report.prop_contacts.moving.p99_mm, 10.0);
    failures.0
}

/// The plank on the target hull, in that hull's space: its middle, and half its size.
pub const PLANK_MIDDLE: [f64; 3] = [-6.85, 4.2, 0.0];
pub const PLANK_HALF: [f64; 3] = [0.025, 3.0, 3.0];

/// Gate 7: 100 of 100 shots hit the plank within 10 cm of where they should.
fn volley(report: &Report) -> Vec<String> {
    let mut failures = Failures::default();
    failures.afloat(report, &["hull", "target"]);
    failures.rolling(report);
    let shots = &report.shots;
    failures.require((shots.planned, shots.launched, shots.on_target) == (100, 100, 100), || {
        format!("{} shots planned, {} fired, {} on target, not 100", shots.planned, shots.launched, shots.on_target)
    });
    for shot in &shots.shots {
        let who = format!("shot {} at {:.2} s", shot.projectile, shot.launched_at);
        failures.at_most(&format!("{who}: distance from the expected point, m"), shot.error_m, 0.10);
        let on_plank = |(object, point): &(String, [f64; 3])| {
            // Our own allowances. 5 cm in the plank's thickness, because a contact point can lie that far before
            // or behind its surface; the ship's side below sticks out 12.5 cm. 2 cm across it.
            let allowance = [0.05, 0.02, 0.02];
            object == "target" && (0..3).all(|i| (point[i] - PLANK_MIDDLE[i]).abs() <= PLANK_HALF[i] + allowance[i])
        };
        failures.require(shot.hit.as_ref().is_some_and(on_plank), || format!("{who}: hit {:?}", shot.hit));
    }
    failures.0
}

/// Gate 8 with someone who walks about. 30 m is our own number; the walks in the scene add up to about 59.
fn people(report: &Report) -> Vec<String> {
    let mut failures = Failures(standing(report));
    let walked = report.characters.iter().map(|person| person.walked_m).fold(0.0, f64::max);
    failures.require(walked >= 30.0, || format!("nobody walked further than {walked:.1} m, not 30"));
    failures.0
}

/// Gate 8 in every scene: 5 minutes in the test sea. Every stand counts, wherever it is.
fn standing(report: &Report) -> Vec<String> {
    let mut failures = Failures::default();
    failures.afloat(report, &["hull"]);
    failures.rolling(report);
    failures.nothing_passes_through(report);
    failures.require(!report.characters.is_empty(), || "nobody there".into());
    failures.require(report.seconds >= 299.9, || format!("only {:.0} s long, not 5 minutes", report.seconds));
    for person in &report.characters {
        let name = &person.name;
        // Feet sink in by about a centimetre at most; the deck is 30 cm thick.
        failures.require(person.lowest > -0.10, || {
            format!("{name} got down to {:.2} m in deck space: through the deck or overboard", person.lowest)
        });
        failures.at_most(&format!("{name}: drift in 30 s of standing, m"), person.standing_drift_m, 0.05);
        failures.require(person.standing_s > 29.9, || format!("{name} never stood for 30 s"));
    }
    failures.0
}

/// Gate 8 with a crate resting against someone. Without real contact it would prove nothing.
fn people_leaned_on(report: &Report) -> Vec<String> {
    let mut failures = Failures(people_knocked(report));
    let seconds = report.characters.iter().map(|person| person.touched_s).fold(0.0, f64::max);
    // As long as the drift is measured over.
    failures.require(seconds >= 30.0, || format!("a crate touched someone for only {seconds:.0} s, not 30"));
    failures.0
}

/// Gate 8 with crates that fall against someone and may move on.
fn people_knocked(report: &Report) -> Vec<String> {
    let mut failures = Failures(standing(report));
    let stands: usize = report.characters.iter().map(|person| person.stands_touched).sum();
    failures.require(stands > 0, || "no crate touched anyone who stood still".into());
    failures.0
}
