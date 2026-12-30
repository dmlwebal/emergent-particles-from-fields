//! The window: a live 3D view in the middle, controls on the left, the 17 fields and the readings on the right.
use crate::{look::{choice, dress, picture, png, DIM, INK, WARM}, paint::{Camera, Light, Painter, Seen}, sim::{self, Group, Reading, Sim, Start, LIST}};
use eframe::{egui, egui_wgpu, wgpu};
use egui::{Color32, RichText};
use std::sync::Arc;

const SIZES: [usize; 9] = [32, 48, 64, 96, 128, 160, 192, 256, 384];
fn colour(g: Group) -> Color32 { match g { Group::Quark => Color32::from_rgb(255, 146, 70), Group::Lepton => Color32::from_rgb(77, 187, 242), Group::Force => Color32::from_rgb(165, 125, 255), Group::Higgs => Color32::from_rgb(158, 208, 82) } }
fn the(k: usize) -> String { format!("the {} field", LIST[k].name) }
/// 212345 as 212,345
fn commas(x: f64) -> String { let s = format!("{:.0}", x); s.chars().enumerate().flat_map(|(i, c)| { let gap = i > 0 && (s.len() - i) % 3 == 0; gap.then_some(',').into_iter().chain([c]) }).collect() }

pub struct App {
    sim: Sim, paint: Painter, light: Light, view: wgpu::TextureView, size: [u32; 2], id: egui::TextureId, most: u64,
    now: Reading, first: f64, kind: Start, seen: Seen, want: Option<usize>, say: String, cam: Camera, bright: f32,
    playing: bool, watched: f64, seed: i32, frame: u64, per: u32, fps: f32, clock: (std::time::Instant, u32), shot: Option<(String, f64)>, asked: bool,
}

/// `shot`: save a picture of the window to this file after so many seconds, then close.
pub fn run(kind: Start, n: usize, shot: Option<(String, f64)>) -> eframe::Result {
    let mut o = eframe::NativeOptions { viewport: egui::ViewportBuilder::default().with_inner_size([1460.0, 900.0]).with_title("All 17 fields"), renderer: eframe::Renderer::Wgpu, ..Default::default() };
    if let egui_wgpu::WgpuSetup::CreateNew(c) = &mut o.wgpu_options.wgpu_setup { c.device_descriptor = Arc::new(sim::wish); } // ask for all the memory the chip will give
    eframe::run_native("All 17 fields", o, Box::new(move |cc| Ok(Box::new(App::new(cc, kind, n, shot)))))
}

impl App {
    fn new(cc: &eframe::CreationContext, kind: Start, n: usize, shot: Option<(String, f64)>) -> App {
        dress(&cc.egui_ctx);
        let r: &egui_wgpu::RenderState = cc.wgpu_render_state.as_ref().expect("no graphics chip found");
        let most = r.device.limits().max_storage_buffer_binding_size as u64;
        if sim::largest(n) > most { eprintln!("This cube needs one field of {} MB; this graphics chip allows {} MB.", sim::largest(n) / 1_000_000, most / 1_000_000); std::process::exit(1); }
        let sim = Sim::new(&r.device, &r.queue, n);
        let paint = Painter::new(&r.device, &sim);
        let size = [900, 800];
        let view = picture(&r.device, size);
        let id = r.renderer.write().register_native_texture(&r.device, &view, wgpu::FilterMode::Linear);
        let mut a = App { sim, paint, light: Light::default(), view, size, id, most, now: Reading::default(), first: 0.0, kind, seen: Seen::All, want: None, say: String::new(), cam: Camera { turn: 0.5, tilt: 0.36, far: 1.75 }, bright: 0.0, playing: true, watched: 0.0, seed: 0, frame: 0, per: 2, fps: 20.0, clock: (std::time::Instant::now(), 0), shot, asked: false };
        a.begin(kind);
        a
    }

    fn begin(&mut self, kind: Start) {
        self.kind = kind;
        self.seed += 1;
        self.sim.start(kind, self.seed);
        (self.watched, self.playing) = (0.0, true);
        self.say = match kind {
            Start::Big => "The Higgs field starts at zero, so nothing has any mass. It then falls to its resting strength, as it did just after the Big Bang, and the energy it lets go shakes the other fields.".into(),
            Start::All => "A pulse in each of the 17 fields, at random places.".into(),
            Start::One(k) => format!("A pulse in {} only. Any energy that turns up in another field got there through the forces or the Higgs field.", the(k)),
            Start::Rest => "Empty space.".into(),
        };
        self.see(self.seen);
        self.first = self.now.total;
    }
    fn see(&mut self, seen: Seen) { self.seen = seen; Light::choose(&mut self.sim, seen); self.read(true); }
    fn read(&mut self, fresh: bool) {
        self.now = self.sim.count(fresh);
        if !self.now.total.is_finite() { self.playing = false; self.say = "The numbers have become invalid, so the run has stopped. Start again.".into(); return; }
        let r = self.now.clone();
        self.light.set(&mut self.sim, &r, self.bright, 0.4, 0.3, fresh);
    }

    /// A new grid. The old one is given up first, so both never need to fit at once.
    fn change(&mut self, r: &egui_wgpu::RenderState) {
        let Some(n) = self.want.take() else { return };
        self.sim = Sim::new(&r.device, &r.queue, 16);
        self.paint.attach(&r.device, &self.sim);
        self.sim.wait();
        let watch = r.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let new = Sim::new(&r.device, &r.queue, n);
        let full = pollster::block_on(watch.pop()).is_some();
        self.sim = if full { drop(new); Sim::new(&r.device, &r.queue, 48) } else { new };
        self.paint.attach(&r.device, &self.sim);
        self.begin(self.kind);
        if full { self.say = format!("There is not enough graphics memory free for {n} a side, so this is 48 a side."); }
    }

    fn controls(&mut self, ui: &mut egui::Ui) {
        ui.add_space(8.0);
        ui.label(RichText::new("All 17 fields").size(26.0).italics());
        ui.label(&self.say);
        ui.label(RichText::new("Orange words mean on, or in use now.").color(DIM).small());
        if choice(ui, !self.playing, "Pause", if self.playing { "running" } else { "paused" }) { self.playing = !self.playing; }
        ui.add_space(6.0);
        ui.label("Start with");
        for (k, t) in [(Start::Big, "Switch the Higgs field on"), (Start::All, "Shake all 17 fields")] { let on = self.kind == k; if choice(ui, on, t, if on { "in use" } else { "" }) { self.begin(k); } }
        ui.label(RichText::new("To shake just one field, press Shake beside it in the list.").color(DIM).small());
        ui.add_space(6.0);
        ui.label("Look at");
        for (s, t) in [(Seen::All, "All of them"), (Seen::Only(Group::Quark), "Quarks only"), (Seen::Only(Group::Lepton), "Leptons only"), (Seen::Only(Group::Force), "Forces only"), (Seen::Only(Group::Higgs), "Higgs only")] { let on = self.seen == s; if choice(ui, on, t, if on { "in use" } else { "" }) { self.see(s); } }
        ui.horizontal_wrapped(|ui| for (g, t) in [(Group::Quark, "quarks"), (Group::Lepton, "leptons"), (Group::Force, "forces"), (Group::Higgs, "Higgs")] { let (q, _) = ui.allocate_exact_size(egui::vec2(10.0, 14.0), egui::Sense::hover()); ui.painter().circle_filled(q.center(), 5.0, colour(g)); ui.label(RichText::new(t).color(colour(g))); });
        ui.label(RichText::new(match self.seen { Seen::One(k) => format!("Showing only {}, brightened to suit, so a faint field can look strong. Its true share is in the list.", the(k)), _ => "Each colour is brightened to suit, so a faint one can look strong. The true shares are in the list.".into() }).color(DIM).small());
        ui.add_space(6.0);
        ui.label("Brightness");
        let b = ui.add(egui::Slider::new(&mut self.bright, -1.5..=1.5).custom_formatter(|v, _| if v.abs() < 0.03 { "normal".into() } else { format!("× {:.2}", 10f64.powf(v)) }));
        if b.changed() { let r = self.now.clone(); self.light.set(&mut self.sim, &r, self.bright, 0.4, 0.3, false); }
        ui.label(RichText::new("Drag the picture to turn it. Scroll to move in and out.").color(DIM).small());
        ui.add_space(6.0);
        ui.label("Points along each side of the cube");
        for n in SIZES { let (on, fits) = (n == self.sim.n, sim::largest(n) <= self.most); if choice(ui, on, &{ let m = sim::memory(n) as f64 / 1e6; if m < 1000.0 { format!("{n}  ({m:.0} MB)") } else { format!("{n}  ({:.1} GB)", m / 1000.0) } }, if on { "in use" } else if fits { "" } else { "too big here" }) && fits && !on { self.want = Some(n); } }
        ui.label(RichText::new("More points make a larger cube, and run slower. Above 64 needs a strong graphics card. Changing it starts again.").color(DIM).small());
        ui.add_space(8.0);
    }

    fn readings(&mut self, ui: &mut egui::Ui) {
        let r = self.now.clone();
        ui.add_space(8.0);
        ui.label(RichText::new("Where the energy is").size(20.0).italics());
        let most = r.energy.iter().cloned().fold(1e-30, f64::max);
        let (mut look, mut shake) = (None, None);
        egui::Grid::new("fields").num_columns(5).spacing([10.0, 3.0]).show(ui, |ui| {
            for t in ["Field", "Mass, GeV", "Charge", "Share", ""] { ui.label(RichText::new(t).color(DIM).small()); }
            ui.end_row();
            for (k, f) in LIST.iter().enumerate() {
                ui.horizontal(|ui| { ui.spacing_mut().item_spacing.x = 6.0; let (q, _) = ui.allocate_exact_size(egui::vec2(9.0, 14.0), egui::Sense::hover()); ui.painter().circle_filled(q.center(), 4.5, colour(f.group)); ui.label(f.name); });
                ui.label(if f.group == Group::Lepton && f.iso == 0 { "tiny".into() } else if f.mass == 0.0 { "0".into() } else if f.mass >= 100.0 { format!("{:.1}", f.mass) } else { let d = (2 - f.mass.log10().floor() as i32).max(0) as usize; format!("{:.d$}", f.mass) });
                ui.label(f.charge);
                let s = 100.0 * r.energy[k] / r.total.max(1e-30);
                ui.vertical(|ui| { ui.spacing_mut().item_spacing.y = 1.0; ui.label(if s >= 10.0 { format!("{s:.0}%") } else if s >= 0.1 { format!("{s:.1}%") } else if s > 1e-9 { "< 0.1%".into() } else { "none".into() }); let (b, _) = ui.allocate_exact_size(egui::vec2(58.0, 3.0), egui::Sense::hover()); ui.painter().rect_filled(egui::Rect::from_min_size(b.min, egui::vec2(58.0 * (r.energy[k] / most).clamp(0.0, 1.0) as f32, 3.0)), 1.0, colour(f.group)); });
                ui.horizontal(|ui| { ui.spacing_mut().item_spacing.x = 5.0;
                    let mut b = |on: bool, t: &str| { let c = if on { WARM } else { INK }; ui.add(egui::Button::new(RichText::new(t).color(c).small()).min_size(egui::vec2(46.0, 24.0)).fill(Color32::from_rgb(26, 36, 32)).stroke((1.0, if on { WARM } else { Color32::from_rgb(107, 122, 112) }))).clicked() };
                    if b(self.seen == Seen::One(k), "Look") { look = Some(k); }
                    if b(self.kind == Start::One(k), "Shake") { shake = Some(k); } });
                ui.end_row();
            }
        });
        if let Some(k) = look { self.see(if self.seen == Seen::One(k) { Seen::All } else { Seen::One(k) }); }
        if let Some(k) = shake { self.seen = Seen::All; self.begin(Start::One(k)); }
        ui.label(RichText::new("Share is how much of all the energy in the cube this field holds now.").color(DIM).small());
        ui.add_space(4.0);
        let row = |ui: &mut egui::Ui, a: &str, b: String| { ui.horizontal(|ui| { ui.label(RichText::new(a).color(DIM)); ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| ui.label(b)); }); };
        let sign = |v: f64| if v.abs() < 0.05 { "0".to_string() } else { format!("{}{:.1}", if v > 0.0 { "+" } else { "−" }, v.abs()) };
        row(ui, "Higgs field strength", format!("{:.3}", r.higgs));
        row(ui, "Total energy", format!("{} GeV", commas(r.total * sim::vev())));
        let d = 100.0 * (r.total / self.first.max(1e-30) - 1.0);
        row(ui, "Energy gained or lost by error", if d.abs() < 0.001 { "under 0.001%".into() } else { format!("{}{:.3}%", if d > 0.0 { "+" } else { "−" }, d.abs()) });
        row(ui, "Charge on quarks and leptons", sign(r.charge));
        row(ui, "Charge on W bosons", sign(-r.charge));
        let g = (0..3).map(|i| if r.flow[i] > 1e-9 { r.gauss[i] / r.flow[i] } else { 0.0 }).fold(0.0, f64::max);
        row(ui, "Gauss's law, worst error", if g < 1e-5 { "under 0.001%".into() } else { format!("{:.3}%", 100.0 * g) });
        row(ui, "Time inside the cube", format!("{} rontoseconds", commas(r.time * sim::seconds() * 1e27)));
        row(ui, "You have watched for", if self.watched < 60.0 { let s = self.watched as u32; format!("{s} second{}", if s == 1 { "" } else { "s" }) } else { format!("{} min {} s", self.watched as u32 / 60, self.watched as u32 % 60) });
        row(ui, "Cube, each side", format!("{:.1} attometres", self.sim.n as f64 * sim::metres() * 1e18));
        row(ui, "Points in the grid", commas((self.sim.n as f64).powi(3)));
        row(ui, "Field memory", format!("{} MB", commas(self.sim.bytes as f64 / 1e6)));
        row(ui, "Frames a second, steps a frame", format!("{:.0}, {}", self.fps, self.per));
        ui.add_space(4.0);
        let small = |ui: &mut egui::Ui, t: &str| { ui.label(RichText::new(t).color(DIM).small()); };
        small(ui, "An attometre is a billionth of a billionth of a metre. A proton is about 1,700 of them across. A rontosecond is a billionth of a billionth of a billionth of a second.");
        small(ui, "Higgs field strength is 1 when it is at rest, as it is around us now. At 0, nothing would have any mass.");
        small(ui, "The two charges always cancel, because the cube wraps round. Gauss's law ties each charge to the force lines leaving it. A small error means the three forces are being worked out properly.");
        egui::CollapsingHeader::new("What is real here, and what is not").default_open(true).show(ui, |ui| {
            small(ui, "Real: all 17 fields are present, the electron field included. Each has its measured mass and electric charge. The strong, weak and electromagnetic forces follow the equations of the Standard Model, and every mass comes from the Higgs field.");
            small(ui, "Simplified: the 12 matter fields are plain waves without spin, so they do not refuse to share a place as real electrons and quarks do. All the fields are classical waves, so quarks do not lock together into protons. The three families do not mix. Neutrino masses are set to zero, because they are too small to have been measured.");
            small(ui, "Left out: gravity. At its real strength it would change nothing you could see here.");
        });
        ui.add_space(8.0);
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.change(frame.wgpu_render_state().unwrap());
        self.frame += 1;
        let dt = ctx.input(|i| i.unstable_dt).clamp(0.001, 1.0);
        self.clock.1 += 1;
        let gone = self.clock.0.elapsed().as_secs_f32();
        let fresh = gone > 0.5 && self.clock.1 > 2;
        if fresh { self.fps = (self.clock.1 - 1) as f32 / gone; self.clock = (std::time::Instant::now(), 1); }
        if self.playing { self.sim.step(self.per, true); self.watched += dt as f64; } else { self.sim.step(0, true); }
        if self.playing && self.frame % 2 == 0 { self.read(false); } else { self.sim.wait(); }
        if self.playing && fresh { self.per = if self.fps > 30.0 { (self.per + 1).min(8) } else if self.fps < 18.0 { (self.per - 1).max(1) } else { self.per }; }
        egui::Panel::left("controls").exact_size(300.0).resizable(false).show(ui, |ui| { egui::ScrollArea::vertical().show(ui, |ui| self.controls(ui)); });
        egui::Panel::right("readings").exact_size(450.0).resizable(false).show(ui, |ui| { egui::ScrollArea::vertical().show(ui, |ui| self.readings(ui)); });
        egui::CentralPanel::no_frame().show(ui, |ui| {
            let size = ui.available_size();
            let k = (900.0 / size.x).min(1.0);
            let want = [(size.x * k).max(16.0) as u32, (size.y * k).max(16.0) as u32];
            let r = frame.wgpu_render_state().unwrap();
            if want != self.size { self.size = want; self.view = picture(&r.device, want); r.renderer.write().update_egui_texture_from_wgpu_texture(&r.device, &self.view, wgpu::FilterMode::Linear, self.id); }
            self.paint.draw(&self.sim, &self.view, want, self.cam);
            let r = ui.add(egui::Image::new((self.id, size)).sense(egui::Sense::drag()));
            let d = r.drag_delta();
            self.cam.turn -= d.x * 0.006;
            self.cam.tilt = (self.cam.tilt + d.y * 0.006).clamp(-1.5, 1.5);
            if r.hovered() { self.cam.far = (self.cam.far * (-ctx.input(|i| i.smooth_scroll_delta().y) * 0.002).exp()).clamp(0.02, 4.0); }
        });
        if let Some((file, after)) = self.shot.clone() {
            if !self.asked && ctx.input(|i| i.time) > after {
                self.asked = true;
                println!("{:.0} frames a second, {} steps a frame, {} steps", self.fps, self.per, self.sim.steps);
                let done = ctx.clone();
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::ScreenshotCallback::new(move |m| { std::fs::write(file, png(m.width() as u32, m.height() as u32, m.as_raw())).expect("could not save the picture"); done.send_viewport_cmd(egui::ViewportCommand::Close); })));
            }
        }
        ctx.request_repaint();
    }
}
