//! The limits of the physics gates in `docs/specs/SPEC-M1-sea-legs-and-iron.md`, for the scenes in `scenarios/gates/`.
//! Loosening one needs its own pull request, approved by the owner (AGENTS.md, rule 6).

use crate::Report;

/// One scene and what its report must show.
pub struct Gate {
    /// `scenarios/gates/<name>.scenario.ron`.
    pub name: &'static str,
    /// What went wrong, one line each. Empty means passed.
    pub check: fn(&Report) -> Vec<String>,
    /// Why a gate that doesn't pass yet doesn't stop `cargo xtask sim`. It is still played, measured and
    /// printed as failed. Remove the reason when the gate passes.
    pub known_failure: Option<&'static str>,
}

const fn gate(name: &'static str, check: fn(&Report) -> Vec<String>) -> Gate {
    Gate { name, check, known_failure: None }
}

const fn person_gate(name: &'static str, check: fn(&Report) -> Vec<String>) -> Gate {
    Gate { known_failure: Some("waits for task P2, a person on a moving deck"), ..gate(name, check) }
}

pub const GATES: [Gate; 14] = [
    gate("calm", calm),
    gate("heel", heel),
    gate("waves_1", waves),
    gate("waves_2", waves),
    gate("waves_3", waves),
    gate("waves_4", waves),
    gate("volley", volley),
    person_gate("people", people),
    person_gate("people_leaned_on_1", people_leaned_on),
    person_gate("people_leaned_on_2", people_leaned_on),
    person_gate("people_leaned_on_3", people_leaned_on),
    person_gate("people_leaned_on_4", people_leaned_on),
    person_gate("people_knocked_1", people_knocked),
    person_gate("people_knocked_2", people_knocked),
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

    /// Gate 6 in every scene: overlaps stay short, and no crate goes through the deck or over the side.
    fn crates_stay_on_deck(&mut self, report: &Report) {
        self.require(report.props.len() == 10, || format!("{} crates, not 10", report.props.len()));
        self.at_most("99th percentile of overlap once settled, mm", report.prop_contacts.settled.p99_mm, 5.0);
        self.at_most("longest overlap above 20 mm, s", report.prop_contacts.longest_over_20mm_s, 0.25);
        for prop in &report.props {
            // A crate's centre is 0.4 m up when it rests. A tumbling one may dip for an instant, which the
            // overlap limit covers, but its centre never gets below the deck's surface.
            self.require(prop.lowest > 0.0, || {
                format!("{} got down to {:.2} m in deck space: through the deck or overboard", prop.name, prop.lowest)
            });
        }
    }
}

/// Gate 4: rests at the calculated waterline. Gate 6: crates stay still.
fn calm(report: &Report) -> Vec<String> {
    let mut failures = Failures::default();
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
    for hull in &report.floats {
        failures.at_most(&format!("{}: final heel, degrees", hull.name), hull.final_heel_deg, 1.0);
    }
    failures.0
}

/// Gate 4: stays bounded in the test sea. A run stops by itself at the first NaN. Gate 6: no crate is lost.
fn waves(report: &Report) -> Vec<String> {
    let mut failures = Failures::default();
    for hull in &report.floats {
        // The spec gives no numbers for "bounded". The waves add up to 1.9 m, and a hull this size
        // that heels past 45 degrees or leaves the water by half its draft is out of control.
        failures.at_most(&format!("{}: height above or below calm, m", hull.name), hull.max_error_m, 4.0);
        failures.at_most(&format!("{}: heel, degrees", hull.name), hull.max_heel_deg, 45.0);
    }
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
    let shots = &report.shots;
    failures.require((shots.planned, shots.fired, shots.on_target) == (100, 100, 100), || {
        format!("{} shots planned, {} fired, {} on target, not 100", shots.planned, shots.fired, shots.on_target)
    });
    for shot in &shots.shots {
        let who = format!("shot {} at {:.2} s", shot.projectile, shot.fired_at);
        failures.at_most(&format!("{who}: distance from the expected point, m"), shot.error_m, 0.10);
        let on_plank = |(object, point): &(String, [f64; 3])| {
            // 2 cm for the ball's depth at contact. The ship's side below the plank sticks out 12.5 cm further.
            object == "target" && (0..3).all(|i| (point[i] - PLANK_MIDDLE[i]).abs() <= PLANK_HALF[i] + 0.02)
        };
        failures.require(shot.hit.as_ref().is_some_and(on_plank), || format!("{who}: hit {:?}", shot.hit));
    }
    failures.0
}

/// Gate 8: people stand and walk for 5 minutes in the test sea. Every stand counts, wherever it is.
fn people(report: &Report) -> Vec<String> {
    let mut failures = Failures::default();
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

/// The same with a crate resting against someone. Without real contact it would prove nothing.
fn people_leaned_on(report: &Report) -> Vec<String> {
    let mut failures = Failures(people_knocked(report));
    let seconds = report.characters.iter().map(|person| person.touched_s).fold(0.0, f64::max);
    // As long as the drift is measured over.
    failures.require(seconds >= 30.0, || format!("a crate touched someone for only {seconds:.0} s, not 30"));
    failures.0
}

/// The same with crates that fall against someone and may move on.
fn people_knocked(report: &Report) -> Vec<String> {
    let mut failures = Failures(people(report));
    let stands: usize = report.characters.iter().map(|person| person.stands_touched).sum();
    failures.require(stands > 0, || "no crate touched anyone who stood still".into());
    failures.0
}
