//! What the windows share: colours, buttons, the picture they draw into, and saving a screenshot.
use eframe::{egui, wgpu};
use egui::{Color32, RichText};

pub const INK: Color32 = Color32::from_rgb(238, 240, 228);
pub const DIM: Color32 = Color32::from_rgb(180, 189, 174);
pub const WARM: Color32 = Color32::from_rgb(255, 176, 102);
pub const COLD: Color32 = Color32::from_rgb(111, 211, 230);
pub const DARK: Color32 = Color32::from_rgb(11, 17, 15);

pub fn dress(ctx: &egui::Context) {
    ctx.set_theme(egui::Theme::Dark);
    ctx.all_styles_mut(|s| {
        s.visuals.panel_fill = DARK;
        s.visuals.override_text_color = Some(INK);
        s.visuals.selection.bg_fill = Color32::from_rgb(90, 62, 36);
        s.spacing.item_spacing = egui::vec2(8.0, 7.0);
        s.spacing.slider_width = 150.0;
        for (k, f) in s.text_styles.iter_mut() { f.size *= if *k == egui::TextStyle::Small { 1.45 } else { 1.15 }; }
    });
}

pub fn picture(device: &wgpu::Device, size: [u32; 2]) -> wgpu::TextureView {
    device.create_texture(&wgpu::TextureDescriptor { label: None, size: wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format: wgpu::TextureFormat::Rgba8Unorm, usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING, view_formats: &[] }).create_view(&Default::default())
}

/// A full-width button that says in words what it is doing.
pub fn choice(ui: &mut egui::Ui, on: bool, text: &str, state: &str) -> bool {
    let c = if on { WARM } else { INK };
    let b = egui::Button::new(RichText::new(text).color(c)).right_text(RichText::new(state).small().color(if on { WARM } else { DIM })).min_size(egui::vec2(ui.available_width(), 30.0)).fill(Color32::from_rgb(26, 36, 32)).stroke((1.0, if on { WARM } else { Color32::from_rgb(107, 122, 112) }));
    ui.add(b).clicked()
}

/// A plain, uncompressed PNG, so no picture library is needed.
pub fn png(w: u32, h: u32, rgba: &[u8]) -> Vec<u8> {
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
