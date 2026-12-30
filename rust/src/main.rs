//! Precise mode: no picture, just the physics and its readings, with 64-bit or 32-bit numbers.
//!   emergent-fields run [--start stir|one|same|opposite|empty] [--bits 64|32] [--n 64] [--steps 1000] [--every 250] ...
//!   emergent-fields check [name ...]
mod checks;
mod fields;
mod find;
mod lump;
mod real;
mod start;
mod values;

use fields::{Cfg, Sim};
use real::Real;
use start::Start;

const HELP: &str = "Commands
  run     simulate and print readings
          --start stir|one|same|opposite|empty   --bits 64|32   --n 64 (or 16, 32, 128, 256, 512)
          --steps 1000   --every 250   --turn STEP (turn time round at that step)
          --charge 0.303   --lump 500   --speed 0   --gravity 0 (1 = measured strength)
          --kelvin 0   --contact 0 (contact with the heat bath, try 0.02)
  check   compare the physics with known answers; add names to run only some";

fn bad(m: String) -> ! { eprintln!("{m}\n\n{HELP}"); std::process::exit(2) }

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("check") => std::process::exit(checks::run(&args[1..])),
        Some("run") => {}
        _ => { println!("{HELP}"); return; }
    }
    let (mut c, mut kind, mut bits, mut steps, mut every, mut turn, mut q, mut speed) = (Cfg::measured(64), "stir".to_string(), 64, 1000, 250, usize::MAX, 500.0, None);
    for pair in args[1..].chunks(2) {
        let [name, value] = pair else { bad(format!("{} needs a value", pair[0])) };
        if name == "--start" { kind = value.clone(); continue; }
        let num = value.parse::<f64>().ok().filter(|x| x.is_finite() && *x >= 0.0).unwrap_or_else(|| bad(format!("{name}: {value} is not a number of 0 or more")));
        match name.as_str() {
            "--bits" => bits = num as u32,
            "--n" => c.n = num as usize,
            "--steps" => steps = num as usize,
            "--every" => every = (num as usize).max(1),
            "--turn" => turn = num as usize,
            "--charge" => c.e = num,
            "--lump" => q = num,
            "--speed" => speed = Some(num),
            "--gravity" => c.boost = num,
            "--kelvin" => c.kelvin = num,
            "--contact" => c.cool = num,
            _ => bad(format!("There is no setting called {name}")),
        }
    }
    if !c.n.is_power_of_two() || !(16..=512).contains(&c.n) { bad("--n must be 16, 32, 64, 128, 256 or 512".into()); }
    if speed.is_some_and(|v| v >= 1.0) { bad("--speed is a fraction of light speed, so it must be below 1".into()); }
    if q <= 0.0 { bad("--lump must be more than 0".into()); }
    let (gap, miss) = (c.n as f64 * c.dx * 0.4, 1.0 / c.g2.sqrt());
    let start = match kind.as_str() {
        "stir" => Start::Stir,
        "empty" => Start::Empty,
        "one" => Start::One { speed: speed.unwrap_or(0.0) },
        "same" => Start::Pair { sign: 1.0, speed: speed.unwrap_or(0.3), gap, miss },
        "opposite" => Start::Pair { sign: -1.0, speed: speed.unwrap_or(0.3), gap, miss },
        _ => bad(format!("There is no start called {kind}")),
    };
    match bits {
        64 => show::<f64>(c, &start, q, steps, every, turn),
        32 => show::<f32>(c, &start, q, steps, every, turn),
        _ => bad("--bits must be 64 or 32".into()),
    }
}

fn show<R: Real>(c: Cfg, start: &Start, q: f64, steps: usize, every: usize, turn: usize) {
    let m = start::make(c, start, q);
    if let Some(h) = m.holds { println!("Prediction for a lone lump in this box: {}", if h { "it holds together." } else { "it bursts or leaks." }); }
    let mut sim = Sim::<R>::new(m.cfg, &m.now, &m.rate);
    println!("{}-bit numbers, {} nodes a side, {:.0} MB of fields", R::BITS, c.n, sim.megabytes());
    println!("{:>8} {:>18} {:>18} {:>12} {:>14} {:>10} {:>6}  biggest lump: charge, speed, rest mass, energy of motion", "time", "energy", "charge", "Gauss error", "uneven", "kelvin", "lumps");
    let (clock, mut done) = (std::time::Instant::now(), 0);
    loop {
        let r = sim.measure();
        let l = find::lumps(&r.blocks, &sim.cfg);
        let first = l.first().map_or(String::new(), |l| format!("{:.1}, {:.4}, {:.2}, {:.2e}", l.q, l.speed, l.rest, l.motion));
        println!("{:>8.1} {:>18.10} {:>18.10} {:>12.2e} {:>14.8e} {:>10.3e} {:>6}  {first}", r.time, r.e, r.q, r.gauss, r.uneven, r.kelvin, l.len());
        if !r.e.is_finite() { println!("The numbers have become invalid, so the run has stopped."); break; }
        if done >= steps { break; }
        if done == turn { sim.reverse(); println!("         every motion turned round"); }
        let mut k = every.min(steps - done);
        if done < turn && done + k > turn { k = turn - done; }
        sim.step(k);
        done += k;
    }
    println!("{:.1} thousandths of a second a step", clock.elapsed().as_secs_f64() * 1000.0 / steps.max(1) as f64);
}
