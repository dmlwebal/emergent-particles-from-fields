//! The window: a live 3D view in the middle, controls on the left, readings on the right.
use crate::{elements::{self, Atoms, SETS, TABLE}, look::{choice, dress, picture, png, COLD, DIM, WARM}, sim::{self, Reading, Sim, BOHR, HARTREE}};
use eframe::{egui, egui_wgpu, wgpu};
use egui::{Color32, RichText};
use std::sync::Arc;

/// Measured shapes (NIST Computational Chemistry Comparison and Benchmark Database), angstroms and degrees.
const MEASURED: [(&str, &[(&str, f64)]); 11] = [
    ("H2", &[("H–H", 0.741)]), ("H2O", &[("O–H", 0.958), ("H–O–H", 104.5)]), ("H3N", &[("N–H", 1.012), ("H–N–H", 106.7)]), ("CH4", &[("C–H", 1.087), ("H–C–H", 109.5)]), ("N2", &[("N–N", 1.098)]),
    ("CO2", &[("C–O", 1.162), ("O–C–O", 180.0)]), ("C2H4", &[("C–C", 1.339), ("C–H", 1.086), ("H–C–H", 117.6)]), ("C6H6", &[("C–C", 1.397), ("C–H", 1.084), ("C–C–C", 120.0)]), ("LiH", &[("Li–H", 1.595)]), ("HF", &[("F–H", 0.917)]), ("CO", &[("C–O", 1.128)]),
];
const NAMES: [(&str, &str); 11] = [("H2", "hydrogen"), ("H2O", "water"), ("H3N", "ammonia"), ("CH4", "methane"), ("N2", "nitrogen"), ("CO2", "carbon dioxide"), ("C2H4", "ethylene"), ("C6H6", "benzene"), ("LiH", "lithium hydride"), ("HF", "hydrogen fluoride"), ("CO", "carbon monoxide")];

struct Painter { pipe: wgpu::RenderPipeline, uni: wgpu::Buffer, bind: wgpu::BindGroup, samp: wgpu::Sampler, view: wgpu::TextureView, size: [u32; 2], id: egui::TextureId }

pub struct App {
    sim: Sim, side: f64, set: Option<usize>, paint: Painter, now: Reading, seen: Vec<(u64, f64)>, asked_for: Option<(Option<usize>, Atoms, u32, f64)>, most: u64,
    playing: bool, grid: bool, bright: f32, turn: f32, tilt: f32, far: f32, frame: u64, per: u32, fps: f32, shot: Option<(String, f64)>, asked: bool,
}

/// `shot`: save a picture of the window to this file after so many seconds, then close.
pub fn run(set: Option<usize>, atoms: Atoms, n: u32, side: f64, pair: usize, shot: Option<(String, f64)>) -> eframe::Result {
    let mut o = eframe::NativeOptions { viewport: egui::ViewportBuilder::default().with_inner_size([1400.0, 880.0]).with_title("Several atoms"), renderer: eframe::Renderer::Wgpu, ..Default::default() };
    if let egui_wgpu::WgpuSetup::CreateNew(c) = &mut o.wgpu_options.wgpu_setup { c.device_descriptor = Arc::new(sim::wish); } // ask for all the memory the chip will give
    eframe::run_native("Several atoms", o, Box::new(move |cc| Ok(Box::new(App::new(cc, set, atoms, n, side, pair, shot)))))
}

fn bind(d: &wgpu::Device, pipe: &wgpu::RenderPipeline, uni: &wgpu::Buffer, samp: &wgpu::Sampler, sim: &Sim) -> wgpu::BindGroup {
    d.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &pipe.get_bind_group_layout(0), entries: &[wgpu::BindGroupEntry { binding: 0, resource: uni.as_entire_binding() }, wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&sim.tex.create_view(&Default::default())) }, wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(samp) }] })
}

impl App {
    fn new(cc: &eframe::CreationContext, set: Option<usize>, atoms: Atoms, n: u32, side: f64, pair: usize, shot: Option<(String, f64)>) -> App {
        dress(&cc.egui_ctx);
        let r: &egui_wgpu::RenderState = cc.wgpu_render_state.as_ref().expect("no graphics chip found");
        let d = &r.device;
        let most = d.limits().max_storage_buffer_binding_size as u64;
        if sim::largest(&atoms, n) > most { eprintln!("This cube needs one field of {} MB; this graphics chip allows {} MB.", sim::largest(&atoms, n) / 1_000_000, most / 1_000_000); std::process::exit(1); }
        let mut sim = Sim::new(d, &r.queue, n, side / BOHR, &atoms, false);
        let module = d.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("view"), source: wgpu::ShaderSource::Wgsl(include_str!("view.wgsl").into()) });
        let pipe = d.create_render_pipeline(&wgpu::RenderPipelineDescriptor { label: None, layout: None, vertex: wgpu::VertexState { module: &module, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[] }, primitive: Default::default(), depth_stencil: None, multisample: Default::default(), fragment: Some(wgpu::FragmentState { module: &module, entry_point: Some("fs"), compilation_options: Default::default(), targets: &[Some(wgpu::TextureFormat::Rgba8Unorm.into())] }), multiview_mask: None, cache: None });
        let uni = d.create_buffer(&wgpu::BufferDescriptor { label: None, size: 80 + 1024, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let samp = d.create_sampler(&wgpu::SamplerDescriptor { mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, ..Default::default() });
        let bind = bind(d, &pipe, &uni, &samp, &sim);
        let size = [900, 800];
        let view = picture(d, size);
        let id = r.renderer.write().register_native_texture(d, &view, wgpu::FilterMode::Linear);
        let now = sim.read();
        sim.show = pair.min(sim.k);
        App { sim, side, set, paint: Painter { pipe, uni, bind, samp, view, size, id }, now, seen: vec![], asked_for: None, most, playing: true, grid: true, bright: 1.0, turn: 0.45, tilt: 0.42, far: 0.88, frame: 0, per: 1, fps: 20.0, shot, asked: false }
    }

    /// Puts a new set of atoms, or a new grid, in the cube.
    fn change(&mut self, r: &egui_wgpu::RenderState) {
        let Some((set, atoms, n, side)) = self.asked_for.take() else { return };
        self.sim = Sim::new(&r.device, &r.queue, n, side / BOHR, &atoms, false);
        (self.set, self.side) = (set, side);
        self.paint.bind = bind(&r.device, &self.paint.pipe, &self.paint.uni, &self.paint.samp, &self.sim);
        self.now = self.sim.read();
        self.seen.clear();
        self.playing = true;
    }

    fn draw(&mut self, r: &egui_wgpu::RenderState, want: [u32; 2]) {
        if want != self.paint.size { self.paint.size = want; self.paint.view = picture(&r.device, want); r.renderer.write().update_egui_texture_from_wgpu_texture(&r.device, &self.paint.view, wgpu::FilterMode::Linear, self.paint.id); }
        let (sy, cy, sp, cp) = (self.turn.sin(), self.turn.cos(), self.tilt.sin(), self.tilt.cos());
        let f = [sy * cp, -sp, cy * cp];
        let right = [cy, 0.0, -sy];
        let up = [f[1] * right[2] - f[2] * right[1], f[2] * right[0] - f[0] * right[2], f[0] * right[1] - f[1] * right[0]];
        let side = self.sim.h * self.sim.n as f64;
        let one = self.sim.show > 0;
        let mut v = vec![0f32; 276];
        v[..20].copy_from_slice(&[0.5 - f[0] * self.far, 0.5 - f[1] * self.far, 0.5 - f[2] * self.far, want[0] as f32 / want[1] as f32, right[0], right[1], right[2], 0.5, up[0], up[1], up[2], self.bright, f[0], f[1], f[2], self.grid as u32 as f32, self.sim.n as f32, self.sim.atoms.len() as f32, one as u32 as f32, (0.10 / BOHR / side) as f32]);
        for (i, a) in self.sim.atoms.iter().enumerate() { let e = &TABLE[a.0]; for c in 0..3 { v[20 + 4 * i + c] = (self.now.at[i][c] / side + 0.5) as f32; v[148 + 4 * i + c] = e.colour[c]; } v[23 + 4 * i] = if a.0 == 0 { 0.75 } else { 1.15 }; }
        r.queue.write_buffer(&self.paint.uni, 0, bytemuck::cast_slice(&v));
        let mut e = r.device.create_command_encoder(&Default::default());
        { let mut p = e.begin_render_pass(&wgpu::RenderPassDescriptor { color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: &self.paint.view, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store } })], ..Default::default() }); p.set_pipeline(&self.paint.pipe); p.set_bind_group(0, &self.paint.bind, &[]); p.draw(0..3, 0..1); }
        r.queue.submit([e.finish()]);
    }

    fn controls(&mut self, ui: &mut egui::Ui) {
        ui.add_space(8.0);
        ui.label(RichText::new("Several atoms").size(26.0).italics());
        ui.label("Loose atoms are placed by hand, in the wrong places. The electron fields pull them into shape. Nothing here knows what a bond or a molecule is.");
        ui.label(RichText::new("Orange means on, or in use now.").color(DIM).small());
        if choice(ui, !self.playing, "Pause", if self.playing { "running" } else { "paused" }) { self.playing = !self.playing; }
        if choice(ui, false, "Start again", "") { self.sim.start(); self.now = self.sim.read(); self.seen.clear(); self.playing = true; }
        if choice(ui, self.grid, "Show the grid", if self.grid { "on" } else { "off" }) { self.grid = !self.grid; }
        if choice(ui, self.sim.hold, "Hold the atoms still", if self.sim.hold { "held" } else { "free" }) { self.sim.hold = !self.sim.hold; }
        ui.add_space(6.0);
        ui.label("Start with");
        for (i, s) in SETS.iter().enumerate() { let on = self.set == Some(i); if choice(ui, on, s.1, if on { "in use" } else { "" }) { let a = elements::parse(s.2).unwrap(); let (n, side) = sim::room(&a); self.asked_for = Some((Some(i), a, n, side)); } }
        ui.add_space(6.0);
        ui.label("Points along each side of the cube");
        let base = sim::room(&self.sim.atoms).0;
        let mut sizes = vec![base, 128, 160, 192, 256];
        if !sizes.contains(&self.sim.n) { sizes.push(self.sim.n); sizes.sort(); }
        for n in sizes { let fits = sim::largest(&self.sim.atoms, n) <= self.most; let on = n == self.sim.n;
            if choice(ui, on, &format!("{n} ({:.1} million points)", (n as f64).powi(3) / 1e6), if on { "in use" } else if !fits { "too big here" } else { "" }) && fits && !on { self.asked_for = Some((self.set, self.sim.atoms.clone(), n, self.side)); } }
        ui.label(RichText::new("More points are sharper and slower. Above 128 needs a strong graphics card.").color(DIM).small());
        ui.add_space(6.0);
        ui.label("Brightness");
        ui.add(egui::Slider::new(&mut self.bright, 0.3..=2.5).fixed_decimals(1));
        ui.label(RichText::new("Drag the picture to turn it. Scroll to move in and out.").color(DIM).small());
        ui.add_space(8.0);
    }

    fn readings(&mut self, ui: &mut egui::Ui) {
        let r = self.now.clone();
        let atoms = &self.sim.atoms;
        let j = sim::joined(atoms, &r.at);
        ui.add_space(8.0);
        ui.label(RichText::new("What the fields say").size(20.0).italics());
        let row = |ui: &mut egui::Ui, a: &str, b: String| { ui.horizontal(|ui| { ui.label(RichText::new(a).color(DIM)); ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| ui.label(b)); }); };
        let pull = r.force.iter().map(|f| f.iter().map(|x| x * x).sum::<f64>().sqrt()).fold(0.0, f64::max);
        row(ui, "Now", if self.sim.settling() { format!("electrons settling, {}%", 100 * self.sim.steps / sim::SETTLE) } else if self.sim.hold { "atoms held still".into() } else if pull < 0.004 { "settled".into() } else { "atoms moving".into() });
        let mut m = sim::molecules(atoms, &j);
        let total = m.clone();
        m.dedup();
        for k in &m { let c = total.iter().filter(|x| *x == k).count(); let name = NAMES.iter().find(|x| x.0 == k).map_or("", |x| x.1); let text = if k == "H3N" { "NH3" } else { k }; row(ui, if TABLE.iter().any(|e| e.name == k) { "On its own" } else { "Joined" }, format!("{}{text} {name}", if c > 1 { format!("{c} × ") } else { String::new() })); }
        // Average length and angle of each kind, beside the measured figure when every molecule here is of one kind.
        let mut kinds: Vec<(String, f64, u32)> = vec![];
        let name = |i: usize| TABLE[atoms[i].0].name;
        let mut add = |k: String, v: f64| if let Some(x) = kinds.iter_mut().find(|x| x.0 == k) { x.1 += v; x.2 += 1; } else { kinds.push((k, v, 1)); };
        for b in &j { let mut p = [name(b.0), name(b.1)]; p.sort_by_key(|x| (["C", "N", "O", "F", "H"].iter().position(|y| y == x), *x)); add(format!("{}–{}", p[0], p[1]), b.2); }
        for b in sim::angles(&r.at, &j) { let mut p = [name(b.0), name(b.2)]; p.sort(); add(format!("{}–{}–{}", p[0], name(b.1), p[1]), b.3); }
        let known = if m.len() == 1 { MEASURED.iter().find(|x| x.0 == m[0]).map(|x| x.1) } else { None };
        if !kinds.is_empty() { ui.add_space(4.0); ui.label("Distances and angles"); }
        for (k, v, c) in &kinds { let angle = k.matches('–').count() == 2; let show = |v: f64| if angle { format!("{v:.1}°") } else { format!("{v:.3} Å") };
            let was = known.and_then(|x| x.iter().find(|y| y.0 == k)).map_or(String::new(), |y| format!("   measured {}", show(y.1)));
            row(ui, &if *c > 1 { format!("{k} (average of {c})") } else { k.clone() }, format!("{}{was}", show(v / *c as f64))); }
        ui.add_space(4.0);
        row(ui, "Energy of everything", format!("{:.2} eV", r.energy * HARTREE));
        self.chart(ui);
        ui.label(RichText::new("The energy falls as things settle. The line marks when the atoms were let go.").color(DIM).small());
        ui.add_space(4.0);
        ui.label("The electrons, two at a time");
        ui.label(RichText::new("Each pair has its own wave and energy. Press one to see it alone: orange where the wave is above zero, blue where it is below.").color(DIM).small());
        if choice(ui, self.sim.show == 0, "All the electrons", if self.sim.show == 0 { "showing" } else { "" }) { self.sim.show = 0; }
        for (i, e) in r.levels.iter().enumerate().rev() { let on = self.sim.show == i + 1; if choice(ui, on, &format!("Pair {}: {:.2} eV", i + 1, e * HARTREE), if on { "showing" } else if i + 1 == r.levels.len() { "most loosely held" } else { "" }) { self.sim.show = i + 1; } }
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| { ui.label(RichText::new("Atoms:").color(DIM)); for (i, e) in TABLE.iter().enumerate() { if atoms.iter().any(|a| a.0 == i) { let c = Color32::from_rgb((e.colour[0] * 255.0) as u8, (e.colour[1] * 255.0) as u8, (e.colour[2] * 255.0) as u8); let (q, _) = ui.allocate_exact_size(egui::vec2(10.0, 14.0), egui::Sense::hover()); ui.painter().circle_filled(q.center(), 5.0, c); ui.label(RichText::new(["hydrogen", "helium", "lithium", "carbon", "nitrogen", "oxygen", "fluorine"][i]).color(c)); } } });
        row(ui, "Cube, each side", format!("{:.2} nanometres", self.side / 10.0));
        row(ui, "Points", format!("{0} × {0} × {0}", self.sim.n));
        row(ui, "Field memory", format!("{:.0} MB", self.sim.bytes as f64 / 1e6));
        row(ui, "Steps so far", format!("{}", self.sim.steps));
        row(ui, "Steps a second", format!("{:.0}", self.fps * self.per as f32));
        ui.add_space(6.0);
        ui.label(RichText::new("Fields included: the electron field and the electric field. Each nucleus, with its innermost electrons, is a fixed core with published numbers. Left out: magnetism, spin effects, the strong and weak forces, the Higgs field, gravity and heat.").color(DIM).small());
        ui.label(RichText::new("Electrons feel each other's average cloud plus an average allowance for how they dodge each other. The lengths come out within about 0.03 Å of measurement. Bond energies come out too strong.").color(DIM).small());
        ui.add_space(8.0);
    }

    fn chart(&self, ui: &mut egui::Ui) {
        let (all, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 90.0), egui::Sense::hover());
        let p = ui.painter_at(all);
        let area = all.shrink(4.0);
        p.rect_stroke(all, 2.0, (1.0, Color32::from_gray(45)), egui::StrokeKind::Inside);
        if self.seen.len() < 2 { return; }
        let last = self.seen[self.seen.len() - 1].0.max(1) as f32;
        let low = self.seen.iter().map(|x| x.1).fold(f64::MAX, f64::min);
        // Distance above the lowest so far, squeezed so small late changes still show.
        let y = |e: f64| area.bottom() - area.height() * (((e - low) * HARTREE + 0.02).log10() as f32 + 1.7).clamp(0.0, 4.0) / 4.0;
        let x = |s: u64| area.left() + area.width() * s as f32 / last;
        if last > sim::SETTLE as f32 { p.vline(x(sim::SETTLE), area.y_range(), (1.0, Color32::from_gray(80))); }
        for w in self.seen.windows(2) { p.line_segment([egui::pos2(x(w[0].0), y(w[0].1)), egui::pos2(x(w[1].0), y(w[1].1))], (1.6, if w[1].0 <= sim::SETTLE { COLD } else { WARM })); }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.change(frame.wgpu_render_state().unwrap());
        self.frame += 1;
        let dt = ctx.input(|i| i.unstable_dt).clamp(0.001, 1.0);
        self.fps += (1.0 / dt - self.fps) * 0.08;
        if self.playing { self.sim.step(self.per); }
        self.sim.paint();
        if self.frame % 12 == 0 { self.now = self.sim.read(); if self.playing { self.seen.push((self.sim.steps, self.now.energy)); } self.per = if self.fps < 6.0 { (self.per - 1).max(1) } else if self.fps > 9.0 + self.per as f32 { (self.per + 1).min(12) } else { self.per }; } else { self.sim.wait(); }
        egui::Panel::left("controls").exact_size(300.0).resizable(false).show(ui, |ui| { egui::ScrollArea::vertical().show(ui, |ui| self.controls(ui)); });
        egui::Panel::right("readings").exact_size(360.0).resizable(false).show(ui, |ui| { egui::ScrollArea::vertical().show(ui, |ui| self.readings(ui)); });
        egui::CentralPanel::no_frame().show(ui, |ui| {
            let size = ui.available_size();
            let k = (900.0 / size.x).min(1.0);
            self.draw(frame.wgpu_render_state().unwrap(), [(size.x * k).max(16.0) as u32, (size.y * k).max(16.0) as u32]);
            let r = ui.add(egui::Image::new((self.paint.id, size)).sense(egui::Sense::drag()));
            let d = r.drag_delta();
            self.turn -= d.x * 0.006;
            self.tilt = (self.tilt + d.y * 0.006).clamp(-1.5, 1.5);
            if r.hovered() { self.far = (self.far * (-ctx.input(|i| i.smooth_scroll_delta().y) * 0.002).exp()).clamp(0.02, 3.0); }
        });
        if let Some((file, after)) = self.shot.clone() {
            if !self.asked && ctx.input(|i| i.time) > after {
                self.asked = true;
                println!("{}\n{:.0} frames a second, {} steps a frame, {} steps", crate::shape(&self.sim.atoms, &self.now), self.fps, self.per, self.sim.steps);
                let done = ctx.clone();
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::ScreenshotCallback::new(move |m| { std::fs::write(file, png(m.width() as u32, m.height() as u32, m.as_raw())).expect("could not save the picture"); done.send_viewport_cmd(egui::ViewportCommand::Close); })));
            }
        }
        ctx.request_repaint();
    }
}
