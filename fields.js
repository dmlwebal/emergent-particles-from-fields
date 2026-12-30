// The physics. Seven numbers live at every node: a and b (the matter field, which
// has two parts, chi = a + ib), s (the Higgs-like field, resting at 1; stored as s - 1, so that
// tiny warm ripples are not lost to rounding) and
// A (three parts, the electromagnetic field, sitting on the links between nodes).
// Nothing in this file knows what a "particle" is.
//   chi'' = D.D chi - f2 * s^2 * chi                         D = gradient - i e A
//   s''   = laplacian(s) - (g2/2) * s * (s^2 - 1) - 2 * f2 * s * |chi|^2
//   A''   = -curl curl A + 2 e Im(chi* D chi)                 (Maxwell, no scalar potential)
// Friedberg-Lee-Sirlin model (1976) with electromagnetism added. e = 0 is stage 1.
// The box wraps round, so its total charge must cancel: a fixed, even background
// of the opposite charge (qbar) does that. Gauss's law, div A' = e (q - qbar), is
// set at the start and the update rule then keeps it by itself; we only check it.
// Gravity: a seventh number, Phi, the dip in spacetime (weak form of Einstein's equations,
// harmonic gauge). Clocks run at 1 + Phi and lengths at 1 - Phi, which gives
//   ((1-4Phi) chi')' = D.D chi - (1-2Phi) dV/dchi*       (same for s)
//   Phi'' = laplacian(Phi) - 4 pi G (source - its mean)   source = energy + pressures
// Only sensible while the dip is small, about 10% or less. The mean is removed because
// a box that wraps round cannot hold still otherwise: it would collapse or expand as a whole.
// Temperature: the box sits in a heat bath that touches the Higgs-like field only, so charge and
// Gauss's law are untouched. The bath takes energy away (drag, 'cool') and gives it back as random
// kicks, in exactly the proportion that settles at temperature T; the other fields warm through it.
// With link = 0 nothing affects anything else: the control experiment.
(function () {
'use strict';
// Turning a pair of numbers by an angle needs sine and cosine. A graphics chip's built-in ones may be rough: on the laptop this
// was written on they were wrong by up to 3 parts in 100,000, enough to show against the 64-bit version in rust/.
// So there are three ways of doing it. chip.js tests them all on the chip in use, and the physics is built with the best one.
const TURNS = [
  ['ours', name => `fn ${name}(u:vec2f,t:f32)->vec2f {
  let k=round(t*0.63661977); let r=(t-k*1.5703125)-k*4.8382679e-4; let z=r*r; let q=i32(k)&3;
  let sn=r+r*z*(-0.16666655+z*(8.3321609e-3-z*1.9515296e-4)); let cn=1.0-0.5*z+z*z*(4.1666646e-2+z*(-1.3887316e-3+z*2.4433157e-5));
  let odd=(q&1)==1; var s=select(sn,cn,odd); var c=select(cn,sn,odd); if (q==2||q==3) { s=-s; } if (q==1||q==2) { c=-c; }
  return vec2f(u.x*c-u.y*s,u.x*s+u.y*c);
}`],
  ['our spare', name => `fn ${name}(u:vec2f,t:f32)->vec2f {
  let k=round(t*0.15915494); let h=0.5*((t-k*6.28125)-k*1.9353072e-3); let z=h*h;
  let sn=h*(1.0+z*(-0.16666667+z*(8.3333333e-3+z*(-1.9841270e-4+z*(2.7557319e-6-z*2.5052108e-8))))); let cn=1.0+z*(-0.5+z*(4.1666667e-2+z*(-1.3888889e-3+z*(2.4801587e-5+z*(-2.7557319e-7+z*2.0876757e-9)))));
  let s=2.0*sn*cn; let c=1.0-2.0*sn*sn; return vec2f(u.x*c-u.y*s,u.x*s+u.y*c);
}`],
  ["the chip's own", name => `fn ${name}(u:vec2f,t:f32)->vec2f { let c=cos(t); let s=sin(t); return vec2f(u.x*c-u.y*s,u.x*s+u.y*c); }`],
];
const shader = TURN => `
struct P { n:u32, link:u32, dx:f32, dt:f32, f2:f32, g2:f32, cool:f32, e:f32, qbar:f32, qs:f32, G4:f32, sbar:f32, kT:f32, seed:u32, drag:f32, dragh:f32, jolt:f32, jolth:f32, p1:u32, p2:u32 };
@group(0) @binding(0) var<uniform> p:P;
@group(0) @binding(1) var<storage,read_write> phi:array<f32>;  // now
@group(0) @binding(2) var<storage,read_write> vel:array<f32>;  // rate of change
@group(0) @binding(3) var<storage,read_write> coarse:array<vec4f>; // charge, energy, Gauss error squared, electromagnetic energy per 4x4x4 block
@group(0) @binding(4) var view:texture_storage_3d<rgba8unorm,write>;
@group(0) @binding(5) var bend:texture_storage_3d<rgba16float,write>; // slope of Phi, and Phi
override KICK:f32 = 1.0;
fn ix(i:u32,j:u32)->u32 { return i+j*p.n*p.n*p.n; }  // where number j of node i lives (timed: one block per number is about twice as fast here as one block per node)
fn at(x:u32,y:u32,z:u32)->u32 { let m=p.n-1u; return (x&m)+p.n*((y&m)+p.n*(z&m)); }
fn fld(i:u32)->vec3f { return vec3f(phi[ix(i,0u)],phi[ix(i,1u)],phi[ix(i,2u)]); }
fn fldv(i:u32)->vec3f { return vec3f(vel[ix(i,0u)],vel[ix(i,1u)],vel[ix(i,2u)]); }
fn em(i:u32)->vec3f { return vec3f(phi[ix(i,3u)],phi[ix(i,4u)],phi[ix(i,5u)]); }
fn emv(i:u32)->vec3f { return vec3f(vel[ix(i,3u)],vel[ix(i,4u)],vel[ix(i,5u)]); }
${TURN}
fn crs(u:vec2f,v:vec2f)->f32 { return u.x*v.y-u.y*v.x; }

fn hash(v:u32)->u32 { let s=v*747796405u+2891336453u; let w=((s>>((s>>28u)+4u))^s)*277803737u; return (w>>22u)^w; }
// One random number with a bell-curve spread of 1. Every step differs, because the node's own changing value is mixed in.
fn bell(i:u32,v:f32)->f32 { let a=hash(hash(i+p.seed)^bitcast<u32>(v)); let b=hash(a^0x9e3779b9u); return sqrt(-2.0*log((f32(a>>8u)+0.5)/16777216.0))*turn(vec2f(1.0,0.0),6.2831853*f32(b>>8u)/16777216.0).x; }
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
  var F:vec3f; let S=1.0+u.z;
  if (p.link==1u) {
    F=(1.0-2.0*phi[ix(i,6u)])*vec3f(-p.f2*S*S*u.xy, -0.5*p.g2*S*u.z*(2.0+u.z)-2.0*p.f2*S*dot(u.xy,u.xy));
  } else { F=vec3f(-p.f2*u.xy, -p.g2*u.z); }
  let v=fldv(i)+h*(sum/(p.dx*p.dx)+F);
  vel[ix(i,0u)]=v.x; vel[ix(i,1u)]=v.y; let whole=KICK>0.75; var w=v.z*select(p.dragh,p.drag,whole); if (p.jolt>0.0) { w+=select(p.jolth,p.jolt,whole)*bell(i,v.z); } vel[ix(i,2u)]=w; // cooling touches the Higgs-like field only, so charge is never lost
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
      let Fg=(ax(g+D,b)-ax(g,b))-(ax(g+B,d)-a); let Fb=(ax(back+D,b)-ax(back,b))-(a-ax(back,d));
      cc+=Fg*(1.0+2.0*phi[ix(i,6u)])-Fb*(1.0+2.0*phi[ix(at(back.x,back.y,back.z),6u)]); }
    let q=g+D; let j=at(q.x,q.y,q.z); let nb=turn(vec2f(phi[ix(j,0u)],phi[ix(j,1u)]),-p.e*p.dx*a);
    vel[ix(i,3u+d)]+=h*((2.0*p.e/p.dx)*crs(u,nb)-cc/(p.dx*p.dx));
  }
}
// Moves the fields on. With gravity, vel holds momentum, and a node's clock rate turns it into speed.
@compute @workgroup_size(8,8,4) fn drift(@builtin(global_invocation_id) g:vec3u) {
  let i=at(g.x,g.y,g.z); let k=select(3u,6u,p.e>0.0); var a=1.0; var b=1.0;
  if (p.G4>0.0) {
    var w=vel[ix(i,6u)]; var P=phi[ix(i,6u)]+0.5*p.dt*w; a=1.0/(1.0-4.0*P); b=1.0/(1.0-2.0*P); let v=fldv(i); let W=emv(i);
    w-=p.dt*p.G4*((4.0*dot(v.xy,v.xy)+2.0*v.z*v.z)*a*a+dot(W,W)*b*b); P+=0.5*p.dt*w; vel[ix(i,6u)]=w; phi[ix(i,6u)]=P;
  }
  for (var j=0u;j<k;j++) { phi[ix(i,j)]+=p.dt*vel[ix(i,j)]*select(b,a,j<3u); }
}
// Turns every motion round exactly, so the same laws play the film backwards. Charge keeps its sign: b and A turn
// over instead of the charge (the usual rule for time reversal in electromagnetism).
@compute @workgroup_size(8,8,4) fn flip(@builtin(global_invocation_id) g:vec3u) {
  let i=at(g.x,g.y,g.z); phi[ix(i,1u)]*=-1.0; vel[ix(i,0u)]*=-1.0; vel[ix(i,2u)]*=-1.0; vel[ix(i,6u)]*=-1.0;
  for (var j=3u;j<6u;j++) { phi[ix(i,j)]*=-1.0; }
}
fn pot(u:vec3f)->f32 { let r2=dot(u.xy,u.xy); if (p.link==1u) { let S=1.0+u.z; let t=u.z*(2.0+u.z); return p.f2*S*S*r2+0.125*p.g2*t*t; } return p.f2*r2+0.5*p.g2*u.z*u.z; }
fn dip(x:u32,y:u32,z:u32)->f32 { return phi[ix(at(x,y,z),6u)]; }
@compute @workgroup_size(8,8,4) fn kickg(@builtin(global_invocation_id) g:vec3u) {
  let m=p.n-1u; let i=at(g.x,g.y,g.z); let P=phi[ix(i,6u)]; let B=curl(g.x,g.y,g.z);
  let lap=(dip(g.x+1u,g.y,g.z)-P)+(dip(g.x+m,g.y,g.z)-P)+(dip(g.x,g.y+1u,g.z)-P)+(dip(g.x,g.y+m,g.z)-P)+(dip(g.x,g.y,g.z+1u)-P)+(dip(g.x,g.y,g.z+m)-P);
  vel[ix(i,6u)]+=p.dt*KICK*(lap/(p.dx*p.dx)+p.G4*(2.0*pot(fld(i))-dot(B,B)+p.sbar));
}
fn charge(u:vec3f,v:vec3f)->f32 { return 2.0*(u.x*v.y-u.y*v.x); }
fn curl(x:u32,y:u32,z:u32)->vec3f { let A=em(at(x,y,z)); let X=em(at(x+1u,y,z)); let Y=em(at(x,y+1u,z)); let Z=em(at(x,y,z+1u));
  return vec3f((Y.z-A.z)-(Z.y-A.y), (Z.x-A.x)-(X.z-A.z), (X.y-A.y)-(Y.x-A.x))/p.dx; }
@compute @workgroup_size(4,4,4) fn measure(@builtin(global_invocation_id) g:vec3u) {
  var t4=vec4f(0); var mo=vec3f(0); var th=vec3f(0); var low=1e9; var eg=0.0; let o=g*4u; let d3=p.dx*p.dx*p.dx; let m=p.n-1u;
  for (var k=0u;k<64u;k++) {
    let x=o.x+(k&3u); let y=o.y+((k>>2u)&3u); let z=o.z+(k>>4u);
    let i=at(x,y,z); let u=fld(i); let v=fldv(i); let A=em(i)*p.e*p.dx; let W=emv(i); let B=curl(x,y,z);
    let X=fld(at(x+1u,y,z)); let Y=fld(at(x,y+1u,z)); let Z=fld(at(x,y,z+1u));
    let gx=(vec3f(turn(X.xy,-A.x),X.z)-u)/p.dx; let gy=(vec3f(turn(Y.xy,-A.y),Y.z)-u)/p.dx; let gz=(vec3f(turn(Z.xy,-A.z),Z.z)-u)/p.dx;
    let two=vec3f(2.0,2.0,1.0); mo-=vec3f(dot(two*v,gx),dot(two*v,gy),dot(two*v,gz))+cross(W,B); th+=vec3f(v.z*v.z,1.0,0.0)*f32(dot(u.xy,u.xy)<0.08*p.qs);
    let w=vec3f(1.0,1.0,0.5); let q=charge(u,v); let P=phi[ix(i,6u)]; low=min(low,P);
    let ee=0.5*(dot(W,W)/(1.0-2.0*P)+(1.0+2.0*P)*dot(B,B));
    if (p.G4>0.0) { let c=1.0/sqrt(2.0*p.G4); let G=vec4f(dip(x+1u,y,z)-P,dip(x,y+1u,z)-P,dip(x,y,z+1u)-P,vel[ix(i,6u)]*p.dx)*(c/p.dx); eg+=dot(G,G)-p.sbar*P; }
    let div=(W.x-emv(at(x+m,y,z)).x+W.y-emv(at(x,y+m,z)).y+W.z-emv(at(x,y,z+m)).z)/p.dx; let ge=div-p.e*(q-p.qbar);
    t4+=vec4f(q, dot(w,v*v/(1.0-4.0*P)+gx*gx+gy*gy+gz*gz)+(1.0-2.0*P)*pot(u)+ee, ge*ge, ee);
  }
  let cn=p.n/4u; let o2=3u*(g.x+cn*(g.y+cn*g.z)); coarse[o2]=t4*d3; coarse[o2+1u]=vec4f(low,eg*d3,th.x,th.y); coarse[o2+2u]=vec4f(mo*d3,0.0);
}
@compute @workgroup_size(8,8,4) fn paint(@builtin(global_invocation_id) g:vec3u) {
  let i=at(g.x,g.y,g.z); let u=fld(i); let v=fldv(i); let q=charge(u,v); let W=emv(i); var f=0.0;
  if (p.e>0.0) { let B=curl(g.x,g.y,g.z); f=sqrt(dot(W,W)+dot(B,B)); }
  let r=clamp(abs(v.z)*1.5,0.0,1.0); let haze=max(clamp(-u.z,0.0,1.0)-0.05,0.0)*0.018+r*r*0.10;
  if (p.G4>0.0) { let m=p.n-1u; let k=0.5*f32(p.n);
    textureStore(bend,g,vec4f((dip(g.x+1u,g.y,g.z)-dip(g.x+m,g.y,g.z))*k,(dip(g.x,g.y+1u,g.z)-dip(g.x,g.y+m,g.z))*k,(dip(g.x,g.y,g.z+1u)-dip(g.x,g.y,g.z+m))*k,phi[ix(i,6u)])); }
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

async function create(device, n = 128, way = 0) {   // way: which of TURNS to use
  const cfg = { n, cool: 0.02, link: 1, qbar: 0, boost: 0, sbar: 0, T: 0, model: 'real', ...MODELS.real };
  const c = n ** 3, cn = n / 4, S = GPUBufferUsage;
  const buf = (size, usage) => device.createBuffer({ size, usage });
  const phi = buf(c * 28, S.STORAGE | S.COPY_DST), vel = buf(c * 28, S.STORAGE | S.COPY_DST);
  const coarse = buf(cn ** 3 * 48, S.STORAGE | S.COPY_SRC), back = buf(cn ** 3 * 48, S.COPY_DST | S.MAP_READ);
  const uni = buf(80, S.UNIFORM | S.COPY_DST);
  const tex = device.createTexture({ size: [n, n, n], dimension: '3d', format: 'rgba8unorm',
    usage: GPUTextureUsage.STORAGE_BINDING | GPUTextureUsage.TEXTURE_BINDING });
  const tex2 = device.createTexture({ size: [n, n, n], dimension: '3d', format: 'rgba16float', usage: GPUTextureUsage.STORAGE_BINDING | GPUTextureUsage.TEXTURE_BINDING });
  const module = device.createShaderModule({ code: shader(TURNS[way][1]('turn')) }), C = GPUShaderStage.COMPUTE;
  const errs = (await module.getCompilationInfo()).messages.filter(m => m.type === 'error'); if (errs.length) throw new Error('Physics shader line ' + errs.map(m => m.lineNum + ': ' + m.message).join(' | '));
  const bgl = device.createBindGroupLayout({ entries: [
    { binding: 0, visibility: C, buffer: { type: 'uniform' } },
    ...[1, 2, 3].map(b => ({ binding: b, visibility: C, buffer: { type: 'storage' } })),
    { binding: 4, visibility: C, storageTexture: { access: 'write-only', format: 'rgba8unorm', viewDimension: '3d' } }, { binding: 5, visibility: C, storageTexture: { access: 'write-only', format: 'rgba16float', viewDimension: '3d' } }] });
  const layout = device.createPipelineLayout({ bindGroupLayouts: [bgl] });
  const pipe = (entryPoint, constants) => device.createComputePipelineAsync({ layout, compute: { module, entryPoint, constants } });
  const [kick, half, drift, meas, paint, kickem, halfem, kickg, halfg, flip] = await Promise.all([pipe('kick', { KICK: 1 }), pipe('kick', { KICK: 0.5 }), pipe('drift'), pipe('measure'), pipe('paint'), pipe('kickem', { KICK: 1 }), pipe('kickem', { KICK: 0.5 }), pipe('kickg', { KICK: 1 }), pipe('kickg', { KICK: 0.5 }), pipe('flip')]);
  const bind = device.createBindGroup({ layout: bgl, entries: [
    ...[uni, phi, vel, coarse].map((buffer, binding) => ({ binding, resource: { buffer } })), { binding: 4, resource: tex.createView() }, { binding: 5, resource: tex2.createView() }] });
  const sim = { cfg, tex, tex2, time: 0, bytes: c * 56, busy: false };

  const run = (pass, pl, w) => { pass.setPipeline(pl); pass.dispatchWorkgroups(...w); };
  const W = [n / 8, n / 8, n / 4];
  function uniforms() {
    const d = new ArrayBuffer(80), u = new Uint32Array(d), f = new Float32Array(d);
    u[0] = n; u[1] = cfg.link; f.set([cfg.dx, cfg.dt, cfg.f2, cfg.g2, cfg.cool, cfg.link ? cfg.e : 0, cfg.qbar, cfg.qs, cfg.link ? 4 * Math.PI * K.G * cfg.boost : 0, cfg.sbar, cfg.link ? K.kB * cfg.T / K.vev : 0], 2); u[13] = Math.random() * 4294967296;
    // The heat bath's drag and kicks, for a whole step and a half step: worked out here in 64-bit, not on the graphics chip.
    const kT = cfg.link ? K.kB * cfg.T / K.vev : 0; [1, 0.5].forEach((part, i) => { const x = cfg.cool * cfg.dt * part; f[14 + i] = Math.exp(-x); f[16 + i] = Math.sqrt(-Math.expm1(-2 * x) * kT / cfg.dx ** 3); }); device.queue.writeBuffer(uni, 0, d);
  }
  // Leapfrog: updates in place, so there is never a second copy of the grid.
  sim.step = (k, show = true) => {
    uniforms(); const e = device.createCommandEncoder(), ps = e.beginComputePass(); ps.setBindGroup(0, bind);
    const push = full => { run(ps, full ? kick : half, W); if (cfg.link && cfg.e > 0) run(ps, full ? kickem : halfem, W); if (cfg.link && cfg.boost > 0) run(ps, full ? kickg : halfg, W); };
    if (k > 0) { push(false); for (let i = 0; i < k; i++) { run(ps, drift, W); push(i < k - 1); } }
    if (show) run(ps, paint, W);
    ps.end(); device.queue.submit([e.finish()]); sim.time += k * cfg.dt;
  };
  sim.reverse = () => { uniforms(); const e = device.createCommandEncoder(), ps = e.beginComputePass(); ps.setBindGroup(0, bind); run(ps, flip, W); ps.end(); device.queue.submit([e.finish()]); };
  sim.measure = async () => {
    sim.busy = true; uniforms(); const time = sim.time, e = device.createCommandEncoder(), ps = e.beginComputePass(); ps.setBindGroup(0, bind);
    run(ps, meas, [cn / 4, cn / 4, cn / 4]); ps.end(); e.copyBufferToBuffer(coarse, 0, back, 0, back.size); device.queue.submit([e.finish()]);
    await back.mapAsync(GPUMapMode.READ); const d = new Float32Array(back.getMappedRange().slice(0)); back.unmap(); sim.busy = false;
    let Q = 0, E = 0, G = 0, EM = 0, low = 1, hot = 0, nodes = 0; for (let i = 0; i < d.length; i += 12) { hot += d[i + 6]; nodes += d[i + 7]; low = Math.min(low, d[i + 4]); E += d[i + 5]; Q += d[i]; E += d[i + 1]; G += d[i + 2]; EM += d[i + 3]; }
    // Thermometer: each node's Higgs-like field, away from lumps, should jiggle with energy kT/2.
    return { time, Q, E, EM, dip: low, kelvin: nodes > c / 50 ? hot / nodes * cfg.dx ** 3 * K.vev / K.kB : NaN, gauss: Math.sqrt(G / (n * cfg.dx) ** 3), grid: d, cn };
  };

  sim.free = () => { for (const b of [phi, vel, coarse, back, uni, tex, tex2]) b.destroy(); };
  sim.use = m => Object.assign(cfg, MODELS[m], { model: m });
  // ---- starting states (these set fields only, never particles) ----
  let seed = 7; const rnd = () => { seed = (seed * 1664525 + 1013904223) >>> 0; return seed / 4294967296; };
  // Electric field of a charge spread: solve div grad F = e (q - mean) by Fourier, field = grad F.
  function coulomb(q, scale = cfg.e, vx = 0) {   // vx: speed along x, which squashes the field that way (relativity)
    const re = Float64Array.from(q), im = new Float64Array(c), bits = Math.log2(n), rev = new Uint32Array(n), co = new Float64Array(n / 2), si = new Float64Array(n / 2), xr = new Float64Array(n), xi = new Float64Array(n);
    for (let i = 0; i < n; i++) { let r = 0; for (let b = 0; b < bits; b++) r |= ((i >> b) & 1) << (bits - 1 - b); rev[i] = r; } for (let i = 0; i < n / 2; i++) { co[i] = Math.cos(2 * Math.PI * i / n); si[i] = Math.sin(2 * Math.PI * i / n); }
    const fft = sg => { for (const st of [1, n, n * n]) for (let o = 0; o < c; o++) { if (Math.floor(o / st) % n) { o += st - 1 - (o % st); continue; }
      for (let i = 0; i < n; i++) { xr[rev[i]] = re[o + i * st]; xi[rev[i]] = im[o + i * st]; }
      for (let h = 1; h < n; h *= 2) for (let k = 0, t = n / (2 * h); k < n; k += 2 * h) for (let j = 0; j < h; j++) { const a = k + j, b = a + h, wr = co[j * t], wi = sg * si[j * t], tr = xr[b] * wr - xi[b] * wi, ti = xr[b] * wi + xi[b] * wr; xr[b] = xr[a] - tr; xi[b] = xi[a] - ti; xr[a] += tr; xi[a] += ti; }
      for (let i = 0; i < n; i++) { re[o + i * st] = xr[i]; im[o + i * st] = xi[i]; } } };
    fft(-1); const l = Float64Array.from({ length: n }, (_, i) => (2 * Math.cos(2 * Math.PI * i / n) - 2) / cfg.dx ** 2);
    for (let z = 0, i = 0; z < n; z++) for (let y = 0; y < n; y++) for (let x = 0; x < n; x++, i++) { const f = i ? scale / ((1 - vx * vx) * l[x] + l[y] + l[z]) / c : 0; re[i] *= f; im[i] *= f; }
    fft(1); return re;
  }
  // The exact lump for a chosen charge (lump.js). Tries a fresh start, then creeps up from a
  // weaker charge strength, so a lump that can exist is not missed.
  let memo = {};
  sim.plan = (Q = cfg.Q) => { const e = cfg.link ? cfg.e : 0, key = [cfg.model, Q, e, cfg.dx].join(); if (memo.key === key) return memo.r; const h = 0.175 / Math.sqrt(cfg.f2), n = Math.max(120, Math.round(Math.cbrt(3 / 4 / Math.PI) * sim.cfg.n * cfg.dx / h)),   // a ball as roomy as the box
       go = (ee, from) => QLump.solve({ f2: cfg.f2, g2: cfg.g2, e: ee }, Q, from, { h, n, box: true, max: 4000, tau: 0.5 / cfg.f2 });
    let r = go(e), start = r; if (!r.holds && e > 0) { let p = go(0); start = p; for (let k = 1; k <= 8 && p.holds; k++) { start = p; p = go(e * k / 8, p); } if (p.holds) r = start = p; }
    r.start = start;   // if it cannot hold, begin from the last shape that could, and let the fields decide
    memo = { key, r }; return r; };
  const next = (i, ax) => { const st = [1, n, n * n][ax], k = Math.floor(i / st) % n; return k === n - 1 ? i - (n - 1) * st : i + st; };

  sim.reset = (kind, s = 7) => {
    const pair = typeof kind === 'object' ? { gap: 0, miss: 0, ch: 1, ...kind } : kind === 'stir' ? null : kind === 'empty' ? { none: true, gap: 0, miss: 0 } : kind === 'one' ? { single: true, gap: 0, miss: 0 } : { ch: kind === 'same' ? 1 : -1, speed: 0.3, gap: n * cfg.dx * 0.4, miss: 1 / Math.sqrt(cfg.g2) };
    seed = s; sim.time = 0; const a = new Float32Array(c * 7), v = new Float32Array(c * 7); cfg.qbar = cfg.sbar = 0; sim.force = sim.gforce = 0;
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
      const p1 = sim.plan().start, sp = pair.speed || 0, ga = 1 / Math.sqrt(1 - sp * sp), far = 0.95 * p1.n * p1.h, e0 = cfg.link ? cfg.e : 0;
      const look = (t, r) => { const y = Math.max(0, r / p1.h - 0.5), j = Math.min(p1.n - 2, y | 0); return t[j] + (y - j) * (t[j + 1] - t[j]); }, Pf = r => look(p1.u, r), Sf = r => look(p1.s, r);
      const L = n * cfg.dx, mid = L / 2; a.fill(1, 2 * c, 3 * c);
      const list = (pair.none ? [] : pair.single ? [[0, 1]] : [[-1, 1], [1, pair.ch]]).map(([sx, ch]) => ({ sx, ch, vx: pair.single ? sp : -sx * sp }));
      const each = (o, f) => { for (let z = 0, i = 0; z < n; z++) for (let y = 0; y < n; y++) for (let x = 0; x < n; x++, i++) {
        const X = x * cfg.dx - mid - o.sx * pair.gap / 2, Y = y * cfg.dx - mid - o.sx * pair.miss, Z = z * cfg.dx - mid, r = Math.hypot(ga * X, Y, Z); if (r <= far) f(i, X, Y, Z, r); } };
      // A moving charge brings a squashed electric field and a magnetic field with it. Both come from one
      // potential, solved for the whole box, so nothing is cut off part of the way out.
      const moving = e0 > 0 && sp > 0;
      if (moving) for (const o of list) { const q = new Float64Array(c); each(o, (i, X, Y, Z, r) => { q[i] = 2 * ga * o.ch * look(p1.w, r) * Pf(r) ** 2; }); const F = coulomb(q, cfg.e, o.vx);
        for (let i = 0; i < c; i++) { const j = next(i, 0); a[i + 3 * c] += o.vx * (F[i] + F[j]) / 2; for (let ax = 0; ax < 3; ax++) v[i + (3 + ax) * c] += (ax ? 1 : 1 - o.vx * o.vx) * (F[next(i, ax)] - F[i]) / cfg.dx; } }
      for (const o of list) { const { ch, vx, sx } = o, node = (t, s) => ((Math.round((mid + sx * s) / cfg.dx) % n) + n) % n, at0 = node(0, pair.gap / 2) + n * (node(0, pair.miss) + n * node(0, 0));
        const twist = (moving ? cfg.e * a[at0 + 3 * c] : 0) - ga * vx * ch * (moving ? p1.w[0] : p1.om);   // how fast the phase turns along x
        each(o, (i, X, Y, Z, r) => { const e = 0.01, r1 = Math.hypot(ga * X + e, Y, Z), p0 = Pf(r), dp = (Pf(r1) - p0) / e, S = Sf(r), dS = (Sf(r1) - S) / e, w = ch * look(p1.w, r), th = twist * X, co = Math.cos(th), si = Math.sin(th), vr = -ga * vx * dp, vi = w * ga * p0;
          a[i] += p0 * co; a[i + c] += p0 * si; a[i + 2 * c] += S - 1; v[i] += vr * co - vi * si; v[i + c] += vr * si + vi * co; v[i + 2 * c] += -ga * vx * dS; }); }
      const q = new Float64Array(c); let sum = 0; for (let i = 0; i < c; i++) sum += q[i] = 2 * (a[i] * v[i + c] - a[i + c] * v[i]); cfg.qbar = sum / c;
      if (cfg.link && cfg.e > 0) { if (!moving) { const F = coulomb(q); for (let i = 0; i < c; i++) for (let ax = 0; ax < 3; ax++) v[i + (3 + ax) * c] = (F[next(i, ax)] - F[i]) / cfg.dx; }
        if (pair.predict) { const F1 = coulomb(q.map((v, i) => i % n < n / 2 ? v : 0)); for (let i = 0; i < c; i++) if (i % n > n / 2) sim.force += cfg.e * q[i] * (F1[i + 1 - (i % n === n - 1 ? n : 0)] - F1[i - 1]) / (2 * cfg.dx) * cfg.dx ** 3; } }
    }
    if (cfg.link && cfg.boost > 0) {   // the dip that belongs to what is in the box at the start
      const src = new Float64Array(c); let sum = 0; for (let i = 0; i < c; i++) { const r2 = a[i] ** 2 + a[i + c] ** 2, h = a[i + 2 * c], V = cfg.f2 * h * h * r2 + cfg.g2 / 8 * (h * h - 1) ** 2;
        sum += src[i] = 4 * (v[i] ** 2 + v[i + c] ** 2) + 2 * v[i + 2 * c] ** 2 - 2 * V + v[i + 3 * c] ** 2 + v[i + 4 * c] ** 2 + v[i + 5 * c] ** 2; }
      cfg.sbar = sum / c; a.set(coulomb(src, 4 * Math.PI * K.G * cfg.boost), 6 * c);
      if (pair && pair.predict) { const P1 = coulomb(src.map((v, i) => i % n < n / 2 ? v : 0), 4 * Math.PI * K.G * cfg.boost); sim.gforce = 0; for (let i = 0; i < c; i++) if (i % n > n / 2) sim.gforce -= src[i] * (P1[i + 1 - (i % n === n - 1 ? n : 0)] - P1[i - 1]) / (2 * cfg.dx) * cfg.dx ** 3; } }
    // Copy in the layout that ix() in the shader expects.
    for (const [buffer, src] of [[phi, a], [vel, v]]) { const o = new Float32Array(c * 7); for (let j = 0; j < 7; j++) for (let i = 0, k = j * c; i < c; i++, k++) o[k] = src[i + j * c] - (j === 2 && buffer === phi ? 1 : 0); device.queue.writeBuffer(buffer, 0, o); } sim.step(0);
  };
  return sim;
}

// Find lumps AFTER the event: join neighbouring blocks where charge is concentrated.
function findLumps(m, cfg, prev = []) {
  const { grid, cn } = m, cell = 4 * cfg.dx, thr = cfg.qs / 12 * cell ** 3, seen = new Uint8Array(cn ** 3), L = cn * cell, out = [];
  for (let i = 0; i < cn ** 3; i++) {
    const sg = Math.sign(grid[12 * i]); if (seen[i] || !(Math.abs(grid[12 * i]) >= thr)) continue;
    const st = [[i % cn, Math.floor(i / cn) % cn, Math.floor(i / cn / cn)]]; seen[i] = 1; let q = 0, e = 0, p = [0, 0, 0], cx = 0, cy = 0, cz = 0, cells = 0, w0 = 0; const own = [];
    while (st.length) { const [x, y, z] = st.pop(), w = v => ((v % cn) + cn) % cn, j = w(x) + cn * (w(y) + cn * w(z)), qq = grid[12 * j];
      q += qq; e += grid[12 * j + 1]; for (let k = 0; k < 3; k++) p[k] += grid[12 * j + 8 + k]; cells++; own.push([w(x), w(y), w(z)]); const aq = Math.abs(qq); w0 += aq; cx += aq * x; cy += aq * y; cz += aq * z;
      for (const [dx, dy, dz] of [[1,0,0],[-1,0,0],[0,1,0],[0,-1,0],[0,0,1],[0,0,-1]]) { const k = w(x + dx) + cn * (w(y + dy) + cn * w(z + dz)); if (!seen[k] && grid[12 * k] * sg >= thr) { seen[k] = 1; st.push([x + dx, y + dy, z + dz]); } } }
    // A lump fades out gradually, so its faint edge counts too: every unclaimed block touching it.
    for (const [x, y, z] of own) for (let dz = -1; dz < 2; dz++) for (let dy = -1; dy < 2; dy++) for (let dx = -1; dx < 2; dx++) { const w = v => (v + cn) % cn, j = w(x + dx) + cn * (w(y + dy) + cn * w(z + dz)); if (seen[j] || Math.abs(grid[12 * j]) >= thr) continue; seen[j] = 1; q += grid[12 * j]; e += grid[12 * j + 1]; for (let k = 0; k < 3; k++) p[k] += grid[12 * j + 8 + k]; }
    const f = v => (((v / w0 + 0.5) * cell) % L + L) % L; const P = Math.hypot(...p), rest = Math.sqrt(Math.max(0, e * e - P * P));
    // Einstein's relation, read off the fields: energy^2 = rest mass^2 + momentum^2, speed = momentum / energy.
    // 'motion' is written this way round because energy - rest mass would be lost to rounding for a slow lump.
    out.push({ q, e, p, speed: P / e, rest, motion: P * P / (e + rest), cells, pos: [f(cx), f(cy), f(cz)] });
  }
  out.sort((a, b) => Math.abs(b.q) - Math.abs(a.q));
  const used = new Set(), gap = (a, b) => Math.hypot(...a.map((v, i) => { const d = Math.abs(v - b[i]); return Math.min(d, L - d); }));
  for (const l of out) { let best = null, bd = 10 * cfg.dx; for (const o of prev) { if (used.has(o.id) || Math.sign(o.q) !== Math.sign(l.q)) continue; const d = gap(o.pos, l.pos); if (d < bd) { bd = d; best = o; } }
    if (best) { l.id = best.id; l.born = best.born; used.add(best.id); } }
  let next = Math.max(findLumps.top || 0, 0); for (const l of out) if (!l.id) { l.id = ++next; l.born = m.time; } findLumps.top = next;
  return out;
}
// What the everyday laws say about the lumps that have emerged. This only watches: nothing
// here is fed back into the fields. The laws treat lumps as points, so they can be trusted
// only between two bounds: further apart than touching, nearer than half the box.
function pairForces(lumps, cfg, L) {
  const G = cfg.link ? window.QValues.G * cfg.boost : 0, e = cfg.link ? cfg.e : 0, size = l => Math.cbrt(3 * l.cells * (4 * cfg.dx) ** 3 / (4 * Math.PI)), top = lumps.slice(0, 12), out = [];
  for (let i = 0; i < top.length; i++) for (let j = i + 1; j < top.length; j++) { const A = top[i], B = top[j], d = Math.hypot(...A.pos.map((v, k) => { const x = Math.abs(v - B.pos[k]); return Math.min(x, L - x); })), near = size(A) + size(B);
    out.push({ a: A.id, b: B.id, d, near, far: L / 2, electric: e * e * A.q * B.q / (4 * Math.PI * d * d), gravity: -G * A.e * B.e / (d * d), ok: d < near ? 'touching' : G * Math.max(A.e / size(A), B.e / size(B)) > 0.03 ? 'dip too deep' : d > L / 2 ? 'too far' : 'yes' }); }
  return out.sort((x, y) => x.d - y.d);
}
// Temperature of the lumps themselves, as if they were the molecules of a gas: average energy of motion = 3/2 kT.
// Any drift they all share is not heat, so it is taken off first. Slow lumps only; above about a tenth of light speed it is a rough guide.
function lumpKelvin(lumps) { const N = lumps.length; if (N < 2) return NaN; const M = lumps.reduce((s, l) => s + l.e, 0), V = [0, 1, 2].map(k => lumps.reduce((s, l) => s + l.p[k], 0) / M);
  return lumps.reduce((s, l) => s + [0, 1, 2].reduce((t, k) => t + (l.p[k] / l.e - V[k]) ** 2, 0) * l.e / 2, 0) / (1.5 * (N - 1)) * K.vev / K.kB; }
window.QF = { TURNS, lumpKelvin, pairForces, MODELS, create, findLumps };
})();
