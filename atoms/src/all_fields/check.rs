//! Tests the program. The equations themselves are tested through the web page (tools/check-all-fields.mjs), which runs
//! the same text; `page` shows that this program gets the same numbers from them, and the rest tests what comes out.
use crate::sim::{device, strengths, vev, Group, Reading, Sim, Start, LIST};
use eframe::wgpu;

/// What the web page gets on a grid of 32 from two starts: each field's energy at the start, then after 200 steps.
const PAGE: [(Start, [f64; 17], [f64; 17]); 2] = [
    (Start::All, [43.12380, 43.13148, 43.12677, 43.08389, 82.51802, 45.18801, 37.08390, 36.93368, 36.80309, 31.85632, 36.79901, 37.02947, 55.26269, 77.55695, 127.6423, 74.85666, 10.68933],
        [35.62516, 33.48400, 36.32085, 32.80543, 64.81065, 40.10074, 36.27921, 29.52372, 35.97317, 27.29773, 35.92374, 29.03113, 69.77073, 86.41587, 122.5942, 124.0789, 16.68514]),
    (Start::Big, [14.45810, 14.44174, 13.47624, 13.59527, 13.60530, 13.77181, 5.095109, 4.922234, 5.400056, 5.207006, 3.849142, 3.878397, 0.0, 4.530107, 2.257690, 0.0, 1058.966],
        [14.05126, 14.67451, 13.36110, 13.55056, 13.44769, 13.77826, 5.151458, 4.813331, 5.358153, 5.196713, 4.012765, 3.680669, 0.003819856, 4.706649, 2.730505, 0.08890781, 1058.294]),
];

struct Tally { pass: u32, fail: u32 }
impl Tally { fn say(&mut self, ok: bool, what: &str, got: String) { println!("{} {what}: {got}", if ok { "PASS" } else { "FAIL" }); if ok { self.pass += 1 } else { self.fail += 1 } } }
struct Bench { d: wgpu::Device, q: wgpu::Queue }
impl Bench {
    fn sim(&self, n: usize) -> Sim { Sim::new(&self.d, &self.q, n) }
    fn go(&self, s: &mut Sim, steps: u32) { for _ in 0..steps / 10 { s.step(10, false); s.wait(); } }
}

pub fn run(want: &[String]) -> i32 {
    const PARTS: [&str; 5] = ["page", "steady", "masses", "still", "wake"];
    if let Some(x) = want.iter().find(|x| !PARTS.contains(&x.as_str())) { eprintln!("No such check: {x}. The parts are {}.", PARTS.join(", ")); return 2; }
    let on = |p: &str| want.is_empty() || want.iter().any(|x| x == p);
    let (d, q, name) = device();
    println!("{name}");
    let (b, mut t) = (Bench { d, q }, Tally { pass: 0, fail: 0 });
    if on("page") { page(&b, &mut t); }
    if on("steady") { steady(&b, &mut t); }
    if on("masses") { masses(&b, &mut t); }
    if on("still") { let mut s = b.sim(16); s.start(Start::Rest, 1); b.go(&mut s, 500); let r = s.measure(); t.say(r.total < 1e-6 && (r.higgs - 1.0).abs() < 1e-5, "empty space stays empty", format!("energy {:.1e}", r.total)); }
    if on("wake") { wake(&b, &mut t); }
    println!("{}", if t.fail == 0 { format!("ALL PASSED ({})", t.pass) } else { format!("{} FAILED of {}", t.fail, t.pass + t.fail) });
    (t.fail > 0) as i32
}

fn page(b: &Bench, t: &mut Tally) {
    let mut s = b.sim(32);
    for (kind, first, last) in PAGE {
        let off = |r: &Reading, w: &[f64; 17]| { let all: f64 = w.iter().sum(); r.energy.iter().zip(w).map(|(a, b)| (a - b).abs() / all).fold(0.0, f64::max) };
        s.start(kind, 1);
        let a = off(&s.measure(), &first);
        t.say(a < 1e-6, &format!("{kind:?}: all 17 energies start as on the web page"), format!("worst difference {a:.1e} of the total"));
        b.go(&mut s, 200);
        let a = off(&s.measure(), &last);
        t.say(a < 1e-4, &format!("{kind:?}: and still agree after 200 steps"), format!("worst difference {a:.1e} of the total"));
    }
}

fn steady(b: &Bench, t: &mut Tally) {
    let mut s = b.sim(32);
    for (kind, name) in [(Start::Big, "Higgs switches on"), (Start::All, "shake all 17")] {
        s.start(kind, 1);
        let mut log = vec![s.measure()];
        for _ in 0..20 { b.go(&mut s, 100); log.push(s.measure()); }
        let drift = log.iter().map(|r| (r.total / log[0].total - 1.0).abs()).fold(0.0, f64::max);
        t.say(drift < 0.01, &format!("{name}: energy steady over 2,000 steps"), format!("{:.3}%", 100.0 * drift));
        for (i, n) in ["strong", "weak", "hypercharge"].iter().enumerate() { let (g, f) = log.iter().fold((0.0f64, 0.0f64), |a, r| (a.0.max(r.gauss[i]), a.1.max(r.flow[i]))); t.say(g < 1e-3 * f, &format!("{name}: Gauss's law, {n}"), format!("worst {g:.1e} beside flows of {f:.1e}")); }
        let r = &log[20];
        t.say(r.hyper.abs() < 1e-3 * r.hyper_size, &format!("{name}: total hypercharge stays zero"), format!("{:.1e} of {:.1e}", r.hyper, r.hyper_size));
    }
}

/// Masses are never put into a field directly: each one must come out of the Higgs field. A tiny even swing is timed.
fn masses(b: &Bench, t: &mut Tally) {
    let c = strengths();
    let mut s = b.sim(4);
    for l in &LIST {
        const A: f64 = 1e-3;
        s.start(Start::Rest, 1);
        let co = |x: f64| (1.0 - x * x).sqrt();
        // what to set at every node, and which number to watch
        let (set, link, watch, rest): (Vec<(usize, f64)>, bool, usize, f64) = match (l.group, l.name) {
            (Group::Quark, _) => { let o = 12 * l.pair + 6 * l.iso; (vec![(o, A)], false, o, 0.0) }
            (Group::Lepton, _) => { let o = 36 + 4 * l.pair + 2 * l.iso; (vec![(o, A)], false, o, 0.0) }
            (Group::Higgs, _) => (vec![(50, 0.5f64.sqrt() + A)], false, 50, 0.5f64.sqrt()),
            (_, "gluon") => (vec![(0, co(A)), (1, A), (8, co(A)), (9, -A)], true, 1, 0.0),
            (_, "W boson") => (vec![(36, A), (39, co(A))], true, 36, 0.0),
            (_, n) => { let (w, y) = if n == "Z boson" { (c.cw, -c.sw) } else { (c.sw, c.cw) }; (vec![(38, A * w), (39, co(A * w)), (48, 2.0 * A * y / c.g2)], true, 38, 0.0) }
        };
        for x in 0..64 { for &(k, v) in &set { s.poke(link, x, k, v as f32); } }
        let mut wave = vec![];
        for _ in 0..=80 { wave.push(s.peek(link, 0, watch) as f64 - rest); s.step(5, false); }
        // x(t+h) + x(t-h) = 2 cos(w h) x(t) for any pure swing: fit the cosine by least squares
        let (mut up, mut dn) = (0.0, 0.0);
        for i in 1..80 { up += (wave[i + 1] + wave[i - 1]) * wave[i]; dn += 2.0 * wave[i] * wave[i]; }
        let w = (up / dn).min(1.0).acos() / (5.0 * s.dt);
        let m = 2.0 / s.dt * (w * s.dt / 2.0).sin() * vev();
        if l.mass > 0.5 { t.say((m / l.mass - 1.0).abs() < 0.01, &format!("mass of the {}", l.name), format!("{m:.3} GeV, measured {:.3}", l.mass)); }
        else { let most = if l.mass > 0.05 { 1.5 } else { 0.8 }; t.say(m < most, &format!("mass of the {}", l.name), if l.mass > 0.0 { format!("measured {}, too light to time in this short run; it came out under {most} GeV, as it should", l.mass) } else { format!("none, as it should be (under {most} GeV is as fine as this short run can tell)") }); }
    }
}

/// Shake one field and see which others it wakes. Nothing in the code says which should: it follows from the charges and the forces.
fn wake(b: &Bench, t: &mut Tally) {
    let mut s = b.sim(32);
    let mut shake = |k: usize| { s.start(Start::One(k), 1); b.go(&mut s, 30); let a = s.measure(); b.go(&mut s, 30); let r = s.measure(); let mut e = r.energy.map(|e| e / r.total); if k == 0 || k == 4 { e[16] = e[16].max(a.energy[16] / a.total); } e };
    let (up, top, bottom, neutrino, electron, muon, light) = (shake(0), shake(4), shake(5), shake(6), shake(7), shake(9), shake(12));
    const PH: usize = 12; const Z: usize = 14; const GL: usize = 15; const H: usize = 16;
    let pc = |x: f64| if x < 1e-9 { "none".to_string() } else { format!("{:.2}%", 100.0 * x) };
    let none = |x: f64| x < 1e-9;
    t.say(electron[PH] > 0.01 && electron[Z] > 0.005 && none(electron[GL]), "the electron field wakes light and the Z, never gluons", format!("light {}, Z {}, gluons {}", pc(electron[PH]), pc(electron[Z]), pc(electron[GL])));
    t.say(muon[PH] > 0.01 && none(muon[GL]), "so does the muon field", format!("light {}", pc(muon[PH])));
    t.say(none(neutrino[PH]) && neutrino[Z] > 0.01 && none(neutrino[GL]), "the neutrino field wakes the Z only, never light", format!("light {}, Z {}", pc(neutrino[PH]), pc(neutrino[Z])));
    t.say(bottom[GL] > 0.03 && bottom[GL] > bottom[PH] && bottom[GL] > bottom[Z], "quark fields wake gluons most", format!("bottom: gluons {}, light {}, Z {}", pc(bottom[GL]), pc(bottom[PH]), pc(bottom[Z])));
    t.say(top[H] > 0.05 && up[H] < 0.001 * top[H], "the heaviest quark wakes the Higgs field, a light one hardly does", format!("top {}, up {}", pc(top[H]), pc(up[H])));
    let mut fine = b.sim(64);
    fine.start(Start::One(12), 1);
    b.go(&mut fine, 60);
    let r = fine.measure();
    let f = r.energy[Z] / r.total;
    // The squares of a grid only match smooth space roughly, so a trace leaks from light to the Z. It must fade as the grid gets finer.
    t.say(light.iter().enumerate().all(|(k, e)| k == PH || *e < 1e-5) && f < 0.1 * light[Z], "light on its own wakes nothing, beyond a trace made by the grid", format!("Z {:.1e}, and {f:.1e} on a grid twice as fine", light[Z]));
}
