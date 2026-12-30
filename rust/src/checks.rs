//! Compares the physics with answers worked out another way, and with the browser version.
use crate::{fields::{Cfg, Reading, Sim}, find, real::Real, start::{self, Made, Start}};
use std::f64::consts::PI;

struct Tally { bad: u32, done: u32 }
impl Tally {
    fn ok(&mut self, name: &str, pass: bool, note: String) { self.done += 1; self.bad += !pass as u32; println!("{} {name}: {note}", if pass { "PASS" } else { "FAIL" }); }
}

fn run_made<R: Real>(m: &Made, steps: usize, every: usize) -> Vec<Reading> {
    let mut sim = Sim::<R>::new(m.cfg, &m.now, &m.rate);
    let mut log = vec![sim.measure()];
    for _ in (0..steps).step_by(every) { sim.step(every); log.push(sim.measure()); }
    log
}
fn drift(log: &[Reading], f: fn(&Reading) -> f64) -> f64 { log.iter().map(|r| (f(r) / f(&log[0]) - 1.0).abs()).fold(0.0, f64::max) }

pub fn run(want: &[String]) -> i32 {
    const ALL: [&str; 7] = ["laws", "browser", "bits", "arrow", "heat", "einstein", "push"];
    if let Some(x) = want.iter().find(|w| !ALL.contains(&w.as_str())) { eprintln!("There is no check called {x}. There are: {}", ALL.join(" ")); return 2; }
    let on = |n: &str| want.is_empty() || want.iter().any(|w| w == n);
    let mut t = Tally { bad: 0, done: 0 };
    let stir = |n| start::make(Cfg::measured(n), &Start::Stir, 0.0);

    if on("laws") {
        let mut m = stir(64);
        let log = run_made::<f64>(&m, 2000, 500);
        t.ok("laws, energy steady", drift(&log, |r| r.e) < 0.001, format!("{:.4}%", 100.0 * drift(&log, |r| r.e)));
        t.ok("laws, charge steady", drift(&log, |r| r.q) < 1e-11, format!("{:.1e} of the total", drift(&log, |r| r.q)));
        let g = log.iter().map(|r| r.gauss).fold(0.0, f64::max) / (m.cfg.e * m.cfg.qbar);
        t.ok("laws, Gauss's law holds", g < 1e-10, format!("{g:.1e} of the background charge"));
        // The method's own error should fall about four times when the time step is halved.
        m.cfg.dt = 0.1;
        let d = drift(&run_made::<f64>(&m, 4000, 1000), |r| r.e) / drift(&log, |r| r.e);
        t.ok("laws, half the time step gives about a quarter of the energy error", (0.2..0.3).contains(&d), format!("{d:.3}"));
    }
    if on("browser") {
        match std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/browser-reference.txt")) {
            Err(e) => t.ok("browser", false, format!("cannot read browser-reference.txt: {e}")),
            Ok(text) => {
                let mut c = Cfg::measured(64);
                c.e = 0.1;
                let fast = start::make(c, &Start::One { speed: 0.6 }, 800.0);
                c.boost = 1e30;
                let heavy = start::make(c, &Start::Stir, 0.0);
                for (name, every, m) in [("stir", 125, stir(64)), ("fast-lump", 50, fast), ("gravity", 125, heavy)] {
                    let want: Vec<Vec<f64>> = text.lines().filter_map(|l| l.strip_prefix(name)?.split_whitespace().map(|x| x.parse().ok()).collect()).collect();
                    if want.len() < 3 || want.iter().any(|w| w.len() != 7) { t.ok(&format!("browser, {name}"), false, "the reference is missing or incomplete".into()); continue; }
                    let log = run_made::<f64>(&m, every * (want.len() - 1), every);
                    let (mut worst, mut same) = (0.0f64, true);
                    for (w, r) in want.iter().zip(&log) { // time, energy, charge, electromagnetic energy, deepest dip, unevenness, lumps
                        for (a, b) in [(w[1], r.e), (w[2], r.q), (w[3], r.em), (w[4], r.dip), (w[5], r.uneven)] { if a.abs().max(b.abs()) > 1e-2 { worst = worst.max((a / b - 1.0).abs()); } }
                        same &= (w[0] - r.time).abs() < 1e-6 && w[6] as usize == find::lumps(&r.blocks, &m.cfg).len();
                    }
                    t.ok(&format!("browser, {name}"), worst < 1e-4 && same, format!("readings differ by at most {:.4}% over {} readings; times and lump counts {}", 100.0 * worst, want.len(), if same { "all the same" } else { "DIFFER" }));
                }
            }
        }
    }
    if on("bits") {
        let m = stir(64);
        let (a, b) = (run_made::<f32>(&m, 1000, 250), run_made::<f64>(&m, 1000, 250));
        let count = |r: &Reading| find::lumps(&r.blocks, &m.cfg).len();
        println!("  lumps at each reading: 32-bit {:?}, 64-bit {:?}", a.iter().map(count).collect::<Vec<_>>(), b.iter().map(count).collect::<Vec<_>>());
        let worst = a.iter().zip(&b).skip(1).map(|(x, y)| (x.uneven / y.uneven - 1.0).abs()).fold(0.0, f64::max);
        t.ok("bits, 32-bit and 64-bit tell the same story", worst < 0.01, format!("unevenness differs by at most {:.4}%", 100.0 * worst));
    }
    if on("arrow") {
        // Let lumps form, turn every motion round, wait the same time again, and see how far each node is from where it began.
        fn miss<R: Real>(m: &Made, half: usize) -> (f64, f64) {
            let mut sim = Sim::<R>::new(m.cfg, &m.now, &m.rate);
            sim.step(half);
            let uneven = sim.measure().uneven;
            sim.reverse();
            sim.step(half);
            sim.reverse(); // so that the signs match the start again
            (uneven, (0..3).flat_map(|f| sim.now[f].iter().zip(&m.now[f])).map(|(x, y)| (x.f64() - y).abs()).fold(0.0, f64::max))
        }
        let m = stir(64);
        for half in [500, 1500] {
            let ((_, a), (uneven, b)) = (miss::<f32>(&m, half), miss::<f64>(&m, half));
            t.ok(&format!("arrow, lumps un-emerge after {half} steps each way"), uneven > 1.0 && b < 1e-6 && b < a, format!("unevenness reached {uneven:.2}; worst node missed its start by {a:.1e} in 32-bit, {b:.1e} in 64-bit"));
        }
    }
    if on("heat") {
        for kelvin in [293.0, 1e12] {
            let mut m = start::make(Cfg::measured(64), &Start::Empty, 0.0);
            m.cfg.kelvin = kelvin;
            m.cfg.cool = 0.1;
            let log = run_made::<f64>(&m, 500, 125);
            let k = (log[3].kelvin + log[4].kelvin) / 2.0;
            t.ok("heat, an empty box reads what it is set to", (k / kelvin - 1.0).abs() < 0.03, format!("set {kelvin:e}, reads {k:.4e} K"));
        }
    }
    if on("einstein") {
        let mut c = Cfg::measured(128);
        c.e = 0.1;
        let get = |speed| {
            let m = start::make(c, &Start::One { speed }, 800.0);
            let log = run_made::<f64>(&m, 200, 50);
            let l: Vec<_> = log.iter().map(|r| find::lumps(&r.blocks, &m.cfg)).collect();
            (log[4].e, log[4].time, l)
        };
        let ((e0, _, still), (e1, time, fast)) = (get(0.0), get(0.6));
        let went: f64 = fast.windows(2).map(|w| (w[1][0].pos[0] - w[0][0].pos[0]).rem_euclid(128.0)).sum();
        let v = went / time;
        let gamma = 1.0 / (1.0 - v * v).sqrt();
        t.ok("einstein, energy grows as relativity says", (e1 / e0 / gamma - 1.0).abs() < 0.03, format!("speed {v:.3}, energy {:.4} times rest, theory {gamma:.4}", e1 / e0));
        t.ok("einstein, rest mass is the same moving or still", (fast[4][0].rest / still[4][0].rest - 1.0).abs() < 0.03, format!("{:.2} and {:.2}", fast[4][0].rest, still[4][0].rest));
    }
    if on("push") {
        for sign in [1.0, -1.0] {
            let mut c = Cfg::measured(128);
            c.e = 0.1;
            let m = start::make(c, &Start::Pair { sign, speed: 0.0, gap: 40.0, miss: 0.0 }, 800.0);
            let log = run_made::<f64>(&m, 400, 400);
            let gap = |r: &Reading| { let l = find::lumps(&r.blocks, &m.cfg); if l.len() == 2 { (l[0].pos[0] - l[1].pos[0]).abs() } else { f64::NAN } };
            let (d0, mass) = (gap(&log[0]), log[0].e / 2.0);
            let shape = |d: f64| 1.0 / (d * d) - 4.0 * PI / 3.0 * d / 128f64.powi(3);
            let (mut d, mut v, mut time) = (d0, 0.0, 0.0);
            while time < log[1].time { v += 0.1 * 2.0 * m.force / mass * shape(d) / shape(d0); d += 0.1 * v; time += 0.1; }
            let (moved, want) = (gap(&log[1]) - d0, d - d0);
            t.ok("push, lumps move as Coulomb says", (moved / want - 1.0).abs() < 0.1, format!("moved {moved:.2}, predicted {want:.2}"));
        }
    }
    println!("{} ({} checks)", if t.bad == 0 && t.done > 0 { "ALL PASSED".to_string() } else { format!("{} FAILED", t.bad.max(1)) }, t.done);
    (t.bad > 0 || t.done == 0) as i32
}
