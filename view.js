// Draws the grid as glowing vapour. It only reads the fields; it never changes them.
(function () {
'use strict';
const WGSL = `
struct C { eye:vec4f, right:vec4f, up:vec4f, fwd:vec4f, k:vec4f, g:vec4f }; // k: aspect, tan(fov/2), nodes, haze
@group(0) @binding(0) var<uniform> c:C;
@group(0) @binding(1) var t:texture_3d<f32>;
@group(0) @binding(2) var s:sampler;
@group(0) @binding(3) var b3:texture_3d<f32>; // slope of the dip in spacetime, and the dip
struct V { @builtin(position) p:vec4f, @location(0) uv:vec2f };
@vertex fn vs(@builtin(vertex_index) i:u32)->V { let q=vec2f(f32((i<<1u)&2u),f32(i&2u))*2.0-1.0; return V(vec4f(q,0,1),q); }
fn dens(x:vec3f)->f32 { let v=textureSampleLevel(t,s,x,0.0); return v.r+v.g; }
@fragment fn fs(v:V)->@location(0) vec4f {
  let d=normalize(c.fwd.xyz+c.right.xyz*v.uv.x*c.k.x*c.k.y+c.up.xyz*v.uv.y*c.k.y); let o=c.eye.xyz;
  let a=(vec3f(0)-o)/d; let b=(vec3f(1)-o)/d; let lo=min(a,b); let hi=max(a,b);
  let t0=max(max(lo.x,max(lo.y,lo.z)),0.0); let t1=min(hi.x,min(hi.y,hi.z));
  var col=vec3f(0); var tr=1.0; let bg=mix(vec3f(0.020,0.030,0.028),vec3f(0.040,0.062,0.055),0.5+0.5*v.uv.y);
  if (t1>t0) {
    let h=1.3/c.k.z; let j=fract(52.9829189*fract(dot(v.p.xy,vec2f(0.06711056,0.00583715)))); var q=t0+h*j; var x=o+d*q; var dir=d; var was=0.0;
    for (var i=0;i<240;i++) { if (q>t1||tr<0.02) { break; }
      let f=textureSampleLevel(t,s,x,0.0); let m=f.r+f.g;
      let body=smoothstep(0.22,0.6,m); let mist=m*m*0.02; let haze=f.b*f.b*0.118*c.k.w; let glow=f.a*f.a*0.045*c.eye.w;
      var e=vec3f(0.52,0.60,0.30)*haze+vec3f(0.56,0.42,1.0)*glow;
      if (m>0.02) {
        let hue=mix(vec3f(1.0,0.62,0.26),vec3f(0.30,0.80,0.92),f.g/(m+1e-4)); var li=0.75;
        if (body>0.02) { let r=1.5/c.k.z; let n=vec3f(dens(x+vec3f(r,0,0))-dens(x-vec3f(r,0,0)),dens(x+vec3f(0,r,0))-dens(x-vec3f(0,r,0)),dens(x+vec3f(0,0,r))-dens(x-vec3f(0,0,r)));
          let nn=-n/(length(n)+1e-4); li=0.30+0.75*max(dot(nn,normalize(vec3f(0.4,0.8,-0.3))),0.0)+0.35*pow(1.0-abs(dot(nn,d)),3.0); }
        e+=hue*(body*0.17*li+mist)+vec3f(1.0,0.95,0.85)*smoothstep(0.75,1.0,m)*0.05; }
      col+=tr*e; tr*=1.0-clamp(body*0.16+haze*0.3+mist*0.3,0.0,1.0); q+=h;
      if (c.g.x>0.0) { let b=textureSampleLevel(b3,s,x,0.0); // light follows the curved spacetime: it turns by twice the slope
        if (c.g.y>0.0) { let now=x.y-0.36-c.g.y*b.w; if (now*was<0.0) { let e=abs(fract(x.xz*20.0+0.5)-0.5); let l=smoothstep(0.10,0.03,min(e.x,e.y)); col+=tr*vec3f(0.55,0.72,0.66)*(l*0.75+0.03); tr*=1.0-0.45*l; } was=now; }
        dir=normalize(dir-2.0*b.xyz*h); }
      x+=dir*h; if (any(x<vec3f(-0.01))||any(x>vec3f(1.01))) { break; } }
    let y=o+d*t1; let g=min(y,1.0-y); let near=step(g,vec3f(0.0025)); if (near.x+near.y+near.z>1.5) { col+=tr*vec3f(0.16,0.21,0.18); }
  }
  return vec4f(pow(col+bg*tr,vec3f(0.80)),1);
}`;
function create(device, canvas, sim, paint) {   // paint: another way of colouring what the ray passes through
  const ctx = canvas.getContext('webgpu'), format = navigator.gpu.getPreferredCanvasFormat(); ctx.configure({ device, format, alphaMode: 'opaque' });
  const module = device.createShaderModule({ code: paint ? WGSL.replace(/let f=textureSampleLevel[\s\S]*?q\+=h;/, () => paint + ' q+=h;') : WGSL });
  const pl = device.createRenderPipeline({ layout: 'auto', vertex: { module, entryPoint: 'vs' }, fragment: { module, entryPoint: 'fs', targets: [{ format }] } });
  const uni = device.createBuffer({ size: 96, usage: GPUBufferUsage.UNIFORM | GPUBufferUsage.COPY_DST });
  const samp = device.createSampler({ magFilter: 'linear', minFilter: 'linear', addressModeU: 'clamp-to-edge', addressModeV: 'clamp-to-edge', addressModeW: 'clamp-to-edge' });
  const bind = device.createBindGroup({ layout: pl.getBindGroupLayout(0), entries: [{ binding: 0, resource: { buffer: uni } }, { binding: 1, resource: sim.tex.createView() }, { binding: 2, resource: samp }, { binding: 3, resource: sim.tex2.createView() }] });
  const cam = { eye: [0.5, 0.62, -0.95], yaw: 0, pitch: -0.09, haze: 1, glow: 0.5, sheet: true, dip: 0 }, T = Math.tan(0.5);
  const axes = () => { const { yaw: y, pitch: p } = cam, f = [Math.sin(y) * Math.cos(p), Math.sin(p), Math.cos(y) * Math.cos(p)], r = [Math.cos(y), 0, -Math.sin(y)];
    return { f, r, u: [f[1] * r[2] - f[2] * r[1], f[2] * r[0] - f[0] * r[2], f[0] * r[1] - f[1] * r[0]] }; };
  const dot = (a, b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
  return { cam, axes,
    draw() { const { f, r, u } = axes(), asp = canvas.width / canvas.height; device.queue.writeBuffer(uni, 0, new Float32Array([...cam.eye, cam.glow, ...r, 0, ...u, 0, ...f, 0, asp, T, sim.cfg.n, cam.haze, sim.cfg.link && sim.cfg.boost > 0 ? 1 : 0, cam.sheet ? 0.22 / Math.max(Math.abs(cam.dip), 0.02) : 0, 0, 0]));
      const e = device.createCommandEncoder(), p = e.beginRenderPass({ colorAttachments: [{ view: ctx.getCurrentTexture().createView(), loadOp: 'clear', storeOp: 'store' }] });
      p.setPipeline(pl); p.setBindGroup(0, bind); p.draw(3); p.end(); device.queue.submit([e.finish()]); },
    project(pos) { const { f, r, u } = axes(), d = pos.map((v, i) => v - cam.eye[i]), z = dot(d, f), asp = canvas.width / canvas.height; if (z < 0.03) return null;
      return [0.5 + 0.5 * dot(d, r) / (z * T * asp), 0.5 - 0.5 * dot(d, u) / (z * T), z]; } };
}
window.QView = { create };
})();
