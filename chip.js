// Tests this computer's graphics chip, and corrects for it. Chips are allowed to be rough with some sums, and they differ.
//   quick: each kind of sum the physics uses, against exact answers worked out in 64-bit on the main processor. It also picks
//          the most accurate way of doing sine and cosine on this chip, which the physics is then built with.
//   full:  the real physics for 500 steps, against the 64-bit Rust version in rust/.
(function () {
'use strict';
const N = 4096, cosine = w => [`${w}(vec2f(1.0,0.0),x).x`, Math.cos], sine = w => [`${w}(vec2f(1.0,0.0),x).y`, Math.sin];
// name, the chip's sum, the exact answer, range of x, error allowed, is the error a share of the answer?
const SUMS = [
  ['Square root', 'sqrt(x)', Math.sqrt, [1e-6, 100], 1e-4, true], ['Logarithm', 'log(x)', Math.log, [1e-7, 0.5], 1e-4, true],   // random heat only, so small errors do no harm
  ['Dividing', 'x/y', (x, y) => x / y, [0.5, 100], 1e-6, true], ['Adding', 'x+y', (x, y) => x + y, [0.5, 100], 1.3e-7, true], ['Multiplying', 'x*y', (x, y) => x * y, [0.5, 100], 1.3e-7, true],
];
const LIMIT = 1e-6;

async function quick(device, turns = QF.TURNS) {
  const list = [...turns.flatMap(([name], j) => [[`Sine, ${name}`, ...sine('turn' + j), [-20, 20], LIMIT], [`Cosine, ${name}`, ...cosine('turn' + j), [-20, 20], LIMIT]]), ...SUMS];
  const k = list.length, input = new Float32Array(N * k * 2), size = N * k * 4, U = GPUBufferUsage, exactY = i => 0.5 + ((i * 7919) % N) / N * 9;
  list.forEach(([, , , [lo, hi]], j) => { for (let i = 0; i < N; i++) { input[2 * (j * N + i)] = lo + (hi - lo) * i / (N - 1); input[2 * (j * N + i) + 1] = exactY(i); } });
  const a = device.createBuffer({ size: size * 2, usage: U.STORAGE | U.COPY_DST }), o = device.createBuffer({ size, usage: U.STORAGE | U.COPY_SRC }), back = device.createBuffer({ size, usage: U.COPY_DST | U.MAP_READ });
  device.queue.writeBuffer(a, 0, input);
  const code = `@group(0) @binding(0) var<storage,read> a:array<vec2f>; @group(0) @binding(1) var<storage,read_write> o:array<f32>;
${turns.map(([, f], j) => f('turn' + j)).join('\n')}
@compute @workgroup_size(64) fn main(@builtin(global_invocation_id) g:vec3u) { let x=a[g.x].x; let y=a[g.x].y; var r=0.0;
  switch (g.x/${N}u) { ${list.map(([, f], j) => `case ${j}u: { r=${f}; }`).join(' ')} default: {} } o[g.x]=r; }`;
  const pl = await device.createComputePipelineAsync({ layout: 'auto', compute: { module: device.createShaderModule({ code }), entryPoint: 'main' } });
  const e = device.createCommandEncoder(), ps = e.beginComputePass(); ps.setPipeline(pl); ps.setBindGroup(0, device.createBindGroup({ layout: pl.getBindGroupLayout(0), entries: [{ binding: 0, resource: { buffer: a } }, { binding: 1, resource: { buffer: o } }] }));
  ps.dispatchWorkgroups(N * k / 64); ps.end(); e.copyBufferToBuffer(o, 0, back, 0, size); device.queue.submit([e.finish()]);
  await back.mapAsync(GPUMapMode.READ); const d = new Float32Array(back.getMappedRange().slice(0)); for (const b of [a, o, back]) b.destroy();
  const rows = list.map(([name, , exact, , limit, share], j) => { let worst = 0;
    for (let i = 0; i < N; i++) { const p = 2 * (j * N + i), want = exact(input[p], input[p + 1]), off = Math.abs(d[j * N + i] - want) / (share ? Math.abs(want) || 1 : 1); if (!(off <= worst)) worst = Number.isFinite(off) ? off : Infinity; }
    return { name, worst, ok: worst <= limit }; });
  // The first way that is good enough, or else the least bad one.
  const score = turns.map((_, j) => Math.max(rows[2 * j].worst, rows[2 * j + 1].worst)), good = score.findIndex(x => x <= LIMIT), way = good >= 0 ? good : score.indexOf(Math.min(...score));
  rows.forEach((r, i) => { const mine = i < 2 * turns.length ? i >> 1 : -1; r.result = mine === way ? (r.ok ? 'good, used' : 'best there is, used') : mine >= 0 ? (r.ok ? 'good, not needed' : 'rough, not used') : r.ok ? 'good' : 'FAULT'; r.fault = !r.ok && (mine === way || mine < 0); });
  const chipRough = score.at(-1) > LIMIT, faults = rows.filter(r => r.fault);
  return { way, rows, faults: faults.length, says: faults.length ? 'a fault that cannot be corrected: ' + faults.map(r => r.name.toLowerCase()).join('; ') : chipRough ? 'rough sine and cosine, corrected' : 'every sum is good' };
}

// Readings of the 64-bit Rust version: emergent-fields run --start stir --steps 500 --every 125
//   time, energy, charge, unevenness, lumps
const EXACT = [[25, 9348.5336668189, 14137.4351742128, 0.187477531, 0], [50, 9348.7702100119, 14137.4351742127, 0.277099048, 5], [75, 9349.4203865139, 14137.4351742128, 0.931381624, 9], [100, 9350.0042090617, 14137.4351742128, 1.248305240, 15]];
async function full(device, way = 0) {
  const sim = await QF.create(device, 64, way), top = QF.findLumps.top, w = [0, 0, 0]; let same = true;
  sim.use('real'); sim.cfg.T = 0; sim.reset('stir'); sim.cfg.cool = 0;
  for (const [time, E, Q, uneven, count] of EXACT) {
    for (let i = 0; i < 5; i++) { sim.step(25, false); await device.queue.onSubmittedWorkDone(); }
    const m = await sim.measure(); let a = 0, s = 0, k = 0; for (let i = 0; i < m.grid.length; i += 12) { a += m.grid[i]; s += m.grid[i] ** 2; k++; }
    [[m.E, E], [m.Q, Q], [Math.sqrt(Math.max(0, s / k - (a / k) ** 2)) / Math.abs(a / k), uneven]].forEach(([x, y], i) => { const f = Math.abs(x / y - 1); w[i] = Math.max(w[i], Number.isFinite(f) ? f : Infinity); });
    same = same && Number.isFinite(m.E) && QF.findLumps(m, sim.cfg).length === count && Math.abs(m.time - time) < 0.01;
  }
  QF.findLumps.top = top; sim.free();
  const rows = [['Energy', w[0], 2e-7], ['Charge', w[1], 1e-6], ['How the lumps form', w[2], 1e-5]].map(([name, worst, limit]) => ({ name, worst, ok: worst <= limit })); rows.push({ name: 'Number of lumps', worst: same ? 0 : Infinity, ok: same });
  for (const r of rows) { r.result = r.ok ? 'matches' : 'DIFFERS'; r.fault = !r.ok; } return { rows, faults: rows.filter(r => r.fault).length };
}
window.QChip = { quick, full };
})();
