// Two hydrogen atoms. Atomic units: electron mass, electron charge and h-bar are 1, so a length of 1 is 0.529 angstrom
// and an energy of 1 is 27.2 eV.
//
// Five fields on one grid:
//   0, 1  the two electrons' own clouds (orbitals)
//   2, 3  the electric potential made by each cloud
//   4     the exchange potential, used only when the electrons' spins are the same (Pauli exclusion)
//
// Each cloud obeys Schrodinger's equation, and feels the nuclei and the OTHER electron's potential. (That is the
// Hartree-Fock approximation: each electron feels the other's average cloud, not its position moment by moment.)
// Every field is a damped wave: field'' = -(its equation) - drag * field'. The only state in which it stops
// moving is the lowest energy one, so that is where it ends up. Nothing here knows what a bond is.
struct P { n:u32, same:u32, hold:u32, two:u32, dx:f32, dt:f32, rc:f32, w0:f32, dragp:f32, dragv:f32, dragn:f32, mass:f32, gap:f32, w1:f32, pad1:f32, pad2:f32 };
struct S { a:vec4f, b:vec4f, va:vec4f, vb:vec4f, fa:vec4f, fb:vec4f, c1:vec4f, c2:vec4f, c12:vec4f }; // nuclei: place, speed, force. c: middle of each cloud, and its total in w
@group(0) @binding(0) var<uniform> p:P;
@group(0) @binding(1) var<storage,read_write> u:array<f32>;
@group(0) @binding(2) var<storage,read_write> v:array<f32>;
@group(0) @binding(3) var<storage,read_write> part:array<vec4f>;
@group(0) @binding(4) var<storage,read_write> s:S;
@group(0) @binding(5) var<storage,read_write> line:array<vec4f>;
@group(0) @binding(6) var pic:texture_storage_3d<rgba16float,write>;
const PI=3.14159265; const NF=5u; const NP=7u;
fn at(g:vec3u)->u32 { return NF*(g.x+p.n*(g.y+p.n*g.z)); }
fn place(g:vec3u)->vec3f { return (vec3f(g)-0.5*f32(p.n-1u))*p.dx; }
// erf(x)/x, good to 1e-7 or so: a series near the middle, a fitted form further out.
fn erfx(x:f32)->f32 { let q=x*x;
  if (x<1.0) { return 1.1283791671*(1.0-q*(1.0/3.0-q*(0.1-q*(1.0/42.0-q*(1.0/216.0-q*(1.0/1320.0-q*(1.0/9360.0-q*(1.0/75600.0-q/685440.0)))))))); }
  if (x>4.0) { return 1.0/x; }
  let t=1.0/(1.0+0.5*x); let e=t*exp(-q-1.26551223+t*(1.00002368+t*(0.37409196+t*(0.09678418+t*(-0.18628806+t*(0.27886807+t*(-1.13520398+t*(1.48851587+t*(-0.82215223+t*0.17087277)))))))));
  return (1.0-e)/x; }
// Pull of one nucleus, smoothed inside rc so the grid can hold it. The extra well (w0, w1) puts back exactly
// what the smoothing takes away; it is worked out beforehand by solving one atom on its own (nucleus.rs).
fn well(d:vec3f)->f32 { let x=length(d)/p.rc; return -erfx(x)/p.rc-(p.w0+p.w1*x*x)*exp(-x*x); }
// Slope of that pull: how it changes as the nucleus moves.
fn slope(d:vec3f)->vec3f { let r=max(length(d),1e-4); let x=r/p.rc; let g=exp(-x*x);
  let dv=select((erfx(x)/p.rc-1.1283791671/p.rc*g)/r, 1.1283791671*x*x*x/(p.rc*r)*(2.0/3.0-0.4*x*x)/x, x<0.05)+2.0*x*(p.w0+p.w1*(x*x-1.0))/p.rc*g; return dv*d/r; }
fn nuc(x:vec3f)->f32 { return well(x-s.a.xyz)+select(0.0,well(x-s.b.xyz),p.two==1u); }
// Value at the walls: outside the box each cloud looks like a point charge at its middle.
fn wall(f:u32,x:vec3f)->f32 { if (f<2u) { return 0.0; } if (f==2u) { return 1.0/length(x-s.c1.xyz); } if (f==3u) { return 1.0/length(x-s.c2.xyz); } let r=length(x); return dot(s.c12.xyz,x)/(r*r*r); }
fn val(g:vec3i,f:u32)->f32 { let m=i32(p.n); if (any(g<vec3i(0))||any(g>=vec3i(m))) { return wall(f,(vec3f(g)-0.5*f32(p.n-1u))*p.dx); } return u[at(vec3u(g))+f]; }
// Fourth-order Laplacian: twelve neighbours, so the error falls sixteen-fold when the spacing halves.
fn lap(g:vec3u,f:u32)->f32 { let i=at(g)+f; let m=p.n; let c=u[i];
  if (all(g>=vec3u(2u))&&all(g<vec3u(m-2u))) { let X=NF; let Y=NF*m; let Z=NF*m*m;
    let near=(u[i+X]-c)+(u[i-X]-c)+(u[i+Y]-c)+(u[i-Y]-c)+(u[i+Z]-c)+(u[i-Z]-c); let far=(u[i+2u*X]-c)+(u[i-2u*X]-c)+(u[i+2u*Y]-c)+(u[i-2u*Y]-c)+(u[i+2u*Z]-c)+(u[i-2u*Z]-c);
    return (16.0*near-far)/(12.0*p.dx*p.dx); }
  let q=vec3i(g); var t=0.0; for (var a=0;a<3;a++) { var e=vec3i(0); e[a]=1; t+=16.0*((val(q+e,f)-c)+(val(q-e,f)-c))-((val(q+2*e,f)-c)+(val(q-2*e,f)-c)); } return t/(12.0*p.dx*p.dx); }
// Push on each field.
@compute @workgroup_size(8,8,4) fn kick(@builtin(global_invocation_id) g:vec3u) {
  let i=at(g); let o1=1.0/sqrt(s.c1.w); let A=u[i]*o1; let V=nuc(place(g)); var fa=0.5*lap(g,0u)*o1-V*A;
  if (p.two==1u) { let B=u[i+1u]/sqrt(s.c2.w); fa-=u[i+3u]*A; var fb=0.5*lap(g,1u)/sqrt(s.c2.w)-(V+u[i+2u])*B;
    if (p.same==1u) { let W=u[i+4u]; fa+=W*B; fb+=W*A; v[i+4u]=p.dragv*v[i+4u]+p.dt*(lap(g,4u)+4.0*PI*A*B); }
    v[i+1u]=p.dragp*v[i+1u]+p.dt*fb; v[i+3u]=p.dragv*v[i+3u]+p.dt*(lap(g,3u)+4.0*PI*B*B); }
  v[i]=p.dragp*v[i]+p.dt*fa; v[i+2u]=p.dragv*v[i+2u]+p.dt*(lap(g,2u)+4.0*PI*A*A);
}
// Move each field. Each cloud is kept at exactly one electron, and two electrons of the same spin are kept
// from sharing a state: that is all Pauli exclusion is here.
@compute @workgroup_size(8,8,4) fn drift(@builtin(global_invocation_id) g:vec3u) {
  let i=at(g); let A=u[i]/sqrt(s.c1.w); u[i]=A+p.dt*v[i]; u[i+2u]+=p.dt*v[i+2u];
  if (p.two==1u) { var B=u[i+1u]/sqrt(s.c2.w); if (p.same==1u) { B-=s.c12.w*A; u[i+4u]+=p.dt*v[i+4u]; } u[i+1u]=B+p.dt*v[i+1u]; u[i+3u]+=p.dt*v[i+3u]; }
}
// Add up over the box: along x, then y, then z. Totals, middles and the pull on each nucleus.
@compute @workgroup_size(8,8,1) fn addx(@builtin(global_invocation_id) g:vec3u) {
  var t:array<vec4f,7>; let h=p.dx*p.dx*p.dx;
  for (var k=0u;k<p.n;k++) { let q=vec3u(k,g.x,g.y); let i=at(q); let x=place(q); let A=u[i]; let B=u[i+1u]; let AA=A*A*h; let BB=B*B*h*f32(p.two);
    t[0]+=vec4f(x,1.0)*AA; t[1]+=vec4f(x,1.0)*BB; t[2]+=vec4f(x,1.0)*A*B*h*f32(p.two); let sa=vec4f(slope(x-s.a.xyz),0.0); t[3]+=sa*AA; if (p.two==1u) { let sb=vec4f(slope(x-s.b.xyz),0.0); t[4]+=sb*AA; t[5]+=sa*BB; t[6]+=sb*BB; } }
  for (var j=0u;j<NP;j++) { part[NP*(g.x+p.n*g.y)+j]=t[j]; }
}
@compute @workgroup_size(8) fn addy(@builtin(global_invocation_id) g:vec3u) { if (g.x>=p.n) { return; } for (var j=0u;j<NP;j++) { var t=vec4f(0); for (var k=0u;k<p.n;k++) { t+=part[NP*(k+p.n*g.x)+j]; } line[NP*g.x+j]=t; } }
@compute @workgroup_size(1) fn addz() {
  var t:array<vec4f,7>; for (var k=0u;k<p.n;k++) { for (var j=0u;j<NP;j++) { t[j]+=line[NP*k+j]; } }
  s.c1=vec4f(t[0].xyz/t[0].w,t[0].w); s.c2=vec4f(0.0,0.0,0.0,1.0);
  if (p.two==1u) { s.c2=vec4f(t[1].xyz/t[1].w,t[1].w); s.c12=t[2]/sqrt(t[0].w*t[1].w); }
  // Hellmann and Feynman: a nucleus feels the plain electric pull of the clouds, and the push of the other nucleus.
  // Each cloud counts as exactly one electron, so its pull is divided by its total.
  s.fa=vec4f(t[3].xyz/t[0].w+t[5].xyz/s.c2.w,0.0); s.fb=vec4f(t[4].xyz/t[0].w+t[6].xyz/s.c2.w,0.0);
  if (p.two==1u) { let d=s.b.xyz-s.a.xyz; let r=length(d); let f=d/(r*r*r); s.fa=vec4f(s.fa.xyz-f,0.0); s.fb=vec4f(s.fb.xyz+f,0.0);
    if (p.hold==1u) { let m=0.5*(s.a.xyz+s.b.xyz); let dir=d/r; let go=clamp(p.gap-r,-0.05,0.05)+r; s.a=vec4f(m-0.5*go*dir,0.0); s.b=vec4f(m+0.5*go*dir,0.0); s.va=vec4f(0); s.vb=vec4f(0); }
    else { // only along the line between them, so rounding cannot set the pair drifting or spinning
      let dir=d/r; let pull=0.5*dot(s.fb.xyz-s.fa.xyz,dir); let w=p.dragn*s.vb.w+p.dt*pull/p.mass; let far=0.5*f32(p.n)*p.dx; let go=clamp(r+2.0*p.dt*w,0.4,far); s.vb.w=select(w,0.0,go==far); let m=0.5*(s.a.xyz+s.b.xyz); s.a=vec4f(m-0.5*go*dir,0.0); s.b=vec4f(m+0.5*go*dir,0.0); } }
}
// Energies, for reading only: movement of each cloud, pull of the nuclei, push between the clouds, exchange.
@compute @workgroup_size(8,8,1) fn energy(@builtin(global_invocation_id) g:vec3u) {
  var t=vec4f(0); var w=vec4f(0); let h=p.dx*p.dx*p.dx; let n1=1.0/s.c1.w; let n2=1.0/s.c2.w;
  for (var k=0u;k<p.n;k++) { let q=vec3u(k,g.x,g.y); let i=at(q); let A=u[i]; let V=nuc(place(q)); let AA=A*A*n1; t+=vec4f(-0.5*A*lap(q,0u)*n1,V*AA,0.0,0.0)*h; w.x+=(-0.5*A*lap(q,0u)*n1+V*AA)*h;
    if (p.two==1u) { let B=u[i+1u]; let BB=B*B*n2; let kb=-0.5*B*lap(q,1u)*n2; t+=vec4f(kb,V*BB,0.5*(u[i+3u]*AA+u[i+2u]*BB),0.0)*h; if (p.same==1u) { t.w-=u[i+4u]*A*B*sqrt(n1*n2)*h; } } }
  part[NP*(g.x+p.n*g.y)]=t; part[NP*(g.x+p.n*g.y)+1u]=w;
}
@compute @workgroup_size(8,8,4) fn paint(@builtin(global_invocation_id) g:vec3u) { let i=at(g); let A=u[i]; let B=u[i+1u]*f32(p.two); textureStore(pic,g,vec4f(A*A/s.c1.w,B*B/s.c2.w,0.0,0.0)); }
