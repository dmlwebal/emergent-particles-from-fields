//! The physics: the same equations as the shaders in ../fields.js, on the main processor.
//! Seven numbers at every node: a and b (matter field), s - 1 (Higgs-like field), three parts of the
//! electromagnetic field, and Phi (dip in spacetime). Nothing here knows what a particle is.
use crate::{real::Real, values};
use std::{f64::consts::PI, thread};

#[derive(Clone, Copy)]
pub struct Cfg {
    pub n: usize, pub dx: f64, pub dt: f64, pub f2: f64, pub g2: f64, pub e: f64,
    pub boost: f64,  // multiplies gravity; 0 = off, 1 = measured strength
    pub cool: f64,   // contact with the heat bath
    pub kelvin: f64, // temperature of the heat bath
    pub link: bool,  // false: the fields ignore each other (control run)
    pub mist: f64, pub qs: f64, pub qbar: f64, pub sbar: f64,
}
impl Cfg {
    pub fn measured(n: usize) -> Self {
        let v = values::vev();
        Cfg { n, dx: 1.0, dt: 0.2, f2: (values::TOP / v).powi(2), g2: (values::HIGGS / v).powi(2), e: (4.0 * PI / values::ALPHA_INV).sqrt(),
            boost: 0.0, cool: 0.0, kelvin: 0.0, link: true, mist: 0.22, qs: 1.3, qbar: 0.0, sbar: 0.0 }
    }
    pub fn charge(&self) -> f64 { if self.link { self.e } else { 0.0 } }
    pub fn g4(&self) -> f64 { if self.link { 4.0 * PI * values::newton() * self.boost } else { 0.0 } }
}

pub struct Sim<R> { pub cfg: Cfg, pub now: [Vec<R>; 7], pub rate: [Vec<R>; 7], pub time: f64, kicks: u64, threads: usize }

/// Totals for one block of 4 x 4 x 4 nodes. Always added up in 64-bit, whichever numbers the fields use.
#[derive(Clone, Copy, Default)]
pub struct Block { pub q: f64, pub e: f64, pub gauss: f64, pub em: f64, pub grav: f64, pub low: f64, pub hot: f64, pub nodes: f64, pub p: [f64; 3] }
pub struct Reading { pub time: f64, pub q: f64, pub e: f64, pub em: f64, pub gauss: f64, pub dip: f64, pub kelvin: f64, pub uneven: f64, pub blocks: Vec<Block> }

/// Cuts all seven fields into matching slabs, so each thread can write to its own.
fn slabs<R>(f: &mut [Vec<R>; 7], size: usize) -> Vec<[&mut [R]; 7]> {
    let mut it: Vec<_> = f.iter_mut().map(|v| v.chunks_mut(size)).collect();
    let mut out = Vec::new();
    loop {
        let row: Vec<_> = it.iter_mut().filter_map(|c| c.next()).collect();
        match row.try_into() { Ok(r) => out.push(r), Err(_) => return out }
    }
}
fn mix(mut z: u64) -> u64 { z = z.wrapping_add(0x9e3779b97f4a7c15); z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9); z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb); z ^ (z >> 31) }
/// A random number with a bell-curve spread of 1.
fn bell(key: u64) -> f64 { let a = mix(key); let b = mix(a); let u = |x: u64| ((x >> 11) as f64 + 0.5) / (1u64 << 53) as f64; (-2.0 * u(a).ln()).sqrt() * (2.0 * PI * u(b)).cos() }

impl<R: Real> Sim<R> {
    pub fn new(cfg: Cfg, now: &[Vec<f64>; 7], rate: &[Vec<f64>; 7]) -> Self {
        assert!(cfg.n.is_power_of_two() && cfg.n >= 8, "the grid side must be a power of two, 8 or more");
        let to = |f: &[Vec<f64>; 7]| std::array::from_fn(|j| f[j].iter().map(|&x| R::of(x)).collect());
        Sim { cfg, now: to(now), rate: to(rate), time: 0.0, kicks: 0, threads: thread::available_parallelism().map_or(4, |x| x.get()) }
    }
    pub fn megabytes(&self) -> f64 { (self.cfg.n.pow(3) * 14) as f64 * R::BITS as f64 / 8e6 }

    /// Leapfrog, updating in place: there is never a second copy of the grid.
    pub fn step(&mut self, k: usize) {
        if k == 0 { return; }
        self.kick(0.5);
        for i in 0..k { self.drift(); self.kick(if i < k - 1 { 1.0 } else { 0.5 }); }
        self.time += k as f64 * self.cfg.dt;
    }
    /// Turns every motion round exactly. Charge keeps its sign, because b and A turn over instead.
    pub fn reverse(&mut self) {
        for f in [1, 3, 4, 5] { self.now[f].iter_mut().for_each(|x| *x = -*x); }
        for f in [0, 2, 6] { self.rate[f].iter_mut().for_each(|x| *x = -*x); }
    }

    fn kick(&mut self, part: f64) {
        let c = self.cfg;
        let (n, m, n2) = (c.n, c.n - 1, c.n * c.n);
        let per = n.div_ceil(self.threads);
        let f: [&[R]; 7] = std::array::from_fn(|j| self.now[j].as_slice());
        let (charged, heavy) = (c.charge() > 0.0, c.g4() > 0.0);
        let r = R::of;
        let (h, ke, idx, idx2) = (r(c.dt * part), r(c.e * c.dx), r(1.0 / c.dx), r(1.0 / (c.dx * c.dx)));
        let (f2, g2, g4, sbar, e2) = (r(c.f2), r(c.g2), r(c.g4()), r(c.sbar), r(2.0 * c.e / c.dx));
        let (one, two, six, half) = (r(1.0), r(2.0), r(6.0), r(0.5));
        let drag = r((-c.cool * c.dt * part).exp());
        let jolt = if c.link && c.kelvin > 0.0 { ((1.0 - (-2.0 * c.cool * c.dt * part).exp()) * values::K_B * c.kelvin / values::vev() / c.dx.powi(3)).sqrt() } else { 0.0 };
        self.kicks += 1;
        let kicks = self.kicks;
        thread::scope(|sc| for (t, v) in slabs(&mut self.rate, n2 * per).into_iter().enumerate() {
            sc.spawn(move || {
                // Turning angles of the links, kept for this layer and the one before, so each is worked out only once.
                let mut link = vec![[(one, one); 3]; n2];
                let angles = |z: usize, link: &mut [[(R, R); 3]]| for p in 0..n2 { for d in 0..3 { link[p][d] = (f[3 + d][z * n2 + p] * ke).sin_cos(); } };
                if charged { angles((t * per + m) & m, &mut link); }
                let mut below = link.clone();
                for dz in 0..v[0].len() / n2 {
                    let z = t * per + dz;
                    if charged { std::mem::swap(&mut link, &mut below); angles(z, &mut link); }
                    for y in 0..n { for x in 0..n {
                        let at = |x: usize, y: usize, z: usize| (x & m) + n * ((y & m) + n * (z & m));
                        let (i, j, pl) = (at(x, y, z), dz * n2 + y * n + x, y * n + x);
                        let up = [at(x + 1, y, z), at(x, y + 1, z), at(x, y, z + 1)];
                        let dn = [at(x + m, y, z), at(x, y + m, z), at(x, y, z + m)];
                        let (a, b, s) = (f[0][i], f[1][i], f[2][i]);
                        let (mut la, mut lb, mut ls) = (-six * a, -six * b, -six * s);
                        for d in 0..3 {
                            let (ua, ub, da, db) = (f[0][up[d]], f[1][up[d]], f[0][dn[d]], f[1][dn[d]]);
                            if charged {
                                let (sn, cs) = link[pl][d];
                                la += ua * cs + ub * sn; lb += ub * cs - ua * sn;
                                let (sn, cs) = match d { 0 => link[y * n + ((x + m) & m)][0], 1 => link[((y + m) & m) * n + x][1], _ => below[pl][2] };
                                la += da * cs - db * sn; lb += da * sn + db * cs;
                            } else { la += ua + da; lb += ub + db; }
                            ls += f[2][up[d]] + f[2][dn[d]];
                        }
                        let (dip, big, r2) = (f[6][i], one + s, a * a + b * b);
                        let (fa, fb, fs) = if c.link {
                            let k = one - two * dip;
                            (-f2 * big * big * a * k, -f2 * big * big * b * k, (-half * g2 * big * s * (two + s) - two * f2 * big * r2) * k)
                        } else { (-f2 * a, -f2 * b, -g2 * s) };
                        v[0][j] += h * (la * idx2 + fa);
                        v[1][j] += h * (lb * idx2 + fb);
                        let mut w = (v[2][j] + h * (ls * idx2 + fs)) * drag;
                        if jolt > 0.0 { w += r(jolt * bell((kicks << 34) ^ i as u64)); }
                        v[2][j] = w;
                        if charged { for d in 0..3 {
                            let (here, mut cc) = (f[3 + d][i], r(0.0));
                            for b in [(d + 1) % 3, (d + 2) % 3] {
                                let back = dn[b];
                                let mut q = [x, y, z]; q[b] += m; q[d] += 1;
                                let corner = at(q[0], q[1], q[2]);
                                let front = (f[3 + b][up[d]] - f[3 + b][i]) - (f[3 + d][up[b]] - here);
                                let behind = (f[3 + b][corner] - f[3 + b][back]) - (here - f[3 + d][back]);
                                cc += front * (one + two * dip) - behind * (one + two * f[6][back]);
                            }
                            let ((sn, cs), ua, ub) = (link[pl][d], f[0][up[d]], f[1][up[d]]);
                            v[3 + d][j] += h * (e2 * (a * (ub * cs - ua * sn) - b * (ua * cs + ub * sn)) - cc * idx2);
                        } }
                        if heavy {
                            let mut lap = r(0.0);
                            for d in 0..3 { lap += (f[6][up[d]] - dip) + (f[6][dn[d]] - dip); }
                            let bb = curl(&f, i, &up, idx);
                            let t = s * (two + s);
                            let pot = f2 * big * big * r2 + r(0.125) * g2 * t * t;
                            v[6][j] += h * (lap * idx2 + g4 * (two * pot - bb[0] * bb[0] - bb[1] * bb[1] - bb[2] * bb[2] + sbar));
                        }
                    } }
                }
            });
        });
    }

    /// Moves the fields on. With gravity, `rate` holds momentum, and a node's clock turns it into speed.
    fn drift(&mut self) {
        let c = self.cfg;
        let size = (c.n * c.n) * c.n.div_ceil(self.threads);
        let r = R::of;
        let (dt, g4, one, two, four, half) = (r(c.dt), r(c.g4()), r(1.0), r(2.0), r(4.0), r(0.5));
        let (heavy, last) = (c.g4() > 0.0, if c.charge() > 0.0 { 6 } else { 3 });
        thread::scope(|sc| for (f, v) in slabs(&mut self.now, size).into_iter().zip(slabs(&mut self.rate, size)) {
            sc.spawn(move || {
                if !heavy { for k in 0..last { for (x, y) in f[k].iter_mut().zip(v[k].iter()) { *x += dt * *y; } } return; }
                for i in 0..f[0].len() {
                    let mut w = v[6][i];
                    let mut p = f[6][i] + half * dt * w;
                    let (a, b) = (one / (one - four * p), one / (one - two * p));
                    let sq = |k: usize| v[k][i] * v[k][i];
                    w -= dt * g4 * ((four * (sq(0) + sq(1)) + two * sq(2)) * a * a + (sq(3) + sq(4) + sq(5)) * b * b);
                    p += half * dt * w;
                    for k in 0..last { f[k][i] += dt * v[k][i] * if k < 3 { a } else { b }; }
                    v[6][i] = w; f[6][i] = p;
                }
            });
        });
    }

    pub fn measure(&self) -> Reading {
        let c = self.cfg;
        let (n, m, cn) = (c.n, c.n - 1, c.n / 4);
        let (e, g4, d3) = (c.charge(), c.g4(), c.dx.powi(3));
        let f = |k: usize, i: usize| self.now[k][i].f64();
        let v = |k: usize, i: usize| self.rate[k][i].f64();
        let mut blocks = vec![Block::default(); cn * cn * cn];
        let per = cn.div_ceil(self.threads);
        thread::scope(|sc| for (t, part) in blocks.chunks_mut(cn * cn * per).enumerate() { sc.spawn(move || {
            let grid: [&[R]; 7] = std::array::from_fn(|j| self.now[j].as_slice());
            for (k, o) in part.iter_mut().enumerate() {
                let (bx, by, bz) = (k % cn, k / cn % cn, k / (cn * cn) + t * per);
                o.low = f64::MAX;
                for s in 0..64 {
                    let (x, y, z) = (bx * 4 + (s & 3), by * 4 + (s >> 2 & 3), bz * 4 + (s >> 4));
                    let at = |x: usize, y: usize, z: usize| (x & m) + n * ((y & m) + n * (z & m));
                    let i = at(x, y, z);
                    let (up, dn) = ([at(x + 1, y, z), at(x, y + 1, z), at(x, y, z + 1)], [at(x + m, y, z), at(x, y + m, z), at(x, y, z + m)]);
                    let (a, b, h, p) = (f(0, i), f(1, i), f(2, i), f(6, i));
                    let (va, vb, vs, w) = (v(0, i), v(1, i), v(2, i), [v(3, i), v(4, i), v(5, i)]);
                    let bb = curl(&grid, i, &up, R::of(1.0 / c.dx)).map(|x| x.f64());
                    let (mut slope, mut div, mut slope_p) = (0.0, 0.0, 0.0);
                    for d in 0..3 {
                        let (sn, cs) = (f(3 + d, i) * e * c.dx).sin_cos();
                        let (ua, ub) = (f(0, up[d]), f(1, up[d]));
                        let (ga, gb, gs) = ((ua * cs + ub * sn - a) / c.dx, (ub * cs - ua * sn - b) / c.dx, (f(2, up[d]) - h) / c.dx);
                        slope += ga * ga + gb * gb + 0.5 * gs * gs;
                        let (p1, p2) = ((d + 1) % 3, (d + 2) % 3);
                        o.p[d] -= d3 * (2.0 * (va * ga + vb * gb) + vs * gs + w[p1] * bb[p2] - w[p2] * bb[p1]);
                        div += (w[d] - v(3 + d, dn[d])) / c.dx;
                        slope_p += ((f(6, up[d]) - p) / c.dx).powi(2);
                    }
                    let (r2, q) = (a * a + b * b, 2.0 * (a * vb - b * va));
                    let pot = if c.link { c.f2 * (1.0 + h).powi(2) * r2 + 0.125 * c.g2 * (h * (2.0 + h)).powi(2) } else { c.f2 * r2 + 0.5 * c.g2 * h * h };
                    let dot = |x: &[f64; 3]| x.iter().map(|y| y * y).sum::<f64>();
                    let em = 0.5 * (dot(&w) / (1.0 - 2.0 * p) + (1.0 + 2.0 * p) * dot(&bb));
                    let grav = if g4 > 0.0 { (slope_p + v(6, i).powi(2)) / (2.0 * g4) - c.sbar * p } else { 0.0 };
                    o.q += q * d3;
                    o.em += em * d3;
                    o.e += d3 * ((va * va + vb * vb + 0.5 * vs * vs) / (1.0 - 4.0 * p) + slope + (1.0 - 2.0 * p) * pot + em);
                    o.gauss += d3 * (div - e * (q - c.qbar)).powi(2);
                    o.low = o.low.min(p);
                    if r2 < 0.08 * c.qs { o.hot += vs * vs; o.nodes += 1.0; }
                    o.grav += grav * d3;
                }
            }
        }); });
        self.reading(blocks)
    }
    fn reading(&self, blocks: Vec<Block>) -> Reading {
        let (c, k) = (self.cfg, blocks.len() as f64);
        let sum = |g: fn(&Block) -> f64| blocks.iter().map(g).sum::<f64>();
        let (q, e, em, gauss, hot, nodes, sq) = (sum(|b| b.q), sum(|b| b.e), sum(|b| b.em), sum(|b| b.gauss), sum(|b| b.hot), sum(|b| b.nodes), sum(|b| b.q * b.q));
        let mean = q / k;
        Reading {
            time: self.time, q, e: e + sum(|b| b.grav), em, gauss: (gauss / (c.n as f64 * c.dx).powi(3)).sqrt(), dip: blocks.iter().fold(f64::MAX, |m, b| m.min(b.low)),
            kelvin: if nodes > (c.n.pow(3) / 50) as f64 { hot / nodes * c.dx.powi(3) * values::vev() / values::K_B } else { f64::NAN },
            uneven: (sq / k - mean * mean).max(0.0).sqrt() / mean.abs(), blocks,
        }
    }
}

#[inline(always)]
fn curl<R: Real>(f: &[&[R]; 7], i: usize, up: &[usize; 3], idx: R) -> [R; 3] {
    let d = |k: usize, u: usize| f[3 + k][up[u]] - f[3 + k][i];
    [(d(2, 1) - d(1, 2)) * idx, (d(0, 2) - d(2, 0)) * idx, (d(1, 0) - d(0, 1)) * idx]
}
