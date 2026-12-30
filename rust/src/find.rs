//! Finds lumps after the event: joins neighbouring blocks where charge is concentrated. Same rules as ../fields.js.
use crate::fields::{Block, Cfg};

pub struct Found { pub q: f64, pub speed: f64, pub rest: f64, pub motion: f64, pub pos: [f64; 3] }

pub fn lumps(blocks: &[Block], c: &Cfg) -> Vec<Found> {
    let (cn, cell) = (c.n / 4, 4.0 * c.dx);
    let (thr, side) = (c.qs / 12.0 * cell.powi(3), cn as f64 * cell);
    let at = |p: [i64; 3]| { let w = |v: i64| v.rem_euclid(cn as i64) as usize; w(p[0]) + cn * (w(p[1]) + cn * w(p[2])) };
    let mut seen = vec![false; blocks.len()];
    let mut out = Vec::new();
    for i in 0..blocks.len() {
        if seen[i] || !(blocks[i].q.abs() >= thr) { continue; }
        let sign = blocks[i].q.signum();
        let (mut stack, mut own) = (vec![[(i % cn) as i64, (i / cn % cn) as i64, (i / cn / cn) as i64]], Vec::new());
        let (mut q, mut e, mut p, mut mid, mut weight) = (0.0, 0.0, [0.0; 3], [0.0; 3], 0.0);
        seen[i] = true;
        while let Some(b) = stack.pop() {
            let k = &blocks[at(b)];
            q += k.q; e += k.e; weight += k.q.abs(); own.push(b);
            for d in 0..3 {
                p[d] += k.p[d]; mid[d] += k.q.abs() * b[d] as f64;
                for s in [1, -1] { let mut t = b; t[d] += s; let j = at(t); if !seen[j] && blocks[j].q * sign >= thr { seen[j] = true; stack.push(t); } }
            }
        }
        // A lump fades out gradually, so its faint edge counts too.
        for b in &own {
            for t in 0..27 {
                let j = at([b[0] + t % 3 - 1, b[1] + t / 3 % 3 - 1, b[2] + t / 9 - 1]);
                if seen[j] || blocks[j].q.abs() >= thr { continue; }
                seen[j] = true; q += blocks[j].q; e += blocks[j].e;
                for d in 0..3 { p[d] += blocks[j].p[d]; }
            }
        }
        let p2 = p.iter().map(|x| x * x).sum::<f64>();
        let rest = (e * e - p2).max(0.0).sqrt();
        out.push(Found { q, speed: p2.sqrt() / e, rest, motion: p2 / (e + rest), pos: mid.map(|x| ((x / weight + 0.5) * cell).rem_euclid(side)) });
    }
    out.sort_by(|a, b| b.q.abs().total_cmp(&a.q.abs()));
    out
}
