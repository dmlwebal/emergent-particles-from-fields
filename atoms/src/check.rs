//! Compares the grid with answers worked out another way (predict.rs) and with measurements.
use crate::{predict, sim::{self, Kind, Sim, BOHR, HARTREE}};

pub fn run(want: &[String]) -> i32 {
    let on = |s: &str| want.is_empty() || want.iter().any(|w| w == s);
    let (d, q, name) = sim::device();
    println!("  {name}");
    let (mut bad, mut done) = (0, 0);
    let mut ok = |pass: bool, what: &str, note: String| { done += 1; bad += !pass as i32; println!("{} {what}: {note}", if pass { "PASS" } else { "FAIL" }); };
    let mut s = Sim::new(&d, &q, 128, 1.0 / BOHR * 10.0); // 1 nanometre a side
    let go = |s: &mut Sim, k: u32| { for _ in 0..k / 25 { s.step(25); s.wait(); } s.read() };
    if on("one") {
        let t = std::time::Instant::now();
        s.start(Kind::One, 0.0, false);
        let e = go(&mut s, 500).energy;
        println!("  {:.1} ms a step", t.elapsed().as_secs_f64() * 2.0);
        ok((e + 0.5).abs() < 0.0015, "one atom has hydrogen's energy", format!("{:.3} eV, known -13.606 eV", e * HARTREE));
        s.start_at(Kind::One, 0.0, false, [0.5 * s.dx, 0.25 * s.dx, 0.0]);
        let f = go(&mut s, 500).energy;
        ok((e - f).abs() < 0.0005, "it does not matter where between the grid points it sits", format!("energy moves by {:.4} eV", (e - f).abs() * HARTREE));
    }
    if on("held") {
        for same in [false, true] { for gap in [1.4, 2.0, 3.0] {
            s.start(if same { Kind::Same } else { Kind::Opposite }, gap, true);
            let r = go(&mut s, 700);
            let p = predict::energy(gap, same);
            ok((r.energy - p).abs() < 0.003, &format!("{} spins held {:.2} angstrom apart", if same { "same" } else { "opposite" }, gap * BOHR), format!("{:.3} eV, predicted {:.3} eV", r.energy * HARTREE, p * HARTREE));
            let h = 0.02;
            let f = -(predict::energy(gap + h, same) - predict::energy(gap - h, same)) / (2.0 * h);
            ok((r.force - f).abs() < 0.004, "  and the force on each nucleus", format!("{:+.4}, predicted {:+.4} (minus pulls together)", r.force, f));
            println!("  parts, eV: movement {:.2}, nuclei {:.2}, push between the electrons {:.2}, exchange {:.2}", r.kinetic * HARTREE, r.nuclei * HARTREE, r.push * HARTREE, r.exchange * HARTREE);
        } }
    }
    if on("bond") {
        s.start(Kind::Opposite, 3.0, false);
        let mut line = String::new();
        let mut r = s.read();
        for _ in 0..12 { r = go(&mut s, 150); line += &format!(" {:.2}", r.gap * BOHR); }
        println!("  distance, angstrom:{line}");
        let (g, e) = predict::bond();
        ok((r.gap / g - 1.0).abs() < 0.02, "let go, two atoms pull together and settle", format!("{:.3} angstrom apart, predicted {:.3}, measured 0.741", r.gap * BOHR, g * BOHR));
        ok((r.energy - e).abs() < 0.003, "energy let go by the bond", format!("{:.2} eV, predicted {:.2}, measured 4.75", (-1.0 - r.energy) * HARTREE, (-1.0 - e) * HARTREE));
    }
    if on("pauli") {
        s.start(Kind::Same, 1.4, false);
        let a = s.read();
        let r = go(&mut s, 900);
        ok(r.gap > 3.0, "with the same spin they push apart instead (Pauli exclusion)", format!("from {:.2} to {:.2} angstrom", a.gap * BOHR, r.gap * BOHR));
        ok(r.overlap.abs() < 1e-3, "and their clouds stay different states", format!("overlap {:.1e}", r.overlap));
    }
    println!("{} ({done} checks)", if bad == 0 && done > 0 { "ALL PASSED".into() } else { format!("{} FAILED", bad.max(1)) });
    (bad > 0 || done == 0) as i32
}
