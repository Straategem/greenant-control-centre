//! The small icon beside the clock.
use crate::Click;
use eframe::egui::Context;
use greenant_core::mode::Mode;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent, menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem}};

pub struct Tray { _icon: TrayIcon, clicks: Receiver<Click> }
impl Tray {
    pub fn new(ctx: &Context) -> Option<Tray> {
        let i = eframe::icon_data::from_png_bytes(include_bytes!("../ant.png")).ok()?; let icon = Icon::from_rgba(i.rgba, i.width, i.height).ok()?;
        let menu = Menu::new(); menu.append(&MenuItem::with_id("open", "Open GreenAnt", true, None)).ok()?; menu.append(&PredefinedMenuItem::separator()).ok()?;
        for (n, m) in Mode::ALL.into_iter().enumerate() { menu.append(&MenuItem::with_id(format!("mode{n}"), m.name(), true, None)).ok()?; } menu.append(&PredefinedMenuItem::separator()).ok()?; menu.append(&MenuItem::with_id("quit", "Quit GreenAnt", true, None)).ok()?;
        let (tx, clicks) = channel(); let (t, c) = (tx.clone(), ctx.clone());
        MenuEvent::set_event_handler(Some(Arc::new(move |e: MenuEvent| { let id = e.id().0.as_str(); let k = match id { "open" => Click::Open, "quit" => Click::Quit, m => match m.strip_prefix("mode").and_then(|n| n.parse().ok()) { Some(n) => Click::Mode(n), None => return } }; _ = t.send(k); c.request_repaint(); })));
        let c = ctx.clone(); TrayIconEvent::set_event_handler(Some(move |e| if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e { _ = tx.send(Click::Open); c.request_repaint(); }));
        Some(Tray { _icon: TrayIconBuilder::new().with_menu(Box::new(menu)).with_menu_on_left_click(cfg!(target_os = "macos")).with_tooltip("GreenAnt").with_icon(icon).build().ok()?, clicks })
    }
    pub fn clicked(&self) -> Option<Click> { self.clicks.try_recv().ok() }
}
