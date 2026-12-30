# Two atoms

Two hydrogen atoms in a cube 1 nanometre wide, live in a window. Each electron is a field that fills the cube and obeys its own quantum equation. **Nothing in the code knows what a chemical bond is.** Put two atoms near each other and they pull themselves together, or push apart if their electrons have the same spin.

![Two hydrogen atoms that have joined](../pictures/atoms.png)

## Run it
Install [Rust](https://rustup.rs), then in this folder:
```
cargo run --release
```
The first time takes several minutes, because the window and graphics libraries have to be built. It needs a graphics chip with Vulkan, DirectX 12 or Metal.

Drag to turn, scroll to move in and out. Hold the atoms at any distance with the slider, or let them go.

## What is simulated
Five fields on a 128 x 128 x 128 grid, 84 MB:

| Field | What it obeys |
|---|---|
| Each electron's cloud (two fields) | Schrodinger's equation, feeling both nuclei and the other electron |
| The electric potential of each cloud (two fields) | Poisson's equation |
| Exchange, when the spins are the same (one field) | The part of the force that comes from Pauli exclusion |

Every field is a damped wave, so it settles into the state of lowest energy. The nuclei are heavy points that feel only the plain electric pull and push.

This is the slow-speed form of the electron field. The number of electrons is fixed at two.

## Results
All 18 checks passed on 30 December 2026, on a laptop with Intel Iris Xe graphics.

| Question | The grid | Predicted | Measured |
|---|---|---|---|
| Energy of one atom | -13.607 eV | -13.606 eV | -13.598 eV |
| Do two atoms bond by themselves? | Yes, they settle 0.733 angstrom apart | 0.734 | 0.741 |
| Energy let go by the bond | 3.64 eV | 3.64 eV | 4.75 eV |
| Same spin? | They push apart, from 0.74 to 1.85 angstrom and still going | Push apart | Push apart |
| Energy at six fixed distances and spins | Within 0.007 eV | | |
| Force on the nuclei there | Within 0.001 of an atomic unit | | |

The predicted figure for one atom leaves out the small movement of the nucleus, which accounts for the difference from the measured one.

"Predicted" is a completely different calculation (`src/predict.rs`) with no grid, no smoothing and no time steps.

## What this is not
- **Each electron feels the other's average cloud**, not its exact place (the Hartree-Fock approximation). Real electrons also dodge each other, which is why the measured bond is stronger.
- **The nuclei are placed by hand**, and do not move as quantum objects. A proton does not emerge here.
- **The movement is not in real time.** The fields and nuclei slide to their resting state with drag, so only where they end up means anything.
- **The pull is smoothed close to each nucleus**, within about 0.2 angstrom, because no grid can hold an infinite pull. The smoothing is set so that one atom on its own is exactly right. Nothing about molecules goes in.

## Check it yourself
```
cargo run --release -- check
```
Takes about four minutes. Name parts to run only those: `one`, `held`, `bond`, `pauli`.

## Sources
- Atomic units: [NIST CODATA 2022](https://physics.nist.gov/cuu/Constants/)
- Measured distance, 0.74144 angstrom: [NIST Chemistry WebBook](https://webbook.nist.gov/cgi/cbook.cgi?ID=C1333740&Mask=1000)
- Measured bond energy: the energy needed to split the molecule, 36,118 per cm, plus the energy of its resting vibration, 2,170 per cm, both from the same NIST page. Together that is 4.75 eV
