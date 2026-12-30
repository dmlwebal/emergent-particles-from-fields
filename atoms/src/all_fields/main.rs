//! All 17 known fields in one cube. `all-fields` opens a window; `all-fields run` works without one; `all-fields check` tests it.
mod check;
#[path = "../look.rs"] #[allow(dead_code)] mod look;
mod paint;
mod sim;
mod window;

const HELP: &str = "all-fields                      open the window
all-fields run [start] [steps]  run without a window and print where the energy is (0 steps: time each part)
all-fields check [part]         test it: page, steady, masses, still, wake, or all of them
  start: higgs (it switches on from nothing), all (shake all 17), or one field, such as electron, top, gluon, \"W boson\"
  --grid 48   points along each side, a multiple of 4. More points make a larger cube and need a stronger graphics card
  --picture file.png 30   save a picture of the window after so many seconds, then close";

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let after = |f: &str| a.iter().position(|x| x == f).and_then(|i| a.get(i + 1)).cloned();
    let stop = |t: String| -> ! { eprintln!("{t}"); std::process::exit(1) };
    if a.iter().any(|x| x == "--help" || x == "-h") { println!("{HELP}"); return; }
    if a.first().is_some_and(|x| x == "check") { std::process::exit(check::run(&a[1..])); }
    let n: usize = after("--grid").map_or(48, |x| x.parse().unwrap_or(0));
    if n % 4 != 0 || !(16..=1024).contains(&n) { stop("--grid must be a multiple of 4 from 16 to 1024".into()); }
    let named = |x: &str| sim::LIST.iter().position(|f| f.name == x || f.name.split(' ').next() == Some(x) && f.name.matches(' ').count() == 1 && !f.name.ends_with("neutrino"));
    let start = a.iter().find_map(|x| match x.as_str() { "higgs" => Some(sim::Start::Big), "all" => Some(sim::Start::All), x => named(x).map(sim::Start::One) }).unwrap_or(sim::Start::Big);
    if a.first().is_some_and(|x| x == "run") {
        let steps = (1..a.len()).filter(|&i| !a[i - 1].starts_with("--")).find_map(|i| a[i].parse().ok()).unwrap_or(1000);
        return run(start, n, steps);
    }
    let shot = a.iter().position(|x| x == "--picture").and_then(|i| Some((a.get(i + 1)?.clone(), a.get(i + 2)?.parse().ok()?)));
    if let Err(e) = window::run(start, n, shot) { stop(format!("The window could not open: {e}")); }
}

fn run(start: sim::Start, n: usize, steps: u64) {
    let (d, q, name) = sim::device();
    let most = d.limits().max_storage_buffer_binding_size as u64;
    if sim::largest(n) > most { eprintln!("This cube needs one field of {} MB; {name} allows {} MB.", sim::largest(n) / 1_000_000, most / 1_000_000); std::process::exit(1); }
    let t = std::time::Instant::now();
    let mut s = sim::Sim::new(&d, &q, n);
    s.start(start, 1);
    println!("{name}\n{n} x {n} x {n} points, {:.2e} metres a side, {} MB, ready in {:.1} s", n as f64 * sim::metres(), s.bytes / 1_000_000, t.elapsed().as_secs_f64());
    if steps == 0 { for (p, ms) in s.speed() { println!("{p:12} {ms:7.2} ms"); } return; }
    let t = std::time::Instant::now();
    let first = s.measure().total;
    loop {
        let r = s.measure();
        let mut o: Vec<usize> = (0..17).collect();
        o.sort_by(|&a, &b| r.energy[b].total_cmp(&r.energy[a]));
        println!("step {:5} {:6.1} s  Higgs {:.4}  energy {:.5} ({:+.3}%)  {}", s.steps, t.elapsed().as_secs_f64(), r.higgs, r.total, 100.0 * (r.total / first - 1.0), o[..6].iter().map(|&k| format!("{} {:.2}%", sim::LIST[k].name, 100.0 * r.energy[k] / r.total)).collect::<Vec<_>>().join(", "));
        if s.steps >= steps { return; }
        let mut go = (steps - s.steps).min((steps / 10).max(1)) as u32;
        while go > 0 { let k = go.min(10); s.step(k, false); s.wait(); go -= k; }
    }
}
