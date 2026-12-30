(async function () {
'use strict';
const $ = id => document.getElementById(id), say = t => { $('say').textContent = t; }, q = new URLSearchParams(location.search);
if (!navigator.gpu) return say('This browser cannot use the graphics chip this way. Try an up-to-date Chrome or Edge.');
const ad = await navigator.gpu.requestAdapter({ powerPreference: 'high-performance' }); if (!ad) return say('No graphics chip was offered to the browser.');
const N = [64, 128, 256].includes(+q.get('n')) ? +q.get('n') : 128, need = N ** 3 * 28;
const device = await ad.requestDevice({ requiredLimits: { maxStorageBufferBindingSize: Math.max(need, 134217728), maxBufferSize: Math.max(need, 268435456) } });
device.addEventListener('uncapturederror', e => { (window.gpuErrors ||= []).push(e.error.message); say('Graphics error: ' + e.error.message); });
const canvas = $('c'), sim = await QF.create(device, N), view = QView.create(device, canvas, sim), size3 = () => N * sim.cfg.dx;
let lumps = [], playing = !q.has('manual'), steps = 4, epoch = 0, kind = 'stir';
// Said before the run, from lump.js. The run is then free to prove it wrong.
function plan(k) { const c = sim.cfg; if (k === 'stir') return c.link && c.e > 0 ? 'An even background of opposite charge fills the box and helps lumps hold here.' : ''; const p = sim.plan();
  return 'Prediction for a lone lump in this box: ' + (p.bound ? 'it holds together.' : p.holds ? 'it can hold, but only just: loose waves would need less energy.' : p.s[0] < 0.6 ? 'more charge than it can keep for good. It should leak, perhaps very slowly, down to a smaller core.' : 'it cannot hold and will burst.') + (c.boost > 0 ? ' (Worked out without gravity.)' : ''); }
const words = { one: 'One lump, left alone.', stir: 'An even mist with faint ripples. Nobody has placed any particles.', same: 'Two pockets of the same charge, thrown at each other.', opposite: 'A pocket and its opposite, thrown at each other.' };
const kel = x => !Number.isFinite(x) ? '\u2013' : x < 1e5 ? x.toFixed(0) + ' K' : x.toExponential(1).replace('e+', ' \u00d7 10').replace(/10(\d+)$/, (_, d) => '10' + [...d].map(c => '\u2070\u00b9\u00b2\u00b3\u2074\u2075\u2076\u2077\u2078\u2079'[c]).join('')) + ' K';
function heat() { $('kelvin').value = sim.cfg.T < 1e5 ? sim.cfg.T : sim.cfg.T.toExponential(2); $('temp').value = Math.log10(Math.max(1, sim.cfg.T)); }
function start(k) { kind = k; epoch++; lumps = []; QF.findLumps.top = 0; sim.cfg.cool = k === 'stir' ? 0.02 : 0.005; $('cool').value = sim.cfg.cool; heat(); sim.reset(k); $('charge').value = sim.cfg.e; $('r-c').textContent = sim.cfg.e.toFixed(3); $('lumpq').value = sim.cfg.Q; $('r-lq').textContent = sim.cfg.Q; $('plan').textContent = plan(k); const lg = Math.log10(sim.cfg.boost); $('grav').value = sim.cfg.boost ? lg : -1; $('r-g').textContent = !sim.cfg.boost ? 'off' : lg < 0.25 ? 'measured' : '\u00d7 1e' + lg.toFixed(1).replace('.0', ''); $('r-free').textContent = Math.sqrt(sim.cfg.f2).toFixed(2);
  $('r-units').textContent = sim.cfg.model === 'real' ? `Energy 1 = ${QValues.vev.toFixed(0)} GeV. The box is ${(size3() * QValues.hbarc / QValues.vev / 1000).toFixed(2)} femtometres wide.` : 'Made-up units, chosen so lumps form quickly.'; say((words[k] || 'Two pockets of field at rest.') + (sim.cfg.link ? '' : ' The fields are ignoring each other.')); show(); }
async function read() { const ep = epoch, m = await sim.measure(); if (ep !== epoch) return; if (!Number.isFinite(m.E)) { playing = false; lumps = []; say('The numbers have become invalid, so the run has stopped. Start again.'); return m; } lumps = QF.findLumps(m, sim.cfg, lumps);
  $('r-n').textContent = lumps.length; $('r-t').textContent = m.time.toFixed(0); $('r-q').textContent = (Math.round(m.Q) || 0); $('r-e').textContent = m.E.toFixed(0); $('r-em').textContent = m.EM.toFixed(0); $('r-hot').textContent = kel(m.kelvin); $('r-lhot').textContent = kel(QF.lumpKelvin(lumps)); view.cam.dip = m.dip; const D = -m.dip; $('r-dip').textContent = !sim.cfg.boost || !sim.cfg.link ? 'none' : D > 0.001 ? (100 * D).toFixed(1) + '%' + (D > 0.1 ? ', too deep' : D > 0.02 ? ', rough' : '') : D.toExponential(0);
  $('rows').replaceChildren(...lumps.slice(0, 10).map(l => { const tr = document.createElement('tr'); tr.className = l.q > 0 ? 'pos' : 'neg'; for (const v of [l.id, l.q.toFixed(0), (l.e / Math.abs(l.q)).toFixed(2), l.speed.toFixed(3), l.rest.toFixed(0), l.motion < 0.1 ? l.motion.toExponential(0) : l.motion.toFixed(1)]) { const td = document.createElement('td'); td.textContent = v; tr.append(td); } return tr; }));
  const f = x => x === 0 ? '0' : (x > 0 ? '+' : '\u2212') + (Math.abs(x) >= 0.01 ? Math.abs(x).toFixed(2) : Math.abs(x).toExponential(0));
  $('pairs').replaceChildren(...QF.pairForces(lumps, sim.cfg, size3()).slice(0, 5).map(p => { const tr = document.createElement('tr'); for (const v of [p.a + ' & ' + p.b, p.d.toFixed(0), f(p.electric), f(p.gravity), p.ok]) { const td = document.createElement('td'); td.textContent = v; tr.append(td); } return tr; })); return m; }
const tags = []; function label() { const w = canvas.clientWidth, h = canvas.clientHeight; for (let i = 0; i < 14; i++) { const s = tags[i] ||= $('labels').appendChild(document.createElement('span')), l = lumps[i], p = l && view.project(l.pos.map(v => v / size3()));
  s.hidden = !p || p[0] < 0 || p[0] > 1 || p[1] < 0 || p[1] > 1; if (!s.hidden) { s.className = l.q > 0 ? 'pos' : 'neg'; s.textContent = l.id + ' · ' + l.q.toFixed(0); s.style.transform = `translate(${p[0] * w + 14}px,${p[1] * h - 10}px)`; } } }
function size() { const k = Math.min(1, 1000 / Math.max(canvas.clientWidth, 1)); canvas.width = Math.max(2, canvas.clientWidth * k | 0); canvas.height = Math.max(2, canvas.clientHeight * k | 0); }
function show() { view.draw(); label(); }
addEventListener('resize', () => { size(); show(); });
document.querySelectorAll('[data-start]').forEach(b => b.addEventListener('click', () => start(b.dataset.start)));
$('pause').addEventListener('click', e => { playing = !playing; e.target.setAttribute('aria-pressed', !playing); e.target.textContent = playing ? 'Pause' : 'Paused'; });
$('back').addEventListener('click', () => { sim.reverse(); say('Every motion has been turned round exactly, so the film now runs backwards. Contact with the heat, or enough time, spoils the return.'); });
$('link').addEventListener('click', e => { sim.cfg.link ^= 1; e.target.setAttribute('aria-pressed', !!sim.cfg.link); e.target.textContent = sim.cfg.link ? 'Fields affect each other' : 'Fields ignore each other'; start(kind); });
$('cool').addEventListener('input', e => { sim.cfg.cool = +e.target.value; }); $('temp').addEventListener('input', e => { sim.cfg.T = 10 ** +e.target.value; $('kelvin').value = sim.cfg.T < 1e5 ? Math.round(sim.cfg.T) : sim.cfg.T.toExponential(2); });
$('kelvin').addEventListener('change', e => { const x = +e.target.value; if (Number.isFinite(x) && x >= 0) sim.cfg.T = Math.min(x, 1e14); heat(); }); $('room').addEventListener('click', () => { sim.cfg.T = 293; heat(); }); $('model').addEventListener('click', e => { sim.use(sim.cfg.model === 'real' ? 'easy' : 'real'); e.target.setAttribute('aria-pressed', sim.cfg.model === 'real'); e.target.textContent = sim.cfg.model === 'real' ? 'Real measured values' : 'Easy made-up values'; start(kind); });
$('grav').addEventListener('change', e => { const x = +e.target.value; sim.cfg.boost = x < 0 ? 0 : 10 ** x; start(kind); }); $('sheet').addEventListener('click', e => { view.cam.sheet = !view.cam.sheet; e.target.setAttribute('aria-pressed', view.cam.sheet); });
$('measured').addEventListener('click', () => { sim.cfg.e = QF.MODELS.real.e; start(kind); }); $('lumpq').addEventListener('change', e => { sim.cfg.Q = +e.target.value; start(kind === 'stir' ? 'one' : kind); });
$('charge').addEventListener('change', e => { sim.cfg.e = +e.target.value; start(kind); }); $('glow').addEventListener('input', e => { view.cam.glow = +e.target.value; });
$('haze').addEventListener('input', e => { view.cam.haze = +e.target.value; });
const keys = new Set(), move = { KeyW: ['f', 1], ArrowUp: ['f', 1], KeyS: ['f', -1], ArrowDown: ['f', -1], KeyD: ['r', 1], ArrowRight: ['r', 1], KeyA: ['r', -1], ArrowLeft: ['r', -1], KeyE: ['u', 1], KeyQ: ['u', -1] };
addEventListener('keydown', e => { if (e.target.tagName === 'INPUT' || e.ctrlKey || e.metaKey || e.altKey) return; keys.add(e.code); if (move[e.code]) e.preventDefault(); }); addEventListener('keyup', e => keys.delete(e.code)); addEventListener('blur', () => keys.clear());
canvas.addEventListener('pointerdown', e => canvas.setPointerCapture(e.pointerId)); canvas.addEventListener('pointermove', e => { if (!e.buttons) return; view.cam.yaw -= e.movementX * 0.003; view.cam.pitch = Math.max(-1.5, Math.min(1.5, view.cam.pitch + e.movementY * 0.003)); });
canvas.addEventListener('wheel', e => { e.preventDefault(); const f = view.axes().f; view.cam.eye = view.cam.eye.map((v, i) => v - f[i] * e.deltaY * 0.0006); }, { passive: false });
let last = performance.now(), fps = 30, n = 0, inFlight = 0;
function frame(now) { requestAnimationFrame(frame); if (inFlight > 1) return; const dt = Math.min(0.1, (now - last) / 1000); last = now; if (dt > 0) fps += (1 / dt - fps) * 0.05;
  const ax = view.axes(), sp = (keys.has('ShiftLeft') || keys.has('ShiftRight') ? 0.9 : 0.3) * dt; for (const k of keys) if (move[k]) { const [d, s] = move[k]; view.cam.eye = view.cam.eye.map((v, i) => v + ax[d][i] * s * sp); }
  if (playing) sim.step(steps); show(); inFlight++; device.queue.onSubmittedWorkDone().then(() => inFlight--);
  if (++n % 20 === 0) { $('r-f').textContent = fps.toFixed(0); if (!sim.busy) read(); steps = Math.max(1, Math.min(10, steps + (fps > 32 ? 1 : fps < 24 ? -1 : 0))); } }
sim.cfg.T = 293; size(); $('r-m').textContent = (sim.bytes / 1e6).toFixed(0) + ' MB'; start('stir'); window.app = { sim, view, start, read, show, device, get lumps() { return lumps; } };
if (!q.has('manual')) requestAnimationFrame(frame);
})();
