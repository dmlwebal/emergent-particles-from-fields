//! The same two atoms worked out a completely different way, to check the grid against.
//!
//! No grid, no smoothing and no time steps: each cloud is a sum of round bumps (Gaussians) whose energies are known
//! exactly by formula, with bare point nuclei. This is how chemists have done it since the 1950s.
//! Atomic units throughout.
use crate::nucleus::erf;
use std::f64::consts::PI;

pub type M = Vec<Vec<f64>>;
fn zero(n: usize) -> M { vec![vec![0.0; n]; n] }
fn mul(a: &M, b: &M) -> M {
    let (n, m, k) = (a.len(), b[0].len(), b.len());
    let mut c = vec![vec![0.0; m]; n];
    for i in 0..n { for l in 0..k { let x = a[i][l]; for j in 0..m { c[i][j] += x * b[l][j]; } } }
    c
}
fn flip(a: &M) -> M { (0..a[0].len()).map(|j| a.iter().map(|r| r[j]).collect()).collect() }

/// Every level of a symmetric table and its shape, lowest first (Jacobi's method).
pub fn levels(a: &M) -> (Vec<f64>, M) {
    let n = a.len();
    let mut a = a.clone();
    let mut v = zero(n);
    for i in 0..n { v[i][i] = 1.0; }
    for _ in 0..60 {
        let off: f64 = (0..n).flat_map(|i| (0..i).map(move |j| (i, j))).map(|(i, j)| a[i][j] * a[i][j]).sum();
        if off < 1e-22 { break; }
        for p in 0..n { for q in p + 1..n {
            if a[p][q].abs() < 1e-300 { continue; }
            let t = (a[q][q] - a[p][p]) / (2.0 * a[p][q]);
            let t = if t == 0.0 { 1.0 } else { t.signum() / (t.abs() + (t * t + 1.0).sqrt()) };
            let c = 1.0 / (t * t + 1.0).sqrt();
            let s = t * c;
            for k in 0..n { let (x, y) = (a[k][p], a[k][q]); a[k][p] = c * x - s * y; a[k][q] = s * x + c * y; }
            for k in 0..n { let (x, y) = (a[p][k], a[q][k]); a[p][k] = c * x - s * y; a[q][k] = s * x + c * y; }
            for k in 0..n { let (x, y) = (v[k][p], v[k][q]); v[k][p] = c * x - s * y; v[k][q] = s * x + c * y; }
        } }
    }
    let mut o: Vec<usize> = (0..n).collect();
    o.sort_by(|&i, &j| a[i][i].partial_cmp(&a[j][j]).unwrap());
    (o.iter().map(|&i| a[i][i]).collect(), (0..n).map(|k| o.iter().map(|&i| v[k][i]).collect()).collect())
}

fn f0(t: f64) -> f64 { if t < 1e-8 { 1.0 - t / 3.0 } else { 0.5 * (PI / t).sqrt() * erf(t.sqrt()) } }

/// Lowest energy of two hydrogen atoms `gap` apart. `same`: the electrons' spins are the same.
pub fn energy(gap: f64, same: bool) -> f64 {
    // The bumps: ten sizes on each nucleus, and wider ones just beside each nucleus and midway, so clouds can lean.
    let mut g: Vec<(f64, f64)> = Vec::new(); // (sharpness, place along the line)
    for side in [-0.5, 0.5] {
        for k in 0..10 { g.push((0.05 * 3.1f64.powi(k), side * gap)); }
        for (a, d) in [(0.35, 0.5), (1.1, 0.3), (3.5, 0.15)] { for w in [-1.0, 1.0] { g.push((a, side * gap + w * d)); } }
    }
    for a in [0.15, 0.6] { g.push((a, 0.0)); }
    let n = g.len();
    // Each bump scaled to one electron.
    let c: Vec<f64> = g.iter().map(|b| (2.0 * b.0 / PI).powf(0.75)).collect();
    let pair = |i: usize, j: usize| {
        let ((a, x), (b, y)) = (g[i], g[j]);
        let p = a + b;
        (p, (a * x + b * y) / p, (-a * b / p * (x - y).powi(2)).exp() * c[i] * c[j], a * b / p, (x - y).powi(2))
    };
    let (mut s, mut h) = (zero(n), zero(n));
    for i in 0..n { for j in 0..n {
        let (p, x, k, r, d) = pair(i, j);
        s[i][j] = k * (PI / p).powf(1.5);
        h[i][j] = r * (3.0 - 2.0 * r * d) * s[i][j] - 2.0 * PI / p * k * (f0(p * (x + gap / 2.0).powi(2)) + f0(p * (x - gap / 2.0).powi(2)));
    } }
    // Push between every pair of pairs.
    let list: Vec<(usize, usize)> = (0..n).flat_map(|i| (0..=i).map(move |j| (i, j))).collect();
    let pairs: Vec<_> = list.iter().map(|&(i, j)| pair(i, j)).collect();
    let mut index = vec![vec![0; n]; n];
    for (k, &(i, j)) in list.iter().enumerate() { index[i][j] = k; index[j][i] = k; }
    let push: M = pairs.iter().map(|a| pairs.iter().map(|b| {
        let (p, q) = (a.0, b.0);
        2.0 * PI.powf(2.5) / (p * q * (p + q).sqrt()) * a.2 * b.2 * f0(p * q / (p + q) * (a.1 - b.1).powi(2))
    }).collect()).collect();
    // Make the bumps independent of each other, leaving out near copies.
    let (e, v) = levels(&s);
    let keep: Vec<usize> = (0..n).filter(|&i| e[i] > 1e-7).collect();
    let x: M = (0..n).map(|k| keep.iter().map(|&i| v[k][i] / e[i].sqrt()).collect()).collect();
    let xt = flip(&x);
    let solve = |f: &M| { let (e, y) = levels(&mul(&xt, &mul(f, &x))); (e, mul(&x, &y)) };
    let cloud = |v: &M, k: usize| -> M { (0..n).map(|i| (0..n).map(|j| v[i][k] * v[j][k]).collect()).collect() };
    let coulomb = |d: &M| -> M { let w: Vec<f64> = list.iter().map(|&(i, j)| d[i][j] * if i == j { 1.0 } else { 2.0 }).collect();
        let t: Vec<f64> = push.iter().map(|r| r.iter().zip(&w).map(|(a, b)| a * b).sum()).collect();
        (0..n).map(|i| (0..n).map(|j| t[index[i][j]]).collect()).collect() };
    let exchange = |d: &M| -> M { let mut k = zero(n); for i in 0..n { for j in 0..n { let mut t = 0.0; for a in 0..n { for b in 0..n { t += d[a][b] * push[index[i][a]][index[j][b]]; } } k[i][j] = t; } } k };
    let dot = |a: &M, b: &M| -> f64 { a.iter().flatten().zip(b.iter().flatten()).map(|(x, y)| x * y).sum() };
    let add = |a: &M, b: &M, t: f64| -> M { (0..n).map(|i| (0..n).map(|j| a[i][j] + t * b[i][j]).collect()).collect() };
    // Start with one electron on each atom, then let each settle in the other's push until nothing changes.
    let alone = |side: f64| { let mut f = h.clone(); for i in 0..n { for j in 0..n { let (p, q, k, _, _) = pair(i, j); f[i][j] += 2.0 * PI / p * k * f0(p * (q + side * gap / 2.0).powi(2)); } } cloud(&solve(&f).1, 0) };
    let (mut d1, mut d2) = (alone(1.0), alone(-1.0));
    let mut last = 0.0;
    for step in 0..400 {
        let e;
        let (n1, n2);
        if same {
            let d = add(&d1, &d2, 1.0);
            let f = add(&coulomb(&d), &exchange(&d), -1.0);
            e = dot(&d, &h) + 0.5 * dot(&d, &f);
            let v = solve(&add(&h, &f, 1.0)).1;
            (n1, n2) = (cloud(&v, 0), cloud(&v, 1));
        } else {
            let (j1, j2) = (coulomb(&d1), coulomb(&d2));
            e = dot(&d1, &h) + dot(&d2, &h) + dot(&d1, &j2);
            (n1, n2) = (cloud(&solve(&add(&h, &j2, 1.0)).1, 0), cloud(&solve(&add(&h, &j1, 1.0)).1, 0));
        }
        if step > 3 && (e - last).abs() < 1e-9 { return e + 1.0 / gap; }
        last = e;
        let w = if step == 0 { 1.0 } else { 0.6 };
        d1 = add(&add(&zero(n), &d1, 1.0 - w), &n1, w);
        d2 = add(&add(&zero(n), &d2, 1.0 - w), &n2, w);
    }
    last + 1.0 / gap
}

/// The distance with the lowest energy, and that energy.
pub fn bond() -> (f64, f64) {
    let f = |r: f64| energy(r, false);
    let (mut a, mut b) = (1.2, 1.6);
    let k = 0.618034;
    let (mut x, mut y) = (b - k * (b - a), a + k * (b - a));
    let (mut fx, mut fy) = (f(x), f(y));
    while b - a > 2e-3 { if fx < fy { b = y; y = x; fy = fx; x = b - k * (b - a); fx = f(x); } else { a = x; x = y; fx = fy; y = a + k * (b - a); fy = f(y); } }
    let r = 0.5 * (a + b);
    (r, f(r))
}
