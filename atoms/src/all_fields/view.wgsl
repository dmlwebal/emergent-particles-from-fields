// Draws the fields as glowing vapour, by walking a ray through the cube for every pixel. Each place glows in the colours
// of the fields that are strong there, and hides a little of what is behind it. It only reads the fields.
struct C { eye:vec4f, right:vec4f, up:vec4f, fwd:vec4f }; // w: shape of the picture, tan(fov/2), points a side, not used
@group(0) @binding(0) var<uniform> c:C;
@group(0) @binding(1) var t:texture_3d<f32>;
@group(0) @binding(2) var s:sampler;
struct V { @builtin(position) p:vec4f, @location(0) uv:vec2f };
@vertex fn vs(@builtin(vertex_index) i:u32)->V { let q=vec2f(f32((i<<1u)&2u),f32(i&2u))*2.0-1.0; return V(vec4f(q,0.0,1.0),q); }
@fragment fn fs(v:V)->@location(0) vec4f {
  let d=normalize(c.fwd.xyz+c.right.xyz*v.uv.x*c.eye.w*c.right.w+c.up.xyz*v.uv.y*c.right.w); let o=c.eye.xyz;
  let a=(vec3f(0)-o)/d; let b=(vec3f(1)-o)/d; let lo=min(a,b); let hi=max(a,b);
  let t0=max(max(lo.x,max(lo.y,lo.z)),0.0); let t1=min(hi.x,min(hi.y,hi.z));
  var col=vec3f(0); var tr=1.0; let bg=mix(vec3f(0.020,0.030,0.028),vec3f(0.040,0.062,0.055),0.5+0.5*v.uv.y);
  if (t1>t0) {
    let h=1.3/c.up.w; let j=fract(52.9829189*fract(dot(v.p.xy,vec2f(0.06711056,0.00583715)))); var q=t0+h*j;
    for (var i=0;i<1500;i++) { if (q>t1||tr<0.02) { break; }
      let f=textureSampleLevel(t,s,o+d*q,0.0); let e=f*f; let m=e.x+e.y+e.z+e.w; // quarks, leptons, Higgs, forces
      if (m>0.004) { let hue=(vec3f(1.0,0.50,0.16)*e.x+vec3f(0.14,0.68,0.95)*e.y+vec3f(0.55,0.78,0.20)*e.z+vec3f(0.56,0.36,1.0)*e.w)/m;
        let w=1.0-exp(-22.0*h*pow(m,1.4)); col+=tr*w*(hue*(0.85+0.5*min(m,1.2))+vec3f(0.30)*smoothstep(0.65,1.0,m)); tr*=1.0-0.75*w; }
      q+=h; }
    let y=o+d*t1; let g=min(y,1.0-y); let near=step(g,vec3f(0.0025)); if (near.x+near.y+near.z>1.5) { col+=tr*vec3f(0.16,0.21,0.18); }
  }
  return vec4f(pow(col+bg*tr,vec3f(0.80)),1.0);
}
