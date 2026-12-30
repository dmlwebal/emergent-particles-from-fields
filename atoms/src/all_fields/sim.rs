//! All 17 fields on the graphics chip. The physics itself is not written again here: it is the very same text the web
//! page runs, taken from all-fields.js when this program is built, so the two can never disagree about the equations.
use bytemuck::cast_slice;
use eframe::wgpu;
use std::f64::consts::PI;

pub const PHI: usize = 52;
pub const HBARC: f64 = 0.1973269804; // GeV fm (NIST)
/// The Higgs field's resting strength, GeV, from the Fermi constant (NIST).
pub fn vev() -> f64 { 1.0 / (2f64.sqrt() * 1.1663787e-5).sqrt() }
/// Metres and seconds in one unit of length and time.
pub fn metres() -> f64 { HBARC / vev() * 1e-15 }
pub fn seconds() -> f64 { metres() / 299792458.0 }

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Group { Quark, Lepton, Force, Higgs }
/// `iso`: 0 upper, 1 lower member of its pair. `pair`: which pair. `mass`: measured, GeV (Particle Data Group, 2026).
pub struct Field { pub name: &'static str, pub group: Group, pub iso: usize, pub pair: usize, pub charge: &'static str, pub mass: f64 }
const fn f(name: &'static str, group: Group, iso: usize, pair: usize, charge: &'static str, mass: f64) -> Field { Field { name, group, iso, pair, charge, mass } }
use Group::*;
pub const LIST: [Field; 17] = [
    f("up quark", Quark, 0, 0, "+2/3", 0.00216), f("down quark", Quark, 1, 0, "−1/3", 0.00470), f("charm quark", Quark, 0, 1, "+2/3", 1.2729), f("strange quark", Quark, 1, 1, "−1/3", 0.0929), f("top quark", Quark, 0, 2, "+2/3", 172.60), f("bottom quark", Quark, 1, 2, "−1/3", 4.1859),
    f("electron neutrino", Lepton, 0, 0, "0", 0.0), f("electron", Lepton, 1, 0, "−1", 0.00051099895069), f("muon neutrino", Lepton, 0, 1, "0", 0.0), f("muon", Lepton, 1, 1, "−1", 0.1056583755), f("tau neutrino", Lepton, 0, 2, "0", 0.0), f("tau", Lepton, 1, 2, "−1", 1.77693),
    f("photon", Force, 0, 0, "0", 0.0), f("W boson", Force, 0, 0, "±1", 80.3625), f("Z boson", Force, 0, 0, "0", 91.1879), f("gluon", Force, 0, 0, "0", 0.0), f("Higgs boson", Higgs, 0, 0, "0", 125.13),
];

/// `Big`: the Higgs field starts at zero and switches on. `All`: a pulse in every field. `One`: a pulse in one. `Rest`: empty space.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Start { Big, All, One(usize), Rest }

/// `gauss` and `flow`: Gauss's law, its worst error and the largest flow, for the strong, weak and hypercharge forces.
#[derive(Clone, Default, Debug)]
pub struct Reading { pub time: f64, pub energy: [f64; 17], pub total: f64, pub top: [f64; 4], pub mean: [f64; 4], pub charge: f64, pub hyper: f64, pub hyper_size: f64, pub higgs: f64, pub gauss: [f64; 3], pub flow: [f64; 3] }

pub struct Strengths { pub g1: f64, pub g2: f64, pub g3: f64, pub lam: f64, pub sw: f64, pub cw: f64 }
/// Worked out from measured masses and the measured strong force.
pub fn strengths() -> Strengths {
    let v = vev();
    let (mw, mz) = (LIST[13].mass / v, LIST[14].mass / v);
    let (g2, cw) = (2.0 * mw, mw / mz);
    let sw = (1.0 - cw * cw).sqrt();
    Strengths { g1: g2 * sw / cw, g2, g3: (4.0 * PI * 0.1180f64).sqrt(), lam: (LIST[16].mass / v).powi(2) / 2.0, sw, cw }
}

/// `pick`: which fields go to which of the four colours. `base` and `gain`: the level left dark, and how strongly the rest is drawn.
pub struct Sim {
    pub device: wgpu::Device, pub queue: wgpu::Queue, pub tex: wgpu::Texture, pub n: usize, pub dt: f64, pub steps: u64, pub bytes: u64, pub pick: [[f32; 4]; 17], pub base: [f32; 4], pub gain: [f32; 4],
    unis: [wgpu::Buffer; 2], binds: [wgpu::BindGroup; 2], bufs: Vec<wgpu::Buffer>, back: wgpu::Buffer, kick: Vec<wgpu::ComputePipeline>, rest: Vec<wgpu::ComputePipeline>,
}

const OUT: usize = 56;
/// The web page's shader with its blanks filled in.
fn shader(n: usize) -> String {
    let cut = |t: &'static str, from: &str| { let a = t.find(from).expect("the web page's physics has moved") + from.len(); let b = t[a..].find('`').unwrap(); &t[a..a + b] };
    let turn = cut(include_str!("../../../fields.js"), "['ours', name => `").replace("${name}", "turn");
    let s = n * n * n;
    let mut t = cut(include_str!("../../../all-fields.js"), "S = n ** 3) => `").to_string();
    for (a, b) in [("${TURN}", turn), ("${n}", n.to_string()), ("${S}", s.to_string()), ("${2*S}", (2 * s).to_string()), ("${3*S}", (3 * s).to_string()), ("${12*S}", (12 * s).to_string()), ("${PHI/4}", (PHI / 4).to_string()), ("${OUT}", OUT.to_string())] { t = t.replace(a, &b); }
    assert!(!t.contains("${"), "a blank in the web page's physics was not filled in");
    t
}
/// Bytes of the largest single field, to compare with what the chip allows.
pub fn largest(n: usize) -> u64 { (n * n * n * PHI * 4) as u64 }
/// Bytes of everything together.
pub fn memory(n: usize) -> u64 { (n * n * n * (PHI * 2 + 52 + 36 + 1) * 4) as u64 + 2 * ((n / 4).pow(3) * OUT * 4) as u64 }

/// The same dice as the web page, so the same start gives the same fields.
pub struct Dice(pub i32);
impl Dice {
    pub fn roll(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x6D2B79F5);
        let down = |x: i32, k: u32| ((x as u32) >> k) as i32;
        let s = self.0;
        let mut t = (s ^ down(s, 15)).wrapping_mul(1 | s);
        t = t.wrapping_add((t ^ down(t, 7)).wrapping_mul(61 | t)) ^ t;
        (t ^ down(t, 14)) as u32 as f64 / 4294967296.0
    }
}

impl Sim {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue, n: usize) -> Sim {
        use wgpu::BufferUsages as B;
        let c = n * n * n;
        let buf = |size: usize, usage: B| device.create_buffer(&wgpu::BufferDescriptor { label: None, size: size as u64, usage, mapped_at_creation: false });
        let sums = (n / 4).pow(3) * OUT * 4;
        // the fields, how fast they change, the links, how fast those change, and the sums that are read back
        let bufs: Vec<wgpu::Buffer> = [c * PHI * 4, c * PHI * 4, c * 52 * 4, c * 36 * 4, sums].iter().map(|&s| buf(s, B::STORAGE | B::COPY_DST | B::COPY_SRC)).collect();
        let back = buf(sums, B::COPY_DST | B::MAP_READ);
        let unis = [buf(400, B::UNIFORM | B::COPY_DST), buf(400, B::UNIFORM | B::COPY_DST)];
        let format = wgpu::TextureFormat::Rgba8Unorm;
        let tex = device.create_texture(&wgpu::TextureDescriptor { label: None, size: wgpu::Extent3d { width: n as u32, height: n as u32, depth_or_array_layers: n as u32 }, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D3, format, usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_SRC, view_formats: &[] });
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry { binding, visibility: wgpu::ShaderStages::COMPUTE, ty, count: None };
        let kind = |ty| wgpu::BindingType::Buffer { ty, has_dynamic_offset: false, min_binding_size: None };
        let mut list = vec![entry(0, kind(wgpu::BufferBindingType::Uniform))];
        list.extend((1..6).map(|b| entry(b, kind(wgpu::BufferBindingType::Storage { read_only: false }))));
        list.push(entry(6, wgpu::BindingType::StorageTexture { access: wgpu::StorageTextureAccess::WriteOnly, format, view_dimension: wgpu::TextureViewDimension::D3 }));
        let bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: None, entries: &list });
        let view = tex.create_view(&Default::default());
        let binds = [0, 1].map(|u: usize| {
            let mut parts = vec![wgpu::BindGroupEntry { binding: 0, resource: unis[u].as_entire_binding() }];
            parts.extend(bufs.iter().enumerate().map(|(i, b)| wgpu::BindGroupEntry { binding: i as u32 + 1, resource: b.as_entire_binding() }));
            parts.push(wgpu::BindGroupEntry { binding: 6, resource: wgpu::BindingResource::TextureView(&view) });
            device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &bgl, entries: &parts })
        });
        // Every loop in this shader runs a fixed number of times, so the guard against endless loops is not needed. It made
        // the colouring eight times slower on one chip. The checks that keep every read and write inside its buffer stay on.
        let text = wgpu::ShaderModuleDescriptor { label: Some("all fields"), source: wgpu::ShaderSource::Wgsl(shader(n).into()) };
        let module = unsafe { device.create_shader_module_trusted(text, wgpu::ShaderRuntimeChecks { force_loop_bounding: false, ..wgpu::ShaderRuntimeChecks::checked() }) };
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(&bgl)], ..Default::default() });
        let pipe = |entry: &str, which: Option<f64>| {
            let set: Vec<(&str, f64)> = which.map(|w| ("F", w)).into_iter().collect();
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor { label: Some(entry), layout: Some(&layout), module: &module, entry_point: Some(entry), compilation_options: wgpu::PipelineCompilationOptions { constants: &set, ..Default::default() }, cache: None })
        };
        let kick = [("kickQuark", 3), ("kickPair", 4), ("kickForce", 3)].iter().flat_map(|&(e, k)| (0..k).map(move |i| (e, i))).map(|(e, i)| pipe(e, Some(i as f64))).collect();
        let rest = ["drift", "look", "audit"].iter().map(|e| pipe(e, None)).collect();
        Sim { device: device.clone(), queue: queue.clone(), tex, n, dt: 0.2, steps: 0, bytes: memory(n), pick: [[0.0; 4]; 17], base: [0.0; 4], gain: [0.0; 4], unis, binds, bufs, back, kick, rest }
    }

    pub fn time(&self) -> f64 { self.steps as f64 * self.dt }

    fn settings(&self) {
        let (s, v) = (strengths(), vev());
        let sq = |k: usize| ((LIST[k].mass / v).powi(2)) as f32;
        for (i, part) in [1.0, 0.5].iter().enumerate() {
            let mut f = [0f32; 100];
            f[0] = f32::from_bits(self.n as u32);
            f[1..8].copy_from_slice(&[(self.dt * part) as f32, s.g1 as f32, s.g2 as f32, s.g3 as f32, s.lam as f32, s.sw as f32, s.cw as f32]);
            for (o, k) in [(8, [0, 2, 4]), (12, [1, 3, 5]), (16, [6, 8, 10]), (20, [7, 9, 11])] { for j in 0..3 { f[o + j] = sq(k[j]); } }
            f[24..28].copy_from_slice(&self.base);
            f[28..32].copy_from_slice(&self.gain);
            for k in 0..17 { f[32 + 4 * k..36 + 4 * k].copy_from_slice(&self.pick[k]); }
            self.queue.write_buffer(&self.unis[i], 0, cast_slice(&f));
        }
    }

    fn run(&self, p: &mut wgpu::ComputePass, pipe: &wgpu::ComputePipeline, half: bool) { let w = self.n as u32 / 4; p.set_pipeline(pipe); p.set_bind_group(0, &self.binds[half as usize], &[]); p.dispatch_workgroups(w, w, w); }

    /// Half a kick, then drift and kick in turn, and half a kick to finish: speeds and places always end at the same moment.
    pub fn step(&mut self, k: u32, look: bool) {
        self.settings();
        let mut e = self.device.create_command_encoder(&Default::default());
        {
            let mut p = e.begin_compute_pass(&Default::default());
            if k > 0 {
                for q in &self.kick { self.run(&mut p, q, true); }
                for i in 0..k { self.run(&mut p, &self.rest[0], false); for q in &self.kick { self.run(&mut p, q, i == k - 1); } }
            }
            if look { self.run(&mut p, &self.rest[1], false); }
        }
        self.queue.submit([e.finish()]);
        self.steps += k as u64;
    }

    /// Milliseconds for each part of a step, each run alone.
    pub fn speed(&self) -> Vec<(String, f64)> {
        self.settings();
        let names = ["quark 0", "quark 1", "quark 2", "pair 0", "pair 1", "pair 2", "pair 3", "force 0", "force 1", "force 2", "drift", "look", "audit"];
        names.iter().zip(self.kick.iter().chain(&self.rest)).map(|(name, pipe)| {
            let mut best = f64::MAX;
            for _ in 0..3 { let t = std::time::Instant::now(); let mut e = self.device.create_command_encoder(&Default::default()); { let mut p = e.begin_compute_pass(&Default::default()); for _ in 0..3 { self.run(&mut p, pipe, true); } } self.queue.submit([e.finish()]); self.wait(); best = best.min(t.elapsed().as_secs_f64() * 1000.0 / 3.0); }
            (name.to_string(), best)
        }).collect()
    }

    pub fn wait(&self) { let _ = self.device.poll(wgpu::PollType::wait_indefinitely()); }

    pub fn measure(&self) -> Reading { self.count(true) }
    /// `look`: work the energies out first. Not needed straight after a step that did so.
    pub fn count(&self, look: bool) -> Reading {
        self.settings();
        let mut e = self.device.create_command_encoder(&Default::default());
        { let mut p = e.begin_compute_pass(&Default::default()); if look { self.run(&mut p, &self.rest[1], false); } self.run(&mut p, &self.rest[2], false); }
        e.copy_buffer_to_buffer(&self.bufs[4], 0, &self.back, 0, self.back.size());
        self.queue.submit([e.finish()]);
        self.back.slice(..).map_async(wgpu::MapMode::Read, |_| {});
        self.wait();
        let mut r = Reading { time: self.time(), ..Default::default() };
        let mut size = 0.0;
        let nodes = (self.n as f64).powi(3);
        {
            let m = self.back.slice(..).get_mapped_range().expect("the graphics chip gave no answer");
            for block in cast_slice::<u8, f32>(&m).chunks(OUT) {
                let o = |k: usize| block[k] as f64;
                for k in 0..17 { r.energy[k] += o(k); }
                r.charge += o(34);
                size += o(36);
                r.hyper += o(37);
                r.hyper_size += o(38);
                for k in 0..4 { r.top[k] = r.top[k].max(o(39 + k)); r.mean[k] += o(43 + k) / nodes; }
                for k in 0..3 { r.gauss[k] = r.gauss[k].max(o(48 + k)); r.flow[k] = r.flow[k].max(o(51 + k)); }
            }
        }
        self.back.unmap();
        r.higgs = (2.0 * size / nodes).sqrt();
        r.total = r.energy.iter().sum();
        r
    }

    /// Writes or reads one number of the matter fields (`link` false) or the links (true) at one node, for the checks.
    pub fn poke(&self, link: bool, node: usize, k: usize, v: f32) { self.queue.write_buffer(&self.bufs[if link { 2 } else { 0 }], 4 * (4 * (node + k / 4 * self.n.pow(3)) + k % 4) as u64, cast_slice(&[v])); }
    pub fn peek(&self, link: bool, node: usize, k: usize) -> f32 {
        let b = self.device.create_buffer(&wgpu::BufferDescriptor { label: None, size: 16, usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let mut e = self.device.create_command_encoder(&Default::default());
        e.copy_buffer_to_buffer(&self.bufs[if link { 2 } else { 0 }], 16 * (node + k / 4 * self.n.pow(3)) as u64, &b, 0, 16);
        self.queue.submit([e.finish()]);
        b.slice(..).map_async(wgpu::MapMode::Read, |_| {});
        self.wait();
        let m = b.slice(..).get_mapped_range().expect("the graphics chip gave no answer");
        cast_slice::<u8, f32>(&m)[k % 4]
    }

    /// Every start has all speeds at zero, so no node has charge of any kind and Gauss's law holds exactly.
    pub fn start(&mut self, kind: Start, seed: i32) {
        let n = self.n;
        let nf = n as f64;
        let mut dice = Dice(seed);
        // Ripples for the Higgs start: twelve smooth waves in each number. Pulses for the others: which field, and where.
        let mut waves: Vec<(usize, [f64; 3], f64)> = vec![];
        let mut pulses: Vec<(usize, [f64; 3])> = vec![];
        match kind {
            Start::Big => for k in 0..PHI { for _ in 0..12 { let q = [0; 3].map(|_| (dice.roll() * 9.0).floor() - 4.0); waves.push((k, q, 2.0 * PI * dice.roll())); } },
            Start::All => for k in 0..17 { pulses.push((k, [0; 3].map(|_| dice.roll() * nf))); },
            Start::One(k) => pulses.push((k, [nf / 2.0; 3])),
            Start::Rest => {}
        }
        let (waves, pulses) = (&waves, &pulses);
        let hands = std::thread::available_parallelism().map_or(4, |x| x.get());
        for first in (0..n).step_by(hands) {
            let slabs: Vec<(usize, Vec<f32>, Vec<f32>)> = std::thread::scope(|t| {
                let work: Vec<_> = (first..(first + hands).min(n)).map(|z| t.spawn(move || slab(n, z, kind, waves, pulses))).collect();
                work.into_iter().map(|h| h.join().unwrap()).collect()
            });
            for (z, phi, lnk) in &slabs { for (b, a) in [(0, phi), (2, lnk)] { for g in 0..13 { self.queue.write_buffer(&self.bufs[b], 16 * (g * n * n * n + z * n * n) as u64, cast_slice(&a[4 * g * n * n..4 * (g + 1) * n * n])); } } }
            self.queue.submit([]);
            self.wait();
        }
        let mut e = self.device.create_command_encoder(&Default::default());
        for b in [1, 3, 4] { e.clear_buffer(&self.bufs[b], 0, None); }
        self.queue.submit([e.finish()]);
        self.steps = 0;
    }
}

/// One layer of a start, stored as the chip stores it: four numbers of every node together.
fn slab(n: usize, z: usize, kind: Start, waves: &[(usize, [f64; 3], f64)], pulses: &[(usize, [f64; 3])]) -> (usize, Vec<f32>, Vec<f32>) {
    let s = strengths();
    let (m, nf) = (n * n, n as f64);
    let (mut phi, mut lnk) = (vec![0f32; 52 * m], vec![0f32; 52 * m]);
    let at = |k: usize, x: usize| 4 * (x + k / 4 * m) + k % 4;
    for x in 0..m {
        for i in 0..3 { for k in [12 * i, 12 * i + 8, 36 + 4 * i + 3] { lnk[at(k, x)] = 1.0; } }
        if kind != Start::Big { phi[at(50, x)] = 0.5f32.sqrt(); }
    }
    let (a, w) = (0.01 / 6f64.sqrt(), 2.0 * PI / nf);
    for (k, q, ph) in waves {
        let (co, si) = ((w * q[0]).cos(), (w * q[0]).sin());
        for y in 0..n {
            let t = w * (q[1] * y as f64 + q[2] * z as f64) + ph;
            let (mut r, mut i) = (a * t.cos(), a * t.sin());
            for x in 0..n { phi[at(*k, x + n * y)] += r as f32; (r, i) = (r * co - i * si, r * si + i * co); }
        }
    }
    // A smooth ball of waves in one field; matter gets a corkscrew twist, so it carries a current and can wake the force fields.
    let width = nf / 12.0;
    for &(k, mid) in pulses {
        let l = &LIST[k];
        for i in 0..m {
            let near = |v: usize, m: f64| { let d = v as f64 - m; d - nf * (d / nf + 0.5).floor() };
            let d = [near(i % n, mid[0]), near(i / n, mid[1]), near(z, mid[2])];
            let g = (-(d[0] * d[0] + d[1] * d[1] + d[2] * d[2]) / (2.0 * width * width)).exp();
            if g < 1e-7 { continue; }
            match l.group {
                Quark => for j in 0..3 { let t = 0.6 * d[j]; let o = 12 * l.pair + 6 * l.iso + 2 * j; phi[at(o, i)] += (0.5 * g * t.cos()) as f32; phi[at(o + 1, i)] += (0.5 * g * t.sin()) as f32; },
                Lepton => { let t = 0.6 * d[0]; let o = 36 + 4 * l.pair + 2 * l.iso; phi[at(o, i)] += (0.8 * g * t.cos()) as f32; phi[at(o + 1, i)] += (0.8 * g * t.sin()) as f32; }
                Higgs => phi[at(50, i)] -= (0.5 * g) as f32,
                Force => {
                    let a = 2.0 * g / width;
                    for (j, amount) in [(0, -a * d[1]), (1, a * d[0])] { // circular, so it has no beginning or end
                        if l.name == "gluon" {
                            let t = 0.5 * s.g3 * amount;
                            let (co, si) = (t.cos() as f32, t.sin() as f32);
                            for (p, v) in if j == 1 { [(0, co), (1, si), (8, co), (9, -si)] } else { [(0, co), (3, si), (7, si), (8, co)] } { lnk[at(12 * j + p, i)] = v; }
                        } else {
                            let (w3, y, dir) = match l.name { "photon" => (s.sw * amount, s.cw * amount, 2), "Z boson" => (s.cw * amount, -s.sw * amount, 2), _ => (amount, 0.0, j) };
                            let t = 0.5 * s.g2 * w3;
                            lnk[at(36 + 4 * j + dir, i)] = t.sin() as f32;
                            lnk[at(39 + 4 * j, i)] = t.cos() as f32;
                            lnk[at(48 + j, i)] += y as f32;
                        }
                    }
                }
            }
        }
    }
    (z, phi, lnk)
}

/// What the chip must be asked for: everything it can give, so large cubes fit.
pub fn wish(ad: &wgpu::Adapter) -> wgpu::DeviceDescriptor<'static> { wgpu::DeviceDescriptor { required_limits: ad.limits(), ..Default::default() } }

/// The graphics chip without a window.
pub fn device() -> (wgpu::Device, wgpu::Queue, String) {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let ad = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions { power_preference: wgpu::PowerPreference::HighPerformance, ..Default::default() })).expect("no graphics chip found");
    let (d, q) = pollster::block_on(ad.request_device(&wish(&ad))).expect("the graphics chip could not be opened");
    (d, q, format!("{} ({:?})", ad.get_info().name, ad.get_info().backend))
}
