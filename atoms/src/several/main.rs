//! Several atoms, from the electrons' own equation. `several-atoms` opens a window; `several-atoms run water` works
//! without one; `several-atoms check` tests it.
mod check;
mod elements;
#[path = "../look.rs"] mod look;
#[path = "../nucleus.rs"] #[allow(dead_code)] mod nucleus;
#[path = "../predict.rs"] #[allow(dead_code)] mod predict;
mod sim;
mod window;

const HELP: &str = "several-atoms                        open the window
several-atoms run [atoms] [steps]    run without a window and print the shapes
several-atoms check [part]           test it: basic, shapes, angles, groups, ring, finer, or all of them
  atoms: 4h 8h water ammonia methane nitrogen co2 ethylene benzene waters lih helium
  --pair 1           show one pair of electrons, lowest energy first
  --picture file.png 30   save a picture of the window after so many seconds, then close
  --file atoms.txt   your own atoms, one a line: O 0.0 0.1 -0.2 (angstroms; H He Li C N O F)
  --grid 96          points along each side, a multiple of 8 (80 or 96 unless you say). More points need a stronger graphics card
  --side 10          length of each side in angstroms (8 or 10 unless you say). Keep side / grid near 0.1 or below";

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let after = |f: &str| a.iter().position(|x| x == f).and_then(|i| a.get(i + 1)).cloned();
    let stop = |t: String| -> ! { eprintln!("{t}"); std::process::exit(1) };
    if a.iter().any(|x| x == "--help" || x == "-h") { println!("{HELP}"); return; }
    if a.first().is_some_and(|x| x == "check") { std::process::exit(check::run(&a[1..])); }
    let set = a.iter().find_map(|x| elements::SETS.iter().position(|s| s.0 == x));
    let text = match after("--file") { Some(f) => std::fs::read_to_string(&f).unwrap_or_else(|e| stop(format!("{f}: {e}"))), None => elements::SETS[set.unwrap_or(2)].2.into() };
    let atoms = elements::parse(&text).unwrap_or_else(|e| stop(e));
    let (n, side) = sim::room(&atoms);
    let side: f64 = after("--side").map_or(side, |x| x.parse().unwrap_or(0.0));
    let n: u32 = after("--grid").map_or(n, |x| x.parse().unwrap_or(0));
    if n % 8 != 0 || !(32..=1024).contains(&n) { stop("--grid must be a multiple of 8 from 32 to 1024".into()); }
    if !(5.0..=200.0).contains(&side) { stop("--side must be from 5 to 200 angstroms".into()); }
    if let Some(p) = elements::problem(&atoms, side) { stop(p); }
    if a.first().is_some_and(|x| x == "run") { let steps = (1..a.len()).filter(|&i| !a[i - 1].starts_with("--") || a[i - 1] == "--hold").find_map(|i| a[i].parse().ok()).unwrap_or(3000); run(&atoms, n, side, steps, a.iter().any(|x| x == "--hold")); return; }
    let shot = a.iter().position(|x| x == "--picture").and_then(|i| Some((a.get(i + 1)?.clone(), a.get(i + 2)?.parse().ok()?)));
    let set = if after("--file").is_some() { None } else { Some(set.unwrap_or(2)) };
    if let Err(e) = window::run(set, atoms, n, side, after("--pair").and_then(|x| x.parse().ok()).unwrap_or(0), shot) { stop(format!("The window could not open: {e}")); }
}

pub fn shape(atoms: &elements::Atoms, r: &sim::Reading) -> String {
    let j = sim::joined(atoms, &r.at);
    let name = |i: usize| elements::TABLE[atoms[i].0].name;
    format!("{} | {} | {}", sim::molecules(atoms, &j).join(" + "), j.iter().map(|b| format!("{}{} {:.3}", name(b.0), name(b.1), b.2)).collect::<Vec<_>>().join(" "), sim::angles(&r.at, &j).iter().map(|b| format!("{}{}{} {:.1}", name(b.0), name(b.1), name(b.2), b.3)).collect::<Vec<_>>().join(" "))
}

fn run(atoms: &elements::Atoms, n: u32, side: f64, steps: u64, hold: bool) {
    let (d, q, name) = sim::device();
    let (most, need) = (d.limits().max_storage_buffer_binding_size as u64, sim::largest(atoms, n));
    if need > most { eprintln!("This cube needs one field of {} MB; {name} allows {} MB.", need / 1_000_000, most / 1_000_000); std::process::exit(1); }
    let mut s = sim::Sim::new(&d, &q, n, side / sim::BOHR, atoms, hold);
    println!("{name}\n{} atoms, {} electron pairs, {n} x {n} x {n} points over {side} angstroms, {} MB", atoms.len(), s.k, s.bytes / 1_000_000);
    if steps == 0 { for (p, ms) in s.speed() { println!("{p:6} {ms:6.2} ms"); } return; }
    let t = std::time::Instant::now();
    loop {
        let r = s.read();
        println!("step {:5}  {:6.1} s  energy {:.5}  {}", s.steps, t.elapsed().as_secs_f64(), r.energy, shape(atoms, &r));
        if s.steps >= steps { println!("levels, eV: {}\nparts: {:?}\nstrongest pull left: {:.4}", r.levels.iter().map(|e| format!("{:.2}", e * sim::HARTREE)).collect::<Vec<_>>().join(" "), r.parts, r.force.iter().flatten().fold(0f64, |a, b| a.max(b.abs()))); break; }
        for _ in 0..50 { s.step(10); s.wait(); if s.steps >= steps { break; } }
    }
}
