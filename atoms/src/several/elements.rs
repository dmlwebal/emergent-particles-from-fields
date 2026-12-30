//! The atoms that can be used, and some loose starting arrangements.
//!
//! Each core (the nucleus with its innermost electrons) is described by the published numbers of Goedecker, Teter and
//! Hutter, Physical Review B 54, 1703 (1996), as listed in the CP2K project's GTH_POTENTIALS file (GTH-PADE).

pub struct Element { pub name: &'static str, pub charge: f64, pub smooth: f64, pub poly: [f64; 4], pub round: f64, pub extra: f64, /// Covalent radius, angstrom (Cordero and others, 2008). Used only to say in words who is joined to whom.
    pub size: f64, pub colour: [f32; 3] }

pub const TABLE: [Element; 7] = [
    Element { name: "H", charge: 1.0, smooth: 0.2, poly: [-4.18023680, 0.72507482, 0.0, 0.0], round: 1.0, extra: 0.0, size: 0.31, colour: [0.95, 0.96, 0.92] },
    Element { name: "He", charge: 2.0, smooth: 0.2, poly: [-9.11202340, 1.69836797, 0.0, 0.0], round: 1.0, extra: 0.0, size: 0.28, colour: [0.70, 0.95, 0.90] },
    Element { name: "Li", charge: 3.0, smooth: 0.4, poly: [-14.03486849, 9.55347627, -1.76648817, 0.08436998], round: 1.0, extra: 0.0, size: 1.28, colour: [0.72, 0.52, 0.98] },
    Element { name: "C", charge: 4.0, smooth: 0.34883045, poly: [-8.51377110, 1.22843203, 0.0, 0.0], round: 0.30455321, extra: 9.52284179, size: 0.76, colour: [0.62, 0.66, 0.66] },
    Element { name: "N", charge: 5.0, smooth: 0.28917923, poly: [-12.23481988, 1.76640728, 0.0, 0.0], round: 0.25660487, extra: 13.55224272, size: 0.71, colour: [0.40, 0.58, 1.00] },
    Element { name: "O", charge: 6.0, smooth: 0.24762086, poly: [-16.58031797, 2.39570092, 0.0, 0.0], round: 0.22178614, extra: 18.26691718, size: 0.66, colour: [1.00, 0.36, 0.30] },
    Element { name: "F", charge: 7.0, smooth: 0.21852465, poly: [-21.30736112, 3.07286942, 0.0, 0.0], round: 0.19556721, extra: 23.58494211, size: 0.57, colour: [0.55, 0.95, 0.45] },
];

pub type Atoms = Vec<(usize, [f64; 3])>; // which element, and where, in angstroms

/// One atom a line: `O 0.0 0.1 -0.2`, in angstroms. Lines that start with # are notes.
pub fn parse(text: &str) -> Result<Atoms, String> {
    let mut out = vec![];
    for l in text.split(['\n', ';']).map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
        let w: Vec<&str> = l.split_whitespace().collect();
        let k = TABLE.iter().position(|e| e.name == w[0]).ok_or(format!("\"{}\" is not one of H, He, Li, C, N, O, F", w[0]))?;
        let q: Vec<f64> = w[1..].iter().filter_map(|x| x.parse().ok()).filter(|x: &f64| x.is_finite()).collect();
        if q.len() != 3 || w.len() != 4 { return Err(format!("\"{l}\" should be an element and three distances")); }
        out.push((k, [q[0], q[1], q[2]]));
    }
    Ok(out)
}

/// Whether these atoms can be run in a cube of this size (angstroms), and why not.
pub fn problem(a: &Atoms, side: f64) -> Option<String> {
    let e: f64 = a.iter().map(|x| TABLE[x.0].charge).sum();
    if a.is_empty() || a.len() > 32 { return Some("between 1 and 32 atoms, please".into()); }
    if e as u32 % 2 == 1 { return Some(format!("these atoms have an odd number of outer electrons ({e}). Every electron here is paired with one of opposite spin, so the number must be even")); }
    if e > 64.0 { return Some(format!("these atoms have {e} outer electrons; the most is 64")); }
    if a.iter().any(|x| x.1.iter().any(|q| q.abs() > 0.5 * side - 1.6)) { return Some("an atom is too close to the wall. Make the cube larger with --side".into()); }
    for i in 0..a.len() { for j in 0..i { if (0..3).map(|k| (a[i].1[k] - a[j].1[k]).powi(2)).sum::<f64>() < 0.09 { return Some("two atoms are in the same place".into()); } } }
    None
}

/// Starting places. They are deliberately wrong: too far apart, uneven, and with the wrong angles.
pub const SETS: [(&str, &str, &str); 12] = [
    ("4h", "Four hydrogen atoms", "H -1.05 0.55 0.1; H -0.85 -0.55 -0.1; H 1.0 0.6 -0.1; H 0.9 -0.65 0.15"),
    ("8h", "Eight hydrogen atoms", "H -1.9 1.2 0.3; H -0.9 1.6 0.1; H 1.0 1.5 -0.2; H 1.9 1.0 0.4; H -1.8 -1.0 -0.5; H -1.0 -1.7 0.2; H 1.1 -1.2 0.9; H 1.7 -1.6 0.0"),
    ("water", "Oxygen and two hydrogens", "O 0 -0.1 0; H 1.25 0.1 0.1; H -1.2 0.25 -0.1"),
    ("ammonia", "Nitrogen and three hydrogens", "N 0 0.05 0; H 1.3 -0.1 0.1; H -0.6 -0.1 1.15; H -0.75 0.0 -1.05"),
    ("methane", "Carbon and four hydrogens", "C 0 0 0; H 0.9 0.9 0.3; H -1.0 -0.6 0.7; H -0.6 1.0 -0.8; H 0.7 -0.9 -0.9"),
    ("nitrogen", "Two nitrogen atoms", "N -0.7 0.1 0; N 0.7 -0.1 0.1"),
    ("co2", "Carbon and two oxygens", "C 0 0.3 0; O 1.35 -0.15 0.1; O -1.3 -0.2 0"),
    ("ethylene", "Two carbons and four hydrogens", "C -0.8 0 0; C 0.8 0.05 0; H -1.4 1.0 0.3; H -1.5 -0.9 -0.2; H 1.5 0.9 -0.3; H 1.4 -1.0 0.2"),
    ("benzene", "Six carbons and six hydrogens", "C 1.55 0.1 0.1; C 0.7 1.3 -0.1; C -0.8 1.25 0.1; C -1.5 -0.1 0; C -0.75 -1.35 0.1; C 0.8 -1.25 -0.1; H 2.8 0 0; H 1.35 2.4 0; H -1.45 2.3 0.1; H -2.75 0.1 0; H -1.3 -2.4 -0.1; H 1.4 -2.35 0"),
    ("waters", "Two oxygens and four hydrogens", "O -1.55 0.1 0; H -0.5 0.2 0.1; H -1.9 -1.0 0.1; O 1.5 0 0.1; H 1.95 0.6 0.9; H 1.9 0.5 -0.85"),
    ("lih", "Lithium and hydrogen", "Li -0.9 0 0; H 1.0 0.1 0"),
    ("helium", "Two helium atoms", "He -0.8 0 0; He 0.8 0.1 0"),
];
