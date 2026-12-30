//! Turns the fields into a picture. Works with or without a window, at any size.
use crate::sim::{Group, Reading, Sim, LIST};
use eframe::wgpu;

/// Which fields to look at.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Seen { All, Only(Group), One(usize) }

/// How brightly each of the four colours is drawn: only what stands out above the average, up to the strongest place.
#[derive(Default)]
pub struct Light { gain: [f64; 4], base: [f64; 4] }
impl Light {
    pub fn choose(sim: &mut Sim, seen: Seen) {
        for (k, f) in LIST.iter().enumerate() {
            let c = match f.group { Group::Quark => 0, Group::Lepton => 1, Group::Higgs => 2, Group::Force => 3 };
            sim.pick[k] = [0.0; 4];
            if seen == Seen::All || seen == Seen::Only(f.group) || seen == Seen::One(k) { sim.pick[k][c] = 1.0; }
        }
    }
    /// `ease`: how far to move towards the new level each time. `fresh`: jump straight there. `leap`: also jump when the
    /// level has moved by more than this part of the range.
    pub fn set(&mut self, sim: &mut Sim, r: &Reading, bright: f32, ease: f64, leap: f64, fresh: bool) {
        for c in 0..4 {
            let gap = r.top[c] - r.mean[c];
            let (want, low) = (if gap > 1e-14 { 1.2 / gap } else { 0.0 }, r.mean[c] + 0.2 * gap);
            if fresh || self.gain[c] == 0.0 || want == 0.0 || (low - self.base[c]).abs() > leap * gap { self.gain[c] = want; self.base[c] = low; }
            else { self.gain[c] *= (want / self.gain[c]).powf(ease); self.base[c] += (low - self.base[c]) * ease; }
            sim.gain[c] = (self.gain[c] * 10f64.powf(bright as f64)) as f32;
            sim.base[c] = self.base[c] as f32;
        }
    }
}

/// Where the picture is taken from: always looking at the middle of the cube.
#[derive(Clone, Copy)]
pub struct Camera { pub turn: f32, pub tilt: f32, pub far: f32 }

pub struct Painter { pipe: wgpu::RenderPipeline, uni: wgpu::Buffer, samp: wgpu::Sampler, bind: wgpu::BindGroup }
impl Painter {
    pub fn new(d: &wgpu::Device, sim: &Sim) -> Painter {
        let module = d.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("view"), source: wgpu::ShaderSource::Wgsl(include_str!("view.wgsl").into()) });
        let pipe = d.create_render_pipeline(&wgpu::RenderPipelineDescriptor { label: None, layout: None, vertex: wgpu::VertexState { module: &module, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[] }, primitive: Default::default(), depth_stencil: None, multisample: Default::default(), fragment: Some(wgpu::FragmentState { module: &module, entry_point: Some("fs"), compilation_options: Default::default(), targets: &[Some(wgpu::TextureFormat::Rgba8Unorm.into())] }), multiview_mask: None, cache: None });
        let uni = d.create_buffer(&wgpu::BufferDescriptor { label: None, size: 64, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let samp = d.create_sampler(&wgpu::SamplerDescriptor { mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, ..Default::default() });
        let bind = join(d, &pipe, &uni, &samp, sim);
        Painter { pipe, uni, samp, bind }
    }
    /// Points the painter at a new cube.
    pub fn attach(&mut self, d: &wgpu::Device, sim: &Sim) { self.bind = join(d, &self.pipe, &self.uni, &self.samp, sim); }

    pub fn draw(&self, sim: &Sim, view: &wgpu::TextureView, size: [u32; 2], cam: Camera) {
        let (sy, cy, sp, cp) = (cam.turn.sin(), cam.turn.cos(), cam.tilt.sin(), cam.tilt.cos());
        let f = [sy * cp, -sp, cy * cp];
        let up = [sp * sy, cp, sp * cy];
        let v = [0.5 - f[0] * cam.far, 0.5 - f[1] * cam.far, 0.5 - f[2] * cam.far, size[0] as f32 / size[1] as f32, cy, 0.0, -sy, 0.42, up[0], up[1], up[2], sim.n as f32, f[0], f[1], f[2], 0.0];
        sim.queue.write_buffer(&self.uni, 0, bytemuck::cast_slice(&v));
        let mut e = sim.device.create_command_encoder(&Default::default());
        { let mut p = e.begin_render_pass(&wgpu::RenderPassDescriptor { color_attachments: &[Some(wgpu::RenderPassColorAttachment { view, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store } })], ..Default::default() }); p.set_pipeline(&self.pipe); p.set_bind_group(0, &self.bind, &[]); p.draw(0..3, 0..1); }
        sim.queue.submit([e.finish()]);
    }
}

fn join(d: &wgpu::Device, pipe: &wgpu::RenderPipeline, uni: &wgpu::Buffer, samp: &wgpu::Sampler, sim: &Sim) -> wgpu::BindGroup {
    d.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &pipe.get_bind_group_layout(0), entries: &[wgpu::BindGroupEntry { binding: 0, resource: uni.as_entire_binding() }, wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&sim.tex.create_view(&Default::default())) }, wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(samp) }] })
}
