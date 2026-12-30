// Draws the electron clouds as glowing vapour and the atoms as small beads, by walking a ray through the cube for every pixel.
struct C { eye:vec4f, right:vec4f, up:vec4f, fwd:vec4f, more:vec4f, at:array<vec4f,32>, hue:array<vec4f,32> }; // w: shape, tan(fov/2), brightness, grid on. more: points a side, atoms, one pair only, bead size
@group(0) @binding(0) var<uniform> c:C;
@group(0) @binding(1) var t:texture_3d<f32>;
@group(0) @binding(2) var s:sampler;
struct V { @builtin(position) p:vec4f, @location(0) uv:vec2f };
@vertex fn vs(@builtin(vertex_index) i:u32)->V { let q=vec2f(f32((i<<1u)&2u),f32(i&2u))*2.0-1.0; return V(vec4f(q,0.0,1.0),q); }
fn level(x:vec3f)->vec3f { return textureSampleLevel(t,s,x,0.0).xyz; }
@fragment fn fs(v:V)->@location(0) vec4f {
  let d=normalize(c.fwd.xyz+c.right.xyz*v.uv.x*c.eye.w*c.right.w+c.up.xyz*v.uv.y*c.right.w); let o=c.eye.xyz;
  let lo=min((vec3f(0)-o)/d,(vec3f(1)-o)/d); let hi=max((vec3f(0)-o)/d,(vec3f(1)-o)/d);
  let t0=max(max(lo.x,max(lo.y,lo.z)),0.0); let t1=min(hi.x,min(hi.y,hi.z));
  var col=vec3f(0); var tr=1.0; let bg=mix(vec3f(0.020,0.030,0.028),vec3f(0.040,0.062,0.055),0.5+0.5*v.uv.y);
  if (t1>t0) {
    var stop=t1; var bead=vec3f(0.0); let one=c.more.z>0.5;
    for (var a=0u;a<u32(c.more.y);a++) { let m=c.at[a].xyz-o; let k=dot(m,d); let r=c.more.w*c.at[a].w; let q=r*r-dot(m,m)+k*k; if (q>0.0) { let z=k-sqrt(q); if (z>t0&&z<stop) { stop=z; let nrm=(o+d*z-c.at[a].xyz)/r; bead=c.hue[a].xyz*(0.35+0.65*max(dot(nrm,normalize(c.up.xyz*0.8-c.fwd.xyz+c.right.xyz*0.4)),0.0)); } } }
    let h=1.3/c.more.x; let j=fract(52.9829189*fract(dot(v.p.xy,vec2f(0.06711056,0.00583715)))); var q=t0+h*j; var was=0.0;
    for (var i=0;i<400;i++) { if (q>stop||tr<0.02) { break; } let x=o+d*q; let n=level(x); let m=select(n.x*0.5,(n.y+n.z)*9.0,one);
      if (m>2e-5) { // squeezed so the faint outer cloud still shows
        let e=clamp(pow(m*2.2,0.45),0.0,1.2)*c.up.w; let k=e*e*0.11*(96.0/c.more.x);
        let hue=select(mix(vec3f(0.95,0.42,0.16),vec3f(1.0,0.86,0.62),clamp(m*3.5,0.0,1.0)),mix(vec3f(1.0,0.62,0.26),vec3f(0.30,0.80,0.92),n.z/max(n.y+n.z,1e-12)),one);
        col+=tr*hue*k; tr*=1.0-clamp(k*0.5,0.0,1.0); }
      if (c.fwd.w>0.5) { let g=level(vec3f(x.x,0.5,x.z)); let w=select(0.5*g.x,(g.y+g.z)*5.0,one); let now=x.y-0.30+0.16*min(sqrt(w),0.9); // the grid sinks where the electrons are thickest, through the middle of the cube
        if (now*was<0.0) { let z=x-d*h*now/(now-was); let e=abs(fract(z.xz*c.more.x/4.0+0.5)-0.5); let l=smoothstep(0.10,0.03,min(e.x,e.y)); col+=tr*vec3f(0.55,0.72,0.66)*l*0.30; tr*=1.0-0.2*l; } was=now; }
      q+=h; }
    if (stop<t1) { col+=tr*bead; tr=0.0; }
    let y=o+d*t1; let g=min(y,1.0-y); let near=step(g,vec3f(0.0025)); if (near.x+near.y+near.z>1.5) { col+=tr*vec3f(0.16,0.21,0.18); }
  }
  return vec4f(pow(col+bg*tr,vec3f(0.80)),1.0);
}
