//! Two hydrogen atoms, from the electrons' own equation. `two-atoms` opens a window; `two-atoms check` tests it.
mod check;
mod look;
mod nucleus;
mod predict;
mod sim;
mod window;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    if a.first().is_some_and(|x| x == "check") { std::process::exit(check::run(&a[1..])); }
    // two-atoms [opposite|same|one] [--picture file.png seconds]
    let kind = match a.first().map(|s| s.as_str()) { Some("same") => sim::Kind::Same, Some("one") => sim::Kind::One, _ => sim::Kind::Opposite };
    let shot = a.iter().position(|x| x == "--picture").and_then(|i| Some((a.get(i + 1)?.clone(), a.get(i + 2)?.parse().ok()?)));
    if let Err(e) = window::run(kind, shot) { eprintln!("The window could not open: {e}"); std::process::exit(1); }
}
