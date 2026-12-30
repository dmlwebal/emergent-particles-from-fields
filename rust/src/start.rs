//! Starting states, worked out in 64-bit. These set fields only, never particles. Same recipes as ../fields.js.
use crate::{fields::Cfg, lump};
use std::f64::consts::PI;

pub enum Start { Stir, Empty, One { speed: f64 }, Pair { sign: f64, speed: f64, gap: f64, miss: f64 } }
pub struct Made { pub cfg: Cfg, pub now: [Vec<f64>; 7], pub rate: [Vec<f64>; 7], pub force: f64, pub holds: Option<bool> }

/// Solves div grad F = scale (q - mean) in the wrapped-round box by Fourier. `vx` is the speed of the source
/// along x, which squashes its field that way, as relativity says.
fn coulomb(q: &[f64], c: &Cfg, scale: f64, vx: f64) -> Vec<f64> {
    let (n, n3) = (c.n, q.len());
    let bits = n.trailing_zeros();
    let rev: Vec<usize> = (0..n).map(|i| i.reverse_bits() >> (usize::BITS - bits)).collect();
    let tw: Vec<(f64, f64)> = (0..n / 2).map(|i| (2.0 * PI * i as f64 / n as f64).sin_cos()).collect();
    let (mut re, mut im) = (q.to_vec(), vec![0.0; n3]);
    let fft = |re: &mut [f64], im: &mut [f64], sign: f64| {
        let (mut xr, mut xi) = (vec![0.0; n], vec![0.0; n]);
        for st in [1, n, n * n] {
            for o in 0..n3 {
                if o / st % n != 0 { continue; }
                for i in 0..n { xr[rev[i]] = re[o + i * st]; xi[rev[i]] = im[o + i * st]; }
                let mut h = 1;
                while h < n {
                    let t = n / (2 * h);
                    for k in (0..n).step_by(2 * h) {
                        for j in 0..h {
                            let (a, b, (s, wr)) = (k + j, k + j + h, tw[j * t]);
                            let wi = sign * s;
                            let (tr, ti) = (xr[b] * wr - xi[b] * wi, xr[b] * wi + xi[b] * wr);
                            xr[b] = xr[a] - tr; xi[b] = xi[a] - ti; xr[a] += tr; xi[a] += ti;
                        }
                    }
                    h *= 2;
                }
                for i in 0..n { re[o + i * st] = xr[i]; im[o + i * st] = xi[i]; }
            }
        }
    };
    fft(&mut re, &mut im, -1.0);
    let l: Vec<f64> = (0..n).map(|i| (2.0 * (2.0 * PI * i as f64 / n as f64).cos() - 2.0) / (c.dx * c.dx)).collect();
    for i in 0..n3 {
        let f = if i > 0 { scale / ((1.0 - vx * vx) * l[i % n] + l[i / n % n] + l[i / n / n]) / n3 as f64 } else { 0.0 };
        re[i] *= f; im[i] *= f;
    }
    fft(&mut re, &mut im, 1.0);
    re
}

pub fn make(mut c: Cfg, start: &Start, lump_q: f64) -> Made {
    let (n, n3) = (c.n, c.n.pow(3));
    let mut a: [Vec<f64>; 7] = std::array::from_fn(|_| vec![0.0; n3]);
    let mut v = a.clone();
    let (mut force, mut holds) = (0.0, None);
    let next = |i: usize, ax: usize| { let st = n.pow(ax as u32); if i / st % n == n - 1 { i - (n - 1) * st } else { i + st } };
    let e = c.charge();
    let list: Vec<(f64, f64, f64)> = match *start { // side, sign of charge, speed
        Start::One { speed } => vec![(0.0, 1.0, speed)],
        Start::Pair { sign, speed, .. } => vec![(-1.0, 1.0, speed), (1.0, sign, -speed)],
        _ => vec![],
    };
    if let Start::Stir = start {
        // An even mist with faint random ripples and perfectly even charge. The random numbers match the browser's.
        let mut seed: u32 = 7;
        let mut rnd = || { seed = seed.wrapping_mul(1664525).wrapping_add(1013904223); seed as f64 / 4294967296.0 };
        let s0 = if c.link { (1.0 - 4.0 * c.f2 * c.mist * c.mist / c.g2).sqrt() } else { 1.0 };
        let (w, m) = (c.f2.sqrt() * s0, 28);
        let waves: Vec<([f64; 3], f64)> = (0..m).map(|_| { let k = [0; 3].map(|_| (rnd() * 12.0 - 6.0 + 0.5).floor()); (k, rnd() * 6.283) }).collect();
        let amp = 0.25 / (m as f64).sqrt();
        for i in 0..n3 {
            let (x, y, z) = ((i % n) as f64, (i / n % n) as f64, (i / n / n) as f64);
            let (mut r, mut q) = (0.0, 0.0);
            for (k, (kv, ph)) in waves.iter().enumerate() {
                let h = (2.0 * PI * (kv[0] * x + kv[1] * y + kv[2] * z) / n as f64 + ph).cos();
                if k & 1 == 1 { q += h } else { r += h }
            }
            let (re, im) = (c.mist * (1.0 + amp * r), c.mist * amp * q);
            let k = w * c.mist * c.mist / (re * re + im * im);
            a[0][i] = re; a[1][i] = im; a[2][i] = s0 - 1.0; v[0][i] = -k * im; v[1][i] = k * re;
        }
        c.qbar = 2.0 * w * c.mist * c.mist;
    } else if !list.is_empty() {
        let (p, ok) = lump::plan(c.f2, c.g2, e, lump_q, n as f64 * c.dx);
        holds = Some(ok);
        let (sp, gap, miss) = match *start { Start::Pair { speed, gap, miss, .. } => (speed, gap, miss), _ => (list[0].2, 0.0, 0.0) };
        let (ga, far, mid) = (1.0 / (1.0 - sp * sp).sqrt(), 0.95 * p.u.len() as f64 * p.h, n as f64 * c.dx / 2.0);
        let look = |t: &[f64], r: f64| { let y = (r / p.h - 0.5).max(0.0); let j = (y as usize).min(t.len() - 2); t[j] + (y - j as f64) * (t[j + 1] - t[j]) };
        let place = |i: usize, side: f64| ((i % n) as f64 * c.dx - mid - side * gap / 2.0, (i / n % n) as f64 * c.dx - mid - side * miss, (i / n / n) as f64 * c.dx - mid);
        let len = |x: f64, y: f64, z: f64| (x * x + y * y + z * z).sqrt();
        let moving = e > 0.0 && sp != 0.0;
        if moving {
            for &(side, ch, vx) in &list {
                // A moving charge brings a squashed electric field and a magnetic field with it.
                let q: Vec<f64> = (0..n3).map(|i| { let (x, y, z) = place(i, side); let r = len(ga * x, y, z); if r <= far { 2.0 * ga * ch * look(&p.w, r) * look(&p.u, r).powi(2) } else { 0.0 } }).collect();
                let f = coulomb(&q, &c, e, vx);
                for i in 0..n3 {
                    a[3][i] += vx * (f[i] + f[next(i, 0)]) / 2.0;
                    for ax in 0..3 { let squash = if ax == 0 { 1.0 - vx * vx } else { 1.0 }; v[3 + ax][i] += squash * (f[next(i, ax)] - f[i]) / c.dx; }
                }
            }
        }
        for &(side, ch, vx) in &list {
            let node = |s: f64| ((mid + side * s) / c.dx).round() as usize % n;
            let at0 = node(gap / 2.0) + n * (node(miss) + n * node(0.0));
            let twist = if moving { e * a[3][at0] - ga * vx * ch * p.w[0] } else { -ga * vx * ch * p.om };
            for i in 0..n3 {
                let (x, y, z) = place(i, side);
                let r = len(ga * x, y, z);
                if r > far { continue; }
                let (tiny, p0, s0) = (0.01, look(&p.u, r), look(&p.s, r));
                let r1 = len(ga * x + tiny, y, z);
                let (dp, ds, w) = ((look(&p.u, r1) - p0) / tiny, (look(&p.s, r1) - s0) / tiny, ch * look(&p.w, r));
                let ((si, co), vr, vi) = ((twist * x).sin_cos(), -ga * vx * dp, w * ga * p0);
                a[0][i] += p0 * co; a[1][i] += p0 * si; a[2][i] += s0 - 1.0;
                v[0][i] += vr * co - vi * si; v[1][i] += vr * si + vi * co; v[2][i] -= ga * vx * ds;
            }
        }
        let q: Vec<f64> = (0..n3).map(|i| 2.0 * (a[0][i] * v[1][i] - a[1][i] * v[0][i])).collect();
        c.qbar = q.iter().sum::<f64>() / n3 as f64;
        if e > 0.0 && !moving {
            let f = coulomb(&q, &c, e, 0.0);
            for i in 0..n3 { for ax in 0..3 { v[3 + ax][i] = (f[next(i, ax)] - f[i]) / c.dx; } }
            if list.len() == 2 { // the push on the right-hand lump, for predictions
                let left: Vec<f64> = q.iter().enumerate().map(|(i, &x)| if i % n < n / 2 { x } else { 0.0 }).collect();
                let f = coulomb(&left, &c, e, 0.0);
                force = (0..n3).filter(|i| i % n > n / 2).map(|i| e * q[i] * (f[next(i, 0)] - f[i - 1]) / (2.0 * c.dx) * c.dx.powi(3)).sum();
            }
        }
    }
    if c.g4() > 0.0 { // the dip that belongs to what is in the box at the start
        let src: Vec<f64> = (0..n3).map(|i| {
            let (r2, h) = (a[0][i].powi(2) + a[1][i].powi(2), a[2][i]);
            let pot = c.f2 * (1.0 + h).powi(2) * r2 + c.g2 / 8.0 * (h * (2.0 + h)).powi(2);
            4.0 * (v[0][i].powi(2) + v[1][i].powi(2)) + 2.0 * v[2][i].powi(2) - 2.0 * pot + v[3][i].powi(2) + v[4][i].powi(2) + v[5][i].powi(2)
        }).collect();
        c.sbar = src.iter().sum::<f64>() / n3 as f64;
        a[6] = coulomb(&src, &c, c.g4(), 0.0);
    }
    Made { cfg: c, now: a, rate: v, force, holds }
}
