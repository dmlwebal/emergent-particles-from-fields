//! The pull of one nucleus, smoothed so that a grid can hold it.
//!
//! A bare nucleus pulls infinitely hard at its centre, which no grid can hold. Inside a small distance `rc` the pull is
//! rounded off, and an extra well is added so that ONE hydrogen atom on its own still has exactly its known energy, minus
//! one half, and its known cloud everywhere further out. Nothing about molecules goes in: the bond has to come out by itself.

/// erf(x), to about 1e-15.
pub fn erf(x: f64) -> f64 {
    if x < 0.0 { return -erf(-x); }
    if x > 6.0 { return 1.0; }
    if x < 2.5 {
        let (mut t, mut s, mut n) = (x, x, 0.0);
        while t.abs() > 1e-17 * s.abs() { n += 1.0; t *= -x * x / n; s += t / (2.0 * n + 1.0); if n > 200.0 { break; } }
        return s * 2.0 / std::f64::consts::PI.sqrt();
    }
    let mut f = 0.0;
    for k in (1..=60).rev() { f = 0.5 * k as f64 / (x + f); }
    1.0 - (-x * x).exp() / ((x + f) * std::f64::consts::PI.sqrt())
}

fn pull(r: f64, rc: f64, w: [f64; 2]) -> f64 { let q = (r / rc).powi(2); -erf(r / rc) / r - (w[0] + w[1] * q) * (-q).exp() }

/// Follows the atom's radial equation outwards at energy -1/2. Gives whether the cloud crosses zero (then the pull is too
/// strong), and how much stronger than the true cloud it is at a distance of 2, once scaled to one electron.
fn follow(rc: f64, w: [f64; 2]) -> (bool, f64) {
    // y = r * cloud, y'' = 2 (V + 1/2) y, by Numerov's method. True answer: y = 2 r exp(-r).
    let h = 0.002;
    let k = |r: f64| 2.0 * (pull(r, rc, w) + 0.5) * h * h / 12.0;
    let (mut a, mut b, mut sum, mut at2) = (0.0, h, h * h, 0.0);
    let mut crossed = false;
    for i in 1..7000 {
        let r = i as f64 * h;
        let c = (2.0 * b * (1.0 + 5.0 * k(r)) - if i == 1 { 0.0 } else { a * (1.0 - k(r - h)) }) / (1.0 - k(r + h));
        if c < 0.0 { crossed = true; break; }
        if i + 1 <= 1000 { sum += c * c; at2 = c; }
        a = b;
        b = c;
        if b > 1e200 { break; }
    }
    // Beyond a distance of 2 both clouds have the same shape, so only the part inside needs adding up.
    let true_in = 1.0 - (-4.0f64).exp() * 13.0;
    let true2 = 4.0 * (-2.0f64).exp();
    let inside = (sum - 0.5 * at2 * at2) * h / (at2 * at2);
    (crossed, inside / (true_in / (true2 * true2)))
}

/// The extra well, (w0 + w1 x^2) exp(-x^2) with x = r / rc, for a smoothing distance `rc`. Two things are matched to the
/// true atom: its energy, and how much of the electron lies inside. The second keeps it right when a neighbour squeezes it.
pub fn well(rc: f64) -> [f64; 2] {
    let first = |w1: f64| { let (mut lo, mut hi) = (-20.0 / rc, 20.0 / rc); for _ in 0..56 { let m = 0.5 * (lo + hi); if follow(rc, [m, w1]).0 { hi = m } else { lo = m } } 0.5 * (lo + hi) };
    let miss = |w1: f64| { let w0 = first(w1); (w0, follow(rc, [w0, w1]).1 - 1.0) };
    let (mut a, mut b) = (0.0, -1.0 / rc);
    let (mut fa, mut fb) = (miss(a).1, miss(b).1);
    for _ in 0..12 { if (fb - fa).abs() < 1e-14 { break; } let c = b - fb * (b - a) / (fb - fa); (a, fa) = (b, fb); b = c; fb = miss(b).1; if fb.abs() < 1e-10 { break; } }
    [miss(b).0, b]
}
