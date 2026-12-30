// Measured values, read from the official pages on 30 Dec 2026.
//   PDG   = Particle Data Group, 2026 edition, https://pdglive.lbl.gov/
//   NIST  = CODATA 2022, https://physics.nist.gov/cuu/Constants/
(function () {
'use strict';
const GF = 1.1663787e-5;                 // Fermi constant, GeV^-2 (NIST)
const vev = 1 / Math.sqrt(Math.SQRT2 * GF);
window.QValues = {
  G: 6.70883e-39 * vev * vev,            // Newton's constant, 6.70883(15)e-39 per GeV^2 (NIST; the same as 6.67430(15)e-11 m^3/kg/s^2), in simulator units
  alphaInv: 137.035999177,               // inverse fine-structure constant (NIST)
  kB: 8.617333262e-14,                   // Boltzmann constant, GeV per kelvin (NIST, exact: 8.617333262e-5 eV/K)
  hbarc: 197.3269804,                    // MeV fm (NIST, exact)
  vev,  // Higgs field's resting strength, GeV: worked out from GF, about 246.22
  higgs: 125.13,                         // GeV, +/- 0.11 (PDG)
  top: 172.60,                           // GeV, +/- 0.27 (PDG, direct measurements)
  sunGM: 1.3271244e20,                   // Sun's mass times G, m^3/s^2 (IAU 2015 Resolution B3)
  c: 299792458,                          // light speed, m/s (NIST, exact)
  // All 17, for later stages. Mass in GeV; used now: higgs, top and the photon's zero.
  // Light quark masses depend on the convention used; see the PDG page for each.
  fields: [
    ['up quark', 0.00216], ['down quark', 0.00470], ['charm quark', 1.2729], ['strange quark', 0.0929], ['top quark', 172.60], ['bottom quark', 4.1859],
    ['electron', 0.00051099895069], ['muon', 0.1056583755], ['tau', 1.77693],
    ['electron neutrino', null], ['muon neutrino', null], ['tau neutrino', null],   // not zero, too small to have been measured directly: below 0.45 eV
    ['photon', 0], ['gluon', 0], ['W boson', 80.3625], ['Z boson', 91.1879], ['Higgs boson', 125.13],
  ],
};
// Held still a short way outside a black hole that does not spin (Schwarzschild's exact answer). d is the height above the
// horizon by ruler, metres. Gives the pull in m/s^2 and how many times faster a clock far away runs.
window.QValues.hole = (suns, d) => { const { sunGM, c } = QValues, GM = suns * sunGM, rs = 2 * GM / c ** 2; let lo = 0, hi = d;
  for (let i = 0; i < 200; i++) { const x = (lo + hi) / 2; if (Math.sqrt((rs + x) * x) + rs * Math.asinh(Math.sqrt(x / rs)) < d) lo = x; else hi = x; }
  const r = rs + lo, slow = Math.sqrt(lo / r); return { rs, pull: GM / r ** 2 / slow, faster: 1 / slow }; };
})();
