//! Runs atoms.wgsl on the graphics chip: sets the fields up, steps them, and reads the results back.
use crate::nucleus;
use bytemuck::{Pod, Zeroable};
use eframe::wgpu;

pub const BOHR: f64 = 0.529177210544; // angstrom (NIST CODATA 2022)
pub const HARTREE: f64 = 27.211386245981; // eV (NIST CODATA 2022)
const RC: f64 = 0.4; // smoothing distance at each nucleus, atomic units: 0.2 angstrom

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Uni { n: u32, same: u32, hold: u32, two: u32, dx: f32, dt: f32, rc: f32, w0: f32, dragp: f32, dragv: f32, dragn: f32, mass: f32, gap: f32, w1: f32, pad: [f32; 2] }

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind { Opposite, Same, One }

/// What the fields say. Distances in atomic units (0.529 angstrom), energies in atomic units (27.2 eV).
#[derive(Clone, Copy, Default, Debug)]
pub struct Reading { pub gap: f64, pub energy: f64, pub force: f64, pub overlap: f64, pub a: [f32; 3], pub b: [f32; 3], pub kinetic: f64, pub nuclei: f64, pub push: f64, pub exchange: f64 }

pub struct Sim {
    pub device: wgpu::Device, pub queue: wgpu::Queue, pub tex: wgpu::Texture, pub n: u32, pub dx: f64, pub kind: Kind, pub hold: bool, pub gap: f64, pub steps: u64, pub bytes: u64,
    well: [f64; 2], uni: wgpu::Buffer, u: wgpu::Buffer, v: wgpu::Buffer, part: wgpu::Buffer, state: wgpu::Buffer, back: wgpu::Buffer, bind: wgpu::BindGroup, pipes: Vec<wgpu::ComputePipeline>,
}

impl Sim {
    /// `side`: length of the cube in atomic units.
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue, n: u32, side: f64) -> Sim {
        use wgpu::BufferUsages as B;
        let c = (n as u64).pow(3);
        let buf = |size: u64, usage: B| device.create_buffer(&wgpu::BufferDescriptor { label: None, size, usage, mapped_at_creation: false });
        let uni = buf(64, B::UNIFORM | B::COPY_DST);
        let (u, v) = (buf(c * 20, B::STORAGE | B::COPY_DST), buf(c * 20, B::STORAGE | B::COPY_DST));
        let part = buf((n * n) as u64 * 112, B::STORAGE | B::COPY_SRC);
        let state = buf(144, B::STORAGE | B::COPY_SRC | B::COPY_DST);
        let line = buf(n as u64 * 112, B::STORAGE);
        let back = buf(part.size() + 144, B::MAP_READ | B::COPY_DST);
        let format = wgpu::TextureFormat::Rgba16Float;
        let tex = device.create_texture(&wgpu::TextureDescriptor { label: None, size: wgpu::Extent3d { width: n, height: n, depth_or_array_layers: n }, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D3, format, usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING, view_formats: &[] });
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry { binding, visibility: wgpu::ShaderStages::COMPUTE, ty, count: None };
        let kind = |ty| wgpu::BindingType::Buffer { ty, has_dynamic_offset: false, min_binding_size: None };
        let mut list = vec![entry(0, kind(wgpu::BufferBindingType::Uniform))];
        list.extend((1..6).map(|b| entry(b, kind(wgpu::BufferBindingType::Storage { read_only: false }))));
        list.push(entry(6, wgpu::BindingType::StorageTexture { access: wgpu::StorageTextureAccess::WriteOnly, format, view_dimension: wgpu::TextureViewDimension::D3 }));
        let bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: None, entries: &list });
        let view = tex.create_view(&Default::default());
        let mut parts: Vec<_> = [&uni, &u, &v, &part, &state, &line].iter().enumerate().map(|(i, b)| wgpu::BindGroupEntry { binding: i as u32, resource: b.as_entire_binding() }).collect();
        parts.push(wgpu::BindGroupEntry { binding: 6, resource: wgpu::BindingResource::TextureView(&view) });
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &bgl, entries: &parts });
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("atoms"), source: wgpu::ShaderSource::Wgsl(include_str!("atoms.wgsl").into()) });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(&bgl)], ..Default::default() });
        let pipes = ["kick", "drift", "addx", "addy", "addz", "energy", "paint"].iter().map(|e| device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor { label: Some(e), layout: Some(&layout), module: &module, entry_point: Some(e), compilation_options: Default::default(), cache: None })).collect();
        let bytes = 2 * u.size();
        let mut s = Sim { device: device.clone(), queue: queue.clone(), tex, n, dx: side / n as f64, kind: Kind::Opposite, hold: false, gap: 3.0, steps: 0, bytes, well: nucleus::well(RC), uni, u, v, part, state, back, bind, pipes };
        s.start(Kind::Opposite, 3.0, false);
        s
    }

    fn settings(&self) {
        let dt = 0.45 * self.dx; // the grid's own limit is 0.5
        let drag = |k: f64| (-k * dt).exp() as f32;
        let u = Uni { n: self.n, same: (self.kind == Kind::Same) as u32, hold: self.hold as u32, two: (self.kind != Kind::One) as u32, dx: self.dx as f32, dt: dt as f32, rc: RC as f32, w0: self.well[0] as f32, dragp: drag(1.2), dragv: drag(0.6), dragn: drag(0.25), mass: 12.0, gap: self.gap as f32, w1: self.well[1] as f32, pad: [0.0; 2] };
        self.queue.write_buffer(&self.uni, 0, bytemuck::bytes_of(&u));
    }

    /// Places the nuclei by hand, each with the known cloud of a lone hydrogen atom. Nothing else is given.
    pub fn start(&mut self, kind: Kind, gap: f64, hold: bool) { self.start_at(kind, gap, hold, [0.0; 3]); }
    pub fn start_at(&mut self, kind: Kind, gap: f64, hold: bool, off: [f64; 3]) {
        (self.kind, self.gap, self.hold, self.steps) = (kind, gap, hold, 0);
        let n = self.n as usize;
        let half = if kind == Kind::One { 0.0 } else { gap / 2.0 };
        let (a, b) = ([off[0] - half, off[1], off[2]], [off[0] + half, off[1], off[2]]);
        let mut u = vec![0f32; n * n * n * 5];
        let at = |i: usize| (i as f64 - 0.5 * (n as f64 - 1.0)) * self.dx;
        std::thread::scope(|t| for (z, slab) in u.chunks_mut(n * n * 5).enumerate() { t.spawn(move || for y in 0..n { for x in 0..n {
            let q = [at(x), at(y), at(z)];
            let r = |c: [f64; 3]| ((q[0] - c[0]).powi(2) + (q[1] - c[1]).powi(2) + (q[2] - c[2]).powi(2)).sqrt().max(1e-6);
            let (ra, rb) = (r(a), r(b));
            let cloud = |r: f64| ((-r).exp() / std::f64::consts::PI.sqrt()) as f32;
            let volt = |r: f64| (if r < 1e-3 { 1.0 } else { (1.0 - (-2.0 * r).exp() * (1.0 + r)) / r }) as f32;
            slab[5 * (x + n * y)..][..4].copy_from_slice(&if kind == Kind::One { [cloud(ra), 0.0, volt(ra), 0.0] } else { [cloud(ra), cloud(rb), volt(ra), volt(rb)] });
        } }); });
        self.queue.write_buffer(&self.u, 0, bytemuck::cast_slice(&u));
        let mut s = [[0f32; 4]; 9];
        for k in 0..3 { (s[0][k], s[1][k], s[6][k], s[7][k]) = (a[k] as f32, b[k] as f32, a[k] as f32, b[k] as f32); }
        (s[6][3], s[7][3]) = (1.0, 1.0);
        self.queue.write_buffer(&self.state, 0, bytemuck::cast_slice(&s));
        let mut e = self.device.create_command_encoder(&Default::default());
        e.clear_buffer(&self.v, 0, None);
        self.settings();
        self.queue.submit([e.finish()]);
        self.step(0);
    }

    fn pass(&self, e: &mut wgpu::CommandEncoder, list: &[usize]) {
        let (w, d) = (self.n / 8, self.n / 4);
        let mut p = e.begin_compute_pass(&Default::default());
        p.set_bind_group(0, &self.bind, &[]);
        for &i in list { p.set_pipeline(&self.pipes[i]); let (x, y, z) = [(w, w, d), (w, w, d), (w, w, 1), (w, 1, 1), (1, 1, 1), (w, w, 1), (w, w, d)][i]; p.dispatch_workgroups(x, y, z); }
    }

    pub fn step(&mut self, k: u32) {
        self.settings();
        let mut e = self.device.create_command_encoder(&Default::default());
        for _ in 0..k { self.pass(&mut e, &[0, 1, 2, 3, 4]); }
        self.pass(&mut e, &[6]);
        self.queue.submit([e.finish()]);
        self.steps += k as u64;
    }

    pub fn wait(&self) { let _ = self.device.poll(wgpu::PollType::wait_indefinitely()); }

    pub fn read(&self) -> Reading {
        let mut e = self.device.create_command_encoder(&Default::default());
        self.pass(&mut e, &[5]);
        e.copy_buffer_to_buffer(&self.state, 0, &self.back, 0, 144);
        e.copy_buffer_to_buffer(&self.part, 0, &self.back, 144, self.part.size());
        self.queue.submit([e.finish()]);
        self.back.slice(..).map_async(wgpu::MapMode::Read, |_| {});
        self.wait();
        let d: Vec<f32> = { let m = self.back.slice(..).get_mapped_range().expect("the graphics chip gave no answer"); bytemuck::cast_slice(&m).to_vec() };
        self.back.unmap();
        let s = |i: usize| [d[4 * i], d[4 * i + 1], d[4 * i + 2]];
        let mut t = [0f64; 4];
        for row in d[36..].chunks(28) { for k in 0..4 { t[k] += row[k] as f64; } }
        let (a, b) = (s(0), s(1));
        let two = self.kind != Kind::One;
        let d2 = [b[0] - a[0], b[1] - a[1], b[2] - a[2]].map(|x| x as f64);
        let gap = if two { d2.iter().map(|x| x * x).sum::<f64>().sqrt() } else { 0.0 };
        let (fa, fb) = (s(4), s(5));
        let force = if two { (0..3).map(|k| 0.5 * (fb[k] - fa[k]) as f64 * d2[k] / gap).sum() } else { 0.0 };
        Reading { gap, energy: t.iter().sum::<f64>() + if two { 1.0 / gap } else { 0.0 }, force, overlap: d[35] as f64, a, b, kinetic: t[0], nuclei: t[1], push: t[2], exchange: t[3] }
    }
}

/// The graphics chip without a window, for the checks.
pub fn device() -> (wgpu::Device, wgpu::Queue, String) {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let ad = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions { power_preference: wgpu::PowerPreference::HighPerformance, ..Default::default() })).expect("no graphics chip found");
    let (d, q) = pollster::block_on(ad.request_device(&wgpu::DeviceDescriptor::default())).expect("the graphics chip could not be opened");
    (d, q, format!("{} ({:?})", ad.get_info().name, ad.get_info().backend))
}
