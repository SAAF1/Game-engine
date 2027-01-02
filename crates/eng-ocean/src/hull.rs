//! What the water around a hull does besides lifting her, worked out from her shape in slices along her length:
//! it grips her sideways, holds her back ahead, is carried along when she moves, and takes away the waves she makes.
//! The README names the sources, and what is left out.

use crate::buoyancy::{DRAG_FADE, wet_part};
use crate::{HullFloat, WaterSurface};
use eng_core::*;
use std::f64::consts::{FRAC_PI_2, PI};

/// Of a plate or hull slice across the flow (Hoerner, Fluid-Dynamic Drag, 1965: 0.7 for a round bilge with little
/// keel to 1.2 for a box, in open water with the surface as a mirror).
const CROSS_FLOW: f64 = 1.0;
/// Added to that for the part of the speed that comes from rolling. Water that goes to and fro less than the size of
/// the thing in it holds back far more than a steady flow: a thin plate 5 to 10 instead of 2 (Keulegan and Carpenter
/// 1958, Graham 1980). A hull's bilge and keel are blunter. With this, ships roll out about as fast as Froude's did.
const TO_AND_FRO: f64 = 2.0;
/// How much more than a flat plate a hull's friction is, for her shape, and how much her planks add to it.
const FORM: f64 = 1.2;
const ROUGH: f64 = 0.0004;
/// Of sea water at 15 degrees, m2/s.
const VISCOSITY: f64 = 1.19e-6;
/// Two points this share of a length from its middle, each with half of what is spread evenly over it, turn as hard.
const SPREAD: f64 = 0.288_675_134_594_812_9;

/// A body in the water, in world space.
#[derive(Clone, Copy, Debug)]
pub struct Afloat {
    pub mass: f64,
    /// About the centre of mass, per kg m2.
    pub inverse_inertia: DMat3,
    pub pose: Pose,
    pub center_of_mass: DVec3,
    pub motion: Motion,
}

/// One slice of the hull, as far as it is wet.
#[derive(Clone, Copy, Debug, Default)]
struct Slice {
    /// Wet cross-section, m2.
    section: f64,
    /// The longest wet length of a column, and its middle in body space.
    depth: f64,
    middle: DVec3,
    width: f64,
    /// Share of the width with water above it too.
    under: f64,
    /// Middle of the wet part in body space.
    center: DVec3,
    /// How the water moves there, and how fast that changes.
    water: DVec3,
    speeding: DVec3,
}

/// The water at one point of the hull that only acts along one direction.
struct Line {
    point: DVec3,
    direction: DVec3,
    /// Water carried along, kg.
    mass: f64,
    /// N per m/s, for the change of speed within the step.
    drag: f64,
    /// What it pushes with if the speed doesn't change, N.
    push: f64,
}

impl Line {
    /// Holds back like `rate` times the speed.
    fn hold(&mut self, rate: f64, speed: f64) {
        self.drag += rate;
        self.push -= rate * speed;
    }
}

/// What the water around her does to a hull with [`HullFloat::slices`] in the step that begins now. Call it after
/// everything else that pushes her is in `forces`, except gravity; it adds its own. It has to know them: the water she
/// carries along weighs about as much as she does, so it must be sped up in the same step, not by the last one's.
/// Without slices, or if the body can't move, it adds nothing.
pub fn hull_water(water: &dyn WaterSurface, hull: &HullFloat, body: &Afloat, t: f64, forces: &mut Vec<ForceAt>) {
    let Some(cut) = hull.slices else { return };
    let dz = (cut.stern - cut.bow) / cut.count as f64;
    let slices = cut_up(water, hull, cut.bow, dz, cut.count, body, t);
    let lines = lines(&slices, dz, body);
    if let Some((speeding, turning)) = solve(&lines, body, forces) {
        for line in &lines {
            let speeding = line.direction.dot(speeding + turning.cross(line.point - body.center_of_mass));
            let force = line.push - (line.mass + line.drag * DT) * speeding;
            forces.push(ForceAt { force: line.direction * force, point: line.point });
        }
    }
}

fn cut_up(
    water: &dyn WaterSurface,
    hull: &HullFloat,
    bow: f64,
    dz: f64,
    count: usize,
    body: &Afloat,
    t: f64,
) -> Vec<Slice> {
    let mut columns = vec![Vec::new(); count];
    for column in &hull.columns {
        let i = ((column.bottom.z - bow) / dz).floor();
        columns[(i.max(0.0) as usize).min(count - 1)].push(column);
    }
    let mut slices = vec![Slice::default(); count];
    for (slice, columns) in slices.iter_mut().zip(&columns) {
        if columns.is_empty() {
            continue;
        }
        let middle = columns.iter().map(|c| c.bottom + DVec3::Y * (c.height / 2.0)).sum::<DVec3>();
        let middle = body.pose.point_to_world(middle / columns.len() as f64);
        // One look at the waves is enough for a slice. Its columns lie under the plane that touches them there.
        let at = water.sample(middle.x, middle.z, t);
        let level = |p: DVec3| {
            at.height - (at.normal.x * (p.x - middle.x) + at.normal.z * (p.z - middle.z)) / at.normal.y - p.y
        };
        let (mut moment, mut shallow, mut deep) = (DVec3::ZERO, f64::MAX, 0.0_f64);
        for column in columns {
            let (bottom, top) = (column.bottom, column.bottom + DVec3::Y * column.height);
            let depth = level(body.pose.point_to_world(bottom));
            let top_depth = level(body.pose.point_to_world(top));
            let Some((from, to)) = wet_part(depth, top_depth) else { continue };
            let (share, center) = (to - from, bottom.lerp(top, (from + to) / 2.0));
            let width = column.area / dz * (share / DRAG_FADE).min(1.0);
            let section = column.area / dz * column.height * share;
            slice.section += section;
            moment += center * section;
            slice.width += width;
            slice.under += if top_depth > 0.0 && depth > 0.0 { width } else { 0.0 };
            if column.height * share > slice.depth {
                (slice.depth, slice.middle) = (column.height * share, center);
            }
            shallow = shallow.min(depth.min(top_depth).max(0.0));
            deep = deep.max(depth.max(top_depth));
        }
        if slice.section > 0.0 {
            slice.center = moment / slice.section;
            slice.under /= slice.width;
            let place = body.pose.point_to_world(slice.center);
            let below = water.below(place.x, place.z, t, shallow, deep);
            (slice.water, slice.speeding) = (below.velocity, -GRAVITY * below.wave_pressure);
        }
    }
    slices
}

/// Water carried along by a metre of hull that moves across `span`, a length that crosses it, kg/m. `upright` is
/// how much of that movement is up and down, squared; the rest is sideways. Half of what a plate of that size
/// carries under water, or of twice the size if it moves along the surface, which acts as a mirror.
fn carried(span: f64, upright: f64, under: f64) -> f64 {
    let (aside, up) = (0.5 - 0.25 * under, 0.125 * (1.0 + under));
    WATER_DENSITY * PI * span * span * ((1.0 - upright) * aside + upright * up)
}

fn lines(slices: &[Slice], dz: f64, body: &Afloat) -> Vec<Line> {
    let turn = body.pose.rotation;
    let (right, up, ahead) = (turn * DVec3::X, turn * DVec3::Y, turn * DVec3::NEG_Z);
    let rolling = ahead * body.motion.angular.dot(ahead);
    let rolls = |line: &mut Line, area: f64| {
        let speed = rolling.cross(line.point - body.center_of_mass).dot(line.direction);
        line.hold(0.5 * WATER_DENSITY * TO_AND_FRO * area * speed.abs(), speed);
    };
    // How far each of her own directions is up and down, squared.
    let (right_up, up_up) = (right.y * right.y, up.y * up.y);
    let turning = body.motion.angular;
    let volume: f64 = slices.iter().map(|s| s.section * dz).sum();
    if volume <= 0.0 {
        return Vec::new();
    }

    let aside: Vec<f64> = slices.iter().map(|s| carried(s.depth, right_up, s.under)).collect();
    let below: Vec<f64> = slices.iter().map(|s| carried(s.width, up_up, s.under)).collect();

    // She bobs in her own rhythm, and that decides how long the waves are that she makes.
    let sum = |of: &dyn Fn(usize) -> f64| (0..slices.len()).map(of).sum::<f64>() * dz;
    let lift = sum(&|i| WATER_DENSITY * GRAVITY * slices[i].width * (1.0 - slices[i].under));
    let moved = WATER_DENSITY * volume + sum(&|i| up_up * below[i] + right_up * aside[i]);
    let rhythm = (lift / moved).sqrt();
    // What the waves take away from a metre of hull (Yamamoto, Fujino and Fukasawa 1980), N per m/s and metre.
    let waves = |span: f64, slice: &Slice| {
        if rhythm <= 0.0 || span <= 0.0 {
            return 0.0;
        }
        let k = rhythm * rhythm / GRAVITY;
        let height = 2.0 * libm::sin((k * span / 2.0).min(FRAC_PI_2)) * libm::exp(-k * slice.section / span);
        WATER_DENSITY * (GRAVITY * height).powi(2) / rhythm.powi(3) * (1.0 - slice.under)
    };

    // The lift is that of the beginning of the step. Held through all of it, it would rock her a little harder each time,
    // so she gets what it is half a step on, when she has moved up or down.
    let later = |span: f64, slice: &Slice| WATER_DENSITY * GRAVITY * span * (1.0 - slice.under) * DT / 2.0;

    let speed_at = |slice: &Slice, point: DVec3| body.motion.at(point, body.center_of_mass) - slice.water;
    let (mut lines, mut way, mut middle, mut skin) = (Vec::new(), 0.0, DVec3::ZERO, 0.0);
    // The biggest cross-section that the water has passed so far. Behind it, the flow has left the hull.
    let astern = body.motion.linear.dot(ahead) < 0.0;
    let mut passed = 0.0_f64;
    let mut grown = vec![0.0; slices.len()];
    for step in 0..slices.len() {
        let i = if astern { slices.len() - 1 - step } else { step };
        grown[i] = (aside[i] - passed).max(0.0);
        passed = passed.max(aside[i]);
    }
    for (i, slice) in slices.iter().enumerate().filter(|(_, s)| s.section > 0.0) {
        let center = body.pose.point_to_world(slice.center);
        let along = speed_at(slice, center).dot(ahead);
        way += along * slice.section * dz;
        middle += center * slice.section * dz;
        skin += 1.7 * slice.depth.min(slice.width) + slice.section / slice.depth.min(slice.width).max(1e-3);

        // Sideways, at two depths, so that rolling meets it too.
        for side in [-1.0, 1.0] {
            let at = DVec3::new(slice.center.x, slice.middle.y + side * SPREAD * slice.depth, slice.center.z);
            let point = body.pose.point_to_world(at);
            let speed = speed_at(slice, point).dot(right);
            let mass = aside[i] * dz / 2.0;
            // The water beside her is turned along with her while she moves on through it.
            let swept = 2.0 * mass * along * turning.cross(ahead).dot(right);
            let push = mass * slice.speeding.dot(right) + swept;
            let mut line = Line { point, direction: right, mass, drag: 0.0, push };
            line.hold(0.5 * WATER_DENSITY * CROSS_FLOW * slice.depth * dz / 2.0 * speed.abs(), speed);
            rolls(&mut line, slice.depth * dz / 2.0);
            line.hold(along.abs() * grown[i] / 2.0, speed);
            line.hold(right_up * (waves(slice.depth, slice) + later(slice.depth, slice)) * dz / 2.0, speed);
            lines.push(line);
        }

        // Up and down.
        let speed = speed_at(slice, center).dot(up);
        let mass = below[i] * dz;
        let before = if i == 0 { 0.0 } else { (below[i - 1] + below[i]) / 2.0 };
        let after = below.get(i + 1).map_or(0.0, |next| (below[i] + next) / 2.0);
        let swept = along * (2.0 * mass * turning.cross(ahead).dot(up) + (before - after) * speed);
        let push = mass * slice.speeding.dot(up) + swept;
        let mut line = Line { point: center, direction: up, mass, drag: 0.0, push };
        line.hold(up_up * waves(slice.width, slice) * dz, speed);
        lines.push(line);
        for side in [-1.0, 1.0] {
            let at = slice.center + DVec3::X * (side * SPREAD * slice.width);
            let point = body.pose.point_to_world(at);
            let speed = speed_at(slice, point).dot(up);
            let mut line = Line { point, direction: up, mass: 0.0, drag: 0.0, push: 0.0 };
            line.hold(0.5 * WATER_DENSITY * CROSS_FLOW * slice.width * dz / 2.0 * speed.abs(), speed);
            rolls(&mut line, slice.width * dz / 2.0);
            line.hold(up_up * later(slice.width, slice) * dz / 2.0, speed);
            lines.push(line);
        }
    }
    lines.push(resistance(slices, dz, way / volume, middle / volume, skin * dz, volume, ahead));
    lines
}

/// Holds her back ahead and astern, at the middle of her wet part: friction and the waves of her way.
fn resistance(slices: &[Slice], dz: f64, way: f64, point: DVec3, skin: f64, volume: f64, ahead: DVec3) -> Line {
    let length = slices.iter().filter(|s| s.section > 0.0).count() as f64 * dz;
    let widest = slices.iter().map(|s| s.section).fold(0.0, f64::max);
    // How slender she is with her mirror image above the surface, and the water that a body like that takes along
    // (a fit to Lamb, Hydrodynamics, 1932, article 114: half her weight for a ball, 6% at five to one).
    let slender = length / (8.0 * widest / PI).sqrt();
    let mass = WATER_DENSITY * volume * 0.5 * libm::pow(slender.max(1.0), -1.4);

    let speed = way.abs();
    let mut line = Line { point, direction: ahead, mass, drag: 0.0, push: 0.0 };
    // The ITTC 1957 line. Slower than this it means nothing, and neither does the force.
    let flow = (speed * length / VISCOSITY).max(1e5);
    let friction = 0.075 / (libm::log10(flow) - 2.0).powi(2) * FORM + ROUGH;
    line.hold(0.5 * WATER_DENSITY * friction * skin * speed, way);
    if speed > 0.0 {
        let waves = 0.0413 * libm::exp(-0.169 * GRAVITY * length / (speed * speed));
        line.hold(waves * WATER_DENSITY * volume * GRAVITY / speed, way);
    }
    line
}

/// How the hull speeds up and turns when she, the water she carries along, all that pushes her and all that holds her
/// back within the step are weighed together.
fn solve(lines: &[Line], body: &Afloat, forces: &[ForceAt]) -> Option<(DVec3, DVec3)> {
    let turns = body.inverse_inertia.determinant();
    if lines.is_empty() || !(turns > 0.0 && turns.is_finite()) {
        return None;
    }
    let inertia = body.inverse_inertia.inverse();
    let mut a = [[0.0; 7]; 6];
    for i in 0..3 {
        a[i][i] = body.mass;
        for j in 0..3 {
            a[i + 3][j + 3] = inertia.col(j)[i];
        }
    }
    let mut add = |force: DVec3, point: DVec3| {
        let turn = (point - body.center_of_mass).cross(force);
        for i in 0..3 {
            a[i][6] += force[i];
            a[i + 3][6] += turn[i];
        }
    };
    add(DVec3::NEG_Y * GRAVITY * body.mass, body.center_of_mass);
    forces.iter().for_each(|f| add(f.force, f.point));
    lines.iter().for_each(|line| add(line.direction * line.push, line.point));
    for line in lines {
        let turn = (line.point - body.center_of_mass).cross(line.direction);
        let n = [line.direction.x, line.direction.y, line.direction.z, turn.x, turn.y, turn.z];
        let mass = line.mass + line.drag * DT;
        for (row, x) in a.iter_mut().zip(n) {
            for (cell, y) in row.iter_mut().zip(n) {
                *cell += mass * x * y;
            }
        }
    }
    // Symmetric and positive, so it needs no swapping of rows.
    for i in 0..6 {
        let known = a[i];
        for row in &mut a[i + 1..] {
            let share = row[i] / known[i];
            row.iter_mut().zip(known).skip(i).for_each(|(cell, x)| *cell -= share * x);
        }
    }
    let mut x = [0.0; 6];
    for i in (0..6).rev() {
        let known: f64 = (i + 1..6).map(|j| a[i][j] * x[j]).sum();
        x[i] = (a[i][6] - known) / a[i][i];
    }
    Some((DVec3::new(x[0], x[1], x[2]), DVec3::new(x[3], x[4], x[5])))
}
