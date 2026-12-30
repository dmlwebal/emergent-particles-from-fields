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
Only electromagnetism and gravity act in the simulation. The strong and weak forces would each need fields of their own. `node tools/check-forces.mjs` checks that independent measurements agree.

| Force | Value | Source |
|---|---|---|
| Electromagnetic | 1 / 137.035999177(21) | [NIST](https://physics.nist.gov/cgi-bin/cuu/Value?alphinv) |
| Strong, at the Z boson's energy | 0.1180 +/- 0.0009 | [PDG 2026](https://pdg.lbl.gov/2026/reviews/rpp2026-rev-phys-constants.pdf) |
| Strong, one experiment | 0.1183 +/- 0.0009 | [ATLAS at CERN](https://home.cern/atlas-measures-strength-strong-force-record-precision/) |
| Weak mixing angle (effective) | 0.23154 +/- 0.00006 | [PDG 2026](https://pdg.lbl.gov/2026/reviews/rpp2026-rev-phys-constants.pdf) |
| Weak mixing angle, one experiment | 0.23152 +/- 0.00031 | [CMS at CERN](https://arxiv.org/abs/2408.07622) |
| Gravity | 6.70883(15)e-39 per GeV^2 | [NIST](https://physics.nist.gov/cgi-bin/cuu/Value?bgspu) |

## Other sources
- Particle masses: [PDG live tables](https://pdglive.lbl.gov/)
- Constants: [NIST CODATA 2022](https://physics.nist.gov/cuu/Constants/)
- The model: R. Friedberg, T. D. Lee and A. Sirlin, 1976. A recent grid study of it: [arXiv 2601.19150](https://arxiv.org/abs/2601.19150)
- Grid methods for fields with electromagnetism: [CosmoLattice](https://arxiv.org/abs/2102.01031)
