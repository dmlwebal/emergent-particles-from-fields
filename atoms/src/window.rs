//! The window: a live 3D view in the middle, controls on the left, readings on the right.
use crate::{predict, sim::{Kind, Reading, Sim, BOHR, HARTREE}};
use eframe::{egui, egui_wgpu, wgpu};
use egui::{Color32, RichText};
use std::sync::mpsc;

const INK: Color32 = Color32::from_rgb(238, 240, 228);
const DIM: Color32 = Color32::from_rgb(180, 189, 174);
const WARM: Color32 = Color32::from_rgb(255, 176, 102);
const COLD: Color32 = Color32::from_rgb(111, 211, 230);
const DARK: Color32 = Color32::from_rgb(11, 17, 15);

struct Painter { pipe: wgpu::RenderPipeline, uni: wgpu::Buffer, bind: wgpu::BindGroup, view: wgpu::TextureView, size: [u32; 2], id: egui::TextureId }

pub struct App {
    sim: Sim, paint: Painter, now: Reading, seen: Vec<(f64, f64)>, line: [Vec<(f64, f64)>; 2], post: mpsc::Receiver<(bool, f64, f64)>,
    playing: bool, grid: bool, bright: f32, turn: f32, tilt: f32, far: f32, frame: u64, per: u32, fps: f32, shot: Option<(String, f64)>, asked: bool,
}

/// How far apart the atoms start, in atomic units.
fn first(k: Kind) -> f64 { if k == Kind::Same { 1.4 } else { 2.6 } }

/// `shot`: save a picture of the window to this file after so many seconds, then close.
pub fn run(kind: Kind, shot: Option<(String, f64)>) -> eframe::Result {
    let o = eframe::NativeOptions { viewport: egui::ViewportBuilder::default().with_inner_size([1360.0, 860.0]).with_title("Two atoms"), renderer: eframe::Renderer::Wgpu, ..Default::default() };
    eframe::run_native("Two atoms", o, Box::new(move |cc| Ok(Box::new(App::new(cc, kind, shot)))))
}

fn picture(device: &wgpu::Device, size: [u32; 2]) -> wgpu::TextureView {
    device.create_texture(&wgpu::TextureDescriptor { label: None, size: wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format: wgpu::TextureFormat::Rgba8Unorm, usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING, view_formats: &[] }).create_view(&Default::default())
}

impl App {
    fn new(cc: &eframe::CreationContext, kind: Kind, shot: Option<(String, f64)>) -> App {
        cc.egui_ctx.set_theme(egui::Theme::Dark);
        cc.egui_ctx.all_styles_mut(|s| {
            s.visuals.panel_fill = DARK;
            s.visuals.override_text_color = Some(INK);
            s.visuals.selection.bg_fill = Color32::from_rgb(90, 62, 36);
            s.spacing.item_spacing = egui::vec2(8.0, 7.0);
            s.spacing.slider_width = 150.0;
            for (k, f) in s.text_styles.iter_mut() { f.size *= if *k == egui::TextStyle::Small { 1.45 } else { 1.15 }; }
        });
        let r: &egui_wgpu::RenderState = cc.wgpu_render_state.as_ref().expect("no graphics chip found");
        let mut sim = Sim::new(&r.device, &r.queue, 128, 10.0 / BOHR);
        sim.start(kind, first(kind), false);
        let d = &r.device;
        let module = d.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("view"), source: wgpu::ShaderSource::Wgsl(include_str!("view.wgsl").into()) });
        let pipe = d.create_render_pipeline(&wgpu::RenderPipelineDescriptor { label: None, layout: None, vertex: wgpu::VertexState { module: &module, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[] }, primitive: Default::default(), depth_stencil: None, multisample: Default::default(), fragment: Some(wgpu::FragmentState { module: &module, entry_point: Some("fs"), compilation_options: Default::default(), targets: &[Some(wgpu::TextureFormat::Rgba8Unorm.into())] }), multiview_mask: None, cache: None });
        let uni = d.create_buffer(&wgpu::BufferDescriptor { label: None, size: 96, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let samp = d.create_sampler(&wgpu::SamplerDescriptor { mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, ..Default::default() });
        let bind = d.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &pipe.get_bind_group_layout(0), entries: &[wgpu::BindGroupEntry { binding: 0, resource: uni.as_entire_binding() }, wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&sim.tex.create_view(&Default::default())) }, wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&samp) }] });
        let size = [900, 800];
        let view = picture(d, size);
        let id = r.renderer.write().register_native_texture(d, &view, wgpu::FilterMode::Linear);
        // The predicted curves, worked out on the main processor while the fields run.
        let (tell, post) = mpsc::channel();
        std::thread::spawn(move || for k in 0..32 { let g = 0.9 + k as f64 * 0.16; for same in [false, true] { if tell.send((same, g, predict::energy(g, same))).is_err() { return; } } });
        let now = sim.read();
        App { sim, paint: Painter { pipe, uni, bind, view, size, id }, now, seen: vec![], line: [vec![], vec![]], post, playing: true, grid: true, bright: 1.3, turn: 0.35, tilt: 0.20, far: 0.80, frame: 0, per: 2, fps: 30.0, shot, asked: false }
    }

    fn start(&mut self, kind: Kind) { let g = if self.sim.hold { self.sim.gap } else { first(kind) }; let h = self.sim.hold && kind != Kind::One; self.sim.start(kind, g, h); self.seen.clear(); self.now = self.sim.read(); self.playing = true; }

    fn draw(&mut self, r: &egui_wgpu::RenderState, want: [u32; 2]) {
        if want != self.paint.size { self.paint.size = want; self.paint.view = picture(&r.device, want); r.renderer.write().update_egui_texture_from_wgpu_texture(&r.device, &self.paint.view, wgpu::FilterMode::Linear, self.paint.id); }
        let (sy, cy, sp, cp) = (self.turn.sin(), self.turn.cos(), self.tilt.sin(), self.tilt.cos());
        let f = [sy * cp, -sp, cy * cp];
        let right = [cy, 0.0, -sy];
        let up = [f[1] * right[2] - f[2] * right[1], f[2] * right[0] - f[0] * right[2], f[0] * right[1] - f[1] * right[0]];
        let side = (self.sim.dx * self.sim.n as f64) as f32;
        let spot = |p: [f32; 3]| p.map(|v| v / side + 0.5);
        let (a, b) = (spot(self.now.a), spot(self.now.b));
        let v: [f32; 24] = [0.5 - f[0] * self.far, 0.5 - f[1] * self.far, 0.5 - f[2] * self.far, want[0] as f32 / want[1] as f32, right[0], right[1], right[2], 0.5, up[0], up[1], up[2], self.bright, f[0], f[1], f[2], self.grid as u32 as f32, a[0], a[1], a[2], self.sim.n as f32, b[0], b[1], b[2], (self.sim.kind != Kind::One) as u32 as f32];
        r.queue.write_buffer(&self.paint.uni, 0, bytemuck::cast_slice(&v));
        let mut e = r.device.create_command_encoder(&Default::default());
        { let mut p = e.begin_render_pass(&wgpu::RenderPassDescriptor { color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: &self.paint.view, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store } })], ..Default::default() }); p.set_pipeline(&self.paint.pipe); p.set_bind_group(0, &self.paint.bind, &[]); p.draw(0..3, 0..1); }
        r.queue.submit([e.finish()]);
    }

    fn controls(&mut self, ui: &mut egui::Ui) {
        ui.add_space(8.0);
        ui.label(RichText::new("Two atoms").size(26.0).italics());
        ui.label(match self.sim.kind { Kind::Opposite => "Two hydrogen atoms whose electrons have opposite spins. Nothing tells them to bond.", Kind::Same => "Two hydrogen atoms whose electrons have the same spin. They may not share a state.", Kind::One => "One hydrogen atom on its own." });
        ui.label(RichText::new("Orange means on, or in use now.").color(DIM).small());
        for (k, t) in [(Kind::Opposite, "Two atoms, opposite spins"), (Kind::Same, "Two atoms, same spin"), (Kind::One, "One atom on its own")] { if choice(ui, self.sim.kind == k, t, if self.sim.kind == k { "in use" } else { "" }) { self.start(k); } }
        ui.add_space(6.0);
        if choice(ui, !self.playing, "Pause", if self.playing { "running" } else { "paused" }) { self.playing = !self.playing; }
        if choice(ui, false, "Start again", "") { let k = self.sim.kind; self.start(k); }
        if choice(ui, self.grid, "Show the grid", if self.grid { "on" } else { "off" }) { self.grid = !self.grid; }
        ui.add_space(6.0);
        if self.sim.kind != Kind::One {
            let free = !self.sim.hold;
            if choice(ui, free, "Atoms free to move", if free { "in use" } else { "" }) { self.sim.hold = false; self.playing = true; }
            if choice(ui, !free, "Held at a distance", if free { "" } else { "in use" }) { self.sim.gap = self.now.gap.clamp(0.8, 7.0); self.sim.hold = true; self.playing = true; }
            let mut g = (if self.sim.hold { self.sim.gap } else { self.now.gap }) * BOHR;
            ui.label("Distance, ångströms");
            // shown to two places but not rounded, or the slider would take hold of the atoms by itself
            if ui.add(egui::Slider::new(&mut g, 0.45..=3.7).custom_formatter(|x, _| format!("{x:.2}"))).changed() { self.sim.gap = g / BOHR; self.sim.hold = true; self.playing = true; }
            ui.label(RichText::new("Moving the slider holds the atoms there. Press \"Atoms free to move\" to let go.").color(DIM).small());
        }
        ui.add_space(6.0);
        ui.label("Brightness");
        ui.add(egui::Slider::new(&mut self.bright, 0.3..=2.5).fixed_decimals(1));
        ui.label(RichText::new("Drag the picture to turn it. Scroll to move in and out, right through the clouds.").color(DIM).small());
    }

    fn readings(&mut self, ui: &mut egui::Ui) {
        let (r, two) = (self.now, self.sim.kind != Kind::One);
        ui.add_space(8.0);
        ui.label(RichText::new("What the fields say").size(20.0).italics());
        let row = |ui: &mut egui::Ui, a: &str, b: String| { ui.horizontal(|ui| { ui.label(RichText::new(a).color(DIM)); ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| ui.label(b)); }); };
        if two {
            row(ui, "Distance between the nuclei", format!("{:.3} Å", r.gap * BOHR));
            if self.sim.kind == Kind::Opposite {
                row(ui, "Measured, for a real molecule", "0.741 Å".into());
                row(ui, "Energy let go by joining", format!("{:.2} eV", (-1.0 - r.energy) * HARTREE));
                row(ui, "Best this method can give", "3.64 eV".into());
                row(ui, "Measured", "4.75 eV".into());
            } else { row(ui, "Energy needed to hold them here", format!("{:.2} eV", (1.0 + r.energy) * HARTREE)); }
            row(ui, "The nuclei are", if r.force.abs() < 0.002 { "in balance".into() } else if r.force < 0.0 { "pulled together".into() } else { "pushed apart".into() });
            row(ui, "Clouds overlap", if self.sim.kind == Kind::Same { "not allowed".into() } else { format!("{:.0}%", 100.0 * r.overlap.abs()) });
        } else {
            row(ui, "Energy", format!("{:.2} eV", r.energy * HARTREE));
            row(ui, "Measured", "-13.60 eV".into());
        }
        row(ui, "Cube, each side", "1 nanometre".into());
        row(ui, "Field memory", format!("{:.0} MB", self.sim.bytes as f64 / 1e6));
        row(ui, "Frames a second", format!("{:.0}", self.fps));
        ui.add_space(8.0);
        if two { ui.label("Energy at each distance"); self.chart(ui); ui.label(RichText::new("Lines: predicted a different way, without the grid. Orange dots: what the fields did.").color(DIM).small()); }
        ui.add_space(4.0);
        ui.label(RichText::new("Orange cloud: one electron. Blue cloud: the other. White points: the nuclei, placed by hand. A cloud is brightest where its electron is most likely to be found.").color(DIM).small());
        ui.label(RichText::new("Each electron feels the other's average cloud, not its exact place. That is why the bond comes out weaker than measured.").color(DIM).small());
    }

    fn chart(&self, ui: &mut egui::Ui) {
        let (all, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 170.0), egui::Sense::hover());
        let p = ui.painter_at(all);
        let area = egui::Rect::from_min_max(all.min + egui::vec2(38.0, 6.0), all.max - egui::vec2(6.0, 22.0));
        let at = |g: f64, e: f64| { let (x, y) = ((g * BOHR - 0.4) / 2.8, ((e + 1.0) * HARTREE + 4.2) / 8.2); egui::pos2(area.left() + area.width() * x as f32, area.bottom() - area.height() * y as f32) };
        let font = egui::FontId::proportional(11.0);
        for ev in [-4.0, -2.0, 0.0, 2.0, 4.0] { let y = at(1.0, -1.0 + ev / HARTREE).y; p.hline(area.x_range(), y, (1.0, Color32::from_gray(if ev == 0.0 { 90 } else { 38 }))); p.text(egui::pos2(area.left() - 5.0, y), egui::Align2::RIGHT_CENTER, format!("{ev:+.0} eV"), font.clone(), DIM); }
        for a in [0.5, 1.0, 1.5, 2.0, 2.5, 3.0] { p.text(egui::pos2(at(a / BOHR, 0.0).x, area.bottom() + 11.0), egui::Align2::CENTER_CENTER, format!("{a} Å"), font.clone(), DIM); }
        let inside = p.with_clip_rect(area);
        for (k, l) in self.line.iter().enumerate() { let on = (k == 1) == (self.sim.kind == Kind::Same); let c = if on { COLD } else { Color32::from_gray(70) }; for w in l.windows(2) { inside.line_segment([at(w[0].0, w[0].1), at(w[1].0, w[1].1)], (1.6, c)); } }
        for q in &self.seen { inside.circle_filled(at(q.0, q.1), 1.6, WARM); }
        inside.circle_filled(at(self.now.gap, self.now.energy), 4.5, WARM);
    }
}

/// A full-width button that says in words what it is doing.
fn choice(ui: &mut egui::Ui, on: bool, text: &str, state: &str) -> bool {
    let c = if on { WARM } else { INK };
    let b = egui::Button::new(RichText::new(text).color(c)).right_text(RichText::new(state).small().color(if on { WARM } else { DIM })).min_size(egui::vec2(ui.available_width(), 30.0)).fill(Color32::from_rgb(26, 36, 32)).stroke((1.0, if on { WARM } else { Color32::from_rgb(107, 122, 112) }));
    ui.add(b).clicked()
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        while let Ok((same, g, e)) = self.post.try_recv() { self.line[same as usize].push((g, e)); }
        self.frame += 1;
        let dt = ctx.input(|i| i.unstable_dt).clamp(0.001, 0.5);
        self.fps += (1.0 / dt - self.fps) * 0.05;
        if self.playing { self.sim.step(self.per); }
        if self.frame % 10 == 0 { self.now = self.sim.read(); if self.playing && self.sim.steps > 60 { self.seen.push((self.now.gap, self.now.energy)); } if self.seen.len() > 3000 { self.seen.remove(0); } self.per = if self.fps < 18.0 { 1 } else if self.fps > 28.0 { (self.per + 1).min(6) } else { self.per }; } else { self.sim.wait(); }
        egui::Panel::left("controls").exact_size(290.0).resizable(false).show(ui, |ui| { egui::ScrollArea::vertical().show(ui, |ui| self.controls(ui)); });
        egui::Panel::right("readings").exact_size(320.0).resizable(false).show(ui, |ui| { egui::ScrollArea::vertical().show(ui, |ui| self.readings(ui)); });
        egui::CentralPanel::no_frame().show(ui, |ui| {
            let size = ui.available_size();
            let k = (1000.0 / size.x).min(1.0);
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
                println!("{:?}\n{:.0} frames a second, {} steps a frame, {} steps", self.now, self.fps, self.per, self.sim.steps);
                let done = ctx.clone();
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::ScreenshotCallback::new(move |m| { std::fs::write(file, png(m.width() as u32, m.height() as u32, m.as_raw())).expect("could not save the picture"); done.send_viewport_cmd(egui::ViewportCommand::Close); })));
            }
        }
        ctx.request_repaint();
    }
}

/// A plain, uncompressed PNG, so no picture library is needed.
fn png(w: u32, h: u32, rgba: &[u8]) -> Vec<u8> {
    let crc = |d: &[u8]| !d.iter().fold(!0u32, |c, &b| (0..8).fold(c ^ b as u32, |c, _| if c & 1 == 1 { (c >> 1) ^ 0xEDB88320 } else { c >> 1 }));
    let mut raw = Vec::with_capacity(rgba.len() + h as usize);
    for row in rgba.chunks(w as usize * 4) { raw.push(0); raw.extend_from_slice(row); }
    let (mut a, mut b) = (1u32, 0u32);
    for &x in &raw { a = (a + x as u32) % 65521; b = (b + a) % 65521; }
    let mut z = vec![0x78, 1];
    let last = (raw.len() - 1) / 65535;
    for (i, c) in raw.chunks(65535).enumerate() { z.push((i == last) as u8); z.extend_from_slice(&(c.len() as u16).to_le_bytes()); z.extend_from_slice(&(!(c.len() as u16)).to_le_bytes()); z.extend_from_slice(c); }
    z.extend_from_slice(&(b << 16 | a).to_be_bytes());
    let mut head = [w.to_be_bytes(), h.to_be_bytes()].concat();
    head.extend_from_slice(&[8, 6, 0, 0, 0]);
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    for (name, d) in [(b"IHDR", &head), (b"IDAT", &z), (b"IEND", &vec![])] { let body = [&name[..], &d[..]].concat(); out.extend_from_slice(&(d.len() as u32).to_be_bytes()); out.extend_from_slice(&body); out.extend_from_slice(&crc(&body).to_be_bytes()); }
    out
}
