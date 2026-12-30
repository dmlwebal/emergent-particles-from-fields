// All 17 known fields at once, on a 3D grid. The Standard Model's forces are the real ones: SU(3) (strong), SU(2) and U(1)
// (weak and electromagnetic together), put on the links between nodes as lattice gauge theory does (Wilson 1974, Kogut and
// Susskind 1975), and one Higgs doublet that gives everything its mass. Nothing here knows what a "particle" is.
//
// WHAT IS SIMPLIFIED: the 12 matter fields are waves without spin ("scalar" stand-ins), so there is no Pauli exclusion;
// everything is a classical wave, not a full quantum field, so quarks do not lock up into protons; the generations do not mix;
// gravity is left out, because at its real strength it would change nothing at all here.
//
// Units: length and time in 1/246.22 GeV (the Higgs field's resting value is 1), one node apart = 1.
// At every node: 52 numbers for the matter and Higgs fields and 52 for how fast they change;
//                51 for the force fields on the three links leaving it and 36 for how fast those change.
//   phi:  quark pair f (up/charm/top with down/strange/bottom): 12 f + 6 (0 upper, 1 lower) + 2 colour + (0 real, 1 imaginary)
//         lepton pair f (neutrino with electron/muon/tau): 36 + 4 f + 2 (0 upper, 1 lower) + ...    Higgs pair: 48...51
//   link: strong, direction i: 12 i (first two columns of a 3 x 3 matrix; the third follows from them)
//         weak: 36 + 4 i (a rotation as four numbers, the plain one last)     hypercharge: 48 + i     51 is spare
//   E:    strong 8 i ... , weak 24 + 4 i ... , hypercharge 27 + 4 i
// Total energy, which the update rule keeps steady:
//   |phi'|^2 + |D phi|^2 + 2 mu^2 |H~* x|^2 + 2 md^2 |H* x|^2 + lambda (|H|^2 - 1/2)^2
//   + E^2/2 + (2/gs^2)(3 - Re tr P3) + (2/g^2)(2 - Re tr P2) + (curl B)^2/2          P = once round a square of links
(function () {
'use strict';
const PHI = 52, LINK = 52, MOM = 36, OUT = 56, V = QValues.vev;
// name, group, isospin (0 upper, 1 lower), pair number; masses come from values.js
const LIST = [
  ['up quark', 'quark', 0, 0, '+2/3'], ['down quark', 'quark', 1, 0, '\u22121/3'], ['charm quark', 'quark', 0, 1, '+2/3'], ['strange quark', 'quark', 1, 1, '\u22121/3'], ['top quark', 'quark', 0, 2, '+2/3'], ['bottom quark', 'quark', 1, 2, '\u22121/3'],
  ['electron neutrino', 'lepton', 0, 0, '0'], ['electron', 'lepton', 1, 0, '\u22121'], ['muon neutrino', 'lepton', 0, 1, '0'], ['muon', 'lepton', 1, 1, '\u22121'], ['tau neutrino', 'lepton', 0, 2, '0'], ['tau', 'lepton', 1, 2, '\u22121'],
  ['photon', 'force', 0, 0, '0'], ['W boson', 'force', 0, 0, '\u00b11'], ['Z boson', 'force', 0, 0, '0'], ['gluon', 'force', 0, 0, '0'], ['Higgs boson', 'higgs', 0, 0, '0'],
];
// In the chip's memory each field's numbers sit together, four at a time: number k of node x is at x + k (n x n x n).
const shader = (TURN, n, S = n ** 3) => `
struct U { n:i32, dt:f32, g1:f32, g2:f32, g3:f32, lam:f32, sw:f32, cw:f32, mu:vec4f, md:vec4f, nu:vec4f, me:vec4f, base:vec4f, gain:vec4f, pick:array<vec4f,17> };
@group(0) @binding(0) var<uniform> u:U;
@group(0) @binding(1) var<storage,read_write> phi:array<vec4f>;
@group(0) @binding(2) var<storage,read_write> mom:array<vec4f>;
@group(0) @binding(3) var<storage,read_write> lnk:array<vec4f>;
@group(0) @binding(4) var<storage,read_write> ele:array<vec4f>;
@group(0) @binding(5) var<storage,read_write> sums:array<f32>;
@group(0) @binding(6) var pic:texture_storage_3d<rgba8unorm,write>;
${TURN}
// complex numbers, colour triples and 3 x 3 matrices
struct C3 { r:vec3f, i:vec3f };
struct M3 { r:mat3x3f, i:mat3x3f };
struct Pair3 { a:C3, b:C3 };           // upper and lower member of a quark pair
struct Pair1 { a:vec2f, b:vec2f };     // the same for a lepton or Higgs pair
fn cm(a:vec2f,b:vec2f)->vec2f { return vec2f(a.x*b.x-a.y*b.y,a.x*b.y+a.y*b.x); }
fn cj(a:vec2f)->vec2f { return vec2f(a.x,-a.y); }
fn cs(s:vec2f,v:C3)->C3 { return C3(s.x*v.r-s.y*v.i,s.x*v.i+s.y*v.r); }
fn add3(a:C3,b:C3)->C3 { return C3(a.r+b.r,a.i+b.i); }
fn sub3(a:C3,b:C3)->C3 { return C3(a.r-b.r,a.i-b.i); }
fn dot3(a:C3,b:C3)->vec2f { return vec2f(dot(a.r,b.r)+dot(a.i,b.i),dot(a.r,b.i)-dot(a.i,b.r)); } // a* . b
fn sq3(a:C3)->f32 { return dot(a.r,a.r)+dot(a.i,a.i); }
fn mm(a:M3,b:M3)->M3 { return M3(a.r*b.r-a.i*b.i,a.r*b.i+a.i*b.r); }
fn mv(a:M3,v:C3)->C3 { return C3(a.r*v.r-a.i*v.i,a.r*v.i+a.i*v.r); }
fn dag(a:M3)->M3 { return M3(transpose(a.r),-1.0*transpose(a.i)); }
fn addm(a:M3,b:M3)->M3 { return M3(a.r+b.r,a.i+b.i); }
fn outer(w:C3,x:C3,s:f32)->M3 { // s w x*
  return M3(mat3x3f(s*(w.r*x.r.x+w.i*x.i.x),s*(w.r*x.r.y+w.i*x.i.y),s*(w.r*x.r.z+w.i*x.i.z)),
            mat3x3f(s*(w.i*x.r.x-w.r*x.i.x),s*(w.i*x.r.y-w.r*x.i.y),s*(w.i*x.r.z-w.r*x.i.z))); }
fn third(a:C3,b:C3)->C3 { return C3(cross(a.r,b.r)-cross(a.i,b.i),-cross(a.r,b.i)-cross(a.i,b.r)); }
fn qm(a:vec4f,b:vec4f)->vec4f { return vec4f(a.w*b.xyz+b.w*a.xyz-cross(a.xyz,b.xyz),a.w*b.w-dot(a.xyz,b.xyz)); }
fn qd(a:vec4f)->vec4f { return vec4f(-a.xyz,a.w); }
fn node(p:vec3i)->i32 { let a=select(p,p+vec3i(${n}),p<vec3i(0)); let q=select(a,a-vec3i(${n}),a>=vec3i(${n})); return q.x+${n}*(q.y+${n}*q.z); }
fn e(i:i32)->vec3i { return vec3i(i32(i==0),i32(i==1),i32(i==2)); }
// Numbers are read four at a time, which is much faster
fn pack(a:vec4f,b:vec4f,c:vec4f)->Pair3 { return Pair3(C3(vec3f(a.x,a.z,b.x),vec3f(a.y,a.w,b.y)),C3(vec3f(b.z,c.x,c.z),vec3f(b.w,c.y,c.w))); }
fn quark(x:i32,f:i32)->Pair3 { let b=x+${3*S}*f; return pack(phi[b],phi[b+${S}],phi[b+${2*S}]); }
fn pair(x:i32,f:i32)->Pair1 { let v=phi[x+${S}*(9+f)]; return Pair1(v.xy,v.zw); } // f = 3 is the Higgs
fn quarkV(x:i32,f:i32)->Pair3 { let b=x+${3*S}*f; return pack(mom[b],mom[b+${S}],mom[b+${2*S}]); }
fn pairV(x:i32,f:i32)->Pair1 { let v=mom[x+${S}*(9+f)]; return Pair1(v.xy,v.zw); }
fn strong(x:i32,i:i32)->M3 { let b=x+${3*S}*i; let c=pack(lnk[b],lnk[b+${S}],lnk[b+${2*S}]); let t=third(c.a,c.b); return M3(mat3x3f(c.a.r,c.b.r,t.r),mat3x3f(c.a.i,c.b.i,t.i)); }
fn weak(x:i32,i:i32)->vec4f { return lnk[x+${S}*(9+i)]; }
fn hyp(x:i32,i:i32)->f32 { return lnk[x+${12*S}][i]; }
// Four complex numbers that turn a pair by the weak link and the hypercharge phase together
struct T2 { a:vec2f, b:vec2f, c:vec2f, d:vec2f };
fn t2(q:vec4f,angle:f32)->T2 { return T2(turn(vec2f(q.w,q.z),angle),turn(vec2f(q.y,q.x),angle),turn(vec2f(-q.y,q.x),angle),turn(vec2f(q.w,-q.z),angle)); }
fn go3(t:T2,m:M3,x:Pair3)->Pair3 { let a=mv(m,x.a); let b=mv(m,x.b); return Pair3(add3(cs(t.a,a),cs(t.b,b)),add3(cs(t.c,a),cs(t.d,b))); }
fn go1(t:T2,x:Pair1)->Pair1 { return Pair1(cm(t.a,x.a)+cm(t.b,x.b),cm(t.c,x.a)+cm(t.d,x.b)); }
// Im x*(sigma/2)w times 2, for the three weak directions, and Im x*w
fn cur(uu:vec2f,ud:vec2f,du:vec2f,dd:vec2f)->vec4f { return vec4f(ud.y+du.y,du.x-ud.x,uu.y-dd.y,uu.y+dd.y); }
fn cur3(x:Pair3,w:Pair3)->vec4f { return cur(dot3(x.a,w.a),dot3(x.a,w.b),dot3(x.b,w.a),dot3(x.b,w.b)); }
fn cur1(x:Pair1,w:Pair1)->vec4f { return cur(cm(cj(x.a),w.a),cm(cj(x.a),w.b),cm(cj(x.b),w.a),cm(cj(x.b),w.b)); }

// KICK: every force on every field at one node, from its neighbours. Done as ten small jobs (F says which), because one big one is slow.
override F:i32=0;
@compute @workgroup_size(4,4,4) fn kickQuark(@builtin(global_invocation_id) id:vec3u) { // F: which pair of quarks
  let p=vec3i(id); let x=node(p); let c=quark(x,F); let H=pair(x,3); let hp=H.a; let h0=H.b;
  let mu=2.0*u.mu[F]; let md=2.0*u.md[F]; // mass, through the Higgs field, and the push back on the Higgs field
  let a=sub3(cs(h0,c.a),cs(hp,c.b)); let b=add3(cs(cj(hp),c.a),cs(cj(h0),c.b)); let a1=cs(mu*cj(h0),a); let b1=cs(md*hp,b); let a2=cs(-mu*cj(hp),a); let b2=cs(md*h0,b);
  var A=C3(-a1.r-b1.r-6.0*c.a.r,-a1.i-b1.i-6.0*c.a.i); var B=C3(-a2.r-b2.r-6.0*c.b.r,-a2.i-b2.i-6.0*c.b.i);
  mom[x+${12*S}]+=u.dt*vec4f(mu*dot3(c.b,a)-md*dot3(b,c.a),-mu*dot3(c.a,a)-md*dot3(b,c.b));
  for (var i=0;i<3;i++) {
    let xp=node(p+e(i)); let xm=node(p-e(i)); let w=go3(t2(weak(x,i),u.g1*hyp(x,i)/6.0),strong(x,i),quark(xp,F)); let v=go3(t2(qd(weak(xm,i)),-u.g1*hyp(xm,i)/6.0),dag(strong(xm,i)),quark(xm,F));
    A.r+=w.a.r+v.a.r; A.i+=w.a.i+v.a.i; B.r+=w.b.r+v.b.r; B.i+=w.b.i+v.b.i;
    pushStrong(x,i,addm(outer(w.a,c.a,2.0*u.g3),outer(w.b,c.b,2.0*u.g3))); let k=cur3(c,w); ele[x+${S}*(6+i)]-=u.dt*vec4f(u.g2*k.xyz,u.g1*k.w/3.0);
  }
  let q=x+${3*S}*F; mom[q]+=u.dt*vec4f(A.r.x,A.i.x,A.r.y,A.i.y); mom[q+${S}]+=u.dt*vec4f(A.r.z,A.i.z,B.r.x,B.i.x); mom[q+${2*S}]+=u.dt*vec4f(B.r.y,B.i.y,B.r.z,B.i.z);
}
@compute @workgroup_size(4,4,4) fn kickPair(@builtin(global_invocation_id) id:vec3u) { // F: which pair of leptons, or 3 for the Higgs
  let p=vec3i(id); let x=node(p); let c=pair(x,F); let H=pair(x,3); let hp=H.a; let h0=H.b; var A=-6.0*c.a; var B=-6.0*c.b; let y=select(-0.5,0.5,F==3);
  if (F==3) { let s=-2.0*u.lam*(dot(hp,hp)+dot(h0,h0)-0.5); A+=s*hp; B+=s*h0; }
  else { let nu=2.0*u.nu[F]; let me=2.0*u.me[F]; let a=cm(h0,c.a)-cm(hp,c.b); let d=cm(cj(hp),c.a)+cm(cj(h0),c.b);
    A-=nu*cm(cj(h0),a)+me*cm(hp,d); B+=nu*cm(cj(hp),a)-me*cm(h0,d); mom[x+${12*S}]+=u.dt*vec4f(nu*cm(cj(c.b),a)-me*cm(cj(d),c.a),-nu*cm(cj(c.a),a)-me*cm(cj(d),c.b)); }
  for (var i=0;i<3;i++) {
    let xp=node(p+e(i)); let xm=node(p-e(i)); let w=go1(t2(weak(x,i),y*u.g1*hyp(x,i)),pair(xp,F)); let v=go1(t2(qd(weak(xm,i)),-y*u.g1*hyp(xm,i)),pair(xm,F));
    A+=w.a+v.a; B+=w.b+v.b; let k=cur1(c,w); ele[x+${S}*(6+i)]-=u.dt*vec4f(u.g2*k.xyz,2.0*y*u.g1*k.w);
  }
  mom[x+${S}*(9+F)]+=u.dt*vec4f(A,B);
}
fn pushStrong(x:i32,i:i32,M:M3) { let b=x+${2*S}*i; let h=0.5*u.dt; let d=vec3f(M.i[0][0],M.i[1][1],M.i[2][2]);
  ele[b]-=h*vec4f(M.i[1][0]+M.i[0][1],M.r[1][0]-M.r[0][1],d.x-d.y,M.i[2][0]+M.i[0][2]);
  ele[b+${S}]-=h*vec4f(M.r[2][0]-M.r[0][2],M.i[2][1]+M.i[1][2],M.r[2][1]-M.r[1][2],(d.x+d.y-2.0*d.z)*0.57735027); }
@compute @workgroup_size(4,4,4) fn kickForce(@builtin(global_invocation_id) id:vec3u) { // F: which direction the link points. The force fields act on themselves through the squares of links that share this one.
  let p=vec3i(id); let x=node(p); let i=F; let xp=node(p+e(i)); let U2=weak(x,i); let U1=hyp(x,i); var S3=M3(mat3x3f(),mat3x3f()); var S2=vec4f(0); var c1=0.0;
  for (var o=1;o<3;o++) { let j=(i+o)%3; let xj=node(p+e(j)); let xb=node(p-e(j)); let xd=node(p+e(i)-e(j));
    S3=addm(S3,mm(strong(xp,j),dag(mm(strong(x,j),strong(xj,i))))); S3=addm(S3,mm(dag(mm(strong(xb,i),strong(xd,j))),strong(xb,j)));
    S2+=qm(weak(xp,j),qd(qm(weak(x,j),weak(xj,i))))+qm(qd(qm(weak(xb,i),weak(xd,j))),weak(xb,j));
    c1+=(U1+hyp(xp,j)-hyp(xj,i)-hyp(x,j))-(hyp(xb,i)+hyp(xd,j)-U1-hyp(xb,j)); }
  let G=mm(strong(x,i),S3); let k=2.0/u.g3; pushStrong(x,i,M3(k*G.r,k*G.i)); ele[x+${S}*(6+i)]-=u.dt*vec4f((2.0/u.g2)*qm(U2,S2).xyz,c1);
}

fn colour(b:i32)->M3 { // the eight strong numbers as a matrix
  let v=ele[b]; let w=ele[b+${S}]; let a=v.z; let c=w.w*0.57735027; let r1=0.5*v.x; let r4=0.5*v.w; let r6=0.5*w.y; let i2=0.5*v.y; let i5=0.5*w.x; let i7=0.5*w.z;
  return M3(mat3x3f(vec3f(0.5*(a+c),r1,r4),vec3f(r1,0.5*(c-a),r6),vec3f(r4,r6,-c)),mat3x3f(vec3f(0,i2,i5),vec3f(-i2,0,i7),vec3f(-i5,-i7,0))); }
// DRIFT: every field moves on by its own rate of change. Links turn, so they stay exact rotations.
@compute @workgroup_size(4,4,4) fn drift(@builtin(global_invocation_id) id:vec3u) {
  let x=node(vec3i(id)); for (var k=0;k<${PHI/4};k++) { let b=x+${S}*k; phi[b]+=u.dt*mom[b]; } var B=lnk[x+${12*S}];
  for (var i=0;i<3;i++) {
    let H=colour(x+${2*S}*i); let s=u.g3*u.dt; let X=M3(-s*H.i,s*H.r); let one=mat3x3f(1,0,0,0,1,0,0,0,1);
    var Y=M3(one+X.r*0.2,X.i*0.2); for (var k=4;k>0;k--) { let Z=mm(X,Y); let w=1.0/f32(k); Y=M3(one+w*Z.r,w*Z.i); }
    let W=mm(Y,strong(x,i)); var a=C3(W.r[0],W.i[0]); var c=C3(W.r[1],W.i[1]); let na=inverseSqrt(sq3(a)); a=C3(a.r*na,a.i*na);
    c=sub3(c,cs(dot3(a,c),a)); let nc=inverseSqrt(sq3(c)); c=C3(c.r*nc,c.i*nc);
    let o=x+${3*S}*i; lnk[o]=vec4f(a.r.x,a.i.x,a.r.y,a.i.y); lnk[o+${S}]=vec4f(a.r.z,a.i.z,c.r.x,c.i.x); lnk[o+${2*S}]=vec4f(c.r.y,c.i.y,c.r.z,c.i.z);
    let ev=ele[x+${S}*(6+i)]; let v=0.5*u.g2*u.dt*ev.xyz; let t=length(v); let r=turn(vec2f(1,0),t);
    lnk[x+${S}*(9+i)]=normalize(qm(vec4f(v*select(1.0,r.y/max(t,1e-12),t>1e-5),r.x),weak(x,i))); B[i]+=u.dt*ev.w;
  }
  lnk[x+${12*S}]=B;
}

// LOOK: how much energy each of the 17 fields holds at each node. Which part of a pair is "upper" or "lower", and which part
// of the weak and hypercharge fields is photon, W or Z, is read off the Higgs field's direction there: that is what sets them apart.
var<workgroup> own:array<array<f32,47>,64>;
@compute @workgroup_size(4,4,4) fn look(@builtin(global_invocation_id) id:vec3u,@builtin(local_invocation_index) li:u32,@builtin(workgroup_id) wg:vec3u) {
  let p=vec3i(id); let x=node(p); var E:array<f32,17>; let H=pair(x,3); let size=dot(H.a,H.a)+dot(H.b,H.b); let one=inverseSqrt(max(size,1e-30));
  var hp=H.a*one; var h0=H.b*one; if (size<1e-20) { hp=vec2f(0); h0=vec2f(1,0); }
  let hc=cm(cj(hp),h0); let n=vec3f(-2.0*hc.x,-2.0*hc.y,dot(h0,h0)-dot(hp,hp)); var charge=0.0; var hy=0.0;
  for (var f=0;f<3;f++) {
    let q=quark(x,f); let v=quarkV(x,f); let a=sub3(cs(h0,v.a),cs(hp,v.b)); let b=add3(cs(cj(hp),v.a),cs(cj(h0),v.b)); let c=sub3(cs(h0,q.a),cs(hp,q.b)); let d=add3(cs(cj(hp),q.a),cs(cj(h0),q.b));
    E[2*f]+=sq3(a)+2.0*u.mu[f]*size*sq3(c); E[2*f+1]+=sq3(b)+2.0*u.md[f]*size*sq3(d); let ca=dot3(a,c).y; let cb=dot3(b,d).y; charge+=2.0*(2.0*ca-cb)/3.0; hy+=(ca+cb)/3.0;
    let l=pair(x,f); let w=pairV(x,f); let r=cm(h0,w.a)-cm(hp,w.b); let s=cm(cj(hp),w.a)+cm(cj(h0),w.b); let k=cm(h0,l.a)-cm(hp,l.b); let m=cm(cj(hp),l.a)+cm(cj(h0),l.b);
    E[6+2*f]+=dot(r,r)+2.0*u.nu[f]*size*dot(k,k); E[7+2*f]+=dot(s,s)+2.0*u.me[f]*size*dot(m,m); let lo=cm(cj(s),m).y; charge-=2.0*lo; hy-=lo+cm(cj(r),k).y; }
  { let w=pairV(x,3); hy+=cm(cj(w.a),H.a).y+cm(cj(w.b),H.b).y; let r=cm(h0,w.a)-cm(hp,w.b); let s=cm(cj(hp),w.a)+cm(cj(h0),w.b); E[13]+=dot(r,r); E[14]+=s.y*s.y; let t=size-0.5; E[16]+=s.x*s.x+u.lam*t*t; }
  for (var i=0;i<3;i++) {
    let xp=node(p+e(i)); let U3=strong(x,i); let U2=weak(x,i); let U1=hyp(x,i); let th=u.g1*U1; let tq=t2(U2,th/6.0); let tl=t2(U2,-0.5*th); let ht=t2(U2,0.5*th);
    for (var f=0;f<3;f++) {
      let g=go3(tq,U3,quark(xp,f)); let q=quark(x,f); let da=sub3(g.a,q.a); let db=sub3(g.b,q.b); E[2*f]+=sq3(sub3(cs(h0,da),cs(hp,db))); E[2*f+1]+=sq3(add3(cs(cj(hp),da),cs(cj(h0),db)));
      let k=go1(tl,pair(xp,f)); let l=pair(x,f); let r=cm(h0,k.a-l.a)-cm(hp,k.b-l.b); let s=cm(cj(hp),k.a-l.a)+cm(cj(h0),k.b-l.b); E[6+2*f]+=dot(r,r); E[7+2*f]+=dot(s,s); }
    { let k=go1(ht,pair(xp,3)); let r=cm(h0,k.a-H.a)-cm(hp,k.b-H.b); let s=cm(cj(hp),k.a-H.a)+cm(cj(h0),k.b-H.b); E[13]+=dot(r,r); E[14]+=s.y*s.y; E[16]+=s.x*s.x; }
    let g=ele[x+${2*S}*i]; let gg=ele[x+${2*S}*i+${S}]; E[15]+=0.5*(dot(g,g)+dot(gg,gg)); let ev=ele[x+${S}*(6+i)];
    let j=(i+1)%3; let xj=node(p+e(j)); let P=mm(mm(U3,strong(xp,j)),dag(mm(strong(x,j),strong(xj,i)))); let one3=mat3x3f(1,0,0,0,1,0,0,0,1); let R=P.r-one3;
    E[15]+=(dot(R[0],R[0])+dot(R[1],R[1])+dot(R[2],R[2])+dot(P.i[0],P.i[0])+dot(P.i[1],P.i[1])+dot(P.i[2],P.i[2]))/(u.g3*u.g3);
    let Q=qm(qm(U2,weak(xp,j)),qd(qm(weak(x,j),weak(xj,i)))); let mag=Q.xyz*(2.0/u.g2)*sqrt(2.0/max(1.0+Q.w,1e-4)); let el=ev.xyz;
    let b1=U1+hyp(xp,j)-hyp(xj,i)-hyp(x,j); let e1=ev.w; let me=dot(n,el); let mb=dot(n,mag);
    let ge=u.sw*me+u.cw*e1; let gb=u.sw*mb+u.cw*b1; let ze=u.cw*me-u.sw*e1; let zb=u.cw*mb-u.sw*b1;
    E[12]+=0.5*(ge*ge+gb*gb); E[14]+=0.5*(ze*ze+zb*zb); E[13]+=0.5*(max(dot(el,el)-me*me,0.0)+max(dot(mag,mag)-mb*mb,0.0));
  }
  var c=vec4f(0); for (var k=0;k<17;k++) { c+=u.pick[k]*E[k]; own[li][k]=E[k]; own[li][k+17]=E[k]; }
  own[li][34]=charge; own[li][35]=abs(charge); own[li][36]=size; own[li][37]=hy; own[li][38]=abs(hy);
  for (var k=0;k<4;k++) { own[li][39+k]=c[k]; own[li][43+k]=c[k]; } textureStore(pic,p,sqrt(clamp((c-u.base)*u.gain,vec4f(0),vec4f(1)))); // only what stands out above the average is drawn
  workgroupBarrier();
  if (li==0u) { let m=u32(u.n)/4u; let o=(wg.x+m*(wg.y+m*wg.z))*${OUT}u; for (var k=0u;k<47u;k++) { var t=0.0; for (var y=0u;y<64u;y++) { if ((k>=17u&&k<34u)||(k>=39u&&k<43u)) { t=max(t,own[y][k]); } else { t+=own[y][k]; } } sums[o+k]=t; } }
}

// AUDIT: Gauss's law for all three forces. What flows out of a node must match the charge in it. The update rule keeps this by itself.
var<workgroup> off:array<array<f32,6>,64>;
@compute @workgroup_size(4,4,4) fn audit(@builtin(global_invocation_id) id:vec3u,@builtin(local_invocation_index) li:u32,@builtin(workgroup_id) wg:vec3u) {
  let p=vec3i(id); let x=node(p); var g3=M3(mat3x3f(),mat3x3f()); var g2=vec3f(0); var g1=0.0; var s3=0.0; var s2=0.0; var s1=0.0;
  for (var i=0;i<3;i++) { let xm=node(p-e(i));  let D=strong(xm,i); let a=colour(x+${2*S}*i); let o=mm(dag(D),mm(colour(xm+${2*S}*i),D)); g3=addm(g3,M3(a.r-o.r,a.i-o.i)); s3+=length(a.r[0])+length(a.i[0])+length(a.r[1]);
    let va=ele[x+${S}*(6+i)]; let wa=ele[xm+${S}*(6+i)]; let v=va.xyz; let w=wa.xyz; let q=weak(xm,i); g2+=v-qm(qd(q),qm(vec4f(w,0),q)).xyz; s2+=length(v); g1+=va.w-wa.w; s1+=abs(va.w); }
  var j2=vec3f(0); var j1=0.0; var M=M3(mat3x3f(),mat3x3f());
  for (var f=0;f<4;f++) { var k:vec4f; var y=0.5; if (f<3) { let q=quark(x,f); let v=quarkV(x,f); k=cur3(v,q); j2+=k.xyz; j1+=k.w/6.0; M=addm(M,addm(outer(q.a,v.a,2.0*u.g3),outer(q.b,v.b,2.0*u.g3))); y=-0.5; } k=cur1(pairV(x,f),pair(x,f)); j2+=k.xyz; j1+=y*k.w; }
  g2-=u.g2*j2; g1-=2.0*u.g1*j1; // and for the strong force, minus half the hermitian, trace-free part of M/i
  let A=M3(0.5*(M.i+transpose(M.i)),-0.5*(M.r-transpose(M.r))); let t=(A.r[0][0]+A.r[1][1]+A.r[2][2])/3.0; let R=g3.r-0.5*(A.r-mat3x3f(t,0,0,0,t,0,0,0,t)); let I=g3.i-0.5*A.i;
  off[li][0]=sqrt(2.0*(dot(R[0],R[0])+dot(R[1],R[1])+dot(R[2],R[2])+dot(I[0],I[0])+dot(I[1],I[1])+dot(I[2],I[2]))); off[li][1]=length(g2); off[li][2]=abs(g1); off[li][3]=s3; off[li][4]=s2; off[li][5]=s1;
  workgroupBarrier();
  if (li==0u) { let m=u32(u.n)/4u; let o=(wg.x+m*(wg.y+m*wg.z))*${OUT}u+48u; for (var k=0u;k<6u;k++) { var t=0.0; for (var y=0u;y<64u;y++) { t=max(t,off[y][k]); } sums[o+k]=t; } }
}`;

async function create(device, n = 64, way = 0) {
  if (n % 4) throw new Error('The grid must be a multiple of 4');
  const N3 = n ** 3, B = GPUBufferUsage, use = B.STORAGE | B.COPY_DST | B.COPY_SRC, M = LIST.map(([name]) => (QValues.fields.find(f => f[0] === name)[1] || 0) / V), sq = k => M[k] ** 2;
  const mW = M[13], mZ = M[14], g2 = 2 * mW, cw = mW / mZ, sw = Math.sqrt(1 - cw * cw), g1 = g2 * sw / cw, g3 = Math.sqrt(4 * Math.PI * QForces.strongAtZ.alphaS), lam = M[16] ** 2 / 2;
  const cfg = { n, dt: 0.2, g1, g2, g3, lam, sw, cw, e: g2 * sw, M, link: 0, boost: 0, dx: 1 };
  const size = { phi: N3 * PHI, mom: N3 * PHI, lnk: N3 * LINK, ele: N3 * MOM, sums: (n / 4) ** 3 * OUT }, buf = Object.fromEntries(Object.entries(size).map(([k, s]) => [k, device.createBuffer({ size: s * 4, usage: use })]));
  const tex = device.createTexture({ size: [n, n, n], dimension: '3d', format: 'rgba8unorm', usage: GPUTextureUsage.STORAGE_BINDING | GPUTextureUsage.TEXTURE_BINDING }), tex2 = device.createTexture({ size: [4, 4, 4], dimension: '3d', format: 'rgba16float', usage: GPUTextureUsage.TEXTURE_BINDING });
  const back = device.createBuffer({ size: size.sums * 4, usage: B.COPY_DST | B.MAP_READ }), module = device.createShaderModule({ code: shader(QF.TURNS[way][1]('turn'), n) }), C = GPUShaderStage.COMPUTE;
  const wrong = (await module.getCompilationInfo()).messages.filter(m => m.type === 'error'); if (wrong.length) throw new Error('Shader: ' + wrong.map(m => m.lineNum + ': ' + m.message).join('; '));
  const layout = device.createBindGroupLayout({ entries: [{ binding: 0, visibility: C, buffer: { type: 'uniform' } }, ...[1, 2, 3, 4, 5].map(binding => ({ binding, visibility: C, buffer: { type: 'storage' } })), { binding: 6, visibility: C, storageTexture: { access: 'write-only', format: 'rgba8unorm', viewDimension: '3d' } }] });
  const KICK = [['kickQuark', 0], ['kickQuark', 1], ['kickQuark', 2], ['kickPair', 0], ['kickPair', 1], ['kickPair', 2], ['kickPair', 3], ['kickForce', 0], ['kickForce', 1], ['kickForce', 2]], pipelineLayout = device.createPipelineLayout({ bindGroupLayouts: [layout] }), make = (entryPoint, F) => device.createComputePipelineAsync({ layout: pipelineLayout, compute: { module, entryPoint, constants: F === undefined ? {} : { F } } });
  const pl = { kick: await Promise.all(KICK.map(k => make(...k))) }; for (const k of ['drift', 'look', 'audit']) pl[k] = [await make(k)];
  // Two sets of settings, for a whole step and for half a one
  const pick = Array.from({ length: 17 }, () => [0, 0, 0, 0]), base = [0, 0, 0, 0], gain = [0, 0, 0, 0], unis = [1, 0.5].map(() => device.createBuffer({ size: 400, usage: B.UNIFORM | B.COPY_DST }));
  const binds = unis.map(b => device.createBindGroup({ layout, entries: [{ binding: 0, resource: { buffer: b } }, ...['phi', 'mom', 'lnk', 'ele', 'sums'].map((k, i) => ({ binding: i + 1, resource: { buffer: buf[k] } })), { binding: 6, resource: tex.createView() }] }));
  const settings = () => [1, 0.5].forEach((part, i) => { const a = new ArrayBuffer(400), f = new Float32Array(a); new Int32Array(a)[0] = n; f.set([cfg.dt * part, g1, g2, g3, lam, sw, cw], 1);
    f.set([sq(0), sq(2), sq(4)], 8); f.set([sq(1), sq(3), sq(5)], 12); f.set([sq(6), sq(8), sq(10)], 16); f.set([sq(7), sq(9), sq(11)], 20); f.set(base, 24); f.set(gain, 28); f.set(pick.flat(), 32); device.queue.writeBuffer(unis[i], 0, a); });
  const run = list => { settings(); const enc = device.createCommandEncoder(), ps = enc.beginComputePass(); for (const [what, half] of list) for (const one of pl[what]) { ps.setPipeline(one); ps.setBindGroup(0, binds[half ? 1 : 0]); ps.dispatchWorkgroups(n / 4, n / 4, n / 4); } ps.end(); return enc; };
  const swap = (a, m, into) => { const out = new Float32Array(a.length); for (let x = 0; x < N3; x++) for (let k = 0; k < m; k++) { const node = 4 * (x * m + k), chip = 4 * (x + k * N3), [f, t] = into ? [node, chip] : [chip, node]; out[t] = a[f]; out[t + 1] = a[f + 1]; out[t + 2] = a[f + 2]; out[t + 3] = a[f + 3]; } return out; };
  let queue = Promise.resolve();
  const sim = { cfg, tex, tex2, buf, size, time: 0, steps: 0, pick, base, gain, list: LIST,
    // Half a kick, then drift and kick in turn, and half a kick to finish: speeds and places always end at the same moment.
    step(k, look = true) { const l = []; if (k > 0) { l.push(['kick', 1]); for (let i = 0; i < k; i++) l.push(['drift'], ['kick', i === k - 1]); } if (look) l.push(['look']); device.queue.submit([run(l).finish()]); sim.time += k * cfg.dt; sim.steps += k; },
    only(what, part) { const all = pl[what]; if (part !== undefined) pl[what] = [all[part]]; device.queue.submit([run([[what]]).finish()]); pl[what] = all; },   // one kick or one drift by itself, for the checks
    write(k, a) { device.queue.writeBuffer(buf[k], 0, swap(a, size[k] / N3 / 4, true)); },   // given node by node, which is easier to follow
    async readAll(k) { const b = device.createBuffer({ size: size[k] * 4, usage: B.COPY_DST | B.MAP_READ }), enc = device.createCommandEncoder(); enc.copyBufferToBuffer(buf[k], 0, b, 0, size[k] * 4); device.queue.submit([enc.finish()]); await b.mapAsync(GPUMapMode.READ); const a = new Float32Array(b.getMappedRange().slice(0)); b.destroy(); return swap(a, size[k] / N3 / 4, false); },
    measure() { return queue = queue.catch(() => {}).then(() => sim.measureNow()); },   // one reading at a time
    async measureNow() { const time = sim.time, enc = run([['look'], ['audit']]); enc.copyBufferToBuffer(buf.sums, 0, back, 0, size.sums * 4); device.queue.submit([enc.finish()]); await back.mapAsync(GPUMapMode.READ); const d = new Float32Array(back.getMappedRange().slice(0)); back.unmap();
      const E = new Array(17).fill(0), peak = new Array(17).fill(0), g = new Array(6).fill(0); let Q = 0, Qabs = 0, H = 0, Y = 0, Yabs = 0; const top = [0, 0, 0, 0], mean = [0, 0, 0, 0];
      for (let o = 0; o < d.length; o += OUT) { for (let k = 0; k < 17; k++) { E[k] += d[o + k]; peak[k] = Math.max(peak[k], d[o + 17 + k]); } Q += d[o + 34]; Qabs += d[o + 35]; H += d[o + 36]; Y += d[o + 37]; Yabs += d[o + 38]; for (let k = 0; k < 4; k++) { top[k] = Math.max(top[k], d[o + 39 + k]); mean[k] += d[o + 43 + k] / N3; } for (let k = 0; k < 6; k++) g[k] = Math.max(g[k], d[o + 48 + k]); }
      return { time, E, peak, top, mean, total: E.reduce((a, b) => a + b, 0), Q, Qabs, Y, Yabs, higgs: Math.sqrt(2 * H / N3), gauss: g.slice(0, 3), flow: g.slice(3) }; },
    // STARTS. Speeds are all zero, so every node starts with no charge of any kind and Gauss's law holds exactly.
    start(kind, o = {}) {
      const phi = new Float32Array(size.phi), lnk = new Float32Array(size.lnk), rnd = seeded(o.seed ?? 1), W = 2 * Math.PI / n;
      for (let x = 0; x < N3; x++) { const b = x * LINK; for (let i = 0; i < 3; i++) { lnk[b + 12 * i] = 1; lnk[b + 12 * i + 8] = 1; lnk[b + 36 + 4 * i + 3] = 1; } if (kind !== 'big') phi[x * PHI + 50] = Math.SQRT1_2; }
      if (kind === 'big') { // the Higgs field starts at zero, not at rest; every field has faint smooth ripples
        const amp = o.ripple ?? 0.01; for (let k = 0; k < PHI; k++) for (let w = 0; w < 12; w++) { const [kx, ky, kz] = [0, 1, 2].map(() => Math.floor(rnd() * 9) - 4), a = amp / Math.sqrt(6), ph = 2 * Math.PI * rnd(), c = Math.cos(W * kx), s = Math.sin(W * kx);
          for (let z = 0; z < n; z++) for (let y = 0; y < n; y++) { let r = a * Math.cos(W * (ky * y + kz * z) + ph), i = a * Math.sin(W * (ky * y + kz * z) + ph), q = n * (y + n * z) * PHI + k; for (let x = 0; x < n; x++, q += PHI) { phi[q] += r; const t = r * c - i * s; i = r * s + i * c; r = t; } } } }
      else if (kind !== 'rest') for (const k of kind === 'all' ? LIST.keys() : [kind]) pulse(k, kind === 'all' ? [rnd(), rnd(), rnd()].map(v => v * n) : [n / 2, n / 2, n / 2], phi, lnk, o.size ?? 1);
      for (const [k, a] of [['phi', phi], ['lnk', lnk]]) sim.write(k, a); for (const k of ['mom', 'ele', 'sums']) { const enc = device.createCommandEncoder(); enc.clearBuffer(buf[k]); device.queue.submit([enc.finish()]); } sim.time = 0; sim.steps = 0; },
  };
  // A smooth ball of waves in one field, 5 nodes across; matter gets a corkscrew twist, so it carries a current and can wake the force fields
  function pulse(k, c, phi, lnk, amount) { const [, group, iso, f] = LIST[k], w = n / 12, near = (v, m) => v - m - n * Math.round((v - m) / n);
    for (let z = 0; z < n; z++) for (let y = 0; y < n; y++) for (let x = 0; x < n; x++) { const d = [near(x, c[0]), near(y, c[1]), near(z, c[2])], g = Math.exp(-(d[0] ** 2 + d[1] ** 2 + d[2] ** 2) / (2 * w * w)); if (g < 1e-7) continue; const i = x + n * (y + n * z), b = i * PHI, l = i * LINK;
      if (group === 'quark') for (let j = 0; j < 3; j++) { const a = 0.5 * amount * g, t = 0.6 * d[j]; phi[b + 12 * f + 6 * iso + 2 * j] += a * Math.cos(t); phi[b + 12 * f + 6 * iso + 2 * j + 1] += a * Math.sin(t); }
      else if (group === 'lepton') { const a = 0.8 * amount * g, t = 0.6 * d[0]; phi[b + 36 + 4 * f + 2 * iso] += a * Math.cos(t); phi[b + 37 + 4 * f + 2 * iso] += a * Math.sin(t); }
      else if (group === 'higgs') phi[b + 50] -= 0.5 * amount * g;
      else { const a = 2 * amount * g / w; for (const [j, s, v] of [[0, -1, 1], [1, 1, 0]]) { const A = a * s * d[v], name = LIST[k][0]; // circular, so it has no beginning or end
        if (name === 'gluon') { const t = 0.5 * g3 * A, q = [Math.cos(t), Math.sin(t)], o = l + 12 * j; if (j) { lnk[o] = q[0]; lnk[o + 1] = q[1]; lnk[o + 8] = q[0]; lnk[o + 9] = -q[1]; } else { lnk[o] = q[0]; lnk[o + 3] = q[1]; lnk[o + 7] = q[1]; lnk[o + 8] = q[0]; } }
        else { const o = l + 36 + 4 * j, W3 = name === 'photon' ? sw * A : name === 'Z boson' ? cw * A : A, t = 0.5 * g2 * W3, dir = name === 'W boson' ? j : 2; lnk[o + dir] = Math.sin(t); lnk[o + 3] = Math.cos(t); lnk[l + 48 + j] += name === 'photon' ? cw * A : name === 'Z boson' ? -sw * A : 0; } } } } }
  return sim;
}
const seeded = s => () => { s = (s + 0x6D2B79F5) | 0; let t = Math.imul(s ^ (s >>> 15), 1 | s); t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t; return ((t ^ (t >>> 14)) >>> 0) / 4294967296; };
window.QAll = { create, LIST, PHI, LINK, MOM, seeded };
})();
