// The page for all 17 fields: buttons, readings and the camera. The physics is in all-fields.js.
(async function () {
'use strict';
// Each place glows in the colours of the fields that are strong there, and hides a little of what is behind it
const GLOW = `let f=textureSampleLevel(t,s,x,0.0); let v=f*f; let m=v.x+v.y+v.z+v.w;
  if (m>0.004) { let hue=(vec3f(1.0,0.50,0.16)*v.x+vec3f(0.14,0.68,0.95)*v.y+vec3f(0.55,0.78,0.20)*v.z+vec3f(0.56,0.36,1.0)*v.w)/m; let w=1.0-exp(-22.0*h*pow(m,1.4)); col+=tr*w*(hue*(0.85+0.5*min(m,1.2))+vec3f(0.30)*smoothstep(0.65,1.0,m)); tr*=1.0-0.75*w; }`;
const $ = id => document.getElementById(id), say = t => { $('say').textContent = t; }, q = new URLSearchParams(location.search);
if (!navigator.gpu) return say('This browser cannot use the graphics chip this way. Try an up-to-date Chrome or Edge.');
const ad = await navigator.gpu.requestAdapter({ powerPreference: 'high-performance' }); if (!ad) return say('No graphics chip was offered to the browser.');
const N = [16, 32, 48, 64, 96, 128].includes(+q.get('n')) ? +q.get('n') : 48, need = n => n ** 3 * QAll.PHI * 4, fits = n => need(n) <= Math.min(ad.limits.maxStorageBufferBindingSize, ad.limits.maxBufferSize);
document.querySelectorAll('[data-n]').forEach(b => { if (!fits(+b.dataset.n)) { b.disabled = true; b.title = 'This graphics chip cannot hold a grid this large'; } b.addEventListener('click', () => { q.set('n', b.dataset.n); location.search = q; }); });
if (!fits(N)) return say('This graphics chip cannot hold a grid this large. Choose a smaller one.');
const device = await ad.requestDevice({ requiredLimits: { maxStorageBufferBindingSize: Math.max(need(N), 134217728), maxBufferSize: Math.max(need(N), 268435456) } }); device.addEventListener('uncapturederror', e => { (window.gpuErrors ||= []).push(e.error.message); say('Graphics error: ' + e.error.message); });
const chip = await QChip.quick(device), canvas = $('c'), sim = await QAll.create(device, N, chip.way), view = QView.create(device, canvas, sim, GLOW), L = sim.list;
$('chip-says').textContent = chip.says; view.cam.eye = [0.56, 0.66, -1.12]; view.cam.pitch = -0.13;
let playing = !q.has('manual'), kind = 'big', seen = 'all', epoch = 0, first = 0, watched = 0, bright = 0, busy = false, steps = 2, seed = 1;
const sci = (x, unit) => { const [a, b] = x.toExponential(1).split('e'); return a + ' × 10^' + b.replace('+', '').replace('-', '\u2212') + ' ' + unit; };
const put = (id, text) => $(id).replaceChildren(...text.split(' ').flatMap((w, i) => { const [a, b] = w.split('^'), out = [(i ? ' ' : '') + a]; if (b) { const s = document.createElement('sup'); s.textContent = b; out.push(s); } return out; }));
const name = k => L[k][0], the = k => 'the ' + name(k) + ' field';
// The list of 17, with its two buttons for each
const el = (t, text, cls) => { const x = document.createElement(t); if (text !== undefined) x.textContent = text; if (cls) x.className = cls; return x; };
const rows = L.map(([n, group, , , charge], k) => { const tr = el('tr'), th = el('th'), m = sim.cfg.M[k] * QValues.vev, share = el('td', '0%', 'share'), bar = el('i', undefined, 'bar ' + group), b = el('td', undefined, 'two'), look = el('button', 'Look'), shake = el('button', 'Shake'); th.scope = 'row'; th.append(el('i', undefined, 'dot ' + group), n[0].toUpperCase() + n.slice(1));
  look.setAttribute('aria-label', 'Look at ' + the(k)); shake.setAttribute('aria-label', 'Shake ' + the(k)); look.addEventListener('click', () => see(k)); shake.addEventListener('click', () => { seen = 'all'; start(k); }); share.append(bar); b.append(look, shake);
  tr.append(th, el('td', group === 'lepton' && L[k][2] === 0 ? 'tiny' : m === 0 ? '0' : m >= 100 ? m.toFixed(1) : +m.toPrecision(3) + ''), el('td', charge), share, b); $('rows').append(tr); return { tr, share, bar, look, shake, text: share.firstChild }; });
function mark() { const set = (b, on, text) => { b.toggleAttribute('data-on', on); const s = b.querySelector('.state'); if (s) s.textContent = text; };
  document.querySelectorAll('[data-start]').forEach(b => set(b, b.dataset.start === kind, b.dataset.start === kind ? 'in use' : '')); document.querySelectorAll('[data-view]').forEach(b => set(b, b.dataset.view === seen, b.dataset.view === seen ? 'in use' : ''));
  document.querySelectorAll('[data-n]').forEach(b => set(b, +b.dataset.n === N, +b.dataset.n === N ? 'in use' : '')); set($('pause'), !playing, playing ? 'running' : 'paused');
  rows.forEach((r, k) => { set(r.look, seen === k); set(r.shake, kind === k); r.look.setAttribute('aria-pressed', seen === k); r.shake.setAttribute('aria-pressed', kind === k); }); $('r-bright').textContent = bright === 0 ? 'normal' : '× ' + (10 ** bright).toFixed(bright < 1 ? 1 : 0);
  $('scale').textContent = typeof seen === 'number' ? `Showing only ${the(seen)}, brightened to suit, so a faint field can look strong. Its true share is in the list.` : seen === 'all' ? 'Orange is quarks, blue is leptons, violet is forces, green is Higgs. Each colour is brightened to suit, so a faint one can look strong. The true shares are in the list.' : 'Brightened to suit, so a faint field can look strong. The true shares are in the list.'; }
// How brightly each colour is drawn: only what stands out above the average, up to the strongest place, changed smoothly
const CH = { quark: 0, lepton: 1, higgs: 2, force: 3 }; let top = null, mean = null, gain = [0, 0, 0, 0], base = [0, 0, 0, 0];
function pick() { L.forEach(([, g], k) => { sim.pick[k].fill(0); if (seen === 'all' || seen === g || seen === k) sim.pick[k][CH[g]] = 1; }); }
function paint(fresh) { if (!top) return; top.forEach((p, c) => { const gap = p - mean[c], w = gap > 1e-14 ? 1.2 / gap : 0, low = mean[c] + 0.2 * gap, jump = fresh || !gain[c] || !w || Math.abs(low - base[c]) > 0.3 * gap;
  gain[c] = jump ? w : gain[c] * (w / gain[c]) ** 0.4; base[c] = jump ? low : base[c] + (low - base[c]) * 0.4; sim.gain[c] = gain[c] * 10 ** bright; sim.base[c] = base[c]; }); }
function see(k) { seen = k; pick(); mark(); read(true); }
function start(k) { kind = k; epoch++; seed++; watched = 0; first = 0; pick(); sim.start(k === 'big' || k === 'all' ? k : +k, { seed }); mark(); read(true).then(() => { sim.step(0); });
  say(k === 'big' ? 'The Higgs field starts at zero, so nothing has any mass. It then falls to its resting strength, as it did just after the Big Bang, and the energy it lets go shakes the other fields.' : k === 'all' ? 'A pulse in each of the 17 fields, at random places.' : `A pulse in ${the(k)} only. Any energy that turns up in another field got there through the forces or the Higgs field.`); }
async function read(fresh) { if (busy && !fresh) return; busy = true; const ep = epoch, m = await sim.measure(); busy = false; if (ep !== epoch) return m; if (!Number.isFinite(m.total)) { playing = false; mark(); say('The numbers have become invalid, so the run has stopped. Start again.'); return m; }
  if (!first) first = m.total; top = m.top; mean = m.mean; paint(fresh); const most = Math.max(...m.E); m.E.forEach((e, k) => { const s = e / m.total * 100; rows[k].text.textContent = s >= 10 ? s.toFixed(0) + '%' : s >= 0.1 ? s.toFixed(1) + '%' : s > 1e-9 ? '< 0.1%' : 'none'; rows[k].bar.style.setProperty('--w', Math.max(0, e / most)); });
  $('r-h').textContent = m.higgs.toFixed(3); put('r-e', sci(m.total * QValues.vev, 'GeV')); const d = 100 * (m.total / first - 1); $('r-d').textContent = Math.abs(d) < 0.001 ? 'under 0.001%' : (d > 0 ? '+' : '\u2212') + Math.abs(d).toFixed(3) + '%'; const sign = v => Math.abs(v) < 0.05 ? '0' : (v > 0 ? '+' : '\u2212') + Math.abs(v).toFixed(1); $('r-q').textContent = sign(m.Q); $('r-qw').textContent = sign(-m.Q);
  const g = Math.max(...m.gauss.map((v, i) => m.flow[i] > 1e-9 ? v / m.flow[i] : 0)); $('r-g').textContent = g < 1e-5 ? 'under 0.001%' : (100 * g).toFixed(3) + '%'; const s = m.time * QValues.hbarc / QValues.vev * 1e-18 / QValues.c * 1e27; $('r-real').textContent = Math.round(s).toLocaleString('en-GB') + ' rontoseconds'; $('r-watch').textContent = watched < 60 ? watched.toFixed(0) + (watched.toFixed(0) === '1' ? ' second' : ' seconds') : Math.floor(watched / 60) + ' min ' + (watched % 60).toFixed(0) + ' s'; return m; }
function size() { const k = Math.min(1, 1000 / Math.max(canvas.clientWidth, 1)); canvas.width = Math.max(2, canvas.clientWidth * k | 0); canvas.height = Math.max(2, canvas.clientHeight * k | 0); }
addEventListener('resize', () => { size(); view.draw(); });
document.querySelectorAll('[data-start]').forEach(b => b.addEventListener('click', () => start(b.dataset.start))); document.querySelectorAll('[data-view]').forEach(b => b.addEventListener('click', () => see(b.dataset.view)));
$('pause').addEventListener('click', () => { playing = !playing; mark(); }); $('bright').addEventListener('input', e => { bright = +e.target.value; paint(); mark(); });
const keys = new Set(), move = { KeyW: ['f', 1], ArrowUp: ['f', 1], KeyS: ['f', -1], ArrowDown: ['f', -1], KeyD: ['r', 1], ArrowRight: ['r', 1], KeyA: ['r', -1], ArrowLeft: ['r', -1], KeyE: ['u', 1], KeyQ: ['u', -1] };
addEventListener('keydown', e => { if (e.target.tagName === 'INPUT' || e.ctrlKey || e.metaKey || e.altKey) return; keys.add(e.code); if (move[e.code]) e.preventDefault(); }); addEventListener('keyup', e => keys.delete(e.code)); addEventListener('blur', () => keys.clear());
canvas.addEventListener('pointerdown', e => canvas.setPointerCapture(e.pointerId)); canvas.addEventListener('pointermove', e => { if (!e.buttons) return; view.cam.yaw -= e.movementX * 0.003; view.cam.pitch = Math.max(-1.5, Math.min(1.5, view.cam.pitch + e.movementY * 0.003)); });
canvas.addEventListener('wheel', e => { e.preventDefault(); const f = view.axes().f; view.cam.eye = view.cam.eye.map((v, i) => v - f[i] * e.deltaY * 0.0006); }, { passive: false });
let last = performance.now(), fps = 30, n = 0, inFlight = 0;
function frame(now) { requestAnimationFrame(frame); if (inFlight > 1) return; const dt = Math.min(0.1, (now - last) / 1000); last = now; if (dt > 0) fps += (1 / dt - fps) * 0.05;
  const ax = view.axes(), sp = (keys.has('ShiftLeft') || keys.has('ShiftRight') ? 0.9 : 0.3) * dt; for (const k of keys) if (move[k]) { const [d, s] = move[k]; view.cam.eye = view.cam.eye.map((v, i) => v + ax[d][i] * s * sp); }
  if (playing) { sim.step(steps); watched += dt; } else sim.step(0); view.draw(); inFlight++; device.queue.onSubmittedWorkDone().then(() => inFlight--);
  if (++n % 6 === 0) read(); if (n % 15 === 0) { $('r-f').textContent = fps.toFixed(0); steps = Math.max(1, Math.min(8, steps + (fps > 30 ? 1 : fps < 18 ? -1 : 0))); } }
const metres = N * QValues.hbarc / QValues.vev * 1e-18; put('r-side', sci(metres, 'm')); $('r-n').textContent = (N ** 3).toLocaleString('en-GB'); $('r-m').textContent = (Object.values(sim.size).reduce((a, b) => a + b) * 4 / 1e6).toFixed(0) + ' MB'; $('r-charge').textContent = sim.cfg.e.toFixed(4);
size(); start('big'); window.app = { chip, sim, view, start, read, device }; if (!q.has('manual')) requestAnimationFrame(frame);
})();
