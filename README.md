# Emergent particles from fields

A 3D grid of fields, run live in the browser on the graphics chip. **Nothing in the code knows what a particle is.** The fields are stirred, they affect each other, and particle-like lumps form by themselves. The program only looks for lumps after they have formed, then labels, tracks and weighs them.

![Lumps that formed from an even mist](pictures/stir.png)

## Run it
**[Run it in your browser](https://dmlwebal.github.io/emergent-particles-from-fields/)**, in an up-to-date Chrome or Edge (it needs WebGPU). Or download it and open `index.html`. There is nothing to install. Add `?n=64` to the address for a slower computer.

Drag to look, W A S D to fly. You can change the electric charge, temperature and how much charge a starting lump holds, and turn time round. Gravity can be off, at its real strength, strong enough to see, or as it would be 1 metre from a black hole. Orange buttons are on or in use.

Everything here is tiny and very fast. The readings show the cube's size in metres and the time inside it in rontoseconds (10^-27 of a second), beside how long you have watched.

## Your graphics chip is tested first
Graphics chips are allowed to be rough with some sums, and they differ. When the page opens it tests every kind of sum the physics uses against exact answers, and builds the physics with the most accurate sine and cosine for your chip. The result is under **Graphics chip** in the controls.

**Test the whole physics** there runs the real equations for a few seconds and compares them with answers worked out in 64-bit. If your chip has a fault that cannot be corrected, the page says so.

This matters. On the laptop this was written on, the chip's own sine and cosine are wrong by up to 3 parts in 100,000.

## All 17 fields
**[Open it in your browser](https://dmlwebal.github.io/emergent-particles-from-fields/all-fields.html)**. This is a second page, with every known field in one cube: six quarks, six leptons (the electron's field is always in), the photon, W, Z and gluon, and the Higgs. The strong, weak and electromagnetic forces follow the equations of the Standard Model.

![All 17 fields after the Higgs field has switched on](pictures/all-fields.png)

You can switch the Higgs field on from nothing, as happened just after the Big Bang, and watch its energy spread to the other fields. Or shake one field and see which others it wakes. A list shows how much of the energy each field holds.

The grid can be 32, 48, 64, 96 or 128 points a side. On a laptop with Intel Iris Xe graphics, 48 runs at about 20 frames a second and 128 takes nearly a second a step. The two largest are meant for a strong graphics card; 128 needs 1.6 GB of graphics memory.

Even 128 is far smaller than a proton. The heavy fields need points about 8 x 10^-19 metres apart, so a cube big enough for one atom would need about 2 x 10^24 points, far beyond any computer. For atoms, see [Several atoms](#several-atoms).

It is simplified in ways that matter:
- The 12 matter fields are plain waves without spin, so there is no Pauli exclusion.
- All the fields are classical waves, so quarks do not lock together into protons.
- The three families do not mix, and neutrino masses are set to zero.
- Gravity is left out. At its real strength it would change nothing here.

Its physics is checked on the graphics chip with `node tools/check-all-fields.mjs`; results are below.

### The same 17 fields without a browser
[`atoms/`](atoms/README.md#all-17-fields) also holds this as a Rust program with its own window. It reads its physics from this page's own file, so both always solve the same equations. A browser limits how much graphics memory a page may use; the program can use all that the card allows, so a strong machine can run grids of 192, 256 or more.

![All 17 fields in the Rust window](pictures/all-fields-window.png)

## Precise mode
[`rust/`](rust/README.md) holds the same physics written again in Rust, with 64-bit or 32-bit numbers. It has no picture; it is there to check the browser version and for exact runs.

## Several atoms
[`atoms/`](atoms/README.md) also holds two programs about atoms, each with its own live window. In the first, loose atoms are dropped in the wrong places and the electron fields pull them into shape. One oxygen and two hydrogens become water, bent at 105.6 degrees (measured: 104.5). Six carbons and six hydrogens become a perfect ring. Nothing in the code knows what a molecule is.

![Oxygen and two hydrogens that have become water](pictures/several-water.png)

It takes up to 32 atoms and any grid your graphics card can hold, so a strong machine can go much further than the laptop it was written on. It can also run without a window.

## Two atoms
The second program in the same folder does two hydrogen atoms with greater care for spin. Its cube is 1 nanometre wide and holds two hydrogen atoms. The electrons are fields that obey their own quantum equation, and the atoms bond by themselves.

![Two hydrogen atoms that have joined](pictures/atoms.png)

## What is simulated
| Field | Numbers per node | Notes |
|---|---|---|
| Matter field | 2 | Carries charge, positive or negative |
| Higgs-like field | 1 | Gives the matter field its mass |
| Electromagnetic field | 3 | Maxwell's equations |
| Dip in spacetime | 1 | Weak form of Einstein's equations |

The first two are the Friedberg-Lee-Sirlin model of 1976; its lumps are called Q-balls. Masses and strengths use measured values (Particle Data Group 2026, NIST CODATA 2022): the top quark's mass for the matter field, the Higgs boson's mass, the electric charge and Newton's constant. Every variable and source is listed in [VARIABLES-AND-SOURCES.md](VARIABLES-AND-SOURCES.md).

The cube is about 1.0 x 10^-16 metres a side, a volume of about 1.1 x 10^-48 cubic metres, so a proton is about 16 times wider and a hydrogen atom about a million times wider. The grid has 2.1 million nodes and uses 117 MB. It updates in place, and the picture is drawn by walking rays through the grid, with no vertices.

## What this is not
- **Not a full quantum simulation.** These are classical waves. There is no Pauli exclusion, no Dirac field and no quantum fluctuation. A lump can hold any charge above a rough minimum, not just whole numbers.
- **Not the Standard Model.** The matter field borrows the top quark's mass but does not behave like a quark. Of the 17 known fields, 14 are missing from this first page: the electron, muon and tau, the three neutrinos, the other five quarks, the gluon, and the W and Z. They are all in the [17-field page](#all-17-fields).
- **Gravity is put in, not emergent.** At its measured strength it changes nothing here (a dip of 2 in 10^32), so you can multiply it by up to 10^31 to make it visible.

## Results
Measured on 30 December 2026 on a laptop with Intel Iris Xe graphics.

| Question | Result |
|---|---|
| Do lumps form by themselves? | Yes: 78 lumps, merging to 42. With electromagnetism off, 113 merging to 25 |
| And if the fields ignore each other? | Nothing holds together. One passing ripple was briefly counted as a lump |
| Is energy kept? Charge? | To 0.013%, and to better than 0.0001% |
| Do like charges push apart as Coulomb says? | Moved 3.79, predicted 3.81 |
| Do opposites attract? | Moved -4.03, predicted -4.15 |
| How close can lumps be before Coulomb's point law fails? | Within 1% at gaps of 16 to 28; 10% out once touching (12) |
| Does a fast lump obey relativity? | At 0.578 of light speed its energy is 1.244 times the rest energy; Einstein says 1.226. Its rest mass is unchanged to 1.3% |
| Do lumps fall as Newton says? | They gain 93%, 88% and 79% of Newton's momentum at dips of 1.2%, 2.4% and 4.8%, which leads back to 100% at no dip |
| Does the box reach the temperature it is set to? | Set to 293 K, it read 293.0 K |
| Is emerging a one-way trip? | Not by the laws alone. Turn every motion round and 15 lumps dissolve back into the even mist. Touching a 293 K heat bath, they do not |

![Two lumps of opposite charge, with gravity turned up so the dip in spacetime shows](pictures/opposite.png)

### The 17-field page
| Question | Result |
|---|---|
| Do the masses come out right? | W 80.362, Z 91.188, Higgs 125.126, top 172.600, bottom 4.186, tau 1.777 and charm 1.272 GeV, each within 0.1% of the measured value used. Lighter fields swing too slowly to time |
| Do light and gluons stay without mass? | Yes, below 0.1 GeV, the limit of the test |
| Do the forces agree with a separate 64-bit working? | To 2 parts in 10 million, for every kind of field |
| Is energy kept? | To 0.14% when the Higgs field switches on, 0.72% when all 17 are shaken, over 2,000 steps |
| Does Gauss's law hold for all three forces? | To better than 0.004% of the flow |
| Does relabelling the forces at every node change anything? | No, as it must not |
| Which fields does each one wake? | Electron: light and the Z, never gluons. Neutrino: the Z only, never light. Quarks: gluons most. The top quark also wakes the Higgs field strongly. Light alone: nothing, beyond about 1 part in a million that is an error of the coarse grid; on a grid twice as fine it is 20 times smaller |

Nothing in the code lists which field wakes which. It follows from the charges and the forces.

The masses are not a prediction: the strengths were chosen from measured masses. The test shows that the Higgs field really does hand each field the right one.

### How much charge can a lump hold?
At the measured electric charge a lone lump bursts. With a weaker charge it holds:

| Electric charge | Lump of | Result |
|---|---|---|
| 0.303 (measured) | 500 | bursts |
| 0.2 | 1,000 | holds |
| 0.2 | 2,000 | leaks slowly, 1,996 to about 1,960 |
| 0.1 | 3,000 | holds |

`lump.js` predicts this beforehand from the exact shape of a round lump. It cannot say how fast a leak will be.

### Known limits
- Gravity makes lumps act too heavy as the dip deepens. Treat gravity readings as rough past a 2% dip and as wrong past 10%. A likely cause is that this version keeps only one of the ten parts of Einstein's gravity field.
- The box wraps round, so an even background of opposite charge is needed. It helps lumps hold together.
- Temperature reaches the matter field only through the Higgs-like field. Classical waves also share heat evenly among all ripples, which real quantum fields do not.

## Check it yourself
```
npm install
node tools/check.mjs check-pictures
```
Name parts to run only those, for example `node tools/check.mjs check-pictures einstein pull heat arrow`. The predictions are worked out separately from the runs they are compared with.

## Files
- `fields.js`: the physics (WGSL shaders), starting states, lump finder
- `lump.js`: exact round-lump solver, used for predictions
- `chip.js`: tests the graphics chip and picks the best sums for it
- `rust/`: precise mode, 64-bit or 32-bit
- `atoms/`: several atoms, two hydrogen atoms, and all 17 fields, each in a window
- `view.js`, `main.js`: the 3D view and the controls
- `all-fields.html`, `all-fields.js`, `all-main.js`: the page with all 17 fields, its physics and its controls
- `values.js`, `forces.js`: measured values with sources
- `stage-1/`, `stage-2/`: earlier versions, before electromagnetism and before gravity

## Related work
- [The same model on a 512 grid](https://arxiv.org/abs/2601.19150) (2026)
- [CosmoLattice](https://github.com/cosmolattice/cosmolattice), field simulations of the early universe
- [openQCD](https://luscher.web.cern.ch/openQCD/index.html), the strong force on a grid

## Licence
[MIT](LICENSE): use it, change it and share it freely, keeping the copyright notice.
