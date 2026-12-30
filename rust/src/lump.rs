//! The exact shape of one round lump holding a chosen charge, found by letting its energy run
//! downhill at fixed charge. The same method as ../lump.js: only distance from the centre matters.
use std::f64::consts::PI;

#[derive(Clone)]
pub struct Lump { pub u: Vec<f64>, pub s: Vec<f64>, pub w: Vec<f64>, pub om: f64, pub h: f64, pub holds: bool }

fn tri(a: &[f64], b: &[f64], c: &[f64], d: &[f64]) -> Vec<f64> {
    let n = b.len();
    let (mut k, mut x) = (vec![0.0; n], vec![0.0; n]);
    k[0] = c[0] / b[0];
    x[0] = d[0] / b[0];
    for i in 1..n { let m = b[i] - a[i] * k[i - 1]; k[i] = c[i] / m; x[i] = (d[i] - a[i] * x[i - 1]) / m; }
    for i in (0..n - 1).rev() { x[i] -= k[i] * x[i + 1]; }
    x
}

fn solve(f2: f64, g2: f64, e: f64, q: f64, from: Option<&Lump>, h: f64, n: usize) -> Lump {
    let (m, tau) = (f2.sqrt(), 0.5 / f2);
    let r: Vec<f64> = (0..n).map(|i| (i as f64 + 0.5) * h).collect();
    let vol: Vec<f64> = (0..n).map(|i| 4.0 * PI / 3.0 * h.powi(3) * (((i + 1) as f64).powi(3) - (i as f64).powi(3))).collect();
    let area: Vec<f64> = (0..=n).map(|i| 4.0 * PI * (i as f64 * h).powi(2) / h).collect();
    let (mut u, mut s) = match from {
        Some(p) => (p.u.clone(), p.s.clone()),
        None => { let big = (4.2 / m).max((2.0 * q / g2).powf(0.25));
            (r.iter().map(|&x| if x < big { (PI * x / big).sin() / x * big / 3.0 } else { 1e-6 }).collect(), r.iter().map(|&x| 0.5 * (1.0 + (x - big).tanh())).collect()) }
    };
    let (mut a, mut b, mut c, mut d) = (vec![0.0; n], vec![0.0; n], vec![0.0; n], vec![0.0; n]);
    let all = 4.0 * PI / 3.0 * (n as f64 * h).powi(3);
    let out = |i: usize| if i < n - 1 { area[i + 1] } else { 0.0 };
    // w: how fast the matter field turns, as felt locally. With charge, an even opposite background fills the ball.
    let turning = |u: &[f64]| -> (Vec<f64>, f64) {
        if e == 0.0 { let i: f64 = (0..n).map(|i| 2.0 * u[i] * u[i] * vol[i]).sum(); return (vec![q / i; n], q / i); }
        let (mut a, mut b, mut c, mut d) = (vec![0.0; n], vec![0.0; n], vec![0.0; n], vec![0.0; n]);
        for i in 0..n { a[i] = -area[i]; c[i] = -out(i); b[i] = area[i] + out(i) + 2.0 * e * e * u[i] * u[i] * vol[i]; d[i] = e * e * q / all * vol[i]; }
        let w = tri(&a, &b, &c, &d);
        let om = w[0];
        (w, om)
    };
    let mut last = 1e9;
    for it in 0..4000 {
        let (w, _) = turning(&u);
        for i in 0..n {
            a[i] = -tau * area[i] / vol[i]; c[i] = -tau * out(i) / vol[i];
            b[i] = 1.0 + tau * (area[i] + area[i + 1]) / vol[i] + tau * f2 * s[i] * s[i];
            d[i] = u[i] * (1.0 + tau * w[i] * w[i]);
        }
        let u1 = tri(&a, &b, &c, &d);
        for i in 0..n { b[i] = 1.0 + tau * (area[i] + out(i)) / vol[i] + tau * (0.5 * g2 * s[i] * s[i] + 2.0 * f2 * u1[i] * u1[i]); d[i] = s[i] * (1.0 + tau * 0.5 * g2); }
        s = tri(&a, &b, &c, &d);
        u = u1;
        if it % 200 == 199 {
            let (w, om) = turning(&u);
            let mut energy: f64 = if e > 0.0 { 0.0 } else { 0.5 * om * q };
            for i in 0..n {
                if e > 0.0 { energy += vol[i] * (w[i] * u[i]).powi(2) + if i < n - 1 { area[i + 1] * (w[i + 1] - w[i]).powi(2) / (2.0 * e * e) } else { 0.0 }; }
                let (du, ds) = if i < n - 1 { (u[i + 1] - u[i], s[i + 1] - s[i]) } else { (-u[i], 0.0) };
                energy += area[i + 1] * (du * du + 0.5 * ds * ds) + vol[i] * (f2 * s[i] * s[i] * u[i] * u[i] + g2 / 8.0 * (s[i] * s[i] - 1.0).powi(2));
            }
            if (energy / last - 1.0).abs() < 1e-8 { break; }
            last = energy;
        }
    }
    let (w, om) = turning(&u);
    let (mut sum, mut r90) = (0.0, 0.0);
    for i in 0..n { sum += 2.0 * w[i] * u[i] * u[i] * vol[i]; if sum < 0.9 * q { r90 = r[i]; } }
    let holds = s[0] < 0.6 && r90 < 0.6 * n as f64 * h;
    Lump { holds, u, s, w, om, h }
}

/// Shape to start from, and whether theory says it can hold. If it cannot, the shape is the last one that could.
pub fn plan(f2: f64, g2: f64, e: f64, q: f64, side: f64) -> (Lump, bool) {
    let h = 0.175 / f2.sqrt();
    let n = ((3.0 / 4.0 / PI).cbrt() * side / h).round().max(120.0) as usize;
    let r = solve(f2, g2, e, q, None, h, n);
    if r.holds || e == 0.0 { let k = r.holds; return (r, k); }
    let mut p = solve(f2, g2, 0.0, q, None, h, n);
    let mut start = p.clone();
    for k in 1..=8 { if !p.holds { break; } start = p.clone(); p = solve(f2, g2, e * k as f64 / 8.0, q, Some(&p), h, n); }
    if p.holds { (p, true) } else { (start, false) }
}
