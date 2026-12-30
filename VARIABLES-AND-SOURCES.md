# Variables and sources

## What it does, step by step
1. Fills a 128 x 128 x 128 grid with an even mist of the matter field and very faint ripples (or places one or two lumps, if you choose).
2. Moves every node forward in small steps of time. Each node looks only at itself and its nearest neighbours.
3. Every so often, adds up charge, energy and momentum in small blocks, and joins neighbouring blocks where charge is concentrated. Those are the lumps.
4. Works out each lump's speed, rest mass and energy of motion from its measured energy and momentum.
5. Compares pairs of lumps with the laws of Coulomb and Newton. This only watches; it never pushes the lumps.

## The equations
| Field | Rule |
|---|---|
| Matter, chi = a + ib | chi'' = D.D chi - f2 s^2 chi, where D = gradient - i e A |
| Higgs-like, s | s'' = laplacian(s) - (g2/2) s (s^2 - 1) - 2 f2 s abs(chi)^2 |
| Electromagnetic, A | A'' = -curl curl A + 2 e Im(chi* D chi) |
| Dip in spacetime, Phi | Phi'' = laplacian(Phi) - 4 pi G (source - its mean) |

With gravity on, clocks run at 1 + Phi and lengths at 1 - Phi, which adds small factors to the first three. They are written out at the top of `fields.js`.

## Units
Light speed = 1, Planck's constant / 2 pi = 1, and the Higgs field's resting strength (246.22 GeV) = 1. So one unit of energy is 246.22 GeV, and the box is about 0.10 femtometres wide. The sizes it is compared with are twice the proton's radius (0.84075 femtometres) and twice the Bohr radius (5.2918e-11 m), both NIST CODATA 2022.

## Numbers used by the physics
| Name in code | Meaning | Value | Where it comes from |
|---|---|---|---|
| `vev` | Higgs field's resting strength | 246.22 GeV | Worked out from the Fermi constant, 1.1663787e-5 per GeV^2 (NIST) |
| `f2` | (matter mass / vev)^2 | 0.4914 | Top quark mass, 172.60 +/- 0.27 GeV (PDG 2026) |
| `g2` | (Higgs mass / vev)^2 | 0.2583 | Higgs boson mass, 125.13 +/- 0.11 GeV (PDG 2026) |
| `e` | Electric charge of one quantum | 0.3028 | Square root of 4 pi / 137.035999177 (NIST) |
| `G` | Newton's constant | 4.067e-34 | 6.70883(15)e-39 per GeV^2, the same as 6.67430(15)e-11 m^3/kg/s^2 (NIST) |
| `kB` | Boltzmann constant | 8.617333262e-14 GeV per kelvin | NIST, exact |
| `hbarc` | Turns energy into length | 197.3269804 MeV fm | NIST, exact |

### One metre from a black hole
This choice holds the cube still 1 metre outside the horizon (by ruler) of a black hole that does not spin and is as heavy as the Sun. The page uses Schwarzschild's exact answer:

| Figure | Value |
|---|---|
| Sun's mass times G, `sunGM` | 1.3271244e20 m^3/s^2 ([IAU 2015 Resolution B3](https://arxiv.org/abs/1510.07674)) |
| Radius of the horizon, 2GM/c^2 | 2,953 m |
| Pull | 8.99e16 m/s^2. This is c^2 / 1 m for any black hole much wider than 1 m |
| How much faster a far-away clock runs | 5,907 times; more for a heavier hole |
| How much clocks differ across the cube | 1 part in 10^16 |

The last figure is smaller than 32-bit numbers can hold (about 1 part in 10^7), so inside the cube the fields run with their own real gravity and nothing else. A falling cube would feel even less, about 1 part in 10^39.

## Settings chosen for the simulation (not measured)
| Name in code | Meaning | Value |
|---|---|---|
| `n` | Nodes along each side | 128 (64 or 256 with `?n=`) |
| `dx`, `dt` | Space and time between steps | 1 and 0.2 |
| `mist` | Starting strength of the even mist | 0.22 |
| `Q` | Charge of a starting lump | 500, slider 100 to 3,000 |
| `boost` | Multiplies gravity | off at first; 1 = measured strength |
| `T` | Temperature of the heat bath | 293 K at first |
| `cool` | How strongly the bath touches the Higgs-like field | 0.02 after a stir, 0.005 otherwise |
| `qs` | Charge density drawn at full brightness, also sets the lump finder's threshold | 1.3 |

"Easy made-up values" on the page swaps in `f2` 4, `g2` 1, `e` 0.2, `dx` 0.5 and `dt` 0.1.

## Force strengths: collated and cross-checked
Only electromagnetism and gravity act on the first page. All but gravity act on the 17-field page. `node tools/check-forces.mjs` checks that independent measurements agree.

| Force | Value | Source |
|---|---|---|
| Electromagnetic | 1 / 137.035999177(21) | [NIST](https://physics.nist.gov/cgi-bin/cuu/Value?alphinv) |
| Strong, at the Z boson's energy | 0.1180 +/- 0.0009 | [PDG 2026](https://pdg.lbl.gov/2026/reviews/rpp2026-rev-phys-constants.pdf) |
| Strong, one experiment | 0.1183 +/- 0.0009 | [ATLAS at CERN](https://home.cern/atlas-measures-strength-strong-force-record-precision/) |
| Weak mixing angle (effective) | 0.23154 +/- 0.00006 | [PDG 2026](https://pdg.lbl.gov/2026/reviews/rpp2026-rev-phys-constants.pdf) |
| Weak mixing angle, one experiment | 0.23152 +/- 0.00031 | [CMS at CERN](https://arxiv.org/abs/2408.07622) |
| Gravity | 6.70883(15)e-39 per GeV^2 | [NIST](https://physics.nist.gov/cgi-bin/cuu/Value?bgspu) |

## The 17-field page (`all-fields.js`)
Each node holds 191 numbers: 103 for the fields and the links between nodes, and 88 for how fast they change. The grid is 48 points a side unless you change it, and points are the same distance apart as above; one step is 0.2 of a unit of time.

| Field | Mass used, GeV | Electric charge |
|---|---|---|
| Up, charm, top quarks | 0.00216, 1.2729, 172.60 | +2/3 |
| Down, strange, bottom quarks | 0.00470, 0.0929, 4.1859 | -1/3 |
| Electron, muon, tau | 0.00051099895, 0.1056583755, 1.77693 | -1 |
| Three neutrinos | 0 (measured only as below 0.45 eV) | 0 |
| Photon, gluon | 0 | 0 |
| W boson | 80.3625 | +1 and -1 |
| Z boson | 91.1879 | 0 |
| Higgs boson | 125.13 | 0 |

All from [PDG 2026](https://pdglive.lbl.gov/). Light quark masses depend on the convention used.

| Name in code | Meaning | Value | Where it comes from |
|---|---|---|---|
| `g2` | Strength of the weak force | 0.6528 | 2 x W mass / vev |
| `cw` | Cosine of the weak mixing angle | 0.8813 | W mass / Z mass |
| `g1` | Strength of the hypercharge force | 0.3500 | g2 x tangent of the same angle |
| `e` | Electric charge | 0.3085 | g2 x sine of the same angle. Not put in: it comes out. Measured 0.3028 at rest and about 0.313 at the energy of the Z |
| `g3` | Strength of the strong force | 1.2177 | Square root of 4 pi x 0.1180 (PDG 2026) |
| `lam` | How stiff the Higgs field is | 0.1291 | (Higgs mass / vev)^2 / 2 |

The total energy, which the rule for each step keeps steady, is written out at the top of `all-fields.js`. No field is given a mass directly: each gets it from the Higgs field. The force fields live on the links between nodes, the method of lattice gauge theory ([Wilson, 1974](https://doi.org/10.1103/PhysRevD.10.2445); [Kogut and Susskind, 1975](https://doi.org/10.1103/PhysRevD.11.395)).

What counts as photon, W or Z at a point, and as the upper or lower member of a pair, is read off the direction of the Higgs field there. While the Higgs field is near zero those names mean little.

Chosen, not measured: ripples of strength about 0.01 in every matter field and the Higgs field when it switches on, and the size and strength of each pulse.

The Rust version (`atoms/src/all_fields/`) reads its equations from `all-fields.js` and uses the same values.

## Several atoms (`atoms/src/several/`)
Atomic units: the electron's mass and charge and Planck's constant / 2 pi are 1. A length of 1 is 0.529177 angstrom and an energy of 1 is 27.2114 eV (NIST CODATA 2022).

| Field | Rule, once settled |
|---|---|
| Each electron wave, psi | -(1/2) laplacian(psi) + (phi + cores + avoidance) psi = energy x psi, with every wave different from the others |
| Electric potential, phi | laplacian(phi) = -4 pi (electrons - cores) |

While they settle, both are damped waves: how fast each field speeds up is what is left over in its rule, less a drag.

| Element | Charge of the core | Smoothing length | Strengths C1 to C4 | Extra push on round waves: length, strength |
|---|---|---|---|---|
| Hydrogen | 1 | 0.2 | -4.18023680, 0.72507482 | none |
| Helium | 2 | 0.2 | -9.11202340, 1.69836797 | none |
| Lithium | 3 | 0.4 | -14.03486849, 9.55347627, -1.76648817, 0.08436998 | none |
| Carbon | 4 | 0.34883045 | -8.51377110, 1.22843203 | 0.30455321, 9.52284179 |
| Nitrogen | 5 | 0.28917923 | -12.23481988, 1.76640728 | 0.25660487, 13.55224272 |
| Oxygen | 6 | 0.24762086 | -16.58031797, 2.39570092 | 0.22178614, 18.26691718 |
| Fluorine | 7 | 0.21852465 | -21.30736112, 3.07286942 | 0.19556721, 23.58494211 |

These, and the eight numbers of the avoidance formula, are from Goedecker, Teter and Hutter, [Physical Review B 54, 1703 (1996)](https://arxiv.org/abs/mtrl-th/9512004), as listed by [CP2K](https://github.com/cp2k/cp2k/blob/master/data/GTH_POTENTIALS) under GTH-PADE. They were fitted to exact results for single atoms and for an even gas of electrons. No measured molecule went into them.

| Chosen, not measured | Value | Why |
|---|---|---|
| Points | 80 or 96 a side, about 0.1 angstrom apart; 0.07 with fluorine | A finer grid changes nitrogen's bond by less than 0.0001 angstrom. Fluorine's core is narrower and needs it |
| Width of the smooth charge standing in for each core | 0.6 | Any width gives the same answer; this one suits the grid |
| Step | 0.40 of the gap between points | The limit is 0.45 |
| Drag on the fields | 1.2, or 2.0 above 15 electron pairs | With 0.6, benzene shakes apart |
| Drag on the atoms, and their mass | 0.06, and 5 for every atom | They only set how fast atoms slide to rest |
| Start | Random mixtures of simple bumps on each atom; atoms held for 300 steps | So no shape is given |

## Other sources
- Particle masses: [PDG live tables](https://pdglive.lbl.gov/)
- Constants: [NIST CODATA 2022](https://physics.nist.gov/cuu/Constants/)
- The model: R. Friedberg, T. D. Lee and A. Sirlin, 1976. A recent grid study of it: [arXiv 2601.19150](https://arxiv.org/abs/2601.19150)
- Grid methods for fields with electromagnetism: [CosmoLattice](https://arxiv.org/abs/2102.01031)
