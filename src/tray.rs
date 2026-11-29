use ksni::menu::StandardItem;
use ksni::{Icon, MenuItem, Tray, TrayService};
use std::sync::mpsc::Sender;

pub const ICON_BYTES: &[u8] = include_bytes!("../assets/icon.png");

#[derive(Clone, Debug)]
pub enum TrayCmd {
    Show,
    Toggle,
    Quit,
}

pub struct StibniteTray {
    pub connected: bool,
    pub tx: Sender<TrayCmd>,
    pub icon_on: Vec<Icon>,
    pub icon_off: Vec<Icon>,
}

pub fn build_tray_icons() -> (Vec<Icon>, Vec<Icon>) {
    let Ok(img) = image::load_from_memory(ICON_BYTES) else {
        return (vec![], vec![]);
    };
    let mut rgba = img.to_rgba8();
    for px in rgba.pixels_mut() {
        let [r, g, b, _] = px.0;
        if r > 238 && g > 238 && b > 238 {
            px.0 = [r, g, b, 0];
        }
    }
    let resized = image::imageops::resize(&rgba, 48, 48, image::imageops::FilterType::Lanczos3);
    let mut argb_on = Vec::with_capacity(48 * 48 * 4);
    let mut argb_off = Vec::with_capacity(48 * 48 * 4);
    for px in resized.pixels() {
        let [r, g, b, a] = px.0;
        argb_on.extend_from_slice(&[a, r, g, b]);
        argb_off.extend_from_slice(&[(a as u16 * 110 / 255) as u8, r, g, b]);
    }
    (
        vec![Icon { width: 48, height: 48, data: argb_on }],
        vec![Icon { width: 48, height: 48, data: argb_off }],
    )
}

impl Tray for StibniteTray {
    fn id(&self) -> String { "stibnitewarp-tray".into() }
    fn title(&self) -> String {
        if self.connected { "StibniteWarp (Активен)".into() } else { "StibniteWarp (Отключено)".into() }
    }
    fn icon_pixmap(&self) -> Vec<Icon> {
        if self.connected { self.icon_on.clone() } else { self.icon_off.clone() }
    }
    fn activate(&mut self, _x: i32, _y: i32) { let _ = self.tx.send(TrayCmd::Show); }
    fn menu(&self) -> Vec<MenuItem<Self>> {
        vec![
            StandardItem {
                label: "Показать / Скрыть окно".into(),
                activate: Box::new(|this: &mut Self| { let _ = this.tx.send(TrayCmd::Show); }),
                ..Default::default()
            }.into(),
            StandardItem {
                label: if self.connected { "Отключить VPN".into() } else { "Подключить VPN".into() },
                activate: Box::new(|this: &mut Self| { let _ = this.tx.send(TrayCmd::Toggle); }),
                ..Default::default()
            }.into(),
            MenuItem::Separator,
            StandardItem {
                label: "Выход".into(),
                activate: Box::new(|this: &mut Self| { let _ = this.tx.send(TrayCmd::Quit); }),
                ..Default::default()
            }.into(),
        ]
    }
}

pub fn spawn_tray(tx: Sender<TrayCmd>) -> ksni::Handle<StibniteTray> {
    let (icon_on, icon_off) = build_tray_icons();
    let service = TrayService::new(StibniteTray { connected: false, tx, icon_on, icon_off });
    let handle = service.handle();
    service.spawn();
    handle
}
