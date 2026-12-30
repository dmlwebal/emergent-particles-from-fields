// Force strengths, collated 30 Dec 2026. In use: electromagnetism (alpha), and in all-fields.js the strong force at the Z. The rest are here to compare with.
// Check them with: node tools/check-forces.mjs
const forces = {
  electromagnetic: { alphaInv: 137.035999177, err: 0.000000021, src: 'NIST CODATA 2022', url: 'https://physics.nist.gov/cgi-bin/cuu/Value?alphinv' },
  electromagneticAtZ: { alphaInv: 128, err: null, note: 'PDG gives only "about 1/128" in the constants table', src: 'PDG 2026 constants', url: 'https://pdg.lbl.gov/2026/reviews/rpp2026-rev-phys-constants.pdf' },
  weakAngleAtZ: { sin2: 0.23122, err: 0.00006, src: 'PDG 2026 constants (MS-bar)', url: 'https://pdg.lbl.gov/2026/reviews/rpp2026-rev-phys-constants.pdf' },
  weakAngleEffective: { sin2: 0.23154, err: 0.00006, src: 'PDG 2026 constants', url: 'https://pdg.lbl.gov/2026/reviews/rpp2026-rev-phys-constants.pdf' },
  weakAngleCMS: { sin2: 0.23152, err: 0.00031, src: 'CERN, CMS experiment, published 2025', url: 'https://arxiv.org/abs/2408.07622' },
  strongAtZ: { alphaS: 0.1180, err: 0.0009, src: 'PDG 2026 constants', url: 'https://pdg.lbl.gov/2026/reviews/rpp2026-rev-phys-constants.pdf' },
  strongATLAS: { alphaS: 0.1183, err: 0.0009, src: 'CERN, ATLAS experiment, 2023', url: 'https://home.cern/atlas-measures-strength-strong-force-record-precision/' },
  gravity: { G: 6.70883e-39, err: 0.00015e-39, unit: '(GeV/c^2)^-2', src: 'NIST CODATA 2022', url: 'https://physics.nist.gov/cgi-bin/cuu/Value?bgspu' },
};
if (typeof module !== 'undefined') module.exports = forces; else window.QForces = forces;
