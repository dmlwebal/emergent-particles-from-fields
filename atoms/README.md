# Atoms, and all 17 fields

Three programs, each with its own live window:
- **[Several atoms](#several-atoms)**: up to 32 atoms of hydrogen, helium, lithium, carbon, nitrogen, oxygen and fluorine, on a grid as large as your graphics card can hold.
- **[Two atoms](#two-atoms)**: two hydrogen atoms, done with greater care for spin.
- **[All 17 fields](#all-17-fields)**: every known field in one cube, far smaller than an atom.

Install [Rust](https://rustup.rs), then in this folder:
```
cargo run --release --bin several-atoms
cargo run --release
cargo run --release --bin all-fields
```
The first time takes several minutes, because the window and graphics libraries have to be built. They need a graphics chip with Vulkan, DirectX 12 or Metal.

# Several atoms

Loose atoms are placed in a cube, deliberately in the wrong places: too far apart, uneven, at the wrong angles. The electron fields then pull them into shape. **Nothing in the code knows what a bond, an angle or a molecule is.** One oxygen and two hydrogens end up as bent water. Four hydrogens end up as two separate molecules. Two heliums stay apart.

![Oxygen and two hydrogens that have become water](../pictures/several-water.png)

The window has twelve starting sets, from two atoms to benzene's twelve. You can look at all the electrons together or one pair at a time, hold the atoms still, and choose the grid.

## Larger grids and your own atoms
```
cargo run --release --bin several-atoms -- benzene --grid 160
cargo run --release --bin several-atoms -- --file my-atoms.txt --side 20 --grid 192
cargo run --release --bin several-atoms -- run water 3000
```
- `--grid` is the number of points along each side. `--side` is the length of the cube in angstroms. Keep side divided by grid at 0.1 or below.
- `--file` reads your own atoms, one a line, such as `O 0.0 0.1 -0.2`, in angstroms. The number of outer electrons must be even, and no more than 64.
- `run` works without a window, so it can be used on a server, and prints the shapes as it goes. `--help` lists everything.

| Grid | Water: memory | Benzene: memory |
|---|---|---|
| 80, for small sets | 30 MB | 86 MB |
| 96, for large sets | 51 MB | 147 MB |
| 128 | 120 MB | 341 MB |
| 192 | 402 MB | 1.1 GB |
| 256 | 950 MB | 2.6 GB |
| 384 | 3.2 GB | 8.8 GB |

On a laptop with Intel Iris Xe graphics, water at 80 runs about 100 steps a second and settles in 40 seconds. Benzene at 96 runs about 20 steps a second.

It runs on one graphics card. Spreading one cube over many cards, as a supercomputer would need, is not written.

## What is simulated
| Field | What it obeys |
|---|---|
| One wave for each pair of electrons | Schrodinger's equation, feeling every atom, every electron's cloud, and an allowance for how electrons avoid each other |
| The electric potential of everything | Poisson's equation |

- **Pauli exclusion** is built in: at every step the waves are turned until each is different from all the others. The two electrons in a pair have opposite spins.
- **The avoidance** is the local density approximation of density functional theory (Kohn and Sham, 1965): at each point, electrons avoid each other as they would in an even gas of the same thickness.
- **The cores.** Each nucleus, with its two innermost electrons where it has them, is a fixed core with published numbers (Goedecker, Teter and Hutter, 1996). Those numbers were fitted to single atoms, not to molecules.

Every field is a damped wave, so it settles into the state of lowest energy, and the atoms slide the way they are pulled.

Fields left out: magnetism, the strong and weak forces, the Higgs field and gravity. Heat and light are left out too.

## Results
All 23 checks passed on 30 December 2026, on a laptop with Intel Iris Xe graphics. Each molecule started from loose atoms in the wrong places.

| | This program | Same method, published | Measured |
|---|---|---|---|
| Hydrogen, H-H | 0.766 angstrom | 0.766 | 0.741 |
| Nitrogen, N-N | 1.093 | 1.094 | 1.098 |
| Carbon monoxide, C-O | 1.126 | 1.126 | 1.128 |
| Methane, C-H | 1.096 | 1.096 | 1.087 |
| Hydrogen fluoride, H-F | 0.935 | 0.933 | 0.917 |
| Water, O-H | 0.970 | 0.971 | 0.958 |
| Water, angle | 105.6 degrees | | 104.5 |
| Ammonia, N-H | 1.021 | 1.022 | 1.012 |
| Ammonia, angle | 107.8 degrees | | 106.7 |
| Benzene, C-C | 1.384, all six equal | | 1.397 |
| Benzene, angles | 120.0 degrees, all of them | | 120 |

"Same method, published" is from the paper that published the cores, which worked with a different program. Agreement there shows this program solves its equations correctly. The gap to "Measured" is the method's own error.

Also checked:
- Four hydrogen atoms end as two molecules, eight as four, and two helium atoms stay apart.
- Helium's energy agrees with a separate 64-bit calculation that uses no cube and no time steps, to 0.02 eV.
- The pull on each atom is the slope of the energy, to 0.0002 of an atomic unit.
- Water's energy changes by 0.01 eV at most between sitting on the grid's points and between them.
- Every electron wave is different from the others and worth one, to 1 part in a million.
- A finer grid gives the same length for nitrogen.

![One of benzene's fifteen electron pairs](../pictures/several-benzene.png)

## What this is not
- **The movement is not in real time.** The atoms and fields slide to rest with drag, so only where they end up means anything.
- **It is not exact.** Lengths come out within about 0.03 angstrom of measurement, but this method makes bonds too strong, and hydrogen molecules slightly too long.
- **Every electron is paired.** Atoms or molecules with a lone electron, or with two of the same spin (such as oxygen gas), cannot be done properly.
- **The number of electrons is fixed**, and the nuclei are placed by hand. They do not move as quantum objects.
- **Fluorine needs a finer grid** than the rest, about 0.07 angstrom between points. It is chosen for you unless you set `--grid`.
- **It finds a nearby resting shape**, not always the best one. A poor start can leave atoms stuck.

## Check it yourself
```
cargo run --release --bin several-atoms -- check
```
Takes about seven minutes. Name parts to run only those: `basic`, `shapes`, `angles`, `groups`, `ring`, `finer`.

## Sources
- Cores, the avoidance formula and the published lengths: S. Goedecker, M. Teter and J. Hutter, [Separable dual-space Gaussian pseudopotentials](https://arxiv.org/abs/mtrl-th/9512004), Physical Review B 54, 1703 (1996). The numbers are as listed in the [CP2K project](https://github.com/cp2k/cp2k/blob/master/data/GTH_POTENTIALS) under GTH-PADE
- Measured shapes: [NIST Computational Chemistry Comparison and Benchmark Database](https://cccbdb.nist.gov/)
- Sizes of atoms, used only to say in words who is joined to whom: B. Cordero and others, Dalton Transactions 2832 (2008)
- Atomic units: [NIST CODATA 2022](https://physics.nist.gov/cuu/Constants/)

# Two atoms

Two hydrogen atoms in a cube 1 nanometre wide, live in a window. Each electron is a field that fills the cube and obeys its own quantum equation. **Nothing in the code knows what a chemical bond is.** Put two atoms near each other and they pull themselves together, or push apart if their electrons have the same spin.

![Two hydrogen atoms that have joined](../pictures/atoms.png)

## Run it
```
cargo run --release
```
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

# All 17 fields

Every known field in one cube: six quarks, six leptons (the electron's field is always in), the photon, W, Z and gluon, and the Higgs. It is the [17-field web page](../README.md#all-17-fields) as a program. The physics is not written twice: the program takes it from `all-fields.js` when it is built, so keep the whole repository together.

![Only the electron's field was shaken here. It has woken light and a little of the Z](../pictures/all-fields-electron.png)

## Run it
```
cargo run --release --bin all-fields
cargo run --release --bin all-fields -- all --grid 96
cargo run --release --bin all-fields -- electron
cargo run --release --bin all-fields -- run higgs 1000
```
The first opens the window. `run` works without a window and prints where the energy is. Starts are `higgs` (it switches on from nothing), `all`, or the name of one field. `--help` lists the rest.

In the window, press **Shake** beside a field to stir only that one, or **Look** to see it alone.

## Larger grids
The distance between points is fixed at 8 x 10^-19 metres, because the heavy fields need it, so more points make a larger cube.

| Points a side | Cube, metres | Graphics memory | Largest single field |
|---|---|---|---|
| 48 | 3.8 x 10^-17 | 0.09 GB | 23 MB |
| 96 | 7.7 x 10^-17 | 0.7 GB | 184 MB |
| 128 | 1.0 x 10^-16 | 1.6 GB | 436 MB |
| 192 | 1.5 x 10^-16 | 5.5 GB | 1.5 GB |
| 256 | 2.1 x 10^-16 | 13 GB | 3.5 GB |

Graphics cards also limit the size of one field, not only the total. The program says so if a grid is too big for yours. Grids above 128 have not been tried: the laptop this was written on cannot hold them. On that laptop (Intel Iris Xe), 48 runs at about 14 frames a second and 64 at about 6.

A proton is about 1.7 x 10^-15 metres across, so no grid here can hold one, let alone an atom.

## What this is not
- **The 12 matter fields are plain waves without spin**, so there is no Pauli exclusion.
- **All the fields are classical waves**, so quarks do not lock together into protons.
- **The three families do not mix**, and neutrino masses are set to zero.
- **Gravity is left out.** At its real strength it would change nothing here.

## Check it yourself
```
cargo run --release --bin all-fields -- check
```
Takes about a minute. It has 38 checks: `page`, `steady`, `masses`, `still`, `wake`. All passed on 30 December 2026.

| Question | Result |
|---|---|
| Does it agree with the web page? | Every field's energy agrees to better than 1 part in a million of the total, at the start and after 200 steps |
| Is energy kept? | To 0.14% when the Higgs field switches on, 0.72% when all 17 are shaken, over 2,000 steps |
| Do the masses come out right? | W 80.362, Z 91.188, Higgs 125.130, top 172.600, bottom 4.186, tau 1.777 and charm 1.272 GeV. Lighter fields swing too slowly to time |
| Which fields does each one wake? | The same as on the web page: electron, light and the Z but never gluons; neutrino, the Z only; quarks, gluons most |

The forces are checked against a separate 64-bit working through the web page, with `node tools/check-all-fields.mjs`.
