// Do the collated numbers agree with each other? Independent measurements must meet.
import { createRequire } from 'module'; const require = createRequire(import.meta.url);
const f = require('../forces.js'); globalThis.window = {}; require('../values.js'); const v = window.QValues, m = Object.fromEntries(v.fields);
let bad = 0; const show = (n, a, b, tol, u = '') => { const d = Math.abs(a / b - 1), ok = d < tol; if (!ok) bad++; console.log(ok ? 'PASS' : 'FAIL', n.padEnd(52), a.toPrecision(5), 'against', b.toPrecision(5), u, (100 * d).toFixed(2) + '% apart'); };
const sigma = (n, a, b) => { const s = Math.abs(a[0] - b[0]) / Math.hypot(a[1], b[1]); if (s > 2) bad++; console.log(s > 2 ? 'FAIL' : 'PASS', n.padEnd(52), a.join(' +/- '), 'against', b.join(' +/- '), s.toFixed(2) + ' standard errors apart'); };
sigma('strong: ATLAS at CERN against world average', [f.strongATLAS.alphaS, f.strongATLAS.err], [f.strongAtZ.alphaS, f.strongAtZ.err]);
sigma('weak angle: CMS at CERN against world average', [f.weakAngleCMS.sin2, f.weakAngleCMS.err], [f.weakAngleEffective.sin2, f.weakAngleEffective.err]);
// The theory ties the forces to the masses; simple form, so 1% is the fair target.
const e = Math.sqrt(4 * Math.PI / f.electromagneticAtZ.alphaInv), s2 = f.weakAngleAtZ.sin2, g = e / Math.sqrt(s2), MW = g * v.vev / 2;
show('W mass worked out from the forces', MW, m['W boson'], 0.01, 'GeV'); show('Z mass worked out from the forces', MW / Math.sqrt(1 - s2), m['Z boson'], 0.01, 'GeV');
if (f.electromagnetic.alphaInv !== v.alphaInv) { bad++; console.log('FAIL alpha differs between files'); }
console.log('\nStrength of each force on one scale (coupling squared / 4 pi):'); for (const [n, x] of [['strong, at the Z mass', f.strongAtZ.alphaS], ['weak, at the Z mass', g * g / 4 / Math.PI], ['electromagnetic, at the Z mass', 1 / f.electromagneticAtZ.alphaInv], ['electromagnetic, everyday', 1 / f.electromagnetic.alphaInv], ['gravity, between two top quarks', f.gravity.G * v.top ** 2]]) console.log('  ' + n.padEnd(34), x.toPrecision(3));
console.log(bad ? bad + ' FAILED' : 'ALL PASSED'); process.exitCode = bad ? 1 : 0;
