// The physics. Three numbers live at every node: a and b (the matter field, which
// has two parts, chi = a + ib) and s (the Higgs-like field, resting at 1).
// Nothing in this file knows what a "particle" is.
//   chi'' = laplacian(chi) - f2 * s^2 * chi
//   s''   = laplacian(s) - (g2/2) * s * (s^2 - 1) - 2 * f2 * s * |chi|^2
// (Friedberg-Lee-Sirlin model, 1976.) With link = 0 each field keeps its mass
// but the fields stop affecting each other or themselves: the control experiment.
(function () {
'use strict';
const WGSL = `
struct P { n:u32, link:u32, dx:f32, dt:f32, f2:f32, g2:f32, cool:f32, pad:f32 };
@group(0) @binding(0) var<uniform> p:P;
@group(0) @binding(1) var<storage,read_write> phi:array<f32>;  // now
@group(0) @binding(2) var<storage,read_write> vel:array<f32>;  // rate of change
@group(0) @binding(3) var<storage,read_write> coarse:array<vec2f>; // charge, energy per 4x4x4 block
@group(0) @binding(4) var view:texture_storage_3d<rgba8unorm,write>;
override KICK:f32 = 1.0;
fn at(x:u32,y:u32,z:u32)->u32 { let m=p.n-1u; return (x&m)+p.n*((y&m)+p.n*(z&m)); }
fn fld(i:u32)->vec3f { let c=p.n*p.n*p.n; return vec3f(phi[i],phi[i+c],phi[i+2u*c]); }
fn fldv(i:u32)->vec3f { let c=p.n*p.n*p.n; return vec3f(vel[i],vel[i+c],vel[i+2u*c]); }

@compute @workgroup_size(8,8,4) fn kick(@builtin(global_invocation_id) g:vec3u) {
  let m=p.n-1u; let c=p.n*p.n*p.n; let i=at(g.x,g.y,g.z); let u=fld(i);
  let lap=(fld(at(g.x+1u,g.y,g.z))+fld(at(g.x+m,g.y,g.z))+fld(at(g.x,g.y+1u,g.z))
          +fld(at(g.x,g.y+m,g.z))+fld(at(g.x,g.y,g.z+1u))+fld(at(g.x,g.y,g.z+m))-6.0*u)/(p.dx*p.dx);
  var F:vec3f;
  if (p.link==1u) {
    F=vec3f(-p.f2*u.z*u.z*u.xy, -0.5*p.g2*u.z*(u.z*u.z-1.0)-2.0*p.f2*u.z*dot(u.xy,u.xy));
  } else { F=vec3f(-p.f2*u.xy, -p.g2*(u.z-1.0)); }
  let h=p.dt*KICK; let v=fldv(i)+h*(lap+F);
  vel[i]=v.x; vel[i+c]=v.y; vel[i+2u*c]=v.z*exp(-p.cool*h); // cooling touches the Higgs-like field only, so charge is never lost
}
@compute @workgroup_size(8,8,4) fn drift(@builtin(global_invocation_id) g:vec3u) {
  let c=p.n*p.n*p.n; let i=at(g.x,g.y,g.z);
  phi[i]+=p.dt*vel[i]; phi[i+c]+=p.dt*vel[i+c]; phi[i+2u*c]+=p.dt*vel[i+2u*c];
}
fn charge(u:vec3f,v:vec3f)->f32 { return 2.0*(u.x*v.y-u.y*v.x); }
@compute @workgroup_size(4,4,4) fn measure(@builtin(global_invocation_id) g:vec3u) {
  var q=0.0; var e=0.0; let o=g*4u; let d3=p.dx*p.dx*p.dx;
  for (var k=0u;k<64u;k++) {
    let x=o.x+(k&3u); let y=o.y+((k>>2u)&3u); let z=o.z+(k>>4u);
    let i=at(x,y,z); let u=fld(i); let v=fldv(i);
    let gx=(fld(at(x+1u,y,z))-u)/p.dx; let gy=(fld(at(x,y+1u,z))-u)/p.dx; let gz=(fld(at(x,y,z+1u))-u)/p.dx;
    let w=vec3f(1.0,1.0,0.5); let r2=dot(u.xy,u.xy);
    var V:f32;
    if (p.link==1u) { let t=u.z*u.z-1.0; V=p.f2*u.z*u.z*r2+0.125*p.g2*t*t; } else { V=p.f2*r2+0.5*p.g2*(u.z-1.0)*(u.z-1.0); }
    e+=dot(w,v*v+gx*gx+gy*gy+gz*gz)+V; q+=charge(u,v);
  }
  let cn=p.n/4u; coarse[g.x+cn*(g.y+cn*g.z)]=vec2f(q,e)*d3;
}
@compute @workgroup_size(8,8,4) fn paint(@builtin(global_invocation_id) g:vec3u) {
  let i=at(g.x,g.y,g.z); let u=fld(i); let v=fldv(i); let q=charge(u,v);
  textureStore(view,g,vec4f(sqrt(clamp(q/3.0,0.0,1.0)),sqrt(clamp(-q/3.0,0.0,1.0)),clamp(1.0-u.z,0.0,1.0),clamp(abs(v.z)*1.5,0.0,1.0)));
}`;

async function create(device, n = 128) {
  const cfg = { n, dx: 0.5, dt: 0.1, f2: 4, g2: 1, cool: 0.02, link: 1 };
  const c = n ** 3, cn = n / 4, S = GPUBufferUsage;
  const buf = (size, usage) => device.createBuffer({ size, usage });
  const phi = buf(c * 12, S.STORAGE | S.COPY_DST), vel = buf(c * 12, S.STORAGE | S.COPY_DST);
  const coarse = buf(cn ** 3 * 8, S.STORAGE | S.COPY_SRC), back = buf(cn ** 3 * 8, S.COPY_DST | S.MAP_READ);
  const uni = buf(32, S.UNIFORM | S.COPY_DST);
  const tex = device.createTexture({ size: [n, n, n], dimension: '3d', format: 'rgba8unorm',
    usage: GPUTextureUsage.STORAGE_BINDING | GPUTextureUsage.TEXTURE_BINDING });
  const module = device.createShaderModule({ code: WGSL }), C = GPUShaderStage.COMPUTE;
  const errs = (await module.getCompilationInfo()).messages.filter(m => m.type === 'error'); if (errs.length) throw new Error('Physics shader line ' + errs.map(m => m.lineNum + ': ' + m.message).join(' | '));
  const bgl = device.createBindGroupLayout({ entries: [
    { binding: 0, visibility: C, buffer: { type: 'uniform' } },
    ...[1, 2, 3].map(b => ({ binding: b, visibility: C, buffer: { type: 'storage' } })),
    { binding: 4, visibility: C, storageTexture: { access: 'write-only', format: 'rgba8unorm', viewDimension: '3d' } }] });
  const layout = device.createPipelineLayout({ bindGroupLayouts: [bgl] });
  const pipe = (entryPoint, constants) => device.createComputePipelineAsync({ layout, compute: { module, entryPoint, constants } });
  const [kick, half, drift, meas, paint] = await Promise.all([pipe('kick', { KICK: 1 }), pipe('kick', { KICK: 0.5 }), pipe('drift'), pipe('measure'), pipe('paint')]);
  const bind = device.createBindGroup({ layout: bgl, entries: [
    ...[uni, phi, vel, coarse].map((buffer, binding) => ({ binding, resource: { buffer } })), { binding: 4, resource: tex.createView() }] });
  const sim = { cfg, tex, time: 0, bytes: c * 24, busy: false };

  const run = (pass, pl, w) => { pass.setPipeline(pl); pass.dispatchWorkgroups(...w); };
  const W = [n / 8, n / 8, n / 4];
  function uniforms() {
    const d = new ArrayBuffer(32), u = new Uint32Array(d), f = new Float32Array(d);
    u[0] = n; u[1] = cfg.link; f.set([cfg.dx, cfg.dt, cfg.f2, cfg.g2, cfg.cool], 2); device.queue.writeBuffer(uni, 0, d);
  }
  // Leapfrog: updates in place, so there is never a second copy of the grid.
  sim.step = (k, show = true) => {
    uniforms(); const e = device.createCommandEncoder(), ps = e.beginComputePass(); ps.setBindGroup(0, bind);
    if (k > 0) { run(ps, half, W); for (let i = 0; i < k; i++) { run(ps, drift, W); run(ps, i < k - 1 ? kick : half, W); } }
    if (show) run(ps, paint, W);
    ps.end(); device.queue.submit([e.finish()]); sim.time += k * cfg.dt;
  };
  sim.measure = async () => {
    sim.busy = true; uniforms(); const time = sim.time, e = device.createCommandEncoder(), ps = e.beginComputePass(); ps.setBindGroup(0, bind);
    run(ps, meas, [cn / 4, cn / 4, cn / 4]); ps.end(); e.copyBufferToBuffer(coarse, 0, back, 0, back.size); device.queue.submit([e.finish()]);
    await back.mapAsync(GPUMapMode.READ); const d = new Float32Array(back.getMappedRange().slice(0)); back.unmap(); sim.busy = false;
    let Q = 0, E = 0; for (let i = 0; i < d.length; i += 2) { Q += d[i]; E += d[i + 1]; }
    return { time, Q, E, grid: d, cn };
  };

  // ---- starting states (these set fields only, never particles) ----
  let seed = 7; const rnd = () => { seed = (seed * 1664525 + 1013904223) >>> 0; return seed / 4294967296; };
  sim.reset = (kind, s = 7) => {
    seed = s; sim.time = 0; const a = new Float32Array(c * 3), v = new Float32Array(c * 3);
    if (kind === 'stir') {           // an even mist of matter field with gentle random ripples
      const A = 0.15, s0 = cfg.link ? Math.sqrt(1 - 4 * cfg.f2 * A * A / cfg.g2) : 1, w = Math.sqrt(cfg.f2) * s0, M = 28, waves = [];
      for (let m = 0; m < M; m++) { const k = [0, 1, 2].map(() => Math.round(rnd() * 12 - 6)), ph = rnd() * 6.283;
        waves.push(k.map((kk, ax) => { const t = new Float32Array(n * 2); for (let i = 0; i < n; i++) { const th = 2 * Math.PI * kk * i / n + (ax ? 0 : ph); t[2 * i] = Math.cos(th); t[2 * i + 1] = Math.sin(th); } return t; })); }
      const amp = 0.25 / Math.sqrt(M), yz = new Float32Array(M * 2);
      for (let z = 0, i = 0; z < n; z++) for (let y = 0; y < n; y++) {
        for (let m = 0; m < M; m++) { const [, Y, Z] = waves[m], cy = Y[2 * y], sy = Y[2 * y + 1], cz = Z[2 * z], sz = Z[2 * z + 1]; yz[2 * m] = cy * cz - sy * sz; yz[2 * m + 1] = cy * sz + sy * cz; }
        for (let x = 0; x < n; x++, i++) { let r = 0, q = 0;
          for (let m = 0; m < M; m++) { const X = waves[m][0], h = X[2 * x] * yz[2 * m] - X[2 * x + 1] * yz[2 * m + 1]; if (m & 1) q += h; else r += h; }
          const re = A * (1 + amp * r), im = A * amp * q; a[i] = re; a[i + c] = im; a[i + 2 * c] = s0; v[i] = -w * im; v[i + c] = w * re; } }
    } else {                         // two pockets thrown at each other: 'same' or 'opposite' charge
      const R = 5, k = Math.PI / R, Q = 4 * (cfg.g2 / 8) * R ** 4, w0 = k, A = Math.sqrt(Q * k * k / (4 * Math.PI * R * w0)), sp = 0.3, ga = 1 / Math.sqrt(1 - sp * sp);
      const Pf = r => r < 1e-4 ? A : r < R ? A * Math.sin(k * r) / (k * r) : 0, Sf = r => 0.5 * (1 + Math.tanh((r - R) / 1.2));
      const L = n * cfg.dx, mid = L / 2; a.fill(1, 2 * c);
      for (const [sx, ch] of [[-1, 1], [1, kind === 'same' ? 1 : -1]]) { const vx = -sx * sp, w = w0 * ch;
        for (let z = 0, i = 0; z < n; z++) for (let y = 0; y < n; y++) for (let x = 0; x < n; x++, i++) {
          const X = x * cfg.dx - mid - sx * L * 0.2, Y = y * cfg.dx - mid - sx * 1, Z = z * cfg.dx - mid, s1 = ga * X, r = Math.hypot(s1, Y, Z); if (r > R + 6) continue;
          const e = 0.01, r1 = Math.hypot(s1 + e, Y, Z), p0 = Pf(r), dp = (Pf(r1) - p0) / e, S = Sf(r), dS = (Sf(r1) - S) / e, th = -w * ga * vx * X, co = Math.cos(th), si = Math.sin(th), vr = -ga * vx * dp, vi = w * ga * p0;
          a[i] += p0 * co; a[i + c] += p0 * si; a[i + 2 * c] += S - 1; v[i] += vr * co - vi * si; v[i + c] += vr * si + vi * co; v[i + 2 * c] += -ga * vx * dS; } }
    }
    device.queue.writeBuffer(phi, 0, a); device.queue.writeBuffer(vel, 0, v); sim.step(0);
  };
  return sim;
}

// Find lumps AFTER the event: join neighbouring blocks where charge is concentrated.
function findLumps(m, cfg, prev = []) {
  const { grid, cn } = m, cell = 4 * cfg.dx, thr = 0.25 * cell ** 3, seen = new Uint8Array(cn ** 3), L = cn * cell, out = [];
  for (let i = 0; i < cn ** 3; i++) {
    const sg = Math.sign(grid[2 * i]); if (seen[i] || Math.abs(grid[2 * i]) < thr) continue;
    const st = [[i % cn, Math.floor(i / cn) % cn, Math.floor(i / cn / cn)]]; seen[i] = 1; let q = 0, e = 0, cx = 0, cy = 0, cz = 0, cells = 0;
    while (st.length) { const [x, y, z] = st.pop(), w = v => ((v % cn) + cn) % cn, j = w(x) + cn * (w(y) + cn * w(z)), qq = grid[2 * j];
      q += qq; e += grid[2 * j + 1]; cells++; const aq = Math.abs(qq); cx += aq * x; cy += aq * y; cz += aq * z;
      for (const [dx, dy, dz] of [[1,0,0],[-1,0,0],[0,1,0],[0,-1,0],[0,0,1],[0,0,-1]]) { const k = w(x + dx) + cn * (w(y + dy) + cn * w(z + dz)); if (!seen[k] && grid[2 * k] * sg >= thr) { seen[k] = 1; st.push([x + dx, y + dy, z + dz]); } } }
    const f = v => (((v / Math.abs(q) + 0.5) * cell) % L + L) % L; out.push({ q, e, cells, pos: [f(cx), f(cy), f(cz)] });
  }
  out.sort((a, b) => Math.abs(b.q) - Math.abs(a.q));
  const used = new Set(), gap = (a, b) => Math.hypot(...a.map((v, i) => { const d = Math.abs(v - b[i]); return Math.min(d, L - d); }));
  for (const l of out) { let best = null, bd = 5; for (const o of prev) { if (used.has(o.id) || Math.sign(o.q) !== Math.sign(l.q)) continue; const d = gap(o.pos, l.pos); if (d < bd) { bd = d; best = o; } }
    if (best) { l.id = best.id; l.born = best.born; used.add(best.id); } }
  let next = Math.max(findLumps.top || 0, 0); for (const l of out) if (!l.id) { l.id = ++next; l.born = m.time; } findLumps.top = next;
  return out;
}
window.QF = { create, findLumps };
})();
