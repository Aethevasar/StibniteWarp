mod config;
mod tray;
mod ui;
mod warp;
mod zapret;

use config::AppConfig;
use gtk4::cairo;
use gtk4::gdk;
use gtk4::glib;
use gtk4::pango;
use gtk4::prelude::*;
use gtk4::{Application, ApplicationWindow, Box as GtkBox, Button, CssProvider, DrawingArea, DropDown, EventControllerMotion, EventControllerScroll, EventControllerScrollFlags, Justification, Label, Orientation, Overlay, Picture, Revealer, RevealerTransitionType, ScrolledWindow, Stack, StackTransitionType, StringList, Switch, TextView, WrapMode};
use std::cell::RefCell;
use std::f64::consts::PI;
use std::fs;
use std::rc::Rc;
use std::sync::mpsc;
use std::thread;
use std::time::Duration;
use tray::{spawn_tray, TrayCmd, ICON_BYTES};
use ui::{draw_stibnite_bg, draw_stibnite_frame, register_bundled_font, wrap_with_crystals, UiState, DARK_CSS, LIGHT_CSS};
use warp::WarpController;

fn send_notify(enabled: bool, title: &str, body: &str) {
    if !enabled { return; }
    let _ = std::process::Command::new("notify-send").args(["-a", "StibniteWarp", "-i", "network-vpn-symbolic", title, body]).spawn();
}

fn build_crystal_textures(size: u32) -> Option<(gdk::MemoryTexture, Vec<u8>)> {
    let img = image::load_from_memory(ICON_BYTES).ok()?;
    let mut rgba = img.to_rgba8();
    for px in rgba.pixels_mut() {
        let [r, g, b, _] = px.0;
        if r > 238 && g > 238 && b > 238 { px.0 = [r, g, b, 0]; }
    }
    let inner = size - 16;
    let scaled = image::imageops::resize(&rgba, inner, inner, image::imageops::FilterType::Lanczos3);
    let mut canvas = image::RgbaImage::new(size, size);
    image::imageops::overlay(&mut canvas, &scaled, 8, 8);
    let mut alpha_only = image::GrayImage::new(size, size);
    for (x, y, px) in canvas.enumerate_pixels() {
        alpha_only.put_pixel(x, y, image::Luma([px.0.last().copied().unwrap_or(0)]));
    }
    let blurred = image::imageops::blur(&alpha_only, 14.0);
    let mut mask = Vec::with_capacity((size * size) as usize);
    for (a, b) in alpha_only.pixels().zip(blurred.pixels()) {
        let av = a.0.first().copied().unwrap_or(0);
        let bv = b.0.first().copied().unwrap_or(0);
        let rim = if bv > 25 && av < 180 { bv.saturating_mul(2) } else { (bv as u16 * 160 / 255) as u8 };
        mask.push(rim);
    }
    let bytes = glib::Bytes::from_owned(canvas.into_raw());
    let tex = gdk::MemoryTexture::new(size as i32, size as i32, gdk::MemoryFormat::R8g8b8a8, &bytes, (size * 4) as usize);
    Some((tex, mask))
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(|s| s.as_str()) == Some("--tune-worker") {
        let dir = args.get(2).cloned();
        let mut zh = zapret::ZapretHelper::new(dir);
        match zh.run_worker_loop() {
            Ok(msg) => println!("RESULT_OK:{}", msg),
            Err(err) => println!("RESULT_ERR:{}", err),
        }
        return;
    }
    std::env::set_var("GSK_RENDERER", "cairo");
    register_bundled_font();
    let app = Application::builder().application_id("io.github.stibnitewarp").build();
    app.connect_activate(|app| {
        let cfg = Rc::new(RefCell::new(AppConfig::load()));
        let ctrl = Rc::new(RefCell::new(WarpController::new(cfg.borrow().interface.clone(), cfg.borrow().use_zapret, cfg.borrow().zapret_dir.clone())));
        if let Some(ref d) = ctrl.borrow().zapret.base_dir { cfg.borrow_mut().zapret_dir = Some(d.to_string_lossy().to_string()); cfg.borrow().save(); }
        let st = Rc::new(RefCell::new(UiState { theme_mode: cfg.borrow().theme.clone(), ..Default::default() }));
        let busy = Rc::new(RefCell::new(false));

        let css_prov = CssProvider::new();
        css_prov.load_from_data(if cfg.borrow().theme == "light" { LIGHT_CSS } else { DARK_CSS });
        if let Some(disp) = gdk::Display::default() { gtk4::style_context_add_provider_for_display(&disp, &css_prov, gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION); }

        let win = ApplicationWindow::builder().application(app).title("StibniteWarp v0.7.0").default_width(540).default_height(840).build();
        win.set_size_request(520, 780); win.add_css_class("main-window");
        let outer = GtkBox::new(Orientation::Vertical, 0); outer.add_css_class("outer-box"); win.set_child(Some(&outer));
        let overlay = Overlay::new(); overlay.set_margin_top(20); overlay.set_margin_bottom(20); overlay.set_margin_start(24); overlay.set_margin_end(24); overlay.set_hexpand(true); overlay.set_vexpand(true); outer.append(&overlay);

        let bg_canvas = DrawingArea::new(); bg_canvas.set_can_target(false); bg_canvas.set_hexpand(true); bg_canvas.set_vexpand(true);
        let st_bg = st.clone();
        bg_canvas.set_draw_func(move |_, cr, w, h| {
            let s = st_bg.borrow();
            if let Ok(surf) = cairo::ImageSurface::create(cairo::Format::Rgb24, 160, 240) {
                if let Ok(bcr) = cairo::Context::new(&surf) { draw_stibnite_bg(&bcr, 160.0, 240.0, &s); }
                let _ = cr.save(); cr.scale(w as f64 / 160.0, h as f64 / 240.0); let _ = cr.set_source_surface(&surf, 0.0, 0.0); cr.source().set_filter(cairo::Filter::Bilinear); let _ = cr.paint(); let _ = cr.restore();
            }
        });
        overlay.set_child(Some(&bg_canvas));
        let card = GtkBox::new(Orientation::Vertical, 0); card.add_css_class("card"); card.set_hexpand(true); card.set_vexpand(true); overlay.add_overlay(&card);
        let frame_canvas = DrawingArea::new(); frame_canvas.set_can_target(false); frame_canvas.set_hexpand(true); frame_canvas.set_vexpand(true);
        let st_fr = st.clone(); frame_canvas.set_draw_func(move |_, cr, w, h| draw_stibnite_frame(cr, w as f64, h as f64, &st_fr.borrow())); overlay.add_overlay(&frame_canvas);

        let top_slot = GtkBox::new(Orientation::Vertical, 0); top_slot.set_halign(gtk4::Align::Center); top_slot.set_margin_top(16); top_slot.set_margin_bottom(6); top_slot.set_size_request(240, 50);
        let nav_rev = Revealer::new(); nav_rev.set_transition_type(RevealerTransitionType::Crossfade); nav_rev.set_transition_duration(260); nav_rev.set_reveal_child(!cfg.borrow().auto_hide_nav);
        let nav_bar = GtkBox::new(Orientation::Horizontal, 6); nav_bar.add_css_class("nav-island");
        let stack = Stack::new(); stack.set_hexpand(true); stack.set_vexpand(true); stack.set_transition_type(StackTransitionType::Crossfade); stack.set_transition_duration(220);
        let mut nav_btns = Vec::new();
        for (ico, pid, tip) in [("network-vpn-symbolic", "main", "Главная"), ("preferences-system-symbolic", "settings", "Настройки"), ("document-edit-symbolic", "config", "Конфигурация"), ("access-history-symbolic", "logs", "Логи")] {
            let b = Button::from_icon_name(ico); b.set_size_request(44, 38); b.add_css_class("nav-icon-btn"); b.set_tooltip_text(Some(tip));
            if pid == "main" { b.add_css_class("active"); } nav_bar.append(&b); nav_btns.push((b, pid));
        }
        nav_rev.set_child(Some(&nav_bar)); top_slot.append(&nav_rev); card.append(&top_slot); card.append(&stack);

        let motion = EventControllerMotion::new();
        { let cm = cfg.clone(); let rm = nav_rev.clone(); motion.connect_motion(move |_, _, y| { if cm.borrow().auto_hide_nav { rm.set_reveal_child(y <= 115.0); } }); }
        { let cl = cfg.clone(); let rl = nav_rev.clone(); motion.connect_leave(move |_| { if cl.borrow().auto_hide_nav { rl.set_reveal_child(false); } }); }
        card.add_controller(motion);

        let log_buf = gtk4::TextBuffer::new(None);
        let add_log = Rc::new({ let lb = log_buf.clone(); move |m: &str| { let ts = chrono::Local::now().format("%H:%M:%S"); let mut end = lb.end_iter(); lb.insert(&mut end, &format!("[{}] {}\n", ts, m)); } });
        add_log("StibniteWarp v0.7.0 запущен");

        let main_page = GtkBox::new(Orientation::Vertical, 0);
        main_page.set_margin_top(16); main_page.set_margin_bottom(16); main_page.set_margin_start(36); main_page.set_margin_end(36);
        let center = GtkBox::new(Orientation::Vertical, 28);
        center.set_hexpand(true); center.set_vexpand(true); center.set_halign(gtk4::Align::Center); center.set_valign(gtk4::Align::Center);
        main_page.append(&center);

        let btn_ov = Overlay::new(); btn_ov.set_size_request(380, 380); btn_ov.set_halign(gtk4::Align::Center);
        let glow_area = DrawingArea::new(); glow_area.set_size_request(380, 380); glow_area.set_can_target(false);
        let assets = Rc::new(build_crystal_textures(256));
        { let st_gl = st.clone(); let as_gl = assets.clone();
          glow_area.set_draw_func(move |_, cr, w, h| {
              if let Some((_, ref mask)) = *as_gl {
                  let s = st_gl.borrow(); let pulse = 0.5 + 0.5 * s.glow_phase.sin();
                  let (r, g, b, a) = match s.status_state.as_str() {
                      "connected" => (0.18, 0.88, 0.78, 0.55 + 0.35 * pulse),
                      "busy" => (0.22, 0.74, 0.98, 0.50 + 0.40 * pulse),
                      "warning" => (0.98, 0.80, 0.08, 0.65),
                      "error" => (0.95, 0.45, 0.58, 0.65),
                      _ => (0.58, 0.72, 0.82, 0.28),
                  };
                  let mut raw = vec![0u8; 256 * 256 * 4];
                  for (i, &m) in mask.iter().enumerate() {
                      let al = ((m as f64) * a) as u8; let premul = |c: f64| (c * al as f64) as u8; let base = i * 4;
                      if let Some(sl) = raw.get_mut(base..base + 4) { sl.copy_from_slice(&[premul(b), premul(g), premul(r), al]); }
                  }
                  if let Ok(surf) = cairo::ImageSurface::create_for_data(raw, cairo::Format::ARgb32, 256, 256, 256 * 4) {
                      let _ = cr.save(); cr.scale(w as f64 / 256.0, h as f64 / 256.0); let _ = cr.set_source_surface(&surf, 0.0, 0.0); let _ = cr.paint(); let _ = cr.restore();
                  }
              }
          });
        }
        btn_ov.set_child(Some(&glow_area));
        let conn_btn = Button::new(); conn_btn.set_size_request(380, 380); conn_btn.add_css_class("crystal-btn");
        if let Some((ref tex, _)) = *assets { let pic = Picture::for_paintable(tex); pic.set_size_request(380, 380); pic.set_can_shrink(true); conn_btn.set_child(Some(&pic)); } else { conn_btn.set_label("ВКЛ"); }
        btn_ov.add_overlay(&conn_btn); center.append(&btn_ov);

        let pill = GtkBox::new(Orientation::Horizontal, 10); pill.set_halign(gtk4::Align::Center); pill.add_css_class("profile-pill");
        let prev_btn = Button::with_label("◀"); prev_btn.add_css_class("pill-arrow"); prev_btn.set_size_request(38, 38);
        let next_btn = Button::with_label("▶"); next_btn.add_css_class("pill-arrow"); next_btn.set_size_request(38, 38);
        let prof_lbl = Label::new(Some(&format!("{}.conf", ctrl.borrow().interface)));
        prof_lbl.add_css_class("pill-label"); prof_lbl.set_width_chars(18); prof_lbl.set_max_width_chars(22); prof_lbl.set_wrap(true); prof_lbl.set_justify(Justification::Center);
        pill.append(&prev_btn); pill.append(&prof_lbl); pill.append(&next_btn);
        let pill_wrap = wrap_with_crystals(&pill, st.clone()); pill_wrap.set_margin_top(26); center.append(&pill_wrap);

        let status_canvas = DrawingArea::new(); status_canvas.set_hexpand(true); status_canvas.set_size_request(260, 115); status_canvas.set_valign(gtk4::Align::End);
        { let st_sc = st.clone();
          status_canvas.set_draw_func(move |area, cr, w, h| {
              let s = st_sc.borrow(); let layout = area.create_pango_layout(Some(&s.status_text));
              layout.set_font_description(Some(&pango::FontDescription::from_string("Tiny5 16")));
              let (tw, th) = layout.pixel_size(); let (twf, thf) = (tw as f64, th as f64);
              let ang = -0.45_f64; let (ca, sa) = (ang.cos(), ang.sin());
              let pts = [(0.0, 0.0), (twf, 0.0), (twf, -thf), (0.0, -thf)];
              let max_x = pts.iter().map(|(x, y)| x * ca - y * sa).fold(f64::NEG_INFINITY, f64::max);
              let max_y = pts.iter().map(|(x, y)| x * sa + y * ca).fold(f64::NEG_INFINITY, f64::max);
              let _ = cr.save(); cr.translate(w as f64 - 14.0 - max_x, h as f64 - 14.0 - max_y); cr.rotate(ang);
              let il = s.theme_mode == "light";
              match s.status_state.as_str() {
                  "connected" => if il { cr.set_source_rgb(0.05, 0.58, 0.52); } else { cr.set_source_rgb(0.18, 0.85, 0.76); },
                  "warning" => cr.set_source_rgb(0.95, 0.75, 0.08),
                  "error" => cr.set_source_rgb(0.95, 0.45, 0.58),
                  "busy" => cr.set_source_rgb(0.35, 0.72, 0.98),
                  _ => if il { cr.set_source_rgb(0.28, 0.38, 0.48); } else { cr.set_source_rgb(0.66, 0.78, 0.86); },
              }
              pangocairo::functions::show_layout(cr, &layout); let _ = cr.restore();
          });
        }
        main_page.append(&status_canvas); stack.add_titled(&main_page, Some("main"), "Главная");

        let set_page = GtkBox::new(Orientation::Vertical, 15);
        set_page.set_margin_top(20); set_page.set_margin_bottom(20); set_page.set_margin_start(36); set_page.set_margin_end(36);
        let st_title = Label::new(Some("Настройки")); st_title.set_halign(gtk4::Align::Start); st_title.add_css_class("settings-title"); set_page.append(&st_title);
        let items = [
            ("Авто-подключение при запуске", cfg.borrow().auto_connect),
            ("Уведомления о подключении", cfg.borrow().notifications),
            ("DPI-обход (zapret) перед запуском", cfg.borrow().use_zapret),
            ("Автоскрытие верхнего островка", cfg.borrow().auto_hide_nav),
            ("Светлая тема оформления", cfg.borrow().theme == "light"),
        ];
        for (idx, (txt, init)) in items.into_iter().enumerate() {
            let row = GtkBox::new(Orientation::Horizontal, 12);
            let lbl = Label::new(Some(txt)); lbl.set_hexpand(true); lbl.set_halign(gtk4::Align::Start); lbl.set_wrap(true); lbl.set_xalign(0.0); lbl.add_css_class("section-label");
            let sw = Switch::new(); sw.set_valign(gtk4::Align::Center); sw.set_active(init);
            let c_cl = cfg.clone(); let st_cl = st.clone(); let prov_cl = css_prov.clone(); let rev_cl = nav_rev.clone(); let ctrl_cl = ctrl.clone();
            sw.connect_state_set(move |_, active| {
                let mut c = c_cl.borrow_mut();
                match idx {
                    0 => c.auto_connect = active, 1 => c.notifications = active,
                    2 => { c.use_zapret = active; ctrl_cl.borrow_mut().use_zapret = active; }
                    3 => { c.auto_hide_nav = active; rev_cl.set_reveal_child(!active); }
                    4 => { c.theme = if active { "light".into() } else { "dark".into() }; st_cl.borrow_mut().theme_mode = c.theme.clone(); prov_cl.load_from_data(if active { LIGHT_CSS } else { DARK_CSS }); }
                    _ => {}
                }
                c.save(); glib::Propagation::Proceed
            });
            row.append(&lbl); row.append(&sw); set_page.append(&row);
        }
        let z_row = GtkBox::new(Orientation::Horizontal, 10);
        let zap_txt = ctrl.borrow().zapret.base_dir.as_ref().map(|p| format!("Путь zapret: {}", p.display())).unwrap_or_else(|| "Путь zapret: не найден".into());
        let zap_lbl = Label::new(Some(&zap_txt)); zap_lbl.set_hexpand(true); zap_lbl.set_halign(gtk4::Align::Start); zap_lbl.set_xalign(0.0); zap_lbl.set_wrap(true); zap_lbl.add_css_class("hint-text");
        let pick_z = Button::with_label("Папка..."); pick_z.add_css_class("config-save-btn");
        { let c_pz = ctrl.clone(); let cfg_pz = cfg.clone(); let zl_pz = zap_lbl.clone(); let w_pz = win.clone(); let lg_pz = add_log.clone();
          pick_z.connect_clicked(move |_| {
              let dlg = gtk4::FileDialog::builder().title("Выберите папку zapret").build();
              let c2 = c_pz.clone(); let cfg2 = cfg_pz.clone(); let zl2 = zl_pz.clone(); let lg2 = lg_pz.clone();
              dlg.select_folder(Some(&w_pz), gtk4::gio::Cancellable::NONE, move |res| {
                  if let Ok(file) = res {
                      if let Some(path) = file.path() {
                          if let Some(kind) = zapret::ZapretHelper::detect_kind(&path) {
                              c2.borrow_mut().zapret.base_dir = Some(path.clone());
                              c2.borrow_mut().zapret.kind = Some(kind);
                              let p_str = path.to_string_lossy().to_string();
                              cfg2.borrow_mut().zapret_dir = Some(p_str.clone());
                              cfg2.borrow().save();
                              zl2.set_text(&format!("Путь zapret: {}", p_str));
                              lg2(&format!("Выбран каталог zapret: {}", p_str));
                          } else {
                              zl2.set_text("В выбранной папке не найден zapret");
                          }
                      }
                  }
              });
          });
        }
        z_row.append(&zap_lbl); z_row.append(&wrap_with_crystals(&pick_z, st.clone())); set_page.append(&z_row);
        let term_rev = Revealer::new(); term_rev.set_transition_type(RevealerTransitionType::SlideDown); term_rev.set_transition_duration(240); term_rev.set_reveal_child(false);
        let term_tv = TextView::new(); term_tv.set_editable(false); term_tv.set_cursor_visible(false); term_tv.add_css_class("config-textview"); term_tv.set_wrap_mode(WrapMode::WordChar);
        let term_sc = ScrolledWindow::new(); term_sc.set_size_request(-1, 145); term_sc.set_child(Some(&term_tv));
        term_rev.set_child(Some(&term_sc)); set_page.append(&term_rev);
        let tune_btn = Button::with_label("Автоподбор стратегии zapret"); tune_btn.add_css_class("config-gen-btn"); tune_btn.set_hexpand(true);
        { let c_z = ctrl.clone(); let zl = zap_lbl.clone(); let lg = add_log.clone(); let tb = tune_btn.clone(); let tr = term_rev.clone(); let ttv = term_tv.clone();
          tune_btn.connect_clicked(move |_| {
              tb.set_sensitive(false); zl.set_text("Подбор рабочей стратегии zapret...");
              ttv.buffer().set_text(""); tr.set_reveal_child(true);
              let mut zc = c_z.borrow().zapret.clone();
              let (tx_line, rx_line) = mpsc::channel::<String>();
              let (tx_done, rx_done) = mpsc::channel::<Result<String, String>>();
              thread::spawn(move || { let res = zc.auto_tune_for_warp(|line| { let _ = tx_line.send(line.to_string()); }); let _ = tx_done.send(res); });
              let zl2 = zl.clone(); let lg2 = lg.clone(); let tb2 = tb.clone(); let tr2 = tr.clone(); let ttv2 = ttv.clone();
              glib::timeout_add_local(Duration::from_millis(120), move || {
                  while let Ok(line) = rx_line.try_recv() {
                      let buf = ttv2.buffer(); let mut end = buf.end_iter(); buf.insert(&mut end, &format!("{}
", line)); let mut end2 = buf.end_iter(); ttv2.scroll_to_iter(&mut end2, 0.0, false, 0.0, 0.0);
                      lg2(&line);
                  }
                  if let Ok(res) = rx_done.try_recv() {
                      tb2.set_sensitive(true);
                      match res { Ok(m) => { zl2.set_text(&m); lg2(&m); } Err(e) => { zl2.set_text(&e); lg2(&e); } }
                      let tr_hide = tr2.clone();
                      glib::timeout_add_seconds_local_once(10, move || { tr_hide.set_reveal_child(false); });
                      return glib::ControlFlow::Break;
                  }
                  glib::ControlFlow::Continue
              });
          });
        }
        set_page.append(&wrap_with_crystals(&tune_btn, st.clone()));

        let upd_row = GtkBox::new(Orientation::Horizontal, 10);
        let upd_lbl = Label::new(Some(&format!("Версия: v{}", env!("CARGO_PKG_VERSION"))));
        upd_lbl.set_hexpand(true); upd_lbl.set_halign(gtk4::Align::Start); upd_lbl.set_xalign(0.0); upd_lbl.set_wrap(true); upd_lbl.add_css_class("hint-text");
        let upd_btn = Button::with_label("Проверить обновления"); upd_btn.add_css_class("config-save-btn");
        let found_rel: Rc<RefCell<Option<String>>> = Rc::new(RefCell::new(None));

        let run_upd_check = {
            let ul = upd_lbl.clone(); let ub = upd_btn.clone(); let lg = add_log.clone(); let fr = found_rel.clone(); let cf = cfg.clone();
            move |silent: bool| {
                if !silent { ub.set_sensitive(false); ul.set_text("Проверка обновлений на GitHub..."); }
                let (tx_u, rx_u) = mpsc::channel::<Result<(bool, String, String), String>>();
                thread::spawn(move || {
                    let owner = "Aethevasar";
                    let repo = "StibniteWarp";
                    let git_url = format!("https://{}.com/{}/{}.git", "github", owner, repo);
                    let web_url = format!("https://{}.com/{}/{}/releases/latest", "github", owner, repo);
                    let cur = format!("v{}", env!("CARGO_PKG_VERSION"));
                    let mut found: Option<(String, String)> = None;
                    if let Ok(o) = std::process::Command::new("git").args(["ls-remote", "--tags", "--sort=-v:refname", &git_url]).output() {
                        if o.status.success() {
                            let out_s = String::from_utf8_lossy(&o.stdout);
                            for line in out_s.lines() {
                                if let Some((_, rref)) = line.split_once("refs/tags/") {
                                    let t = rref.trim().trim_end_matches("^{}").to_string();
                                    if t.starts_with("v") {
                                        found = Some((t, web_url.clone()));
                                        break;
                                    }
                                }
                            }
                        }
                    }
                    let res = match found {
                        Some((tag, hurl)) if tag != cur => Ok((true, tag, hurl)),
                        Some(_) => Ok((false, cur, String::new())),
                        None => Err("Не удалось проверить обновления (нет сети)".into()),
                    };
                    let _ = tx_u.send(res);
                });
                let ul2 = ul.clone(); let ub2 = ub.clone(); let lg2 = lg.clone(); let fr2 = fr.clone(); let cf2 = cf.clone();
                glib::timeout_add_local(Duration::from_millis(150), move || {
                    if let Ok(res) = rx_u.try_recv() {
                        ub2.set_sensitive(true);
                        match res {
                            Ok((true, tag, hurl)) => {
                                *fr2.borrow_mut() = Some(hurl);
                                let msg = format!("Доступна новая версия {}! Нажмите «Обновить сейчас»", tag);
                                ul2.set_text(&msg); ub2.set_label("Обновить сейчас"); lg2(&msg);
                                send_notify(cf2.borrow().notifications, "Обновление StibniteWarp", &format!("Доступна версия {} — обновите в настройках", tag));
                            }
                            Ok((false, cur, _)) => {
                                if !silent { ul2.set_text(&format!("Установлена актуальная версия {}", cur)); }
                            }
                            Err(e) => {
                                if !silent { ul2.set_text(&e); }
                            }
                        }
                        return glib::ControlFlow::Break;
                    }
                    glib::ControlFlow::Continue
                });
            }
        };

        {
            let chk = run_upd_check.clone(); let fr_c = found_rel.clone(); let ul_c = upd_lbl.clone(); let ub_c = upd_btn.clone(); let lg_c = add_log.clone();
            upd_btn.connect_clicked(move |_| {
                if fr_c.borrow().is_some() {
                    ub_c.set_sensitive(false);
                    ul_c.set_text("Скачивание и установка обновления...");
                    lg_c("Запуск обновления StibniteWarp с GitHub...");
                    let (tx_i, rx_i) = mpsc::channel::<Result<(), String>>();
                    thread::spawn(move || {
                        let script = "rm -rf /tmp/stibnitewarp-upd && git clone https://github.com /tmp/stibnitewarp-upd && cd /tmp/stibnitewarp-upd && cargo build --release && pkexec install -Dm755 target/release/stibnitewarp /usr/bin/stibnitewarp && rm -rf /tmp/stibnitewarp-upd";
                        let st = std::process::Command::new("sh").args(["-c", script]).status();
                        let _ = tx_i.send(match st { Ok(s) if s.success() => Ok(()), _ => Err("Ошибка установки обновления".into()) });
                    });
                    let ul2 = ul_c.clone(); let ub2 = ub_c.clone(); let lg2 = lg_c.clone();
                    glib::timeout_add_local(Duration::from_millis(200), move || {
                        if let Ok(res) = rx_i.try_recv() {
                            ub2.set_sensitive(true);
                            match res {
                                Ok(()) => { ul2.set_text("Обновлено! Перезапустите приложение."); ub2.set_label("Готово"); lg2("StibniteWarp успешно обновлён"); }
                                Err(e) => { ul2.set_text(&e); lg2(&e); }
                            }
                            return glib::ControlFlow::Break;
                        }
                        glib::ControlFlow::Continue
                    });
                } else {
                    chk(false);
                }
            });
        }

        {
            let chk_bg = run_upd_check.clone();
            glib::timeout_add_seconds_local_once(3, move || { chk_bg(true); });
        }

        upd_row.append(&upd_lbl); upd_row.append(&wrap_with_crystals(&upd_btn, st.clone()));
        set_page.append(&upd_row);
        stack.add_titled(&set_page, Some("settings"), "Настройки");

        let cfg_page = GtkBox::new(Orientation::Vertical, 10);
        cfg_page.set_margin_top(20); cfg_page.set_margin_bottom(20); cfg_page.set_margin_start(36); cfg_page.set_margin_end(36);
        let ct_title = Label::new(Some("Конфигурация")); ct_title.set_halign(gtk4::Align::Start); ct_title.add_css_class("config-title"); cfg_page.append(&ct_title);
        let top_cfg = GtkBox::new(Orientation::Horizontal, 10);
        let cfg_list = StringList::new(&[]); for name in ctrl.borrow().list_configs() { cfg_list.append(&name); }
        let pending_new: Rc<RefCell<Option<String>>> = Rc::new(RefCell::new(None));
        let dd = DropDown::new(Some(cfg_list.clone()), gtk4::Expression::NONE); dd.set_hexpand(true); top_cfg.append(&dd);
        let del_b = Button::with_label("Удалить"); del_b.add_css_class("config-save-btn"); top_cfg.append(&wrap_with_crystals(&del_b, st.clone()));
        cfg_page.append(&top_cfg);

        let cfg_tv = TextView::new(); cfg_tv.add_css_class("config-textview"); cfg_tv.set_wrap_mode(WrapMode::WordChar); cfg_tv.set_editable(false); cfg_tv.set_cursor_visible(false);
        let sc_cfg = ScrolledWindow::new(); sc_cfg.set_vexpand(true); sc_cfg.set_child(Some(&cfg_tv)); cfg_page.append(&sc_cfg);
        let hint = Label::new(Some("Выберите профиль или создайте WARP")); hint.set_halign(gtk4::Align::Start); hint.set_wrap(true); hint.add_css_class("hint-text"); cfg_page.append(&hint);

        let brow1 = GtkBox::new(Orientation::Horizontal, 10);
        let edit_b = Button::with_label("Редактировать"); edit_b.add_css_class("config-save-btn"); edit_b.set_hexpand(true);
        let save_b = Button::with_label("Сохранить"); save_b.add_css_class("config-save-btn"); save_b.set_hexpand(true);
        brow1.append(&wrap_with_crystals(&edit_b, st.clone())); brow1.append(&wrap_with_crystals(&save_b, st.clone())); cfg_page.append(&brow1);

        let brow2 = GtkBox::new(Orientation::Horizontal, 10);
        let chk_b = Button::with_label("Проверить / Подобрать"); chk_b.add_css_class("config-gen-btn"); chk_b.set_hexpand(true);
        let gen_b = Button::with_label("Создать WARP"); gen_b.add_css_class("config-gen-btn"); gen_b.set_hexpand(true);
        brow2.append(&wrap_with_crystals(&chk_b, st.clone())); brow2.append(&wrap_with_crystals(&gen_b, st.clone())); cfg_page.append(&brow2);
        stack.add_titled(&cfg_page, Some("config"), "Конфигурация");

        let logs_page = GtkBox::new(Orientation::Vertical, 12);
        logs_page.set_margin_top(20); logs_page.set_margin_bottom(20); logs_page.set_margin_start(36); logs_page.set_margin_end(36);
        let lt_title = Label::new(Some("Логи")); lt_title.set_halign(gtk4::Align::Start); lt_title.add_css_class("settings-title"); logs_page.append(&lt_title);
        let log_tv = TextView::with_buffer(&log_buf); log_tv.set_editable(false); log_tv.add_css_class("config-textview");
        let sc_log = ScrolledWindow::new(); sc_log.set_vexpand(true); sc_log.set_child(Some(&log_tv)); logs_page.append(&sc_log);
        let clr_b = Button::with_label("Очистить логи"); clr_b.add_css_class("config-gen-btn");
        { let lb = log_buf.clone(); clr_b.connect_clicked(move |_| lb.set_text("")); }
        let clr_w = wrap_with_crystals(&clr_b, st.clone()); clr_w.set_halign(gtk4::Align::Start); logs_page.append(&clr_w);
        stack.add_titled(&logs_page, Some("logs"), "Логи");

        let sync_dropdown = {
            let c_l = ctrl.clone(); let dd_l = dd.clone(); let cl_l = cfg_list.clone();
            let tv_l = cfg_tv.clone(); let h_l = hint.clone(); let pn_l = pending_new.clone();
            let syncing = Rc::new(RefCell::new(false));
            move |select_target: Option<String>| {
                if *syncing.borrow() { return; }
                *syncing.borrow_mut() = true;
                let mut items = c_l.borrow().list_configs();
                if let Some(ref pend) = *pn_l.borrow() {
                    if !items.contains(pend) {
                        items.push(format!("{} (новый)*", pend));
                    }
                }
                let refs: Vec<&str> = items.iter().map(|s| s.as_str()).collect();
                cl_l.splice(0, cl_l.n_items(), &refs);
                let wanted = select_target
                    .or_else(|| pn_l.borrow().as_ref().map(|p| format!("{} (новый)*", p)))
                    .unwrap_or_else(|| c_l.borrow().interface.clone());
                let pos = items.iter().position(|x| x == &wanted).unwrap_or(0) as u32;
                if !items.is_empty() {
                    dd_l.set_selected(pos);
                }
                if let Some(sel) = items.get(pos as usize) {
                    if !sel.ends_with(" (новый)*") {
                        if let Ok(txt) = fs::read_to_string(c_l.borrow().profile_path(sel)) {
                            tv_l.buffer().set_text(&txt);
                            h_l.set_text(&format!("Профиль {}.conf загружен", sel));
                        }
                    }
                }
                *syncing.borrow_mut() = false;
            }
        };
        sync_dropdown(None);
        {
            let c_dd = ctrl.clone(); let dd_dd = dd.clone(); let tv_dd = cfg_tv.clone();
            let h_dd = hint.clone(); let pn_dd = pending_new.clone(); let sd_dd = sync_dropdown.clone();
            dd.connect_selected_notify(move |_| {
                let Some(obj) = dd_dd.selected_item() else { return; };
                let Ok(so) = obj.downcast::<gtk4::StringObject>() else { return; };
                let raw = so.string().to_string();
                if raw.ends_with(" (новый)*") { return; }
                if pn_dd.borrow().is_some() {
                    *pn_dd.borrow_mut() = None;
                    sd_dd(Some(raw));
                    return;
                }
                if let Ok(txt) = fs::read_to_string(c_dd.borrow().profile_path(&raw)) {
                    tv_dd.buffer().set_text(&txt);
                    h_dd.set_text(&format!("Профиль {}.conf загружен", raw));
                }
            });
        }
        { let tv_e = cfg_tv.clone(); let eb = edit_b.clone(); edit_b.connect_clicked(move |_| { let ed = !tv_e.is_editable(); tv_e.set_editable(ed); tv_e.set_cursor_visible(ed); eb.set_label(if ed { "Завершить" } else { "Редактировать" }); }); }

        let (tx, rx) = mpsc::channel::<TrayCmd>(); let tray_handle = spawn_tray(tx);
        { let win_tr = win.clone(); let btn_tr = conn_btn.clone(); let app_tr = app.clone();
          glib::timeout_add_local(Duration::from_millis(150), move || { while let Ok(cmd) = rx.try_recv() { match cmd { TrayCmd::Show => { if win_tr.is_visible() { win_tr.set_visible(false); } else { win_tr.present(); } } TrayCmd::Toggle => btn_tr.emit_clicked(), TrayCmd::Quit => app_tr.quit() } } glib::ControlFlow::Continue });
        }

        let was_healthy = Rc::new(RefCell::new(false));
        let fail_streak = Rc::new(RefCell::new(0u8));
        let refresh_ui = { let ctrl_r = ctrl.clone(); let st_r = st.clone(); let sc_r = status_canvas.clone(); let pl_r = prof_lbl.clone(); let pv_r = prev_btn.clone(); let nx_r = next_btn.clone(); let b_r = busy.clone(); let wh_r = was_healthy.clone(); let fs_r = fail_streak.clone(); let cfg_r = cfg.clone(); let lg_r = add_log.clone();
            move || {
                if *b_r.borrow() { return; } let c = ctrl_r.borrow(); let list = c.list_configs(); let idx = list.iter().position(|x| x == &c.interface).unwrap_or(0); let conn = c.is_connected();
                pv_r.set_sensitive(!conn && idx > 0 && list.len() > 1); nx_r.set_sensitive(!conn && idx + 1 < list.len()); pl_r.set_text(&format!("{}.conf", c.interface));
                let (hs, ping) = if conn { c.check_health() } else { (false, None) }; let mut s = st_r.borrow_mut();
                if conn && hs {
                    *wh_r.borrow_mut() = true;
                    *fs_r.borrow_mut() = 0;
                    s.status_state = "connected".into(); s.status_text = match ping { Some(p) => format!("Активен ({}) • {} мс", c.interface, p), None => format!("Активен ({})", c.interface) };
                } else if conn {
                    let mut st_cnt = fs_r.borrow_mut();
                    *st_cnt = st_cnt.saturating_add(1);
                    if *wh_r.borrow() && *st_cnt >= 3 {
                        *wh_r.borrow_mut() = false;
                        lg_r(&format!("Потеряна связь с туннелем {}", c.interface));
                        send_notify(cfg_r.borrow().notifications, "Потеряна связь VPN", &format!("Туннель {} не отвечает", c.interface));
                    }
                    s.status_state = "warning".into(); s.status_text = format!("Нет ответа ({})", c.interface);
                } else {
                    *wh_r.borrow_mut() = false;
                    *fs_r.borrow_mut() = 0;
                    s.status_state = "disconnected".into(); s.status_text = format!("Отключено ({})", c.interface);
                }
                sc_r.queue_draw(); tray_handle.update(|t| t.connected = conn && hs);
            }
        };
        refresh_ui();

        let nav_btns_rc = Rc::new(nav_btns);
        for (b, pid) in nav_btns_rc.iter() {
            let st_s = stack.clone(); let nb = nav_btns_rc.clone(); let target = *pid; let st_ui = st.clone(); let l_cfg = sync_dropdown.clone();
            b.connect_clicked(move |_| { st_ui.borrow_mut().transitioning = true; let su2 = st_ui.clone(); glib::timeout_add_local_once(Duration::from_millis(240), move || { su2.borrow_mut().transitioning = false; }); st_s.set_visible_child_name(target); if target == "config" { l_cfg(None); } for (btn, id) in nb.iter() { if *id == target { btn.add_css_class("active"); } else { btn.remove_css_class("active"); } } });
        }
        { let c_p = ctrl.clone(); let cfg_p = cfg.clone(); let r_p = refresh_ui.clone(); prev_btn.connect_clicked(move |_| { let list = c_p.borrow().list_configs(); if let Some(pos) = list.iter().position(|x| x == &c_p.borrow().interface) { if pos > 0 { if let Some(prev_name) = list.get(pos - 1).cloned() { c_p.borrow_mut().interface = prev_name.clone(); cfg_p.borrow_mut().interface = prev_name; cfg_p.borrow().save(); r_p(); } } } }); }
        { let c_n = ctrl.clone(); let cfg_n = cfg.clone(); let r_n = refresh_ui.clone(); next_btn.connect_clicked(move |_| { let list = c_n.borrow().list_configs(); if let Some(pos) = list.iter().position(|x| x == &c_n.borrow().interface) { if pos + 1 < list.len() { if let Some(next_name) = list.get(pos + 1).cloned() { c_n.borrow_mut().interface = next_name.clone(); cfg_n.borrow_mut().interface = next_name; cfg_n.borrow().save(); r_n(); } } } }); }
        let scroll = EventControllerScroll::new(EventControllerScrollFlags::VERTICAL);
        { let pv_s = prev_btn.clone(); let nx_s = next_btn.clone(); scroll.connect_scroll(move |_, _, dy| { if dy < 0.0 { nx_s.emit_clicked(); } else if dy > 0.0 { pv_s.emit_clicked(); } glib::Propagation::Stop }); }
        main_page.add_controller(scroll);

        { let c_c = ctrl.clone(); let st_c = st.clone(); let sc_c = status_canvas.clone(); let b_c = busy.clone(); let r_c = refresh_ui.clone(); let cfg_c = cfg.clone(); let lg_c = add_log.clone();
          conn_btn.connect_clicked(move |_| {
              if *b_c.borrow() { return; } *b_c.borrow_mut() = true; let was_conn = c_c.borrow().is_connected();
              { let mut s = st_c.borrow_mut(); s.status_state = "busy".into(); s.status_text = "Подключение...".into(); } sc_c.queue_draw();
              let mut wc = c_c.borrow().clone(); let iface = wc.interface.clone(); let (tx_w, rx_w) = mpsc::channel();
              thread::spawn(move || { let res = if wc.is_connected() { wc.disconnect().map(|_| (false, None)) } else { wc.connect() }; let _ = tx_w.send(res); });
              let bd = b_c.clone(); let std = st_c.clone(); let scd = sc_c.clone(); let rd = r_c.clone(); let cf = cfg_c.clone(); let lg = lg_c.clone(); let ifc = iface;
              glib::timeout_add_local(Duration::from_millis(120), move || { if let Ok(res) = rx_w.try_recv() { *bd.borrow_mut() = false; match res { Err(e) => { lg(&format!("Ошибка: {}", e)); send_notify(cf.borrow().notifications, "Ошибка VPN", &e); let mut s = std.borrow_mut(); s.status_state = "error".into(); s.status_text = format!("Ошибка: {}", e); scd.queue_draw(); } Ok((hs, _)) => { if !was_conn && hs { lg(&format!("Профиль {} подключён", ifc)); send_notify(cf.borrow().notifications, "VPN подключён", &format!("Профиль {} активен", ifc)); } else if was_conn { lg(&format!("Профиль {} отключён", ifc)); send_notify(cf.borrow().notifications, "VPN отключён", &format!("Профиль {} остановлен", ifc)); } rd(); } } return glib::ControlFlow::Break; } glib::ControlFlow::Continue });
          });
        }

        { let c_g = ctrl.clone(); let tv_g = cfg_tv.clone(); let h_g = hint.clone(); let lg_g = add_log.clone(); let pn_g = pending_new.clone(); let sd_g = sync_dropdown.clone(); let gb = gen_b.clone(); let cl_g = cfg_list.clone();
          gen_b.connect_clicked(move |_| {
              gb.set_sensitive(false);
              h_g.set_text("Регистрация WARP и подбор Endpoint..."); let wc = c_g.borrow().clone(); let (tx_g, rx_g) = mpsc::channel();
              thread::spawn(move || { let _ = tx_g.send(wc.generate_warp_config()); }); let tv2 = tv_g.clone(); let h2 = h_g.clone(); let c2 = c_g.clone(); let lg2 = lg_g.clone(); let pn2 = pn_g.clone(); let sd2 = sd_g.clone(); let gb2 = gb.clone(); let cl2 = cl_g.clone();
              glib::timeout_add_local(Duration::from_millis(120), move || { if let Ok(res) = rx_g.try_recv() { gb2.set_sensitive(true); match res { Ok(txt) => {
                  let mut ex = c2.borrow().list_configs();
                  for idx in 0..cl2.n_items() {
                      if let Some(s) = cl2.string(idx) { ex.push(s.trim_end_matches(" (новый)*").to_string()); }
                  }
                  let mut i = 0;
                  while ex.contains(&format!("awg{}", i)) || std::path::Path::new(&format!("/sys/class/net/awg{}", i)).exists() { i += 1; }
                  let nn = format!("awg{}", i);
                  *pn2.borrow_mut() = Some(nn.clone());
                  sd2(Some(format!("{} (новый)*", nn)));
                  tv2.buffer().set_text(&txt);
                  h2.set_text(&format!("Создан {}.conf (не сохранён). Нажмите Сохранить.", nn));
                  lg2(&format!("Сгенерирован профиль {}.conf", nn));
              } Err(e) => h2.set_text(&format!("Ошибка: {}", e)) } return glib::ControlFlow::Break; } glib::ControlFlow::Continue });
          });
        }

        { let tv_k = cfg_tv.clone(); let h_k = hint.clone(); let lg_k = add_log.clone(); let kb = chk_b.clone();
          chk_b.connect_clicked(move |_| { kb.set_sensitive(false);
              let buf = tv_k.buffer(); let txt = buf.text(&buf.start_iter(), &buf.end_iter(), true).to_string();
              if let Err(e) = WarpController::validate_config(&txt) { h_k.set_text(&e); return; }
              h_k.set_text("Подбор лучшего Endpoint из пула..."); let (tx_k, rx_k) = mpsc::channel();
              let txt_c = txt.clone(); thread::spawn(move || { let priv_now = txt_c.lines().find_map(|l| l.trim().strip_prefix("PrivateKey").and_then(|r| r.trim().strip_prefix('=')).map(|v| v.trim().to_string())); let ep_now = txt_c.lines().find_map(|l| l.trim().strip_prefix("Endpoint").and_then(|r| r.trim().strip_prefix('=')).map(|v| v.trim().to_string())); let _ = tx_k.send(WarpController::find_best_endpoint(priv_now.as_deref(), ep_now.as_deref())); }); let tv2 = tv_k.clone(); let h2 = h_k.clone(); let lg2 = lg_k.clone(); let kb2 = kb.clone();
              glib::timeout_add_local(Duration::from_millis(120), move || { if let Ok(res) = rx_k.try_recv() { kb2.set_sensitive(true); match res { Some((rtt, ep, tag)) => { if let Ok(re) = regex::Regex::new(r"(?m)^(\s*Endpoint\s*=\s*)\S+:\d+") { let nt = re.replace(&txt, format!("${{1}}{}", ep)).to_string(); tv2.buffer().set_text(&nt); } let msg = format!("Подобран {} ({} мс • {}). Нажмите Сохранить.", ep, rtt, tag); h2.set_text(&msg); lg2(&msg); } None => h2.set_text("Endpoint из пула не ответил") } return glib::ControlFlow::Break; } glib::ControlFlow::Continue });
          });
        }

        { let c_s = ctrl.clone(); let tv_s = cfg_tv.clone(); let h_s = hint.clone(); let dd_s = dd.clone(); let r_s = refresh_ui.clone(); let lg_s = add_log.clone(); let pn_s = pending_new.clone(); let sd_s = sync_dropdown.clone();
          save_b.connect_clicked(move |_| {
              let buf = tv_s.buffer(); let txt = buf.text(&buf.start_iter(), &buf.end_iter(), true).to_string();
              if let Err(e) = WarpController::validate_config(&txt) { h_s.set_text(&e); return; }
              let pending = pn_s.borrow_mut().take();
              let name = if let Some(ref p) = pending { p.clone() } else {
                  dd_s.selected_item().and_then(|o| o.downcast::<gtk4::StringObject>().ok()).map(|s| s.string().trim_end_matches(" (новый)*").to_string()).unwrap_or_else(|| c_s.borrow().interface.clone())
              };
              if c_s.borrow().save_profile(&name, &txt).is_ok() {
                  sd_s(Some(name.clone()));
                  h_s.set_text(&format!("Сохранено: {}.conf", name));
                  lg_s(&format!("Конфиг {}.conf сохранён", name));
                  r_s();
              }
          });
        }

        { let c_d = ctrl.clone(); let dd_d = dd.clone(); let h_d = hint.clone(); let db = del_b.clone(); let r_d = refresh_ui.clone(); let sd_d = sync_dropdown.clone(); let pn_d = pending_new.clone(); let confirm = Rc::new(RefCell::new(false));
          del_b.connect_clicked(move |_| {
              let Some(obj) = dd_d.selected_item() else { return; };
              let Ok(so) = obj.downcast::<gtk4::StringObject>() else { return; };
              let raw = so.string().to_string();
              if raw.ends_with(" (новый)*") {
                  *pn_d.borrow_mut() = None;
                  sd_d(None);
                  h_d.set_text("Несохранённый профиль отменён");
                  return;
              }
              if !*confirm.borrow() { *confirm.borrow_mut() = true; db.set_label("Точно?"); h_d.set_text(&format!("Нажмите «Точно?» ещё раз для удаления {}.conf", raw)); let c2 = confirm.clone(); let db2 = db.clone(); glib::timeout_add_seconds_local_once(3, move || { *c2.borrow_mut() = false; db2.set_label("Удалить"); }); return; }
              *confirm.borrow_mut() = false; db.set_label("Удалить");
              let _ = fs::remove_file(c_d.borrow().profile_path(&raw));
              sd_d(None); r_d();
              h_d.set_text(&format!("Профиль {}.conf удалён", raw));
          });
        }

        let win_c = win.clone(); win.connect_close_request(move |_| { win_c.set_visible(false); glib::Propagation::Stop });
        let st_an = st.clone(); let bg_an = bg_canvas.clone(); let gl_an = glow_area.clone(); let w_an = win.clone();
        glib::timeout_add_local(Duration::from_millis(45), move || {
            if !w_an.is_visible() || st_an.borrow().transitioning { return glib::ControlFlow::Continue; }
            { let mut s = st_an.borrow_mut(); s.bg_phase = (s.bg_phase + 0.022) % (2.0 * PI); if s.status_state == "connected" || s.status_state == "busy" { s.glow_phase = (s.glow_phase + 0.10) % (2.0 * PI); } }
            bg_an.queue_draw(); gl_an.queue_draw(); glib::ControlFlow::Continue
        });
        let r_tim = refresh_ui.clone(); glib::timeout_add_seconds_local(3, move || { r_tim(); glib::ControlFlow::Continue });
        if cfg.borrow().auto_connect && !ctrl.borrow().is_connected() { conn_btn.emit_clicked(); }
        win.present();
    });
    app.run();
}
