use eng_cloth::*;
use eng_core::*;

fn stretch(net: &Net, sheet: &Sheet) -> f64 {
    let [na, nd] = sheet.points;
    let p = net.places();
    let (la, ld) = (sheet.size[0] / (na - 1) as f64, sheet.size[1] / (nd - 1) as f64);
    let mut worst = 0.0f64;
    for i in 0..p.len() {
        if i % na + 1 < na {
            worst = worst.max(p[i].distance(p[i + 1]) / la - 1.0);
        }
        if i + na < p.len() {
            worst = worst.max(p[i].distance(p[i + na]) / ld - 1.0);
        }
    }
    worst * 100.0
}

fn strip(rounds: usize, pressure: f64, gravity: f64, slack: f64) -> String {
    let sheet = Sheet::canvas([19, 5], [10.0, 2.0]);
    let w = 10.0 * (1.0 - slack);
    let mut net = Net::new(&sheet, |a, d| DVec3::new(a as f64 / 18.0 * w, 0.0, d as f64 * 0.5)).unwrap();
    for d in 0..5 {
        for a in [0, 18] {
            let i = d * 19 + a;
            net.hold(i, net.places()[i]);
        }
    }
    let still = |_| DVec3::ZERO;
    let around = Around { rounds, pressure, gravity: DVec3::NEG_Y * gravity, air: Some(&still), ..Default::default() };
    let (mut low, mut high, mut worst) = (f64::MAX, 0.0f64, 0.0f64);
    for n in 0..1800 {
        net.step(&around);
        worst = worst.max(stretch(&net, &sheet));
        if n > 1500 {
            let deep = net.places()[2 * 19 + 9].y.abs();
            low = low.min(deep);
            high = high.max(deep);
        }
    }
    let (mut a, mut b) = (1e-6f64, 3.1f64);
    for _ in 0..200 {
        let m = (a + b) / 2.0;
        let over = if pressure != 0.0 { m.sin() / m < w / 10.0 } else { m.sinh() / m > 10.0 / w };
        if over { b = m } else { a = m }
    }
    let exact = if pressure != 0.0 { 10.0 / (2.0 * a) * (1.0 - a.cos()) } else { w / (2.0 * a) * (a.cosh() - 1.0) };
    format!(
        "rounds {rounds:2} p {pressure} g {gravity:.1} slack {slack}: {low:.3e}..{high:.3e} exact {exact:.3} ({:+.2e}%) stretch at end {:.2e}% worst {worst:.2e}%",
        (high / exact - 1.0) * 100.0,
        stretch(&net, &sheet),
    )
}

fn flag(speed: f64, size: [f64; 2], points: [usize; 2], weight: f64) -> String {
    let sheet = Sheet { weight, ..Sheet::canvas(points, size) };
    let [na, nd] = points;
    let (la, ld) = (size[0] / (na - 1) as f64, size[1] / (nd - 1) as f64);
    let place = |a, d| DVec3::new(a as f64 * la * 0.995, -(d as f64) * ld, a as f64 * la * 0.0998);
    let mut net = Net::new(&sheet, place).unwrap();
    for d in 0..nd {
        net.hold(d * na, net.places()[d * na]);
    }
    let wind = |_| DVec3::X * speed;
    let around = Around { air: Some(&wind), ..Default::default() };
    let (mut worst, mut cross, mut sign, mut low, mut high) = (0.0f64, 0, 0.0, 0.0f64, 0.0f64);
    for n in 0..2400 {
        net.step(&around);
        worst = worst.max(stretch(&net, &sheet));
        if n >= 1200 {
            let end = net.places()[(nd / 2) * na + na - 1];
            low = low.min(end.z);
            high = high.max(end.z);
            if end.z.abs() > 0.03 * size[0] && end.z.signum() != sign {
                sign = end.z.signum();
                cross += 1;
            }
        }
    }
    let beat = cross as f64 / 2.0 / 20.0;
    let end = net.places()[(nd / 2) * na + na - 1];
    format!(
        "flag {speed} m/s {size:?} {weight}: beat {beat:.2} Hz, fL/U {:.3}, sway {low:.2e}..{high:.2e}, x {:.2e} y {:.2e}, worst stretch {worst:.2e}%",
        beat * size[0] / speed,
        end.x,
        end.y,
    )
}

fn sail(poles: &[Pole], rows_held: bool) -> String {
    let sheet = Sheet::canvas([19, 15], [10.0, 8.0]);
    let mut net = Net::new(&sheet, |a, d| DVec3::new(a as f64 * 0.54, -(d as f64) * 0.54, 0.0)).unwrap();
    for i in (0..19).filter(|i| rows_held || *i == 0 || *i == 18).chain([14 * 19, 14 * 19 + 18]) {
        net.hold(i, net.places()[i]);
    }
    let wind = |_| DVec3::new(2.0, 0.0, 10.0);
    let around = Around { air: Some(&wind), poles, ..Default::default() };
    let mut worst = 0.0f64;
    let started = std::time::Instant::now();
    (0..1500).for_each(|_| net.step(&around));
    let took = started.elapsed().as_secs_f64() / 1500.0 * 1e3;
    for _ in 0..600 {
        net.step(&around);
        worst = worst.max(stretch(&net, &sheet));
    }
    let deep = net.places()[7 * 19 + 9].z;
    let p = net.places();
    for i in 0..p.len() {
        if i % 19 < 18 && p[i].distance(p[i + 1]) / (10.0 / 18.0) > 1.03 {
            println!("  across {} {} {:.1}%", i % 19, i / 19, p[i].distance(p[i + 1]) / (10.0 / 18.0) * 100.0 - 100.0);
        }
        if i / 19 < 14 && p[i].distance(p[i + 19]) / (8.0 / 14.0) > 1.03 {
            println!("  down {} {} {:.1}%", i % 19, i / 19, p[i].distance(p[i + 19]) / (8.0 / 14.0) * 100.0 - 100.0);
        }
    }
    format!("sail, {} poles: {took:.3} ms a step, belly {deep:.2e} worst stretch {worst:.2e}%", poles.len())
}

fn main() {
    type Job = Box<dyn Fn() -> String + Send + Sync>;
    let mut jobs: Vec<Job> = Vec::new();
    for rounds in [4, 8, 16] {
        for slack in [0.01, 0.1, 0.3] {
            jobs.push(Box::new(move || strip(rounds, 80.0, 0.0, slack)));
            jobs.push(Box::new(move || strip(rounds, 0.0, GRAVITY, slack)));
        }
    }
    for speed in [1.0, 3.0, 5.0, 8.0, 10.0, 15.0, 25.0] {
        jobs.push(Box::new(move || flag(speed, [2.0, 1.2], [19, 11], 0.2)));
        jobs.push(Box::new(move || flag(speed, [3.0, 2.0], [19, 15], 0.5)));
    }
    jobs.push(Box::new(|| flag(8.0, [1.0, 0.6], [19, 11], 0.3)));
    std::thread::scope(|scope| {
        let all: Vec<_> = jobs.chunks(6).map(|some| scope.spawn(|| some.iter().map(|j| j()).collect::<Vec<_>>())).collect();
        all.into_iter().flat_map(|t| t.join().unwrap()).for_each(|line| println!("{line}"));
    });
    let mast = [Pole { from: DVec3::new(5.0, -10.0, 0.5), to: DVec3::new(5.0, 5.0, 0.5), radius: 0.2 }];
    println!("{}\n{}\n{}", sail(&[], true), sail(&[], false), sail(&mast, true));
}
