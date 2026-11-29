use gtk4::cairo;
use gtk4::prelude::*;
use gtk4::{DrawingArea, Overlay, Widget};
use std::cell::RefCell;
use std::f64::consts::PI;
use std::fs;
use std::rc::Rc;

pub const FONT_BYTES: &[u8] = include_bytes!("../assets/fonts/Tiny5-Regular.ttf");

#[derive(Clone)]
pub struct UiState {
    pub status_state: String,
    pub status_text: String,
    pub theme_mode: String,
    pub bg_phase: f64,
    pub glow_phase: f64,
    pub transitioning: bool,
}

impl Default for UiState {
    fn default() -> Self {
        Self { status_state: "disconnected".into(), status_text: "Отключено".into(), theme_mode: "dark".into(), bg_phase: 0.0, glow_phase: 0.0, transitioning: false }
    }
}

pub fn register_bundled_font() {
    if let Some(mut dir) = dirs::data_local_dir() {
        dir.push("fonts"); let _ = fs::create_dir_all(&dir); dir.push("Tiny5-Regular.ttf");
        if !dir.exists() { let _ = fs::write(&dir, FONT_BYTES); }
        if let Ok(c_path) = std::ffi::CString::new(dir.to_string_lossy().as_bytes()) {
            #[link(name = "fontconfig")] extern "C" { fn FcConfigAppFontAddFile(config: *mut std::ffi::c_void, file: *const libc::c_char) -> i32; }
            unsafe { FcConfigAppFontAddFile(std::ptr::null_mut(), c_path.as_ptr()); }
        }
    }
}

pub const DARK_CSS: &str = r#"
* { font-family: "Tiny5", "Exo 2", sans-serif; }
.main-window, .outer-box { background-color: #0b1017; color: #e2e8f0; }
.card { background: rgba(12, 19, 28, 0.35); border-radius: 16px; }
.nav-island { background: rgba(14, 24, 36, 0.45); border: 1px solid rgba(45, 212, 191, 0.35); border-radius: 14px; padding: 4px; }
.nav-icon-btn { background: transparent; border: 1px solid transparent; border-radius: 10px; color: #8aa0b8; min-width: 44px; min-height: 38px; }
.nav-icon-btn:hover { background: rgba(45, 212, 191, 0.14); color: #e2e8f0; }
.nav-icon-btn.active { background: rgba(45, 212, 191, 0.22); border-color: rgba(45, 212, 191, 0.55); color: #5eead4; }
.crystal-btn { background: transparent; border: none; box-shadow: none; padding: 0; transition: transform 180ms ease; } .crystal-btn:hover { transform: scale(1.04); } .crystal-btn:active { transform: scale(0.97); }
.profile-pill { background: rgba(18, 30, 45, 0.32); border: none; border-radius: 12px; padding: 6px 12px; }
.pill-arrow { background: rgba(28, 44, 62, 0.38); color: #94a3b8; border: none; border-radius: 9px; min-width: 36px; min-height: 36px; font-size: 16px; }
.pill-arrow:hover:not(:disabled) { color: #2dd4bf; background: rgba(45, 212, 191, 0.18); }
.pill-label { color: #e2e8f0; font-size: 16px; }
.settings-title, .config-title { font-size: 24px; color: #f1f5f9; margin-bottom: 4px; }
.section-label, .interface-label { font-size: 17px; color: #e2e8f0; }
.hint-text { font-size: 15px; color: #94a3b8; }
switch { min-width: 52px; min-height: 28px; }
switch:checked { background-color: #2dd4bf; border-color: #2dd4bf; }
.config-textview, .config-textview text { font-family: "JetBrains Mono", monospace; font-size: 13px; background-color: rgba(11, 18, 28, 0.55); color: #cbd5e1; padding: 12px; border-radius: 12px; border: 1px solid rgba(45, 212, 191, 0.25); }
.config-save-btn { background: rgba(24, 38, 54, 0.34); color: #e2e8f0; border: none; border-radius: 10px; padding: 10px 16px; font-size: 16px; }
.config-save-btn:hover { background: rgba(45, 212, 191, 0.16); color: #5eead4; }
.config-gen-btn { background: rgba(20, 46, 56, 0.38); color: #5eead4; border: none; border-radius: 10px; padding: 10px 16px; font-size: 16px; }
.config-gen-btn:hover { background: rgba(45, 212, 191, 0.22); }
"#;

pub const LIGHT_CSS: &str = r#"
* { font-family: "Tiny5", "Exo 2", sans-serif; }
.main-window, .outer-box { background-color: #dce8ef; color: #0f172a; }
.card { background: rgba(244, 249, 252, 0.32); border-radius: 16px; }
.nav-island { background: rgba(255, 255, 255, 0.58); border: 1px solid rgba(13, 148, 136, 0.38); border-radius: 14px; padding: 4px; }
.nav-icon-btn { background: transparent; border: 1px solid transparent; border-radius: 10px; color: #475569; min-width: 44px; min-height: 38px; }
.nav-icon-btn:hover { background: rgba(13, 148, 136, 0.12); color: #0f172a; }
.nav-icon-btn.active { background: rgba(13, 148, 136, 0.20); border-color: rgba(13, 148, 136, 0.55); color: #0f766e; }
.crystal-btn { background: transparent; border: none; box-shadow: none; padding: 0; transition: transform 180ms ease; } .crystal-btn:hover { transform: scale(1.04); } .crystal-btn:active { transform: scale(0.97); }
.profile-pill { background: rgba(255, 255, 255, 0.42); border: none; border-radius: 12px; padding: 6px 12px; }
.pill-arrow { background: rgba(241, 245, 249, 0.55); color: #334155; border: none; border-radius: 9px; min-width: 36px; min-height: 36px; font-size: 16px; }
.pill-arrow:hover:not(:disabled) { color: #0f766e; background: rgba(13, 148, 136, 0.16); }
.pill-label { color: #0f172a; font-size: 16px; }
.settings-title, .config-title { font-size: 24px; color: #0f172a; margin-bottom: 4px; }
.section-label, .interface-label { font-size: 17px; color: #1e293b; }
.hint-text { font-size: 15px; color: #475569; }
switch { min-width: 52px; min-height: 28px; }
switch:checked { background-color: #0d9488; border-color: #0d9488; }
.config-textview, .config-textview text { font-family: "JetBrains Mono", monospace; font-size: 13px; background-color: rgba(255, 255, 255, 0.65); color: #0f172a; padding: 12px; border-radius: 12px; border: 1px solid rgba(13, 148, 136, 0.30); }
.config-save-btn { background: rgba(255, 255, 255, 0.44); color: #0f172a; border: none; border-radius: 10px; padding: 10px 16px; font-size: 16px; }
.config-save-btn:hover { background: rgba(13, 148, 136, 0.16); color: #0f766e; }
.config-gen-btn { background: rgba(204, 242, 238, 0.50); color: #0f766e; border: none; border-radius: 10px; padding: 10px 16px; font-size: 16px; }
.config-gen-btn:hover { background: rgba(13, 148, 136, 0.22); }
"#;
pub fn draw_crystal_shard(cr: &cairo::Context, pts: &[(f64, f64)], base: (f64, f64, f64), mid: (f64, f64, f64), tip: (f64, f64, f64), glow: (f64, f64, f64, f64), lw: f64) {
    if pts.len() < 3 { return; }
    let cx = pts.iter().map(|p| p.0).sum::<f64>() / pts.len() as f64;
    let cy = pts.iter().map(|p| p.1).sum::<f64>() / pts.len() as f64;
    let min_x = pts.iter().map(|p| p.0).fold(f64::INFINITY, f64::min);
    let max_x = pts.iter().map(|p| p.0).fold(f64::NEG_INFINITY, f64::max);
    let min_y = pts.iter().map(|p| p.1).fold(f64::INFINITY, f64::min);
    let max_y = pts.iter().map(|p| p.1).fold(f64::NEG_INFINITY, f64::max);
    let grad = cairo::LinearGradient::new(min_x, max_y, max_x, min_y);
    grad.add_color_stop_rgb(0.0, base.0, base.1, base.2);
    grad.add_color_stop_rgb(0.55, mid.0, mid.1, mid.2);
    grad.add_color_stop_rgb(1.0, tip.0, tip.1, tip.2);
    cr.move_to(pts[0].0, pts[0].1);
    for &(x, y) in &pts[1..] { cr.line_to(x, y); }
    cr.close_path();
    let _ = cr.set_source(&grad);
    let _ = cr.fill_preserve();
    cr.set_line_width((lw - 0.3).max(0.8));
    cr.set_source_rgba(tip.0, tip.1, tip.2, 0.28);
    for &(px, py) in pts { cr.move_to(px, py); cr.line_to(cx, cy); }
    let _ = cr.stroke();
    cr.move_to(pts[0].0, pts[0].1);
    for &(x, y) in &pts[1..] { cr.line_to(x, y); }
    cr.close_path();
    cr.set_source_rgba(glow.0, glow.1, glow.2, glow.3);
    cr.set_line_width(lw);
    let _ = cr.stroke();
}

pub fn wrap_with_crystals(widget: &impl IsA<Widget>, state: Rc<RefCell<UiState>>) -> Overlay {
    let ov = Overlay::new();
    ov.set_halign(widget.halign());
    ov.set_valign(widget.valign());
    ov.set_child(Some(widget));
    let canvas = DrawingArea::new();
    canvas.set_can_target(false);
    canvas.set_hexpand(true);
    canvas.set_vexpand(true);
    canvas.set_draw_func(move |_, cr, w, h| {
        let st = state.borrow();
        let is_light = st.theme_mode == "light";
        let conn = st.status_state == "connected";
        let (base, mid, tip, glow) = if is_light {
            ((0.58, 0.68, 0.76), (0.76, 0.85, 0.91), (0.95, 0.98, 1.0),
             if conn { (0.05, 0.58, 0.53, 0.75) } else { (0.25, 0.42, 0.52, 0.55) })
        } else {
            ((0.04, 0.07, 0.10), (0.19, 0.26, 0.32), (0.68, 0.96, 0.92),
             if conn { (0.18, 0.85, 0.76, 0.72) } else { (0.55, 0.75, 0.88, 0.50) })
        };
        let (wf, hf) = (w as f64, h as f64);
        let mini = [
            [(0.0, 0.0), (16.0, 0.0), (12.0, 6.0), (6.0, 12.0), (0.0, 16.0)],
            [(wf, 0.0), (wf - 16.0, 0.0), (wf - 12.0, 6.0), (wf - 6.0, 12.0), (wf, 16.0)],
            [(0.0, hf), (16.0, hf), (12.0, hf - 6.0), (6.0, hf - 12.0), (0.0, hf - 16.0)],
            [(wf, hf), (wf - 16.0, hf), (wf - 12.0, hf - 6.0), (wf - 6.0, hf - 12.0), (wf, hf - 16.0)],
        ];
        for shard in &mini { draw_crystal_shard(cr, shard, base, mid, tip, glow, 1.0); }
    });
    ov.add_overlay(&canvas);
    ov
}

pub fn draw_stibnite_bg(cr: &cairo::Context, width: f64, height: f64, st: &UiState) {
    let t = st.bg_phase;
    let is_light = st.theme_mode == "light";
    let base_grad = cairo::LinearGradient::new(0.0, 0.0, width, height);
    if is_light {
        base_grad.add_color_stop_rgb(0.0, 0.84, 0.90, 0.94);
        base_grad.add_color_stop_rgb(0.5, 0.90, 0.95, 0.97);
        base_grad.add_color_stop_rgb(1.0, 0.81, 0.88, 0.92);
    } else {
        base_grad.add_color_stop_rgb(0.0, 0.045, 0.070, 0.100);
        base_grad.add_color_stop_rgb(0.5, 0.065, 0.098, 0.135);
        base_grad.add_color_stop_rgb(1.0, 0.040, 0.062, 0.090);
    }
    let _ = cr.set_source(&base_grad);
    cr.rectangle(0.0, 0.0, width, height);
    let _ = cr.fill();
    let x1 = width * (0.5 + 0.34 * t.sin());
    let y1 = height * (0.38 + 0.26 * t.cos());
    let x2 = width * (0.5 - 0.32 * t.cos());
    let y2 = height * (0.64 + 0.24 * (2.0 * t).sin());
    let (c1, c2, beam_c) = match st.status_state.as_str() {
        "connected" => if is_light {
            ((0.05, 0.72, 0.65, 0.24), (0.12, 0.52, 0.85, 0.18), (0.08, 0.78, 0.70, 0.15))
        } else {
            ((0.14, 0.82, 0.74, 0.28), (0.16, 0.56, 0.88, 0.24), (0.22, 0.90, 0.82, 0.12))
        },
        "busy" => ((0.15, 0.65, 0.95, 0.26), (0.14, 0.45, 0.82, 0.22), (0.25, 0.75, 0.98, 0.13)),
        "warning" => ((0.94, 0.72, 0.08, 0.22), (0.20, 0.38, 0.60, 0.16), (0.96, 0.78, 0.16, 0.10)),
        "error" => ((0.92, 0.32, 0.48, 0.24), (0.22, 0.32, 0.52, 0.16), (0.94, 0.40, 0.55, 0.10)),
        _ => if is_light {
            ((0.20, 0.55, 0.78, 0.20), (0.35, 0.65, 0.82, 0.16), (1.0, 1.0, 1.0, 0.24))
        } else {
            ((0.24, 0.56, 0.78, 0.24), (0.14, 0.36, 0.58, 0.20), (0.55, 0.78, 0.92, 0.09))
        },
    };
    let r_max = height.max(width) * 0.75;
    let g1 = cairo::RadialGradient::new(x1, y1, 8.0, x1, y1, r_max);
    g1.add_color_stop_rgba(0.0, c1.0, c1.1, c1.2, c1.3);
    g1.add_color_stop_rgba(1.0, c1.0, c1.1, c1.2, 0.0);
    let _ = cr.set_source(&g1);
    let _ = cr.paint();
    let g2 = cairo::RadialGradient::new(x2, y2, 8.0, x2, y2, r_max);
    g2.add_color_stop_rgba(0.0, c2.0, c2.1, c2.2, c2.3);
    g2.add_color_stop_rgba(1.0, c2.0, c2.1, c2.2, 0.0);
    let _ = cr.set_source(&g2);
    let _ = cr.paint();
    let shift = t.sin() * (width * 0.45);
    let beam = cairo::LinearGradient::new(shift, 0.0, width + shift, height);
    beam.add_color_stop_rgba(0.0, beam_c.0, beam_c.1, beam_c.2, 0.0);
    beam.add_color_stop_rgba(0.45, beam_c.0, beam_c.1, beam_c.2, beam_c.3);
    beam.add_color_stop_rgba(0.55, beam_c.0, beam_c.1, beam_c.2, beam_c.3);
    beam.add_color_stop_rgba(1.0, beam_c.0, beam_c.1, beam_c.2, 0.0);
    let _ = cr.set_source(&beam);
    let _ = cr.paint();
}

pub fn draw_stibnite_frame(cr: &cairo::Context, width: f64, height: f64, st: &UiState) {
    let is_light = st.theme_mode == "light";
    let boost = if st.status_state == "connected" { 0.16 * (0.5 + 0.5 * st.glow_phase.sin()) } else { 0.0 };
    let (glow, tip) = match st.status_state.as_str() {
        "connected" => if is_light { ((0.05, 0.62, 0.56, 0.70 + boost), (0.88, 0.98, 0.96)) } else { ((0.18, 0.85, 0.76, 0.60 + boost), (0.68, 0.96, 0.92)) },
        "busy" => ((0.12, 0.58, 0.88, 0.68), (0.85, 0.95, 1.0)),
        "warning" => ((0.85, 0.62, 0.04, 0.65), (0.99, 0.91, 0.55)),
        "error" => ((0.88, 0.28, 0.44, 0.65), (0.98, 0.75, 0.82)),
        _ => if is_light { ((0.28, 0.44, 0.54, 0.45), (0.94, 0.97, 0.99)) } else { ((0.66, 0.78, 0.86, 0.36), (0.83, 0.91, 0.96)) },
    };
    let (base, mid) = if is_light { ((0.54, 0.65, 0.74), (0.74, 0.83, 0.89)) } else { ((0.04, 0.07, 0.10), (0.19, 0.26, 0.32)) };
    let m = 3.0;
    cr.set_source_rgba(glow.0, glow.1, glow.2, glow.3);
    cr.set_line_width(1.5);
    cr.rectangle(m, m, width - 2.0 * m, height - 2.0 * m);
    let _ = cr.stroke();
    let clusters: [&[(f64, f64)]; 22] = [
        &[(0.0, 0.0), (46.0, 0.0), (58.0, 15.0), (18.0, 20.0), (0.0, 50.0)],
        &[(0.0, 0.0), (25.0, 0.0), (38.0, 38.0), (18.0, 44.0), (0.0, 28.0)],
        &[(38.0, 0.0), (82.0, 0.0), (70.0, 12.0), (46.0, 10.0)],
        &[(0.0, 44.0), (13.0, 50.0), (10.0, 88.0), (0.0, 78.0)],
        &[(width, 0.0), (width - 46.0, 0.0), (width - 58.0, 15.0), (width - 18.0, 20.0), (width, 50.0)],
        &[(width, 0.0), (width - 25.0, 0.0), (width - 38.0, 38.0), (width - 18.0, 44.0), (width, 28.0)],
        &[(width - 38.0, 0.0), (width - 82.0, 0.0), (width - 70.0, 12.0), (width - 46.0, 10.0)],
        &[(width, 44.0), (width - 13.0, 50.0), (width - 10.0, 88.0), (width, 78.0)],
        &[(0.0, height), (48.0, height), (60.0, height - 16.0), (20.0, height - 20.0), (0.0, height - 54.0)],
        &[(0.0, height), (28.0, height), (40.0, height - 40.0), (20.0, height - 46.0), (0.0, height - 30.0)],
        &[(40.0, height), (88.0, height), (74.0, height - 12.0), (50.0, height - 10.0)],
        &[(0.0, height - 48.0), (14.0, height - 54.0), (10.0, height - 92.0), (0.0, height - 80.0)],
        &[(width, height), (width - 48.0, height), (width - 60.0, height - 16.0), (width - 20.0, height - 20.0), (width, height - 54.0)],
        &[(width, height), (width - 28.0, height), (width - 40.0, height - 40.0), (width - 20.0, height - 46.0), (width, height - 30.0)],
        &[(width - 40.0, height), (width - 88.0, height), (width - 74.0, height - 12.0), (width - 50.0, height - 10.0)],
        &[(width, height - 48.0), (width - 14.0, height - 54.0), (width - 10.0, height - 92.0), (width, height - 80.0)],
        &[(0.0, height * 0.27), (14.0, height * 0.31), (16.0, height * 0.38), (0.0, height * 0.41)],
        &[(0.0, height * 0.36), (10.0, height * 0.39), (9.0, height * 0.45), (0.0, height * 0.47)],
        &[(0.0, height * 0.56), (16.0, height * 0.59), (13.0, height * 0.67), (0.0, height * 0.70)],
        &[(width, height * 0.28), (width - 15.0, height * 0.32), (width - 12.0, height * 0.40), (width, height * 0.42)],
        &[(width, height * 0.54), (width - 12.0, height * 0.57), (width - 16.0, height * 0.64), (width, height * 0.68)],
        &[(width, height * 0.63), (width - 9.0, height * 0.66), (width - 8.0, height * 0.72), (width, height * 0.74)],
    ];
    for shard in &clusters { draw_crystal_shard(cr, shard, base, mid, tip, glow, 1.3); }
    let _ = PI;
}
