// The physics. Six numbers live at every node: a and b (the matter field, which
// has two parts, chi = a + ib), s (the Higgs-like field, resting at 1) and
// A (three parts, the electromagnetic field, sitting on the links between nodes).
// Nothing in this file knows what a "particle" is.
//   chi'' = D.D chi - f2 * s^2 * chi                         D = gradient - i e A
//   s''   = laplacian(s) - (g2/2) * s * (s^2 - 1) - 2 * f2 * s * |chi|^2
//   A''   = -curl curl A + 2 e Im(chi* D chi)                 (Maxwell, no scalar potential)
// Friedberg-Lee-Sirlin model (1976) with electromagnetism added. e = 0 is stage 1.
// The box wraps round, so its total charge must cancel: a fixed, even background
// of the opposite charge (qbar) does that. Gauss's law, div A' = e (q - qbar), is
// set at the start and the update rule then keeps it by itself; we only check it.
// With link = 0 nothing affects anything else: the control experiment.
(function () {
'use strict';
const WGSL = `
struct P { n:u32, link:u32, dx:f32, dt:f32, f2:f32, g2:f32, cool:f32, e:f32, qbar:f32, qs:f32, p1:f32, p2:f32 };
@group(0) @binding(0) var<uniform> p:P;
@group(0) @binding(1) var<storage,read_write> phi:array<f32>;  // now
@group(0) @binding(2) var<storage,read_write> vel:array<f32>;  // rate of change
@group(0) @binding(3) var<storage,read_write> coarse:array<vec4f>; // charge, energy, Gauss error squared, electromagnetic energy per 4x4x4 block
@group(0) @binding(4) var view:texture_storage_3d<rgba8unorm,write>;
override KICK:f32 = 1.0;
fn ix(i:u32,j:u32)->u32 { return i+j*p.n*p.n*p.n; }  // where number j of node i lives (timed: one block per number is about twice as fast here as one block per node)
fn at(x:u32,y:u32,z:u32)->u32 { let m=p.n-1u; return (x&m)+p.n*((y&m)+p.n*(z&m)); }
fn fld(i:u32)->vec3f { return vec3f(phi[ix(i,0u)],phi[ix(i,1u)],phi[ix(i,2u)]); }
fn fldv(i:u32)->vec3f { return vec3f(vel[ix(i,0u)],vel[ix(i,1u)],vel[ix(i,2u)]); }
fn em(i:u32)->vec3f { return vec3f(phi[ix(i,3u)],phi[ix(i,4u)],phi[ix(i,5u)]); }
fn emv(i:u32)->vec3f { return vec3f(vel[ix(i,3u)],vel[ix(i,4u)],vel[ix(i,5u)]); }
fn turn(u:vec2f,t:f32)->vec2f { let c=cos(t); let s=sin(t); return vec2f(u.x*c-u.y*s,u.x*s+u.y*c); }
fn crs(u:vec2f,v:vec2f)->f32 { return u.x*v.y-u.y*v.x; }

fn near(x:u32,y:u32,z:u32)->vec3f { return fld(at(x,y,z)); }
// Matter and Higgs-like fields. Neighbours are added up one at a time: a small
// calculation stays in the chip's fast registers, a big one spills out and crawls.
@compute @workgroup_size(8,8,4) fn kick(@builtin(global_invocation_id) g:vec3u) {
  let m=p.n-1u; let i=at(g.x,g.y,g.z); let u=fld(i); let h=p.dt*KICK; let k=p.e*p.dx; let x=g.x; let y=g.y; let z=g.z;
  var sum=-6.0*u; var t:vec3f;
  if (p.e>0.0) {
    let A=em(i)*k;
    t=near(x+1u,y,z); sum+=vec3f(turn(t.xy,-A.x),t.z); t=near(x,y+1u,z); sum+=vec3f(turn(t.xy,-A.y),t.z); t=near(x,y,z+1u); sum+=vec3f(turn(t.xy,-A.z),t.z);
    var j=at(x+m,y,z); t=fld(j); sum+=vec3f(turn(t.xy,k*phi[ix(j,3u)]),t.z); j=at(x,y+m,z); t=fld(j); sum+=vec3f(turn(t.xy,k*phi[ix(j,4u)]),t.z); j=at(x,y,z+m); t=fld(j); sum+=vec3f(turn(t.xy,k*phi[ix(j,5u)]),t.z);
  } else { sum+=near(x+1u,y,z); sum+=near(x+m,y,z); sum+=near(x,y+1u,z); sum+=near(x,y+m,z); sum+=near(x,y,z+1u); sum+=near(x,y,z+m); }
  var F:vec3f;
  if (p.link==1u) {
    F=vec3f(-p.f2*u.z*u.z*u.xy, -0.5*p.g2*u.z*(u.z*u.z-1.0)-2.0*p.f2*u.z*dot(u.xy,u.xy));
  } else { F=vec3f(-p.f2*u.xy, -p.g2*(u.z-1.0)); }
  let v=fldv(i)+h*(sum/(p.dx*p.dx)+F);
  vel[ix(i,0u)]=v.x; vel[ix(i,1u)]=v.y; vel[ix(i,2u)]=v.z*exp(-p.cool*h); // cooling touches the Higgs-like field only, so charge is never lost
}
// Electromagnetic field, one direction at a time. It reads only "now" and writes only
// its own rate of change, so it does not matter which of the two passes goes first.
// Every bracket is a difference of near neighbours, so rounding stays tiny even when A grows large.
fn ax(q:vec3u,j:u32)->f32 { return phi[ix(at(q.x,q.y,q.z),3u+j)]; }
fn unit(j:u32)->vec3u { return vec3u(u32(j==0u),u32(j==1u),u32(j==2u)); }
@compute @workgroup_size(8,8,4) fn kickem(@builtin(global_invocation_id) g:vec3u) {
  let m=p.n-1u; let i=at(g.x,g.y,g.z); let u=vec2f(phi[ix(i,0u)],phi[ix(i,1u)]); let h=p.dt*KICK;
  for (var d=0u;d<3u;d++) {
    let D=unit(d); let a=ax(g,d); var cc=0.0;
    for (var s=1u;s<3u;s++) { let b=(d+s)%3u; let B=unit(b); let back=g+B*m;
      cc+=(a-ax(g+B,d))+(a-ax(back,d))+(ax(g+D,b)-ax(g,b))+(ax(back,b)-ax(back+D,b)); }
    let q=g+D; let j=at(q.x,q.y,q.z); let nb=turn(vec2f(phi[ix(j,0u)],phi[ix(j,1u)]),-p.e*p.dx*a);
    vel[ix(i,3u+d)]+=h*((2.0*p.e/p.dx)*crs(u,nb)-cc/(p.dx*p.dx));
  }
}
@compute @workgroup_size(8,8,4) fn drift(@builtin(global_invocation_id) g:vec3u) {
  let i=at(g.x,g.y,g.z); let k=select(3u,6u,p.e>0.0);
  for (var j=0u;j<k;j++) { phi[ix(i,j)]+=p.dt*vel[ix(i,j)]; }
}
fn charge(u:vec3f,v:vec3f)->f32 { return 2.0*(u.x*v.y-u.y*v.x); }
fn curl(x:u32,y:u32,z:u32)->vec3f { let A=em(at(x,y,z)); let X=em(at(x+1u,y,z)); let Y=em(at(x,y+1u,z)); let Z=em(at(x,y,z+1u));
  return vec3f((Y.z-A.z)-(Z.y-A.y), (Z.x-A.x)-(X.z-A.z), (X.y-A.y)-(Y.x-A.x))/p.dx; }
@compute @workgroup_size(4,4,4) fn measure(@builtin(global_invocation_id) g:vec3u) {
  var t4=vec4f(0); let o=g*4u; let d3=p.dx*p.dx*p.dx; let m=p.n-1u;
  for (var k=0u;k<64u;k++) {
    let x=o.x+(k&3u); let y=o.y+((k>>2u)&3u); let z=o.z+(k>>4u);
    let i=at(x,y,z); let u=fld(i); let v=fldv(i); let A=em(i)*p.e*p.dx; let W=emv(i); let B=curl(x,y,z);
    let X=fld(at(x+1u,y,z)); let Y=fld(at(x,y+1u,z)); let Z=fld(at(x,y,z+1u));
    let gx=(vec3f(turn(X.xy,-A.x),X.z)-u)/p.dx; let gy=(vec3f(turn(Y.xy,-A.y),Y.z)-u)/p.dx; let gz=(vec3f(turn(Z.xy,-A.z),Z.z)-u)/p.dx;
    let w=vec3f(1.0,1.0,0.5); let r2=dot(u.xy,u.xy); let q=charge(u,v);
    var V:f32;
    if (p.link==1u) { let t=u.z*u.z-1.0; V=p.f2*u.z*u.z*r2+0.125*p.g2*t*t; } else { V=p.f2*r2+0.5*p.g2*(u.z-1.0)*(u.z-1.0); }
    let ee=0.5*(dot(W,W)+dot(B,B));
    let div=(W.x-emv(at(x+m,y,z)).x+W.y-emv(at(x,y+m,z)).y+W.z-emv(at(x,y,z+m)).z)/p.dx; let ge=div-p.e*(q-p.qbar);
    t4+=vec4f(q, dot(w,v*v+gx*gx+gy*gy+gz*gz)+V+ee, ge*ge, ee);
  }
  let cn=p.n/4u; coarse[g.x+cn*(g.y+cn*g.z)]=t4*d3;
}
@compute @workgroup_size(8,8,4) fn paint(@builtin(global_invocation_id) g:vec3u) {
  let i=at(g.x,g.y,g.z); let u=fld(i); let v=fldv(i); let q=charge(u,v); let W=emv(i); var f=0.0;
  if (p.e>0.0) { let B=curl(g.x,g.y,g.z); f=sqrt(dot(W,W)+dot(B,B)); }
  let r=clamp(abs(v.z)*1.5,0.0,1.0); let haze=max(clamp(1.0-u.z,0.0,1.0)-0.05,0.0)*0.018+r*r*0.10;
  textureStore(view,g,vec4f(sqrt(clamp(q/p.qs,0.0,1.0)),sqrt(clamp(-q/p.qs,0.0,1.0)),sqrt(clamp(haze/0.118,0.0,1.0)),sqrt(clamp(f/0.4,0.0,1.0))));
}`;

// Two sets of numbers. 'real' is measured values (values.js) in units where the
// Higgs field's resting strength (246 GeV) is 1; 'easy' is made up so lumps form fast.
//   f2, g2: (matter mass)^2, (Higgs mass)^2; e: charge of one quantum; qs: charge density drawn as full brightness;
//   mist: starting strength of the even mist; Q: charge of a starting lump
const K = window.QValues;
const MODELS = {
  real: { dx: 1, dt: 0.2, f2: (K.top / K.vev) ** 2, g2: (K.higgs / K.vev) ** 2, e: Math.sqrt(4 * Math.PI / K.alphaInv), qs: 1.3, mist: 0.22, Q: 500 },
  easy: { dx: 0.5, dt: 0.1, f2: 4, g2: 1, e: 0.2, qs: 3, mist: 0.15, Q: 312 },
};

async function create(device, n = 128) {
  const cfg = { n, cool: 0.02, link: 1, qbar: 0, model: 'real', ...MODELS.real };
  const c = n ** 3, cn = n / 4, S = GPUBufferUsage;
  const buf = (size, usage) => device.createBuffer({ size, usage });
  const phi = buf(c * 24, S.STORAGE | S.COPY_DST), vel = buf(c * 24, S.STORAGE | S.COPY_DST);
  const coarse = buf(cn ** 3 * 16, S.STORAGE | S.COPY_SRC), back = buf(cn ** 3 * 16, S.COPY_DST | S.MAP_READ);
  const uni = buf(48, S.UNIFORM | S.COPY_DST);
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
  const [kick, half, drift, meas, paint, kickem, halfem] = await Promise.all([pipe('kick', { KICK: 1 }), pipe('kick', { KICK: 0.5 }), pipe('drift'), pipe('measure'), pipe('paint'), pipe('kickem', { KICK: 1 }), pipe('kickem', { KICK: 0.5 })]);
  const bind = device.createBindGroup({ layout: bgl, entries: [
    ...[uni, phi, vel, coarse].map((buffer, binding) => ({ binding, resource: { buffer } })), { binding: 4, resource: tex.createView() }] });
  const sim = { cfg, tex, time: 0, bytes: c * 48, busy: false };

  const run = (pass, pl, w) => { pass.setPipeline(pl); pass.dispatchWorkgroups(...w); };
  const W = [n / 8, n / 8, n / 4];
  function uniforms() {
    const d = new ArrayBuffer(48), u = new Uint32Array(d), f = new Float32Array(d);
    u[0] = n; u[1] = cfg.link; f.set([cfg.dx, cfg.dt, cfg.f2, cfg.g2, cfg.cool, cfg.link ? cfg.e : 0, cfg.qbar, cfg.qs], 2); device.queue.writeBuffer(uni, 0, d);
  }
  // Leapfrog: updates in place, so there is never a second copy of the grid.
  sim.step = (k, show = true) => {
    uniforms(); const e = device.createCommandEncoder(), ps = e.beginComputePass(); ps.setBindGroup(0, bind);
    const push = full => { run(ps, full ? kick : half, W); if (cfg.link && cfg.e > 0) run(ps, full ? kickem : halfem, W); };
    if (k > 0) { push(false); for (let i = 0; i < k; i++) { run(ps, drift, W); push(i < k - 1); } }
    if (show) run(ps, paint, W);
    ps.end(); device.queue.submit([e.finish()]); sim.time += k * cfg.dt;
  };
  sim.measure = async () => {
    sim.busy = true; uniforms(); const time = sim.time, e = device.createCommandEncoder(), ps = e.beginComputePass(); ps.setBindGroup(0, bind);
    run(ps, meas, [cn / 4, cn / 4, cn / 4]); ps.end(); e.copyBufferToBuffer(coarse, 0, back, 0, back.size); device.queue.submit([e.finish()]);
    await back.mapAsync(GPUMapMode.READ); const d = new Float32Array(back.getMappedRange().slice(0)); back.unmap(); sim.busy = false;
    let Q = 0, E = 0, G = 0, EM = 0; for (let i = 0; i < d.length; i += 4) { Q += d[i]; E += d[i + 1]; G += d[i + 2]; EM += d[i + 3]; }
    return { time, Q, E, EM, gauss: Math.sqrt(G / (n * cfg.dx) ** 3), grid: d, cn };
  };

  sim.use = m => Object.assign(cfg, MODELS[m], { model: m });
  // ---- starting states (these set fields only, never particles) ----
  let seed = 7; const rnd = () => { seed = (seed * 1664525 + 1013904223) >>> 0; return seed / 4294967296; };
  // Electric field of a charge spread: solve div grad F = e (q - mean) by Fourier, field = grad F.
  function coulomb(q) {
    const re = Float64Array.from(q), im = new Float64Array(c), bits = Math.log2(n), rev = new Uint32Array(n), co = new Float64Array(n / 2), si = new Float64Array(n / 2), xr = new Float64Array(n), xi = new Float64Array(n);
    for (let i = 0; i < n; i++) { let r = 0; for (let b = 0; b < bits; b++) r |= ((i >> b) & 1) << (bits - 1 - b); rev[i] = r; } for (let i = 0; i < n / 2; i++) { co[i] = Math.cos(2 * Math.PI * i / n); si[i] = Math.sin(2 * Math.PI * i / n); }
    const fft = sg => { for (const st of [1, n, n * n]) for (let o = 0; o < c; o++) { if (Math.floor(o / st) % n) { o += st - 1 - (o % st); continue; }
      for (let i = 0; i < n; i++) { xr[rev[i]] = re[o + i * st]; xi[rev[i]] = im[o + i * st]; }
      for (let h = 1; h < n; h *= 2) for (let k = 0, t = n / (2 * h); k < n; k += 2 * h) for (let j = 0; j < h; j++) { const a = k + j, b = a + h, wr = co[j * t], wi = sg * si[j * t], tr = xr[b] * wr - xi[b] * wi, ti = xr[b] * wi + xi[b] * wr; xr[b] = xr[a] - tr; xi[b] = xi[a] - ti; xr[a] += tr; xi[a] += ti; }
      for (let i = 0; i < n; i++) { re[o + i * st] = xr[i]; im[o + i * st] = xi[i]; } } };
    fft(-1); const l = Float64Array.from({ length: n }, (_, i) => (2 * Math.cos(2 * Math.PI * i / n) - 2) / cfg.dx ** 2);
    for (let z = 0, i = 0; z < n; z++) for (let y = 0; y < n; y++) for (let x = 0; x < n; x++, i++) { const f = i ? cfg.e / (l[x] + l[y] + l[z]) / c : 0; re[i] *= f; im[i] *= f; }
    fft(1); return re;
  }
  // The exact lump for a chosen charge (lump.js). Tries a fresh start, then creeps up from a
  // weaker charge strength, so a lump that can exist is not missed.
  let memo = {};
  sim.plan = (Q = cfg.Q) => { const e = cfg.link ? cfg.e : 0, key = [cfg.model, Q, e].join(); if (memo.key === key) return memo.r; const h = 0.175 / Math.sqrt(cfg.f2), n = 240, go = (ee, from) => QLump.solve({ f2: cfg.f2, g2: cfg.g2, e: ee }, Q, from, { h, n, max: 4000, tau: 0.5 / cfg.f2 });
    let r = go(e); if (!r.holds && e > 0) { let p = go(0); for (let k = 1; k <= 8 && p.holds; k++) p = go(e * k / 8, p); if (p.holds) r = p; } memo = { key, r }; return r; };
  const next = (i, ax) => { const st = [1, n, n * n][ax], k = Math.floor(i / st) % n; return k === n - 1 ? i - (n - 1) * st : i + st; };

  sim.reset = (kind, s = 7) => {
    const pair = typeof kind === 'object' ? kind : kind === 'stir' ? null : { ch: kind === 'same' ? 1 : -1, speed: 0.3, gap: n * cfg.dx * 0.4, miss: 1 / Math.sqrt(cfg.g2), single: kind === 'one' };
    seed = s; sim.time = 0; const a = new Float32Array(c * 6), v = new Float32Array(c * 6); cfg.qbar = 0; sim.force = 0;
    if (!pair) {                     // an even mist of matter field with gentle random ripples, and perfectly even charge
      const A = cfg.mist, s0 = cfg.link ? Math.sqrt(1 - 4 * cfg.f2 * A * A / cfg.g2) : 1, w = Math.sqrt(cfg.f2) * s0, M = 28, waves = [];
      for (let m = 0; m < M; m++) { const k = [0, 1, 2].map(() => Math.round(rnd() * 12 - 6)), ph = rnd() * 6.283;
        waves.push(k.map((kk, ax) => { const t = new Float32Array(n * 2); for (let i = 0; i < n; i++) { const th = 2 * Math.PI * kk * i / n + (ax ? 0 : ph); t[2 * i] = Math.cos(th); t[2 * i + 1] = Math.sin(th); } return t; })); }
      const amp = 0.25 / Math.sqrt(M), yz = new Float32Array(M * 2);
      for (let z = 0, i = 0; z < n; z++) for (let y = 0; y < n; y++) {
        for (let m = 0; m < M; m++) { const [, Y, Z] = waves[m], cy = Y[2 * y], sy = Y[2 * y + 1], cz = Z[2 * z], sz = Z[2 * z + 1]; yz[2 * m] = cy * cz - sy * sz; yz[2 * m + 1] = cy * sz + sy * cz; }
        for (let x = 0; x < n; x++, i++) { let r = 0, q = 0;
          for (let m = 0; m < M; m++) { const X = waves[m][0], h = X[2 * x] * yz[2 * m] - X[2 * x + 1] * yz[2 * m + 1]; if (m & 1) q += h; else r += h; }
          const re = A * (1 + amp * r), im = A * amp * q; a[i] = re; a[i + c] = im; a[i + 2 * c] = s0; const k = w * A * A / (re * re + im * im); v[i] = -k * im; v[i + c] = k * re; } }
      cfg.qbar = 2 * w * A * A;   // charge starts even, so the electric field starts at exactly zero
    } else {                         // two pockets of field, same or opposite charge, moving or at rest
      const p1 = sim.plan(), sp = pair.single ? 0 : pair.speed, ga = 1 / Math.sqrt(1 - sp * sp), far = 0.95 * p1.n * p1.h, e0 = cfg.link ? cfg.e : 0;
      const look = (t, r) => { const y = Math.max(0, r / p1.h - 0.5), j = Math.min(p1.n - 2, y | 0); return t[j] + (y - j) * (t[j + 1] - t[j]); }, Pf = r => look(p1.u, r), Sf = r => look(p1.s, r);
      const L = n * cfg.dx, mid = L / 2; a.fill(1, 2 * c, 3 * c);
      for (const [sx, ch] of pair.single ? [[0, 1]] : [[-1, 1], [1, pair.ch]]) { const vx = -sx * sp;
        for (let z = 0, i = 0; z < n; z++) for (let y = 0; y < n; y++) for (let x = 0; x < n; x++, i++) {
          const X = x * cfg.dx - mid - sx * pair.gap / 2, Y = y * cfg.dx - mid - sx * pair.miss, Z = z * cfg.dx - mid, s1 = ga * X, r = Math.hypot(s1, Y, Z); if (r > far) continue;
          const e = 0.01, r1 = Math.hypot(s1 + e, Y, Z), p0 = Pf(r), dp = (Pf(r1) - p0) / e, S = Sf(r), dS = (Sf(r1) - S) / e, w = ch * look(p1.w, r), th = -ch * p1.om * ga * vx * X, co = Math.cos(th), si = Math.sin(th), vr = -ga * vx * dp, vi = w * ga * p0;
          a[i] += p0 * co; a[i + c] += p0 * si; a[i + 2 * c] += S - 1; v[i] += vr * co - vi * si; v[i + c] += vr * si + vi * co; v[i + 2 * c] += -ga * vx * dS; if (e0 > 0 && vx) a[i + 3 * c] -= ga * vx * (ch * p1.om - w) / e0; } }   // a moving charge brings its magnetic field with it
      const q = new Float64Array(c); let sum = 0; for (let i = 0; i < c; i++) sum += q[i] = 2 * (a[i] * v[i + c] - a[i + c] * v[i]); cfg.qbar = sum / c;
      if (cfg.link && cfg.e > 0) { const F = coulomb(q); for (let i = 0; i < c; i++) for (let ax = 0; ax < 3; ax++) v[i + (3 + ax) * c] = (F[next(i, ax)] - F[i]) / cfg.dx;
        if (pair.predict) { const F1 = coulomb(q.map((v, i) => i % n < n / 2 ? v : 0)); for (let i = 0; i < c; i++) if (i % n > n / 2) sim.force += cfg.e * q[i] * (F1[i + 1 - (i % n === n - 1 ? n : 0)] - F1[i - 1]) / (2 * cfg.dx) * cfg.dx ** 3; } }
    }
    // Copy in the layout that ix() in the shader expects.
    for (const [buffer, src] of [[phi, a], [vel, v]]) { const o = new Float32Array(c * 6); for (let j = 0; j < 6; j++) for (let i = 0, k = j * c; i < c; i++, k++) o[k] = src[i + j * c]; device.queue.writeBuffer(buffer, 0, o); } sim.step(0);
  };
  return sim;
}

// Find lumps AFTER the event: join neighbouring blocks where charge is concentrated.
function findLumps(m, cfg, prev = []) {
  const { grid, cn } = m, cell = 4 * cfg.dx, thr = cfg.qs / 12 * cell ** 3, seen = new Uint8Array(cn ** 3), L = cn * cell, out = [];
  for (let i = 0; i < cn ** 3; i++) {
    const sg = Math.sign(grid[4 * i]); if (seen[i] || Math.abs(grid[4 * i]) < thr) continue;
    const st = [[i % cn, Math.floor(i / cn) % cn, Math.floor(i / cn / cn)]]; seen[i] = 1; let q = 0, e = 0, cx = 0, cy = 0, cz = 0, cells = 0;
    while (st.length) { const [x, y, z] = st.pop(), w = v => ((v % cn) + cn) % cn, j = w(x) + cn * (w(y) + cn * w(z)), qq = grid[4 * j];
      q += qq; e += grid[4 * j + 1]; cells++; const aq = Math.abs(qq); cx += aq * x; cy += aq * y; cz += aq * z;
      for (const [dx, dy, dz] of [[1,0,0],[-1,0,0],[0,1,0],[0,-1,0],[0,0,1],[0,0,-1]]) { const k = w(x + dx) + cn * (w(y + dy) + cn * w(z + dz)); if (!seen[k] && grid[4 * k] * sg >= thr) { seen[k] = 1; st.push([x + dx, y + dy, z + dz]); } } }
    const f = v => (((v / Math.abs(q) + 0.5) * cell) % L + L) % L; out.push({ q, e, cells, pos: [f(cx), f(cy), f(cz)] });
  }
  out.sort((a, b) => Math.abs(b.q) - Math.abs(a.q));
  const used = new Set(), gap = (a, b) => Math.hypot(...a.map((v, i) => { const d = Math.abs(v - b[i]); return Math.min(d, L - d); }));
  for (const l of out) { let best = null, bd = 10 * cfg.dx; for (const o of prev) { if (used.has(o.id) || Math.sign(o.q) !== Math.sign(l.q)) continue; const d = gap(o.pos, l.pos); if (d < bd) { bd = d; best = o; } }
    if (best) { l.id = best.id; l.born = best.born; used.add(best.id); } }
  let next = Math.max(findLumps.top || 0, 0); for (const l of out) if (!l.id) { l.id = ++next; l.born = m.time; } findLumps.top = next;
  return out;
}
window.QF = { MODELS, create, findLumps };
})();
