//! Tests the program against published figures and against a separate calculation done a different way.
use crate::{elements::{parse, Atoms, SETS, TABLE}, nucleus::erf, sim::{self, Sim, BOHR, HARTREE}};
use std::f64::consts::PI;

struct Tally { pass: u32, fail: u32 }
impl Tally { fn say(&mut self, ok: bool, what: &str, got: String) { println!("{} {what}: {got}", if ok { "PASS" } else { "FAIL" }); if ok { self.pass += 1 } else { self.fail += 1 } } }

/// How the electrons avoid each other: energy each, and pull. The same published fit as the shader, in 64-bit.
fn avoid(d: f64) -> (f64, f64) {
    let e = |d: f64| { let r = (3.0 / (4.0 * PI * d)).cbrt(); -(0.4581652932831429 + r * (2.217058676663745 + r * (0.7405551735357053 + r * 0.01968227878617998))) / (r * (1.0 + r * (4.504130959426697 + r * (1.110667363742916 + r * 0.02359291751427506)))) };
    if d < 1e-14 { return (0.0, 0.0); }
    let s = d * 1e-4;
    (e(d), ((d + s) * e(d + s) - (d - s) * e(d - s)) / (2.0 * s))
}

/// Helium without a grid of cubes, a shader or time steps: only distance from the nucleus matters, so the electron's
/// equation is solved along one line, over and over until it agrees with itself. Gives the level and the energy.
fn helium() -> (f64, f64) {
    let (n, dr) = (2800usize, 0.005);
    let e = &TABLE[1];
    let r: Vec<f64> = (1..=n).map(|i| i as f64 * dr).collect();
    let core: Vec<f64> = r.iter().map(|&r| { let q = (r / e.smooth).powi(2); -e.charge / r * erf(r / (e.smooth * 2f64.sqrt())) + (-0.5 * q).exp() * (e.poly[0] + e.poly[1] * q) }).collect();
    let mut u: Vec<f64> = r.iter().map(|r| r * (-1.6 * r).exp()).collect();
    let mut pull = vec![0.0; n];
    let (mut level, mut energy) = (0.0, 0.0);
    for turn in 0..200 {
        let s = u.iter().map(|x| x * x).sum::<f64>() * dr;
        for x in u.iter_mut() { *x /= s.sqrt(); }
        // Electric push of two electrons spread as u squared.
        let (mut inner, mut outer) = (0.0, u.iter().zip(&r).map(|(u, r)| 2.0 * u * u / r).sum::<f64>() * dr);
        let mut push = vec![0.0; n];
        for i in 0..n { let q = 2.0 * u[i] * u[i] * dr; outer -= 0.5 * q / r[i]; inner += 0.5 * q; push[i] = inner / r[i] + outer; inner += 0.5 * q; outer -= 0.5 * q / r[i]; }
        let x: Vec<(f64, f64)> = (0..n).map(|i| avoid(2.0 * u[i] * u[i] / (4.0 * PI * r[i] * r[i]))).collect();
        let new: Vec<f64> = (0..n).map(|i| core[i] + push[i] + x[i].1).collect();
        energy = 2.0 * level + (0..n).map(|i| 2.0 * u[i] * u[i] * (-0.5 * push[i] + x[i].0 - x[i].1) * dr).sum::<f64>();
        for i in 0..n { pull[i] = if turn == 0 { new[i] } else { 0.6 * pull[i] + 0.4 * new[i] }; }
        // Lowest state in this pull, by inverse iteration.
        let mut guess = level - 0.3;
        for _ in 0..12 {
            let (mut c, mut d) = (vec![0.0; n], vec![0.0; n]);
            let o = -0.5 / (dr * dr);
            for i in 0..n { let b = 1.0 / (dr * dr) + pull[i] - guess; let m = if i == 0 { b } else { b - o * c[i - 1] }; c[i] = o / m; d[i] = if i == 0 { u[0] / m } else { (u[i] - o * d[i - 1]) / m }; }
            for i in (0..n - 1).rev() { d[i] -= c[i] * d[i + 1]; }
            let (a, b) = (d.iter().zip(&u).map(|(a, b)| a * b).sum::<f64>(), d.iter().map(|a| a * a).sum::<f64>());
            level = guess + a / b;
            u = d.iter().map(|x| x / (b * dr).sqrt()).collect();
            if turn > 20 { guess = level - 0.05; }
        }
    }
    (level, energy)
}

struct Bench { d: eframe::wgpu::Device, q: eframe::wgpu::Queue }
impl Bench {
    fn sim(&self, a: &Atoms, n: u32, side: f64, hold: bool) -> Sim { Sim::new(&self.d, &self.q, n, side / BOHR, a, hold) }
    fn go(&self, s: &mut Sim, steps: u32) { for _ in 0..steps / 10 { s.step(10); s.wait(); } }
    fn held(&self, a: &Atoms, n: u32, side: f64) -> sim::Reading { let mut s = self.sim(a, n, side, true); self.go(&mut s, 700); s.read() }
}
/// Average of the distances (one dash) or angles (two) of a kind.
fn mean(a: &Atoms, r: &sim::Reading, kind: &str) -> f64 {
    let w: Vec<&str> = kind.split('-').collect();
    let nm = |i: usize| TABLE[a[i].0].name;
    let j = sim::joined(a, &r.at);
    let v: Vec<f64> = if w.len() == 2 { j.iter().filter(|b| [nm(b.0), nm(b.1)] == [w[0], w[1]] || [nm(b.1), nm(b.0)] == [w[0], w[1]]).map(|b| b.2).collect() }
        else { sim::angles(&r.at, &j).iter().filter(|b| nm(b.1) == w[1] && nm(b.0) == w[0] && nm(b.2) == w[2]).map(|b| b.3).collect() };
    v.iter().sum::<f64>() / v.len() as f64
}
fn set(name: &str) -> Atoms { parse(SETS.iter().find(|s| s.0 == name).unwrap().2).unwrap() }

pub fn run(only: &[String]) -> i32 {
    let (d, q, name) = sim::device();
    println!("{name}");
    let b = Bench { d, q };
    let mut t = Tally { pass: 0, fail: 0 };
    let want = |k: &str| only.is_empty() || only.iter().any(|x| x == k);

    if want("basic") {
        let (level, energy) = helium();
        let r = b.held(&parse("He 0.013 0.021 -0.034").unwrap(), 80, 8.0);
        t.say((r.energy - energy).abs() < 1e-3, "helium's energy matches a separate 64-bit calculation", format!("{:.5} v {energy:.5}", r.energy));
        t.say((r.levels[0] - level).abs() < 1e-3, "helium's level too", format!("{:.3} v {:.3} eV", r.levels[0] * HARTREE, level * HARTREE));

        // The pull on an atom must be the slope of the energy.
        let at = |dx: f64| { let mut a = set("water"); a[1].1 = [0.95 + dx, 0.35, 0.1]; a[2].1 = [-0.9, 0.45, -0.1]; a };
        let e = 0.02;
        let (lo, mid, hi) = (b.held(&at(-e), 80, 8.0), b.held(&at(0.0), 80, 8.0), b.held(&at(e), 80, 8.0));
        let slope = -(hi.energy - lo.energy) / (2.0 * e / BOHR);
        t.say((slope - mid.force[1][0]).abs() < 2e-3, "the pull on a hydrogen in water is the slope of the energy", format!("{:.4} v {slope:.4}", mid.force[1][0]));
        let o = at(0.0).into_iter().enumerate().map(|(i, mut a)| { if i == 0 { a.1[1] += 0.02; } a }).collect(); let p = at(0.0).into_iter().enumerate().map(|(i, mut a)| { if i == 0 { a.1[1] -= 0.02; } a }).collect();
        let slope = -(b.held(&o, 80, 8.0).energy - b.held(&p, 80, 8.0).energy) / (2.0 * e / BOHR);
        t.say((slope - mid.force[0][1]).abs() < 4e-3, "and on the oxygen", format!("{:.4} v {slope:.4}", mid.force[0][1]));
        let all: f64 = (0..3).map(|c| mid.force.iter().map(|f| f[c]).sum::<f64>().abs()).fold(0.0, f64::max);
        t.say(all < 5e-3, "the pulls on all the atoms cancel", format!("{all:.5} left over"));

        // Nothing should depend on where the atoms sit between the grid's points.
        let shift = 0.05; // half a grid space
        let r = b.held(&at(0.0).into_iter().map(|a| (a.0, [a.1[0] + shift, a.1[1] + shift * 0.6, a.1[2] - shift * 0.8])).collect(), 80, 8.0);
        t.say((r.energy - mid.energy).abs() < 2e-3, "water has the same energy between the points as on them", format!("{:.4} eV apart", (r.energy - mid.energy).abs() * HARTREE));

        // Pauli exclusion.
        let mut s = b.sim(&set("ethylene"), 80, 8.0, false);
        b.go(&mut s, 500);
        let w = s.overlap_error();
        t.say(w < 2e-5, "every electron wave is different from the others and worth one", format!("worst error {w:.1e}"));
    }
    if want("shapes") {
        // Bond lengths in atomic units from the paper that published the cores (Goedecker, Teter and Hutter, 1996), for this
        // same method; and measured angles. Every one starts from a loose, wrong arrangement.
        for (what, a, n, kind, paper, near) in [
            ("hydrogen", parse("H -0.5 0 0; H 0.5 0.1 0").unwrap(), 1200, "H-H", 1.447, 0.01), ("nitrogen", set("nitrogen"), 1000, "N-N", 2.067, 0.01), ("methane", set("methane"), 1500, "C-H", 2.072, 0.01),
            ("carbon monoxide", parse("C -0.7 0 0; O 0.7 0.1 0").unwrap(), 1000, "C-O", 2.127, 0.01), ("hydrogen fluoride", parse("F -0.1 0 0; H 1.1 0.1 0.1").unwrap(), 2000, "F-H", 1.764, 0.01)] {
            if only.len() > 1 && !only.iter().any(|x| what.ends_with(x.as_str())) { continue; }
            let (g, side) = sim::room(&a);
            let mut s = b.sim(&a, g, side, false);
            b.go(&mut s, n);
            let v = mean(&a, &s.read(), kind) / BOHR;
            t.say((v - paper).abs() < near, &format!("{what}'s bond length matches the published one"), format!("{v:.3} v {paper} ({:.3} angstroms)", v * BOHR));
        }
    }
    if want("angles") {
        for (what, n, kind, paper, angle, was) in [("water", 3500, "O-H", 1.835, "H-O-H", 104.5), ("ammonia", 5000, "N-H", 1.931, "H-N-H", 106.7)] {
            let a = set(what);
            let mut s = b.sim(&a, 80, 8.0, false);
            b.go(&mut s, n);
            let r = s.read();
            let (v, w) = (mean(&a, &r, kind) / BOHR, mean(&a, &r, angle));
            t.say((v - paper).abs() < 0.015, &format!("{what}'s bond length matches the published one"), format!("{v:.3} v {paper} ({:.3} angstroms)", v * BOHR));
            t.say((w - was).abs() < 2.5, &format!("{what} bends by itself to the measured angle"), format!("{w:.1} v {was} degrees"));
        }
    }
    if want("groups") {
        for (name, n, want) in [("4h", 1500, "H2 + H2"), ("8h", 2000, "H2 + H2 + H2 + H2"), ("helium", 1000, "He + He")] {
            let a = set(name);
            let (g, side) = sim::room(&a);
            let mut s = b.sim(&a, g, side, false);
            b.go(&mut s, n);
            let r = s.read();
            let got = sim::molecules(&a, &sim::joined(&a, &r.at)).join(" + ");
            t.say(got == want, &format!("{} end as {want}", SETS.iter().find(|s| s.0 == name).unwrap().1.to_lowercase()), got);
        }
    }
    if want("ring") {
        // Benzene is the largest set here, and the first to shake apart if the drag is too light, so it runs well past settling.
        let a = set("benzene");
        let (g, side) = sim::room(&a);
        let mut s = b.sim(&a, g, side, false);
        b.go(&mut s, 2000);
        let one = s.read();
        b.go(&mut s, 1000);
        let r = s.read();
        let v: Vec<f64> = sim::joined(&a, &r.at).iter().filter(|b| a[b.0].0 == 3 && a[b.1].0 == 3).map(|b| b.2).collect();
        let (lo, hi) = v.iter().fold((9f64, 0f64), |m, x| (m.0.min(*x), m.1.max(*x)));
        t.say(v.len() == 6 && hi - lo < 0.004, "benzene's six sides come out equal", format!("{lo:.3} to {hi:.3} angstroms, measured 1.397"));
        let w: Vec<f64> = sim::angles(&r.at, &sim::joined(&a, &r.at)).iter().map(|b| b.3).collect();
        let worst = w.iter().map(|x| (x - 120.0).abs()).fold(0.0, f64::max);
        t.say(w.len() == 18 && worst < 1.0, "and all its angles 120 degrees", format!("worst is {worst:.2} away"));
        t.say(r.energy < one.energy + 1e-4, "and it stays settled", format!("energy {:.5}, then {:.5}", one.energy, r.energy));
    }
    if want("finer") {
        let a = set("nitrogen");
        let v: Vec<f64> = [80, 112].iter().map(|&n| { let mut s = b.sim(&a, n, 8.0, false); b.go(&mut s, n * 12); mean(&a, &s.read(), "N-N") }).collect();
        t.say((v[0] - v[1]).abs() < 0.004, "a finer grid gives the same bond length", format!("{:.4} v {:.4} angstroms", v[0], v[1]));
    }
    println!("{} passed, {} failed", t.pass, t.fail);
    (t.fail > 0) as i32
}
