//! Runs several.wgsl on the graphics chip: sets the fields up, steps them, and reads the results back.
use crate::{elements::{Atoms, TABLE}, nucleus::erf, predict::{levels, M}};
use bytemuck::{Pod, Zeroable};
use eframe::wgpu;
use std::f64::consts::PI;

pub const BOHR: f64 = 0.529177210544; // angstrom (NIST CODATA 2022)
pub const HARTREE: f64 = 27.211386245981; // eV (NIST CODATA 2022)
pub const WIDE: f64 = 0.6; // width of the smooth charge standing in for each core in the electric field
pub const SETTLE: u64 = 300; // steps the electrons get to settle before the atoms are let go

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Uni { n: u32, atoms: u32, hold: u32, reach: u32, h: f32, dt: f32, dragp: f32, dragv: f32, dragn: f32, mass: f32, wide: f32, pad: f32 }

#[derive(Clone, Default, Debug)]
pub struct Reading { /// Places and pulls, atomic units.
    pub at: Vec<[f64; 3]>, pub force: Vec<[f64; 3]>, pub energy: f64, /// movement, cores, electric, avoidance, extra push, cores against each other
    pub parts: [f64; 6], pub levels: Vec<f64>, }

pub struct Sim {
    pub device: wgpu::Device, pub queue: wgpu::Queue, pub tex: wgpu::Texture, pub n: u32, pub h: f64, pub hold: bool, pub steps: u64, pub bytes: u64, pub atoms: Atoms, pub k: usize, pub show: usize,
    kv: usize, uni: wgpu::Buffer, u: wgpu::Buffer, v: wgpu::Buffer, phi: wgpu::Buffer, part: wgpu::Buffer, state: wgpu::Buffer, back: wgpu::Buffer, bind: wgpu::BindGroup, pipes: Vec<wgpu::ComputePipeline>, shapes: M,
}

const PASSES: [&str; 12] = ["feel", "kick", "drift", "addx", "addy", "addz", "pauli", "turn", "near", "pull", "energy", "paint"];

/// What the chip must be asked for: everything it can give, so large cubes fit.
pub fn wish(ad: &wgpu::Adapter) -> wgpu::DeviceDescriptor<'static> { wgpu::DeviceDescriptor { required_limits: ad.limits(), ..Default::default() } }

/// A cube with room to spare around these atoms: points along each side, and its length in angstroms. Fluorine's core is
/// so narrow that it needs its points closer together.
pub fn room(atoms: &Atoms) -> (u32, f64) {
    let far = atoms.iter().flat_map(|a| a.1).fold(0f64, |m, x| m.max(x.abs()));
    let (n, side) = if far <= 1.5 { (80, 8.0) } else { (96, 10.0) };
    (if atoms.iter().any(|a| TABLE[a.0].name == "F") { n / 5 * 7 / 8 * 8 } else { n }, side)
}

/// Bytes of the largest single field for this cube, to compare with what the chip allows.
pub fn largest(atoms: &Atoms, n: u32) -> u64 { let e: f64 = atoms.iter().map(|a| TABLE[a.0].charge).sum(); (n as u64).pow(3) * 16 * (e as u64).div_ceil(8) }

impl Sim {
    /// `side`: length of the cube, atomic units. Atoms in angstroms.
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue, n: u32, side: f64, atoms: &Atoms, hold: bool) -> Sim {
        use wgpu::BufferUsages as B;
        let k = (atoms.iter().map(|a| TABLE[a.0].charge).sum::<f64>() / 2.0) as usize;
        let kv = k.div_ceil(4);
        let nb = kv * (kv + 1) / 2;
        let h = side / n as f64;
        let c = (n as u64).pow(3);
        let buf = |size: usize, usage: B| device.create_buffer(&wgpu::BufferDescriptor { label: None, size: size as u64, usage, mapped_at_creation: false });
        let (st, src, dst) = (B::STORAGE, B::COPY_SRC, B::COPY_DST);
        let uni = buf(48, B::UNIFORM | dst);
        let (u, v) = (buf(c as usize * 16 * kv, st | dst | src), buf(c as usize * 16 * kv, st | dst));
        let phi = buf(c as usize * 16, st | dst | src);
        let nn = (n * n) as usize;
        let part = buf(nn * 16 * (4 * nb + 1), st | src);
        let state = buf(16 * (160 + 33 * kv + 4 * kv * kv), st | src | dst);
        let line = buf((n as usize + 1) * 64 * nb, st | src);
        let reach = (5.5 * WIDE / h).ceil() as usize;
        let tug = buf(16 * atoms.len() * (2 * reach + 1) * (4 * kv + 1), st);
        let back = buf((part.size() + state.size() + line.size()) as usize, B::MAP_READ | dst);
        let format = wgpu::TextureFormat::Rgba16Float;
        let tex = device.create_texture(&wgpu::TextureDescriptor { label: None, size: wgpu::Extent3d { width: n, height: n, depth_or_array_layers: n }, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D3, format, usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING, view_formats: &[] });
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry { binding, visibility: wgpu::ShaderStages::COMPUTE, ty, count: None };
        let kind = |ty| wgpu::BindingType::Buffer { ty, has_dynamic_offset: false, min_binding_size: None };
        let mut list = vec![entry(0, kind(wgpu::BufferBindingType::Uniform))];
        list.extend((1..8).map(|b| entry(b, kind(wgpu::BufferBindingType::Storage { read_only: false }))));
        list.push(entry(8, wgpu::BindingType::StorageTexture { access: wgpu::StorageTextureAccess::WriteOnly, format, view_dimension: wgpu::TextureViewDimension::D3 }));
        let bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: None, entries: &list });
        let view = tex.create_view(&Default::default());
        let mut parts: Vec<_> = [&uni, &u, &v, &phi, &part, &state, &line, &tug].iter().enumerate().map(|(i, b)| wgpu::BindGroupEntry { binding: i as u32, resource: b.as_entire_binding() }).collect();
        parts.push(wgpu::BindGroupEntry { binding: 8, resource: wgpu::BindingResource::TextureView(&view) });
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &bgl, entries: &parts });
        let code = include_str!("several.wgsl").replace("@KV@", &kv.to_string()).replace("@K@", &k.to_string()).replace("@NB@", &nb.to_string());
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("several"), source: wgpu::ShaderSource::Wgsl(code.into()) });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(&bgl)], ..Default::default() });
        let pipes = PASSES.iter().map(|e| device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor { label: Some(e), layout: Some(&layout), module: &module, entry_point: Some(e), compilation_options: Default::default(), cache: None })).collect();
        let bytes = [&u, &v, &phi, &part, &state, &line, &tug, &back].iter().map(|b| b.size()).sum::<u64>() + c * 8;
        let mut s = Sim { device: device.clone(), queue: queue.clone(), tex, n, h, hold, steps: 0, bytes, atoms: atoms.clone(), k, show: 0, kv, uni, u, v, phi, part, state, back, bind, pipes, shapes: vec![] };
        s.start();
        s
    }

    fn settings(&self, hold: bool) {
        let dt = 0.40 * self.h; // the grid's own limit is 0.45
        let drag = |k: f64| (-k * dt).exp() as f32;
        // The electron clouds and the electric field answer each other with a delay. Too little drag and that echo grows until
        // the molecule shakes apart; the larger the molecule, the more it takes. Benzene (15 pairs) fails at 0.6 and is steady at 1.2.
        let calm = drag(if self.k > 15 { 2.0 } else { 1.2 });
        let u = Uni { n: self.n, atoms: self.atoms.len() as u32, hold: hold as u32, reach: (5.5 * WIDE / self.h).ceil() as u32, h: self.h as f32, dt: dt as f32, dragp: calm, dragv: calm, dragn: drag(0.06), mass: 5.0, wide: WIDE as f32, pad: 0.0 };
        self.queue.write_buffer(&self.uni, 0, bytemuck::bytes_of(&u));
    }

    /// Puts the atoms at their starting places. The electron waves start as random mixtures of simple bumps on the atoms,
    /// so nothing about a molecule is given.
    pub fn start(&mut self) {
        let (n, kv, k) = (self.n as usize, self.kv, self.k);
        let h = self.h;
        let at: Vec<[f64; 3]> = self.atoms.iter().map(|a| a.1.map(|x| x / BOHR)).collect();
        // Bumps: one round one on each atom, and three two-lobed ones on each atom past helium.
        let mut bumps: Vec<(usize, usize, f64)> = vec![];
        for (i, a) in self.atoms.iter().enumerate() { let z = TABLE[a.0].charge; let wide = [1.0, 0.8, 1.6, 1.0, 0.9, 0.8, 0.7][a.0]; for l in 0..if z > 2.5 { 4 } else { 1 } { bumps.push((i, l, wide)); } }
        let mut seed = 20261230u64;
        let mut dice = || { seed ^= seed << 13; seed ^= seed >> 7; seed ^= seed << 17; (seed >> 11) as f64 / (1u64 << 53) as f64 - 0.5 };
        let mix: M = (0..k).map(|_| bumps.iter().map(|b| dice() * if b.1 == 0 { 1.6 } else { 1.0 }).collect()).collect();
        let place = |i: usize| (i as f64 - 0.5 * (n as f64 - 1.0)) * h;
        let mut u = vec![0f32; n * n * n * 4 * kv];
        let mut phi = vec![0f32; 4 * n * n * n];
        let (at, bumps, mix) = (&at, &bumps, &mix);
        let atoms = &self.atoms;
        let next = std::sync::Mutex::new(u.chunks_mut(n * n * 4 * kv).zip(phi[..n * n * n].chunks_mut(n * n)).enumerate());
        let sums: Vec<M> = std::thread::scope(|t| { let hands: Vec<_> = (0..std::thread::available_parallelism().map_or(4, |x| x.get())).map(|_| t.spawn(|| {
            let mut s = vec![vec![0f64; k]; k];
            loop { let Some((z, (a, b))) = next.lock().unwrap().next() else { return s; };
                for y in 0..n { for x in 0..n { let q = [place(x), place(y), place(z)]; let i = x + n * y;
                    let mut w = vec![0f64; k];
                    for (m, g) in bumps.iter().enumerate() { let d: Vec<f64> = (0..3).map(|c| q[c] - at[g.0][c]).collect(); let r2: f64 = d.iter().map(|v| v * v).sum(); let e = (-0.5 * r2 / (g.2 * g.2)).exp(); if e < 1e-9 { continue; } let e = if g.1 == 0 { e } else { e * d[g.1 - 1] / g.2 * 1.4 }; for j in 0..k { w[j] += mix[j][m] * e; } }
                    for i in 0..k { for j in 0..=i { s[i][j] += w[i] * w[j]; } }
                    for j in 0..k { a[i * 4 * kv + j] = w[j] as f32; }
                    let mut p = 0.0; // each atom's electrons as a round cloud, less its core
                    for (c, at) in atoms.iter().zip(at) { let r = (0..3).map(|c| (q[c] - at[c]).powi(2)).sum::<f64>().sqrt().max(1e-4); let f = |w: f64| erf(r / (w * 2f64.sqrt())) / r; p += TABLE[c.0].charge * (f(1.0) - f(WIDE)); }
                    b[i] = p as f32;
                } } }
        })).collect(); hands.into_iter().map(|h| h.join().unwrap()).collect() });
        // Make the waves different from each other and worth one each.
        let s: M = (0..k).map(|i| (0..k).map(|j| sums.iter().map(|m| m[i.max(j)][i.min(j)]).sum::<f64>() * h.powi(3)).collect()).collect();
        let (e, vec) = levels(&s);
        let x: M = (0..k).map(|i| (0..k).map(|j| (0..k).map(|m| vec[i][m] * vec[j][m] / e[m].max(1e-12).sqrt()).sum()).collect()).collect();
        for w in u.chunks_mut(4 * kv) { if w.iter().all(|v| *v == 0.0) { continue; } let o: Vec<f32> = (0..k).map(|i| (0..k).map(|j| x[i][j] * w[j] as f64).sum::<f64>() as f32).collect(); w[..k].copy_from_slice(&o); }
        for j in 0..kv { let b: Vec<[f32; 4]> = u.chunks(4 * kv).map(|w| [w[4 * j], w[4 * j + 1], w[4 * j + 2], w[4 * j + 3]]).collect(); self.queue.write_buffer(&self.u, (j * b.len() * 16) as u64, bytemuck::cast_slice(&b)); }
        self.queue.write_buffer(&self.phi, 0, bytemuck::cast_slice(&phi));
        let mut s = vec![[0f32; 4]; 160 + 33 * kv + 4 * kv * kv];
        for (i, (a, q)) in self.atoms.iter().zip(at).enumerate() { let t = &TABLE[a.0]; for c in 0..3 { s[i][c] = q[c] as f32; } s[96 + i] = [t.charge as f32, t.smooth as f32, t.round as f32, t.extra as f32]; s[128 + i] = t.poly.map(|v| v as f32); }
        for i in 0..4 * kv { s[160 + 32 * kv + i * kv + i / 4][i % 4] = 1.0; }
        self.queue.write_buffer(&self.state, 0, bytemuck::cast_slice(&s));
        let mut e = self.device.create_command_encoder(&Default::default());
        e.clear_buffer(&self.v, 0, None);
        self.settings(true);
        self.pass(&mut e, &[3, 4, 5, 6, 7, 8, 9, 11]);
        self.queue.submit([e.finish()]);
        (self.steps, self.shapes) = (0, vec![]);
    }

    fn pass(&self, e: &mut wgpu::CommandEncoder, list: &[usize]) {
        let (w, d) = (self.n / 8, self.n / 4);
        let nb = (self.kv * (self.kv + 1) / 2) as u32;
        let slices = (2 * (5.5 * WIDE / self.h).ceil() as u32 + 1).div_ceil(8);
        let mut p = e.begin_compute_pass(&Default::default());
        p.set_bind_group(0, &self.bind, &[]);
        for &i in list { p.set_pipeline(&self.pipes[i]); let (x, y, z) = [(d, d, d), (d, d, d), (d, d, d), (w, w, nb), (w, nb, 1), (nb, 1, 1), (1, 1, 1), (d, d, d), (slices, self.atoms.len() as u32, 1), (1, 1, 1), (w, w, nb + 1), (d, d, d)][i]; p.dispatch_workgroups(x, y, z); }
    }

    /// Milliseconds each pass takes.
    pub fn speed(&self) -> Vec<(&'static str, f64)> {
        self.settings(true);
        (0..PASSES.len()).map(|i| { let mut t = std::time::Instant::now(); for k in 0..11 { if k == 1 { self.wait(); t = std::time::Instant::now(); } let mut e = self.device.create_command_encoder(&Default::default()); self.pass(&mut e, &[i]); self.queue.submit([e.finish()]); } self.wait(); (PASSES[i], t.elapsed().as_secs_f64() * 100.0) }).collect()
    }

    /// Whether the electrons are still being given time to settle.
    pub fn settling(&self) -> bool { self.steps < SETTLE }

    pub fn step(&mut self, k: u32) {
        self.settings(self.hold || self.settling());
        let mut e = self.device.create_command_encoder(&Default::default());
        for _ in 0..k { self.pass(&mut e, &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9]); }
        self.queue.submit([e.finish()]);
        self.steps += k as u64;
    }

    /// Fills the picture: all the electrons, and one pair (`show`, counted from 1, lowest energy first).
    pub fn paint(&self) {
        let mut c = vec![0f32; 4 * self.kv];
        if self.show > 0 && self.show <= self.shapes.len() { for i in 0..self.k { c[i] = self.shapes[i][self.show - 1] as f32; } }
        self.queue.write_buffer(&self.state, 16 * (160 + 32 * self.kv + 4 * self.kv * self.kv) as u64, bytemuck::cast_slice(&c));
        let mut e = self.device.create_command_encoder(&Default::default());
        self.pass(&mut e, &[11]);
        self.queue.submit([e.finish()]);
    }

    pub fn wait(&self) { let _ = self.device.poll(wgpu::PollType::wait_indefinitely()); }

    fn fetch(&self, mut e: wgpu::CommandEncoder, from: &[&wgpu::Buffer]) -> Vec<f32> {
        let mut o = 0;
        for b in from { e.copy_buffer_to_buffer(b, 0, &self.back, o, b.size()); o += b.size(); }
        self.queue.submit([e.finish()]);
        self.back.slice(..o).map_async(wgpu::MapMode::Read, |_| {});
        self.wait();
        let d = { let m = self.back.slice(..o).get_mapped_range().expect("the graphics chip gave no answer"); bytemuck::cast_slice(&m).to_vec() };
        self.back.unmap();
        d
    }

    /// A symmetric table of waves by waves from its stored blocks.
    fn table(&self, d: &[f64]) -> M {
        let (k, kv) = (self.k, self.kv);
        let mut m = vec![vec![0.0; k]; k];
        let mut c = 0;
        for a in 0..kv { for b in a..kv { for q in 0..4 { for r in 0..4 { let (i, j) = (4 * a + r, 4 * b + q); if i < k && j < k { let v = d[16 * c + 4 * q + r] * self.h.powi(3); m[i][j] = v; if a != b { m[j][i] = v; } } } } c += 1; } }
        m
    }

    pub fn read(&mut self) -> Reading {
        let kv = self.kv;
        let nb = kv * (kv + 1) / 2;
        let mut e = self.device.create_command_encoder(&Default::default());
        self.pass(&mut e, &[10]);
        let d = self.fetch(e, &[&self.state, &self.part]);
        let (s, rows) = d.split_at(self.state.size() as usize / 4);
        let mut t = vec![0f64; 16 * nb + 4];
        for r in rows.chunks(16 * nb + 4) { for (a, b) in t.iter_mut().zip(r) { *a += *b as f64; } }
        let v3 = self.h.powi(3);
        let mut ham = self.table(&t);
        let count = self.atoms.len();
        let at: Vec<[f64; 3]> = (0..count).map(|a| [0, 1, 2].map(|c| s[4 * a + c] as f64)).collect();
        let force = (0..count).map(|a| [0, 1, 2].map(|c| s[4 * (64 + a) + c] as f64)).collect();
        let mut parts = [t[16 * nb] * v3, t[16 * nb + 1] * v3, t[16 * nb + 2] * v3, t[16 * nb + 3] * v3, 0.0, 0.0];
        for a in 0..count {
            let (el, b) = (&TABLE[self.atoms[a].0], &s[4 * (160 + a * kv)..]);
            for i in 0..self.k { parts[4] += 2.0 * el.extra * (b[i] as f64).powi(2); for j in 0..self.k { ham[i][j] += el.extra * b[i] as f64 * b[j] as f64; } }
            parts[5] -= el.charge.powi(2) / (2.0 * PI.sqrt() * WIDE);
            for o in 0..a { let r = (0..3).map(|c| (at[a][c] - at[o][c]).powi(2)).sum::<f64>().sqrt(); parts[5] += el.charge * TABLE[self.atoms[o].0].charge / r * (1.0 - erf(r / (2.0 * WIDE))); }
        }
        for i in 0..self.k { for j in 0..i { let m = 0.5 * (ham[i][j] + ham[j][i]); (ham[i][j], ham[j][i]) = (m, m); } }
        let (lv, shapes) = levels(&ham);
        self.shapes = shapes;
        Reading { at, force, energy: parts.iter().sum(), parts, levels: lv }
    }

    /// The worst error in "every wave is different and worth one", worked out here in 64-bit from the raw field. Slow.
    pub fn overlap_error(&self) -> f64 {
        let b = self.device.create_buffer(&wgpu::BufferDescriptor { label: None, size: self.u.size(), usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let mut e = self.device.create_command_encoder(&Default::default());
        e.copy_buffer_to_buffer(&self.u, 0, &b, 0, self.u.size());
        self.queue.submit([e.finish()]);
        b.slice(..).map_async(wgpu::MapMode::Read, |_| {});
        self.wait();
        let m = b.slice(..).get_mapped_range().expect("the graphics chip gave no answer");
        let u: &[f32] = bytemuck::cast_slice(&m);
        let k = self.k;
        let mut o = vec![vec![0f64; k]; k];
        let c = u.len() / 4 / self.kv;
        for i in 0..k { for j in 0..=i { let (a, b) = (&u[i / 4 * c * 4..][..4 * c], &u[j / 4 * c * 4..][..4 * c]); o[i][j] = a.chunks_exact(4).zip(b.chunks_exact(4)).map(|(a, b)| a[i % 4] as f64 * b[j % 4] as f64).sum(); } }
        (0..k).flat_map(|i| (0..=i).map(move |j| (i, j))).map(|(i, j)| (o[i][j] * self.h.powi(3) - (i == j) as u8 as f64).abs()).fold(0.0, f64::max)
    }
}

/// The graphics chip without a window.
pub fn device() -> (wgpu::Device, wgpu::Queue, String) {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let ad = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions { power_preference: wgpu::PowerPreference::HighPerformance, ..Default::default() })).expect("no graphics chip found");
    let (d, q) = pollster::block_on(ad.request_device(&wish(&ad))).expect("the graphics chip could not be opened");
    (d, q, format!("{} ({:?})", ad.get_info().name, ad.get_info().backend))
}

/// Who is close enough to be called joined. A reading only: nothing in the fields uses it.
pub fn joined(atoms: &Atoms, at: &[[f64; 3]]) -> Vec<(usize, usize, f64)> {
    let mut o = vec![];
    for i in 0..at.len() { for j in i + 1..at.len() { let r = (0..3).map(|c| (at[i][c] - at[j][c]).powi(2)).sum::<f64>().sqrt() * BOHR; if r < 1.25 * (TABLE[atoms[i].0].size + TABLE[atoms[j].0].size) { o.push((i, j, r)); } } }
    o
}
/// Angles in degrees at every atom joined to two others: (end, middle, end, angle).
pub fn angles(at: &[[f64; 3]], j: &[(usize, usize, f64)]) -> Vec<(usize, usize, usize, f64)> {
    let mut o = vec![];
    for m in 0..at.len() { let near: Vec<usize> = j.iter().filter_map(|b| if b.0 == m { Some(b.1) } else if b.1 == m { Some(b.0) } else { None }).collect();
        for (x, &a) in near.iter().enumerate() { for &b in &near[x + 1..] { let d = |p: usize| [0, 1, 2].map(|c| at[p][c] - at[m][c]); let (p, q) = (d(a), d(b)); let dot = |p: [f64; 3], q: [f64; 3]| (0..3).map(|c| p[c] * q[c]).sum::<f64>(); o.push((a, m, b, (dot(p, q) / (dot(p, p) * dot(q, q)).sqrt()).clamp(-1.0, 1.0).acos().to_degrees())); } } }
    o
}
/// The atoms sorted into molecules by who is joined, written as formulas such as "H2O".
pub fn molecules(atoms: &Atoms, j: &[(usize, usize, f64)]) -> Vec<String> {
    let mut g: Vec<usize> = (0..atoms.len()).collect();
    for b in j { let (x, y) = (g[b.0], g[b.1]); for v in g.iter_mut() { if *v == y { *v = x; } } }
    let mut o: Vec<String> = (0..atoms.len()).filter(|&r| g.contains(&r)).map(|r| [3, 4, 2, 0, 1, 5, 6].iter().map(|&e| (e, (0..atoms.len()).filter(|&a| g[a] == r && atoms[a].0 == e).count())).filter(|c| c.1 > 0).map(|(e, c)| if c > 1 { format!("{}{c}", TABLE[e].name) } else { TABLE[e].name.into() }).collect()).collect();
    o.sort();
    o
}
