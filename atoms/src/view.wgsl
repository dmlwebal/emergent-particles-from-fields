// Draws the two electron clouds as glowing vapour, by walking a ray through the cube for every pixel.
struct C { eye:vec4f, right:vec4f, up:vec4f, fwd:vec4f, a:vec4f, b:vec4f }; // w: shape, tan(fov/2), brightness, grid on, nodes, second atom on
@group(0) @binding(0) var<uniform> c:C;
@group(0) @binding(1) var t:texture_3d<f32>;
@group(0) @binding(2) var s:sampler;
struct V { @builtin(position) p:vec4f, @location(0) uv:vec2f };
@vertex fn vs(@builtin(vertex_index) i:u32)->V { let q=vec2f(f32((i<<1u)&2u),f32(i&2u))*2.0-1.0; return V(vec4f(q,0.0,1.0),q); }
fn level(x:vec3f)->vec2f { return textureSampleLevel(t,s,x,0.0).xy; }
fn dot_of(o:vec3f,d:vec3f,q:vec3f)->f32 { let k=max(dot(q-o,d),0.0); let r=length(o+d*k-q); return exp(-r*r*60000.0)+0.25*exp(-r*r*4000.0); }
@fragment fn fs(v:V)->@location(0) vec4f {
  let d=normalize(c.fwd.xyz+c.right.xyz*v.uv.x*c.eye.w*c.right.w+c.up.xyz*v.uv.y*c.right.w); let o=c.eye.xyz;
  let lo=min((vec3f(0)-o)/d,(vec3f(1)-o)/d); let hi=max((vec3f(0)-o)/d,(vec3f(1)-o)/d);
  let t0=max(max(lo.x,max(lo.y,lo.z)),0.0); let t1=min(hi.x,min(hi.y,hi.z));
  var col=vec3f(0); var tr=1.0; let bg=mix(vec3f(0.020,0.030,0.028),vec3f(0.040,0.062,0.055),0.5+0.5*v.uv.y);
  if (t1>t0) {
    let h=1.5/c.a.w; let j=fract(52.9829189*fract(dot(v.p.xy,vec2f(0.06711056,0.00583715)))); var q=t0+h*j; var was=0.0;
    for (var i=0;i<240;i++) { if (q>t1||tr<0.02) { break; } let x=o+d*q; let n=level(x); let m=n.x+n.y;
      if (m>1e-5) { // brightness follows the share of the electron, squeezed so the faint outer cloud still shows
        let e=clamp(pow(m*3.2,0.42),0.0,1.3)*c.up.w; let k=e*e*0.085; let hue=mix(vec3f(1.0,0.62,0.26),vec3f(0.30,0.80,0.92),n.y/m);
        let ring=1.0+0.35*smoothstep(0.82,1.0,cos(6.2831853*log2(m)*0.5)); // one faint contour each time the cloud thins four-fold
        col+=tr*hue*k*ring; tr*=1.0-clamp(k*0.55,0.0,1.0); }
      if (c.fwd.w>0.5) { let g=level(vec3f(x.x,0.5,x.z)); let now=x.y-0.34+0.20*sqrt(g.x+g.y); // the grid sinks where an electron is most likely to be
        if (now*was<0.0) { let z=x-d*h*now/(now-was); let e=abs(fract(z.xz*c.a.w/4.0+0.5)-0.5); let l=smoothstep(0.10,0.03,min(e.x,e.y)); col+=tr*vec3f(0.55,0.72,0.66)*l*0.6; tr*=1.0-0.35*l; } was=now; }
      q+=h; }
    let y=o+d*t1; let g=min(y,1.0-y); let near=step(g,vec3f(0.0025)); if (near.x+near.y+near.z>1.5) { col+=tr*vec3f(0.16,0.21,0.18); }
    col+=vec3f(1.0,0.97,0.9)*(dot_of(o,d,c.a.xyz)+c.b.w*dot_of(o,d,c.b.xyz));
  }
  return vec4f(pow(col+bg*tr,vec3f(0.80)),1.0);
}
