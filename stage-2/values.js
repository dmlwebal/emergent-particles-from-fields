// Measured values, read from the official pages on 30 Dec 2026.
//   PDG   = Particle Data Group, 2026 edition, https://pdglive.lbl.gov/
//   NIST  = CODATA 2022, https://physics.nist.gov/cuu/Constants/
(function () {
'use strict';
const GF = 1.1663787e-5;                 // Fermi constant, GeV^-2 (NIST)
window.QValues = {
  alphaInv: 137.035999177,               // inverse fine-structure constant (NIST)
  hbarc: 197.3269804,                    // MeV fm (NIST, exact)
  vev: 1 / Math.sqrt(Math.SQRT2 * GF),   // Higgs field's resting strength, GeV: worked out from GF, about 246.22
  higgs: 125.13,                         // GeV, +/- 0.11 (PDG)
  top: 172.60,                           // GeV, +/- 0.27 (PDG, direct measurements)
  // All 17, for later stages. Mass in GeV; used now: higgs, top and the photon's zero.
  // Light quark masses depend on the convention used; see the PDG page for each.
  fields: [
    ['up quark', 0.00216], ['down quark', 0.00470], ['charm quark', 1.2729], ['strange quark', 0.0929], ['top quark', 172.60], ['bottom quark', 4.1859],
    ['electron', 0.00051099895069], ['muon', 0.1056583755], ['tau', 1.77693],
    ['electron neutrino', null], ['muon neutrino', null], ['tau neutrino', null],   // not zero, too small to have been measured directly: below 0.45 eV
    ['photon', 0], ['gluon', 0], ['W boson', 80.3625], ['Z boson', 91.1879], ['Higgs boson', 125.13],
  ],
};
})();
