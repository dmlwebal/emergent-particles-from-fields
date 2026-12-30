// Several atoms. Atomic units: electron mass, electron charge and h-bar are 1, so a length of 1 is 0.529 angstrom
// and an energy of 1 is 27.2 eV.
//
// The fields: K electron waves, each holding a pair of electrons with opposite spins, and the electric potential of
// everything together. Each wave obeys Schrodinger's equation in the pull of the atoms, the average push of all the
// electrons, and a term for the way electrons avoid each other (the local density approximation of density functional
// theory: Kohn and Sham, 1965). Pauli exclusion: the waves are kept different from each other, so no two pairs share a state.
//
// Every field is a damped wave, so it settles into the state of lowest energy, and the atoms slide the way they are pulled.
// Nothing here knows what a bond, an angle or a molecule is.
const KV:u32=@KV@u; const K:u32=@K@u; const NB:u32=@NB@u; const KW:u32=4u*KV; const PI=3.14159265;
struct P { n:u32, atoms:u32, hold:u32, reach:u32, h:f32, dt:f32, dragp:f32, dragv:f32, dragn:f32, mass:f32, wide:f32, pad:f32 };
struct S { at:array<vec4f,32>, vel:array<vec4f,32>, force:array<vec4f,32>, kind:array<vec4f,32>, poly:array<vec4f,32>, beta:array<vec4f,32u*KV>, x:array<vec4f,KW*KV>, show:array<vec4f,KV> };
// at: place. kind: charge, its smoothing length, the length and strength of the extra push on round waves. poly: shape of the pull close in.
@group(0) @binding(0) var<uniform> p:P;
@group(0) @binding(1) var<storage,read_write> u:array<vec4f>;
@group(0) @binding(2) var<storage,read_write> v:array<vec4f>;
@group(0) @binding(3) var<storage,read_write> phi:array<f32>;   // four fields in turn: potential, how fast it changes, electrons per unit of volume, total pull
@group(0) @binding(4) var<storage,read_write> part:array<vec4f>;
@group(0) @binding(5) var<storage,read_write> s:S;
@group(0) @binding(6) var<storage,read_write> line:array<vec4f>;
@group(0) @binding(7) var<storage,read_write> tug:array<vec4f>;
@group(0) @binding(8) var pic:texture_storage_3d<rgba16float,write>;
alias W=array<vec4f,KV>;
fn cell(g:vec3u)->u32 { return g.x+p.n*(g.y+p.n*g.z); }
fn place(g:vec3u)->vec3f { return (vec3f(g)-0.5*f32(p.n-1u))*p.h; }
// erf(x)/x: a series near the middle, a fitted form further out.
fn erfx(x:f32)->f32 { let q=x*x;
  if (x<1.0) { return 1.1283791671*(1.0-q*(1.0/3.0-q*(0.1-q*(1.0/42.0-q*(1.0/216.0-q*(1.0/1320.0-q*(1.0/9360.0-q*(1.0/75600.0-q/685440.0)))))))); }
  if (x>4.0) { return 1.0/x; }
  let t=1.0/(1.0+0.5*x); let e=t*exp(-q-1.26551223+t*(1.00002368+t*(0.37409196+t*(0.09678418+t*(-0.18628806+t*(0.27886807+t*(-1.13520398+t*(1.48851587+t*(-0.82215223+t*0.17087277)))))))));
  return (1.0-e)/x; }
fn slopex(x:f32)->f32 { if (x<0.3) { let q=x*x; return -1.1283791671*x*(2.0/3.0-q*(0.4-q*(1.0/7.0-q/27.0))); } return (1.1283791671*exp(-x*x)-erfx(x))/x; } // slope of erf(x)/x
// Pull of one atom's core on an electron (Goedecker, Teter and Hutter, 1996), less the pull of a wider smooth charge that the
// electric field carries instead. What is left is short: it is gone within about 3 units.
fn near_v(r:f32,k:vec4f,c:vec4f)->f32 { let a=0.70710678/k.y; let b=0.70710678/p.wide; let q=r*r/(k.y*k.y); return -k.x*(a*erfx(a*r)-b*erfx(b*r))+exp(-0.5*q)*(c.x+q*(c.y+q*(c.z+q*c.w))); }
fn near_s(r:f32,k:vec4f,c:vec4f)->f32 { let a=0.70710678/k.y; let b=0.70710678/p.wide; let q=r*r/(k.y*k.y); return -k.x*(a*a*slopex(a*r)-b*b*slopex(b*r))+exp(-0.5*q)*r/(k.y*k.y)*(2.0*c.y-c.x+q*(4.0*c.z-c.y+q*(6.0*c.w-c.z-q*c.w))); }
fn ball(r2:f32,z:f32)->f32 { let w=p.wide; return z*exp(-0.5*r2/(w*w))/(15.7496099*w*w*w); }
fn knob(r2:f32,rs:f32)->f32 { return 0.42377720812*exp(-0.5*r2/(rs*rs))/pow(rs,1.5); } // the round shape the extra push acts on
fn turned(a:W)->W { var o:W; for (var i=0u;i<KV;i++) { for (var c=0u;c<4u;c++) { var t=0.0; for (var j=0u;j<KV;j++) { t+=dot(s.x[(4u*i+c)*KV+j],a[j]); } o[i][c]=t; } } return o; }
fn block()->u32 { return p.n*p.n*p.n; } // each group of four waves is stored as one block
fn wave(g:vec3u)->W { let i=cell(g); var a:W; for (var j=0u;j<KV;j++) { a[j]=u[i+j*block()]; } return a; }
fn crowd(a:W)->f32 { var t=0.0; for (var j=0u;j<KV;j++) { t+=dot(a[j],a[j]); } return 2.0*t; } // electrons per unit of volume
// How electrons avoid each other: energy each, and the pull it makes. Fitted to exact results for an even gas of electrons.
fn avoid(d:f32)->vec2f { if (d<1e-9) { return vec2f(0.0); } let r=pow(0.238732415/d,1.0/3.0);
  let a=0.4581652932831429+r*(2.217058676663745+r*(0.7405551735357053+r*0.01968227878617998)); let b=r*(1.0+r*(4.504130959426697+r*(1.110667363742916+r*0.02359291751427506)));
  let da=2.217058676663745+r*(1.4811103470714106+r*0.05904683635853994); let db=1.0+r*(9.008261918853394+r*(3.332002091228748+r*0.09437167005710024)); let e=-a/b; return vec2f(e,e+r/3.0*(da*b-a*db)/(b*b)); }
const C1=1.6; const C2=-0.2; const C3=0.025396825; const C4=-0.0017857143; // eighth-order slope of a slope
fn inside(g:vec3u)->bool { return all(g>=vec3u(4u))&&all(g<vec3u(p.n-4u)); }
fn u_at(g:vec3i,j:u32)->vec4f { if (any(g<vec3i(0))||any(g>=vec3i(i32(p.n)))) { return vec4f(0.0); } return u[cell(vec3u(g))+j*block()]; }
fn phi_at(g:vec3i)->f32 { if (any(g<vec3i(0))||any(g>=vec3i(i32(p.n)))) { return 0.0; } return phi[cell(vec3u(g))]; }
fn lap_u(g:vec3u,j:u32,ins:bool)->vec4f { let m=p.n; let k=cell(g)+j*block(); let X=1u; let Y=m; let Z=m*m; let c=6.0*u[k]; var t:vec4f;
  if (ins) { t=C1*(u[k+X]+u[k-X]+u[k+Y]+u[k-Y]+u[k+Z]+u[k-Z]-c)+C2*(u[k+2u*X]+u[k-2u*X]+u[k+2u*Y]+u[k-2u*Y]+u[k+2u*Z]+u[k-2u*Z]-c)
      +C3*(u[k+3u*X]+u[k-3u*X]+u[k+3u*Y]+u[k-3u*Y]+u[k+3u*Z]+u[k-3u*Z]-c)+C4*(u[k+4u*X]+u[k-4u*X]+u[k+4u*Y]+u[k-4u*Y]+u[k+4u*Z]+u[k-4u*Z]-c); }
  else { let q=vec3i(g); t=vec4f(0.0); for (var a=0;a<3;a++) { var e=vec3i(0); e[a]=1; let d=c/3.0; t+=C1*(u_at(q+e,j)+u_at(q-e,j)-d)+C2*(u_at(q+2*e,j)+u_at(q-2*e,j)-d)+C3*(u_at(q+3*e,j)+u_at(q-3*e,j)-d)+C4*(u_at(q+4*e,j)+u_at(q-4*e,j)-d); } }
  return t/(p.h*p.h); }
fn lap_phi(g:vec3u)->f32 { let q=vec3i(g); let c=2.0*phi[cell(g)]; var t=0.0; for (var a=0;a<3;a++) { var e=vec3i(0); e[a]=1; t+=C1*(phi_at(q+e)+phi_at(q-e)-c)+C2*(phi_at(q+2*e)+phi_at(q-2*e)-c)+C3*(phi_at(q+3*e)+phi_at(q-3*e)-c)+C4*(phi_at(q+4*e)+phi_at(q-4*e)-c); } return t/(p.h*p.h); }
fn here(x:vec3f)->vec2f { var o=vec2f(0.0); let far=5.5*p.wide; for (var a=0u;a<p.atoms;a++) { let d=x-s.at[a].xyz; let r2=dot(d,d); if (r2<far*far) { o+=vec2f(near_v(sqrt(r2),s.kind[a],s.poly[a]),ball(r2,s.kind[a].x)); } } return o; } // pull close in, smooth charge of the cores
fn extra(x:vec3f,j:u32)->vec4f { var o=vec4f(0.0); for (var a=0u;a<p.atoms;a++) { let k=s.kind[a]; let d=x-s.at[a].xyz; let r2=dot(d,d); if (k.w!=0.0&&r2<49.0*k.z*k.z) { o+=k.w*knob(r2,k.z)*s.beta[a*KV+j]; } } return o; }

// NEAR: what each atom feels, added up slice by slice over the space around it.
@compute @workgroup_size(8) fn near(@builtin(global_invocation_id) id:vec3u) {
  if (id.x>2u*p.reach) { return; }
  let a=id.y; let R=i32(p.reach); let c=s.at[a].xyz; let k=s.kind[a]; let co=s.poly[a]; let mid=vec3i(round(c/p.h+0.5*f32(p.n-1u))); let far=5.5*p.wide; let h3=p.h*p.h*p.h;
  var b:W; var bx:W; var by:W; var bz:W; var f=vec3f(0.0); let z=mid.z+i32(id.x)-R; let base=(a*(2u*p.reach+1u)+id.x)*(4u*KV+1u);
  if (z>=0&&z<i32(p.n)) { for (var y=mid.y-R;y<=mid.y+R;y++) { for (var x=mid.x-R;x<=mid.x+R;x++) { if (x<0||y<0||x>=i32(p.n)||y>=i32(p.n)) { continue; }
    let g=vec3u(vec3i(x,y,z)); let d=place(g)-c; let r2=dot(d,d); if (r2>far*far) { continue; } let r=sqrt(r2); let w=wave(g);
    f+=crowd(w)*near_s(r,k,co)/max(r,1e-5)*d+ball(r2,k.x)*phi[cell(g)]/(p.wide*p.wide)*d;
    if (k.w!=0.0&&r2<49.0*k.z*k.z) { let t=knob(r2,k.z); let q=t/(k.z*k.z)*d; for (var j=0u;j<KV;j++) { b[j]+=t*w[j]; bx[j]+=q.x*w[j]; by[j]+=q.y*w[j]; bz[j]+=q.z*w[j]; } } } } }
  for (var j=0u;j<KV;j++) { tug[base+j]=b[j]*h3; tug[base+KV+j]=bx[j]*h3; tug[base+2u*KV+j]=by[j]*h3; tug[base+3u*KV+j]=bz[j]*h3; } tug[base+4u*KV]=vec4f(f*h3,0.0);
}
// PULL: add the slices, add the push between the atoms' cores, and let the atoms slide.
@compute @workgroup_size(1) fn pull() {
  var mean=vec3f(0.0);
  for (var a=0u;a<p.atoms;a++) { var f=vec3f(0.0); let N=2u*p.reach+1u; let hs=s.kind[a].w; var bx:W; var by:W; var bz:W; var b:W;
    for (var i=0u;i<N;i++) { let q=(a*N+i)*(4u*KV+1u); for (var j=0u;j<KV;j++) { b[j]+=tug[q+j]; bx[j]+=tug[q+KV+j]; by[j]+=tug[q+2u*KV+j]; bz[j]+=tug[q+3u*KV+j]; } f+=tug[q+4u*KV].xyz; }
    for (var j=0u;j<KV;j++) { s.beta[a*KV+j]=b[j]; f-=4.0*hs*vec3f(dot(b[j],bx[j]),dot(b[j],by[j]),dot(b[j],bz[j])); }
    for (var o=0u;o<p.atoms;o++) { if (o==a) { continue; } let d=s.at[a].xyz-s.at[o].xyz; let r=max(length(d),0.05); let c=0.5/p.wide; f+=s.kind[a].x*s.kind[o].x*(1.0/(r*r)+c*c*slopex(c*r))/r*d; }
    s.force[a]=vec4f(f,0.0); mean+=f/f32(p.atoms); }
  for (var a=0u;a<p.atoms;a++) { if (p.hold==1u) { s.vel[a]=vec4f(0.0); continue; } var w=p.dragn*s.vel[a].xyz+p.dt/p.mass*(s.force[a].xyz-mean); w*=min(1.0,0.06/max(length(w),1e-9)); s.vel[a]=vec4f(w,0.0); let e=0.5*f32(p.n)*p.h-3.0; s.at[a]=vec4f(clamp(s.at[a].xyz+p.dt*w,vec3f(-e),vec3f(e)),0.0); }
}
// FEEL: the total pull at each point, and the push on the electric potential.
@compute @workgroup_size(4,4,4) fn feel(@builtin(global_invocation_id) g:vec3u) { let i=cell(g); let N=p.n*p.n*p.n; let o=here(place(g)); let d=phi[i+2u*N]; phi[i+3u*N]=phi[i]+o.x+avoid(d).y; phi[i+N]=p.dragv*phi[i+N]+p.dt*(lap_phi(g)+4.0*PI*(d-o.y)); }
// KICK: the push on every electron wave.
@compute @workgroup_size(4,4,4) fn kick(@builtin(global_invocation_id) g:vec3u) { let i=cell(g); let V=phi[i+3u*p.n*p.n*p.n]; let x=place(g); let ins=inside(g); for (var j=0u;j<KV;j++) { let k=i+j*block(); v[k]=p.dragp*v[k]+p.dt*(0.5*lap_u(g,j,ins)-V*u[k]-extra(x,j)); } }
@compute @workgroup_size(4,4,4) fn drift(@builtin(global_invocation_id) g:vec3u) { let i=cell(g); for (var j=0u;j<KV;j++) { u[i+j*block()]+=p.dt*v[i+j*block()]; } phi[i]+=p.dt*phi[i+p.n*p.n*p.n]; }
// TURN: make the waves different from each other again, and count the electrons at each point. The waves'
// speeds are left as they are, which adds a gentle brake. Correcting them too was tried: with light drag the fields then
// swing out of step and molecules fly apart.
@compute @workgroup_size(4,4,4) fn turn(@builtin(global_invocation_id) g:vec3u) { let i=cell(g); let w=turned(wave(g)); for (var j=0u;j<KV;j++) { u[i+j*block()]=w[j]; } phi[i+2u*p.n*p.n*p.n]=crowd(w); }
// How much each pair of waves overlaps, added along x, then y, then z.
fn outer(a:vec4f,b:vec4f)->mat4x4f { return mat4x4f(a*b.x,a*b.y,a*b.z,a*b.w); }
fn pair(c:u32)->vec2u { var k=c; for (var a=0u;a<KV;a++) { if (k<KV-a) { return vec2u(a,a+k); } k-=KV-a; } return vec2u(0u); }
@compute @workgroup_size(8,8,1) fn addx(@builtin(global_invocation_id) g:vec3u) {
  let q=pair(g.z); let A=q.x*block(); let B=q.y*block(); let i=p.n*(g.x+p.n*g.y); var t:mat4x4f; for (var k=0u;k<p.n;k++) { t+=outer(u[A+i+k],u[B+i+k]); }
  let o=(g.x+p.n*g.y)*(4u*NB+1u)+4u*g.z; for (var c=0u;c<4u;c++) { part[o+c]=t[c]; }
}
@compute @workgroup_size(8,4,1) fn addy(@builtin(global_invocation_id) g:vec3u) { var t=vec4f(0.0); for (var k=0u;k<p.n;k++) { t+=part[(k+p.n*g.x)*(4u*NB+1u)+g.y]; } line[g.x*4u*NB+g.y]=t; }
@compute @workgroup_size(4) fn addz(@builtin(global_invocation_id) g:vec3u) { var t=vec4f(0.0); for (var k=0u;k<p.n;k++) { t+=line[k*4u*NB+g.x]; } line[p.n*4u*NB+g.x]=t*p.h*p.h*p.h; }
alias M=array<array<vec4f,KV>,KW>; var<workgroup> A:M; var<workgroup> Z:M; var<workgroup> G:M; // tables, a row for each worker
// PAULI: the gentlest turn that makes the waves exactly different from each other and each worth one (Lowdin, 1950):
// one over the square root of the table of overlaps, by four rounds of Newton's method.
@compute @workgroup_size(KW) fn pauli(@builtin(local_invocation_id) id:vec3u) {
  let i=id.x; let me=i/4u; let at=i%4u;
  for (var c=0u;c<NB;c++) { let q=pair(c); let o=(p.n*NB+c)*4u; if (q.y==me) { A[i][q.x]=line[o+at]; } if (q.x==me&&q.y!=me) { A[i][q.y]=vec4f(line[o][at],line[o+1u][at],line[o+2u][at],line[o+3u][at]); } }
  for (var j=0u;j<KV;j++) { Z[i][j]=vec4f(0.0); } Z[i][me][at]=1.0; if (i>=K) { A[i][me][at]=1.0; }
  workgroupBarrier();
  for (var step=0;step<4;step++) { var a:W; var b:W;
    for (var k=0u;k<KW;k++) { let f=-0.5*Z[i][k/4u][k%4u]; for (var j=0u;j<KV;j++) { a[j]+=f*A[k][j]; } } a[me][at]+=1.5;
    workgroupBarrier(); G[i]=a; workgroupBarrier(); a=W();
    for (var k=0u;k<KW;k++) { let f=A[i][k/4u][k%4u]; let e=G[i][k/4u][k%4u]; for (var j=0u;j<KV;j++) { a[j]+=f*G[k][j]; b[j]+=e*Z[k][j]; } }
    workgroupBarrier(); A[i]=a; Z[i]=b; workgroupBarrier(); }
  for (var j=0u;j<KV;j++) { s.x[i*KV+j]=Z[i][j]; }
}
// Energies, for reading only: movement, pull close to the cores, electric, avoidance; and the table the levels come from.
@compute @workgroup_size(8,8,1) fn energy(@builtin(global_invocation_id) g:vec3u) {
  let o=(g.x+p.n*g.y)*(4u*NB+1u)+4u*g.z; let q=pair(g.z); var t:mat4x4f; var e=vec4f(0.0);
  for (var k=0u;k<p.n;k++) { let c=vec3u(k,g.x,g.y); let i=cell(c); let ins=inside(c);
    if (g.z<NB) { let w=u[i+q.y*block()]; t+=outer(u[i+q.x*block()],phi[i+3u*block()]*w-0.5*lap_u(c,q.y,ins)); }
    else { let f=here(place(c)); let d=phi[i+2u*block()]; let x=avoid(d); var kin=0.0; for (var j=0u;j<KV;j++) { kin-=dot(u[i+j*block()],lap_u(c,j,ins)); } e+=vec4f(kin,d*f.x,0.5*(d-f.y)*phi[i],d*x.x); } }
  if (g.z<NB) { for (var c=0u;c<4u;c++) { part[o+c]=t[c]; } } else { part[o]=e; }
}
// red: all the electrons. green and blue: one chosen wave, where it is above zero and below.
@compute @workgroup_size(4,4,4) fn paint(@builtin(global_invocation_id) g:vec3u) { let w=wave(g); var t=0.0; for (var j=0u;j<KV;j++) { t+=dot(s.show[j],w[j]); } textureStore(pic,g,vec4f(crowd(w),select(0.0,t*t,t>0.0),select(0.0,t*t,t<0.0),0.0)); }
