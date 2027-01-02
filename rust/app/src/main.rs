// No console window on Windows.
#![cfg_attr(windows, windows_subsystem = "windows")]
use eframe::egui::{self, ViewportCommand};
use greenant::{agent, brain::{Do, Page}, demo, runner::{self, Link, Msg}, updates::{Ask, Stage}, window::{self, Out, Window}};
use greenant_update::install;
use greenant_hw::{self as hw, keys::Keys, single::One};
use std::{path::PathBuf, process::ExitCode, sync::{Arc, OnceLock}};

#[cfg(any(windows, target_os = "macos"))] mod tray;
#[cfg(not(any(windows, target_os = "macos")))] mod tray { pub struct Tray; impl Tray { pub fn new(_: &eframe::egui::Context) -> Option<Tray> { None } pub fn clicked(&self) -> Option<super::Click> { None } } } // Linux trays need parts many systems lack, so closing quits there
pub enum Click { Open, Mode(usize), Quit }

struct App { healthy: Option<PathBuf>, start: std::time::Instant, taken: bool, tray: Option<tray::Tray>, hidden: bool, asked: bool, leaving: bool, w: Window, link: Option<Link>, one: Option<One>, keys: Option<Keys>, theme: String, picture: Option<PathBuf>, frames: u32, focused: bool, minimised: bool, quit: bool }
impl eframe::App for App {
    fn logic(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        let mut show = self.one.as_ref().is_some_and(One::asked_to_show);
        while let Some(c) = self.tray.as_ref().and_then(tray::Tray::clicked) { match c { Click::Open => show = true, Click::Mode(i) => if let (Some(l), Some(m)) = (&self.link, greenant_core::mode::Mode::from_index(i as i64)) { l.send(Do::Choose(m)); }, Click::Quit => { self.leaving = true; ctx.send_viewport_cmd(ViewportCommand::Visible(true)); ctx.send_viewport_cmd(ViewportCommand::Close); } } }
        if show { self.hidden = false; for c in [ViewportCommand::Visible(true), ViewportCommand::Minimized(false), ViewportCommand::Focus] { ctx.send_viewport_cmd(c); } }
        if ctx.input(|i| i.viewport().close_requested()) && self.tray.is_some() && !self.leaving { self.hidden = true; ctx.send_viewport_cmd(ViewportCommand::CancelClose); ctx.send_viewport_cmd(ViewportCommand::Visible(false)); }
        let Some(l) = &self.link else { return }; self.w.view = l.view();
        if self.healthy.is_some() && self.start.elapsed().as_secs() >= 2 && (self.w.view.notice || !self.w.view.past.is_empty()) && let Some(d) = self.healthy.take() { install::healthy(&d); } // the window and the brain both work
        #[cfg(feature = "rehearsal")] if self.w.view.updates.stage == Stage::Ready { l.send(Do::Update(Ask::Install)); } // nobody is there to click
        if self.w.view.updates.stage == Stage::Restart && !self.leaving { if install::start() { self.leaving = true; ctx.send_viewport_cmd(ViewportCommand::Close); } else { l.send(Do::Update(Ask::NoRestart)); } } if self.w.view.notice && self.hidden && !self.asked { self.asked = true; self.hidden = false; ctx.send_viewport_cmd(ViewportCommand::Visible(true)); } let s = &self.w.view.settings;
        if s.theme != self.theme { self.theme.clone_from(&s.theme); ctx.set_theme(match s.theme.as_str() { "Light" => egui::ThemePreference::Light, "Dark" => egui::ThemePreference::Dark, _ => egui::ThemePreference::System }); }
        let (focused, minimised) = ctx.input(|i| (i.focused, i.viewport().minimized.unwrap_or(false))); if focused != self.focused { self.focused = focused; l.send(Do::Focus(focused)); } let minimised = minimised || self.hidden; if minimised != self.minimised { self.minimised = minimised; _ = l.tx.send(Msg::Shown(!minimised)); }
        if s.mode_keys && self.keys.is_none() { let l = l.clone(); let (k, taken) = Keys::listen(move |i| if let Some(m) = greenant_core::mode::Mode::from_index(i as i64) { l.send(Do::Choose(m)) }); self.w.keys_note = if taken.is_empty() { String::new() } else { format!("Another program already uses {}.", taken.iter().map(|i| format!("F{}", i + 1)).collect::<Vec<_>>().join(", ")) }; self.keys = Some(k); } else if !s.mode_keys && self.keys.take().is_some() { self.w.keys_note.clear(); }
        for f in ctx.input(|i| i.raw.dropped_files.clone()) { if let Some(p) = f.path { l.send(Do::Restore(runner::read_file(&p))); } }
        ctx.request_repaint_after_secs(1.0);
    }
    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        self.w.show(ui); let ctx = ui.ctx().clone();
        for o in std::mem::take(&mut self.w.out) { match (o, &self.link) {
            (Out::Quit, _) => { self.leaving = true; ctx.send_viewport_cmd(ViewportCommand::Close); }
            (Out::Close, _) => ctx.send_viewport_cmd(ViewportCommand::Close), (_, None) => {}
            (Out::Do(d), Some(l)) => l.send(d), (Out::Open(p), _) => { std::thread::spawn(move || hw::open_page(p)); } (Out::RestoreNewest, Some(l)) => l.send(Do::Restore(runner::newest_backup().map(|p| runner::read_file(&p)).unwrap_or_default())),
        } }
        if let Some(p) = &self.picture { self.frames += 1; if self.frames == 8 && self.link.is_none() || self.link.is_some() && !self.taken && self.start.elapsed().as_secs() > 6 { self.taken = true; ctx.send_viewport_cmd(ViewportCommand::Screenshot(Default::default())); } ctx.request_repaint();
            if let Some(i) = ctx.input(|i| i.events.iter().find_map(|e| if let egui::Event::Screenshot { image, .. } = e { Some(image.clone()) } else { None })) { let b: Vec<u8> = i.pixels.iter().flat_map(|c| c.to_array()).collect(); _ = image::save_buffer(p, &b, i.width() as u32, i.height() as u32, image::ColorType::Rgba8); ctx.send_viewport_cmd(ViewportCommand::Close); } else if self.start.elapsed().as_secs() > 20 { ctx.send_viewport_cmd(ViewportCommand::Close); } }
    }
    fn on_exit(&mut self, _: Option<&eframe::glow::Context>) { if !self.quit { self.quit = true; self.keys = None; if let Some(l) = &self.link { l.quit(); } } }
}

#[cfg(all(windows, feature = "rehearsal"))] fn claim(_: &std::path::Path) -> Option<One> { One::named("Local\\GreenAntRehearsal") } // so practice never disturbs the real one
#[cfg(not(all(windows, feature = "rehearsal")))] fn claim(dir: &std::path::Path) -> Option<One> { One::claim(dir) }

fn main() -> ExitCode {
    let args: Vec<_> = std::env::args().skip(1).collect(); let after = |k: &str| args.iter().position(|a| a == k).and_then(|i| args.get(i + 1)).cloned(); let has = |k: &str| args.iter().any(|a| a == k);
    if has("--version") { println!("GreenAnt {}", env!("CARGO_PKG_VERSION")); return ExitCode::SUCCESS; }
    if has("--agent") { let Some(dir) = hw::place::folder() else { return ExitCode::FAILURE }; agent::run(&dir); return ExitCode::SUCCESS; } // started by your AI app, with no window
    if has(install::FINISH) { let Some(dir) = hw::place::folder() else { return ExitCode::FAILURE }; return if install::finish(&dir.join("updates"), &dir.join("settings.json"), std::time::Duration::from_secs(60)) { ExitCode::SUCCESS } else { ExitCode::FAILURE }; } // the earlier version, swapping in the new one
    let updated = has(install::UPDATED); #[cfg(feature = "rehearsal")] if updated && option_env!("GREENANT_REHEARSAL_BROKEN").is_some() { if let Some(d) = hw::place::folder() { _ = std::fs::write(d.join("broken-ran"), "yes"); } return ExitCode::FAILURE; }
    let mut healthy = None;
    let picture = after("--screenshot").map(PathBuf::from); let pretend = has("--demo"); let page = after("--page").and_then(|p| p.parse::<usize>().ok()).unwrap_or(0);
    let (mut one, mut link) = (None, None); let ctx: Arc<OnceLock<egui::Context>> = Arc::default();
    if !pretend {
        let Some(dir) = hw::place::folder() else { eprintln!("GreenAnt couldn't find a folder for its settings."); return ExitCode::FAILURE }; if let Err(e) = hw::place::make(&dir) { eprintln!("GreenAnt couldn't make its settings folder: {e}"); return ExitCode::FAILURE; }
        one = claim(&dir); if one.is_none() { return ExitCode::SUCCESS; } // the first one shows itself
        let c = ctx.clone(); if updated { healthy = Some(dir.join("updates")); } match runner::start(dir, updated, move || if let Some(c) = c.get() { c.request_repaint(); }) { Ok(l) => link = Some(l), Err(e) => { eprintln!("GreenAnt couldn't start: {e}"); return ExitCode::FAILURE; } }
    }
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../ant.png")).ok(); let mut v = egui::ViewportBuilder::default().with_title("GreenAnt Control Centre").with_app_id("greenant").with_inner_size([1080.0, 740.0]).with_min_inner_size([860.0, 560.0]).with_decorations(false); if let Some(i) = icon.clone() { v = v.with_icon(i); }
    let light = has("--light"); let hide = has("--hidden"); let quitter = link.clone();
    let done = eframe::run_native("GreenAnt", eframe::NativeOptions { viewport: v, centered: true, ..Default::default() }, Box::new(move |cc| {
        _ = ctx.set(cc.egui_ctx.clone()); window::style(&cc.egui_ctx); if pretend { cc.egui_ctx.set_theme(if light { egui::Theme::Light } else { egui::Theme::Dark }); }
        let mut w = Window::default(); w.has_keys = Keys::HERE; if pretend { let mut v = demo::view(); v.settings.asked_control = page != 9; w.view = Arc::new(v); } w.logo = icon.map(|i| cc.egui_ctx.load_texture("ant", egui::ColorImage::from_rgba_unmultiplied([i.width as usize, i.height as usize], &i.rgba), Default::default()));
        w.go([Page::Overview, Page::Battery, Page::Graphs, Page::Fans, Page::Lighting, Page::Games, Page::Startup, Page::Pc, Page::Optimise, Page::Optimise, Page::Updates][page.min(10)]); let tray = if pretend || picture.is_some() { None } else { tray::Tray::new(&cc.egui_ctx) }; w.has_tray = tray.is_some(); let hidden = hide && tray.is_some(); if hidden { cc.egui_ctx.send_viewport_cmd(ViewportCommand::Visible(false)); } else if hide { cc.egui_ctx.send_viewport_cmd(ViewportCommand::Minimized(true)); }
        Ok(Box::new(App { healthy, start: std::time::Instant::now(), taken: false, tray, hidden, asked: false, leaving: false, w, link, one, keys: None, theme: "unset".into(), picture, frames: 0, focused: true, minimised: false, quit: false }))
    }));
    if let Err(e) = done { if let Some(l) = quitter { l.quit(); } eprintln!("GreenAnt couldn't open its window: {e}"); return ExitCode::FAILURE; } ExitCode::SUCCESS
}
