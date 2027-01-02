//! Everything you see. It only reads the view and notes what you asked for, so tests can click through all of it.
use crate::{agent, brain::{Brain, COOL, Do, Page, QUIET, View}, draw::{self, card, main_button, note, paint_of, warn}, optimise::{self, Goal, Reach}, updates::{Ask, Stage}};
use eframe::egui::{self, Align, Color32, ComboBox, CornerRadius, Frame, Grid, Layout, Margin, RichText, ScrollArea, Sense, Slider, Stroke, TextEdit, Ui, ViewportCommand, vec2};
use greenant_core::{battery::{Wear, time_left}, fans::{CPU_FLOOR, CUSTOM_WATTS, Curve, DEFAULT, GPU_FLOOR, MAX_WATTS, MIN_WATTS, make_safe}, follow::{Follow, Rgb}, games::{self, GameRule}, mode::Mode, pc, settings::{LightChoice, MAX_PROFILES, Settings}};
use std::{collections::HashMap, sync::Arc};

pub const DONATE: &str = "https://ko-fi.com/straategem";
pub const SUPPORT: &str = "https://github.com/Straategem/greenant-control-centre/issues/new/choose";
pub const BUG: &str = "https://github.com/Straategem/greenant-control-centre/issues/new?template=bug.yml";
pub const RELEASES: &str = "https://github.com/Straategem/greenant-control-centre/releases";
pub const DOWNLOADS: &str = "https://greenant.app/download";
const PAGES: [(Page, &str); 10] = [(Page::Overview, "Overview"), (Page::Optimise, "Optimise"), (Page::Battery, "Battery"), (Page::Graphs, "Graphs"), (Page::Fans, "Fans"), (Page::Lighting, "Lighting"), (Page::Games, "Games"), (Page::Startup, "Startup"), (Page::Pc, "My PC"), (Page::Updates, "Updates")];

/// What agreeing to full control means.
pub const CONTROL: [&str; 3] = [
    "If you agree, GreenAnt's optimiser can change several settings at once, using only the controls listed as available.",
    "It can't get past the fan and heat safety limits, install drivers, delete files or change your graphics chip.",
    "Your settings are saved first, so one click puts them back. You can withdraw at any time.",
];
/// What letting an AI agent in means.
pub const AGENT: &str = "GreenAnt itself still sends nothing. But the AI you connect will see this computer's model, temperatures, battery, settings, and the names of busy and startup programs, and its maker may receive them.";

/// The first-run notice, in the same words as the README and website.
pub const NOTICE: [&str; 3] = [
    "GreenAnt can change power, fan, charging and lighting settings on your computer.",
    "It's free beta software and you use it at your own risk. As far as the law allows, we're not responsible for hardware damage, lost data or any other problem it may cause.",
    "GreenAnt won't change anything until you accept.",
];
pub enum Out { Quit, Do(Do), Open(&'static str), RestoreNewest, Close }
#[derive(Default)]
pub struct Window {
    pub view: Arc<View>, pub page: Page, pub out: Vec<Out>, pub logo: Option<egui::TextureHandle>, pub has_tray: bool, pub has_keys: bool, pub keys_note: String,
    moving: HashMap<String, i32>, fans: Option<(Curve, Curve)>, graphics_curve: bool, goal: Goal, light: String, colour: Option<([u8; 3], String)>, profile: String, game: String, slow: String,
}
fn hue(c: Rgb) -> Color32 { Color32::from_rgb(c.0, c.1, c.2) }
fn pct(v: Option<f64>) -> String { v.map_or("–".into(), |v| format!("{v:.0}%")) }
fn num(v: Option<f64>, unit: &str) -> Option<String> { v.map(|v| format!("{v:.0} {unit}")) }

impl Window {
    fn act(&mut self, d: Do) { self.out.push(Out::Do(d)); }
    fn change(&mut self, f: impl FnOnce(&mut Settings) + Send + 'static) { self.act(Do::Change(Box::new(f))); }
    pub fn go(&mut self, p: Page) { self.page = p; self.act(Do::Page(p)); }
    fn tick(&mut self, ui: &mut Ui, now: bool, t: &str, set: fn(&mut Settings, bool)) { let mut v = now; if check(ui, &mut v, t).changed() { self.change(move |s| set(s, v)); } }
    /// A slider that reports once, when you let go.
    fn slide(&mut self, ui: &mut Ui, key: &str, label: &str, now: i32, range: std::ops::RangeInclusive<i32>, unit: &str) -> Option<i32> {
        let mut v = self.moving.get(key).copied().unwrap_or(now); let r = ui.scope(|ui| { ui.spacing_mut().slider_width = (ui.available_width() - 90.0).clamp(60.0, 360.0); let l = (!label.is_empty()).then(|| ui.label(label)); let r = ui.add(Slider::new(&mut v, range).suffix(unit)); if let Some(l) = l { r.labelled_by(l.id) } else { r } }).inner;
        if r.dragged() || r.has_focus() && r.changed() && ui.input(|i| i.pointer.any_down()) { self.moving.insert(key.into(), v); return None; }
        if r.drag_stopped() || r.changed() { self.moving.remove(key); return (v != now).then_some(v); } None
    }

    pub fn show(&mut self, ui: &mut Ui) {
        let p = paint_of(ui); let bar = |m| Frame::new().fill(p.bg).inner_margin(m);
        egui::Panel::top("top").exact_size(48.0).show_separator_line(false).frame(bar(Margin::symmetric(14, 8))).show(ui, |ui| self.top(ui));
        egui::Panel::bottom("bottom").exact_size(40.0).show_separator_line(false).frame(bar(Margin::symmetric(14, 6))).show(ui, |ui| self.bottom(ui));
        if self.view.notice { egui::CentralPanel::default().frame(bar(Margin::same(24))).show(ui, |ui| self.notice(ui)); edges(ui); return; }
        if !self.view.settings.asked_control { egui::CentralPanel::default().frame(bar(Margin::same(24))).show(ui, |ui| self.setup(ui)); edges(ui); return; }
        egui::Panel::left("pages").exact_size(132.0).resizable(false).show_separator_line(false).frame(bar(Margin::symmetric(10, 4))).show(ui, |ui| for (page, name) in PAGES {
            let on = self.page == page; let t = RichText::new(name).size(15.0); let r = ui.add_sized([112.0, 34.0], egui::Button::selectable(on, if on { t.strong().color(p.ink) } else { t.color(p.dim) }).fill(if on { p.sel } else { Color32::TRANSPARENT }).stroke(Stroke::NONE).right_text("")); r.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, on, name)); if on { ui.painter().rect_filled(egui::Rect::from_min_size(r.rect.left_top() + vec2(0.0, 8.0), vec2(3.0, 18.0)), 2.0, p.green); } if page == Page::Updates && self.view.updates.waiting(&self.view.settings) { ui.painter().circle_filled(r.rect.right_center() - vec2(14.0, 0.0), 4.5, p.green); r.clone().on_hover_text("An update is available"); } if r.clicked() { self.go(page); }
        });
        egui::CentralPanel::default().frame(bar(Margin { left: 6, right: 6, top: 2, bottom: 0 })).show(ui, |ui| {
            for (i, w) in self.view.warnings.clone().into_iter().enumerate() { Frame::new().fill(p.card).stroke(Stroke::new(1.0, p.amber)).corner_radius(10).inner_margin(10).show(ui, |ui| ui.horizontal(|ui| ui.with_layout(Layout::right_to_left(Align::Center), |ui| { if ui.button("Dismiss").clicked() { self.act(Do::Dismiss(i)); } ui.with_layout(Layout::left_to_right(Align::Center), |ui| ui.add(egui::Label::new(&w).wrap())); }))); ui.add_space(8.0); }
            ScrollArea::vertical().id_salt(self.page as u8).auto_shrink(false).show(ui, |ui| { Frame::new().inner_margin(Margin { right: 12, ..Default::default() }).show(ui, |ui| { let v = self.view.clone(); match self.page { Page::Overview => self.overview(ui, &v), Page::Battery => self.battery(ui, &v), Page::Graphs => graphs(ui, &v), Page::Fans => self.fans(ui, &v), Page::Lighting => self.lighting(ui, &v), Page::Games => self.games(ui, &v), Page::Startup => self.startup(ui, &v), Page::Pc => self.pc(ui, &v), Page::Optimise => self.optimise(ui, &v), Page::Updates => self.updates(ui, &v) } }); });
        });
        edges(ui);
    }
    /// Shown before anything else the first time. GreenAnt changes nothing until it's accepted.
    fn notice(&mut self, ui: &mut Ui) {
        ScrollArea::vertical().show(ui, |ui| { ui.vertical_centered(|ui| { ui.set_max_width(560.0); ui.add_space(24.0); card(ui, "Before you start", |ui| {
            for t in NOTICE { ui.add(egui::Label::new(RichText::new(t).size(15.0)).wrap()); ui.add_space(8.0); }
            ui.horizontal(|ui| { if main_button(ui, true, "I understand and accept") { self.act(Do::Accept); } if ui.button("Quit").clicked() { self.out.push(Out::Quit); } });
        }); }); });
    }
    /// Shown once, after the notice: what was found here, what GreenAnt can do with it, and the question about full control.
    fn setup(&mut self, ui: &mut Ui) {
        let v = self.view.clone(); ScrollArea::vertical().show(ui, |ui| { ui.columns(2, |c| {
            card(&mut c[0], "Your computer", |ui| match &v.pc { Some(pc) => { draw::big(ui, pc.title(), 20.0); note(ui, format!("{}, {}, {:.0} GB memory", pc.system, pc.processor, pc.memory_gb)); let n = pc::advice(pc, &v.offers, pc::Date::today()).iter().filter(|t| t.level != pc::Level::Good).count(); note(ui, match n { 0 => "No driver or device problems found.".into(), 1 => "1 driver or device to look at, on the My PC page.".into(), n => format!("{n} drivers or devices to look at, on the My PC page.") }); } None => note(ui, "Looking at your computer…") });
            card(&mut c[0], "What GreenAnt can control here", |ui| reach(ui, &v));
            card(&mut c[1], "Give GreenAnt full control?", |ui| { for t in CONTROL { ui.add(egui::Label::new(t).wrap()); ui.add_space(4.0); }
                ui.horizontal(|ui| { if main_button(ui, true, "I agree to full control") { self.act(Do::Control(true)); self.go(Page::Optimise); } if ui.button("Not now").clicked() { self.act(Do::Control(false)); } }); note(ui, "If you choose Not now, everything still works and you change settings yourself."); });
        }); });
    }
    fn optimise(&mut self, ui: &mut Ui, v: &View) {
        let s = &v.settings; ui.columns(2, |c| {
            card(&mut c[0], "Optimise this computer", |ui| {
                ui.horizontal_wrapped(|ui| for g in Goal::ALL { if ui.selectable_label(self.goal == g, g.name()).clicked() { self.goal = g; } }); ui.add_space(4.0);
                let plan = optimise::plan(self.goal, v); if plan.is_empty() { ui.label("Already set up for this. Nothing to change."); } else { note(ui, "This would:"); for p in &plan { ui.add(egui::Label::new(format!("• {}", p.text())).wrap()); } }
                ui.add_space(4.0); if main_button(ui, s.full_control && !plan.is_empty(), "Make these changes") { self.act(Do::Optimise(self.goal)); } if !s.full_control { note(ui, "Agree to full control first."); }
                if s.before.is_some() { ui.separator(); note(ui, "Your earlier settings are saved."); ui.horizontal_wrapped(|ui| { if ui.button("Put everything back").clicked() { self.act(Do::Undo); } if ui.button("Keep the changes").on_hover_text("Forgets the earlier settings, so the next change starts a new way back").clicked() { self.act(Do::Keep); } }); }
                note(ui, "This optimiser uses fixed rules on your computer. It isn't an online AI.");
            });
            card(&mut c[0], "Full control", |ui| { for t in CONTROL { note(ui, t); } let mut on = s.full_control; if check(ui, &mut on, "I agree to full control").changed() { self.act(Do::Control(on)); } });
            card(&mut c[1], "Your AI agent", |ui| {
                note(ui, "An AI app that supports MCP, such as Claude, can read this computer's status and tune it with the same controls."); warn(ui, AGENT);
                let mut on = s.agent; ui.add_enabled_ui(s.full_control, |ui| if check(ui, &mut on, "Let my AI agent use GreenAnt").changed() { self.act(Do::Agent(on)); });
                if s.agent { if ui.button("Copy the setup for my AI app").clicked() && let Some(t) = agent::setup() { ui.ctx().copy_text(t); } note(ui, "Paste it into your AI app's MCP settings, then ask it to optimise your computer. GreenAnt must be running."); }
                if !v.agent_log.is_empty() { ui.separator(); note(ui, "What it did, newest first:"); for l in v.agent_log.iter().take(8) { ui.add(egui::Label::new(l).wrap()); } }
            });
            card(&mut c[1], "What GreenAnt can control here", |ui| reach(ui, v));
        });
    }
    fn top(&mut self, ui: &mut Ui) {
        let p = paint_of(ui); let ctx = ui.ctx().clone(); let drag = ui.interact(ui.max_rect(), ui.id().with("move"), Sense::click_and_drag()); let big = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        if drag.double_clicked() { ctx.send_viewport_cmd(ViewportCommand::Maximized(!big)); } else if drag.drag_started() { ctx.send_viewport_cmd(ViewportCommand::StartDrag); }
        ui.horizontal_centered(|ui| {
            if let Some(t) = &self.logo { ui.add(egui::Image::new(t).fit_to_exact_size(vec2(28.0, 28.0))); } ui.label(RichText::new("GreenAnt").size(18.0).strong()); Frame::new().fill(p.sel).corner_radius(6).inner_margin(Margin::symmetric(7, 2)).show(ui, |ui| ui.label(RichText::new(crate::SHOWN).size(11.0).strong()));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                for (icon, name) in [(0, "Close"), (1, "Maximise"), (2, "Minimise")] {
                    let (r, resp) = ui.allocate_exact_size(vec2(34.0, 28.0), Sense::click()); resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, name)); let hot = resp.hovered() || resp.has_focus(); let d = ui.painter(); if hot { d.rect_filled(r, 6.0, if icon == 0 { Color32::from_rgb(0xC4, 0x2B, 0x1C) } else { p.sel }); }
                    let (c, s) = (r.center(), Stroke::new(1.4, if hot && icon == 0 { Color32::WHITE } else { p.ink })); match icon { 0 => { d.line_segment([c + vec2(-5.0, -5.0), c + vec2(5.0, 5.0)], s); d.line_segment([c + vec2(-5.0, 5.0), c + vec2(5.0, -5.0)], s); } 1 => { d.rect_stroke(egui::Rect::from_center_size(c, vec2(10.0, 10.0)), 1.0, s, egui::StrokeKind::Middle); } _ => { d.line_segment([c + vec2(-5.0, 0.0), c + vec2(5.0, 0.0)], s); } }
                    if resp.on_hover_text(if icon == 0 && self.has_tray { "Close to the tray. GreenAnt keeps looking after your battery." } else { name }).clicked() { match icon { 0 => self.out.push(Out::Close), 1 => ctx.send_viewport_cmd(ViewportCommand::Maximized(!big)), _ => ctx.send_viewport_cmd(ViewportCommand::Minimized(true)) } }
                }
                ui.add_space(8.0); let dark = ui.visuals().dark_mode; if ui.button(if dark { "Light" } else { "Dark" }).on_hover_text("Switch between light and dark").clicked() { let t = if dark { "Light" } else { "Dark" }; self.change(move |s| s.theme = t.into()); ctx.set_theme(if dark { egui::Theme::Light } else { egui::Theme::Dark }); }
                if ui.button("♥ Donate").on_hover_text("Opens Ko-fi in your browser").clicked() { self.out.push(Out::Open(DONATE)); }
            });
        });
    }
    fn bottom(&mut self, ui: &mut Ui) { ui.horizontal_centered(|ui| ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        if ui.button("Report a bug").on_hover_text("Opens the bug form on GitHub in your browser. Nothing is sent from this app.").clicked() { self.out.push(Out::Open(BUG)); } if ui.button("Support").on_hover_text("Opens GreenAnt's help page on GitHub in your browser").clicked() { self.out.push(Out::Open(SUPPORT)); }
        let p = paint_of(ui); ui.with_layout(Layout::left_to_right(Align::Center), |ui| ui.add(egui::Label::new(RichText::new(if self.view.last.is_empty() { "Private: nothing about you is collected" } else { &self.view.last }).color(p.dim).size(13.0)).truncate()));
    })); }

    fn overview(&mut self, ui: &mut Ui, v: &View) {
        let p = paint_of(ui); self.update_card(ui, v);
        card(ui, "", |ui| {
            ui.columns(4, |c| for (i, m) in Mode::ALL.into_iter().enumerate() { let on = v.mode.0 == m; let b = egui::Button::selectable(on, RichText::new(m.name()).size(15.0).strong().color(if on { p.on_green } else { p.ink })).fill(if on { p.green } else { p.well }).stroke(Stroke::NONE); if c[i].add_sized([c[i].available_width(), 46.0], b).on_hover_text(["Longest battery life", "Cool and quiet", "Everyday use", "Full speed"][i]).clicked() { self.act(Do::Choose(m)); } });
            if let Some(g) = &v.playing { ui.add_space(6.0); note(ui, format!("Playing {g}")); } if !v.can.modes { ui.add_space(6.0); note(ui, "This computer doesn't let programs change its power mode, so the modes change GreenAnt's own settings only."); }
            if v.fans.as_ref().is_some_and(|f| f.supported) {
                ui.add_space(10.0); ui.columns(4, |c| for (i, m) in Mode::ALL.into_iter().enumerate() { let top = if m == Mode::Saver { CUSTOM_WATTS } else { MAX_WATTS[m.laptop()] }; let now = match v.settings.watt_limits[i] { 0 => top, w => w.clamp(MIN_WATTS, top) }; if let Some(w) = self.slide(&mut c[i], &format!("w{i}"), "Processor limit", now, MIN_WATTS..=top, " W") { self.change(move |s| s.watt_limits[i] = if w >= top { 0 } else { w }); } }); note(ui, "Lower limits run cooler and quieter. All the way right is the laptop's own limit.");
            }
        });
        let s = &v.sample; let col = |f: fn(&greenant_hw::sensors::Sample) -> Option<f64>| -> Vec<Option<f64>> { v.past.iter().map(f).collect() };
        ui.columns(4, |c| {
            let ram = if s.ram_total_gb > 0.0 { Some(100.0 * s.ram_used_gb / s.ram_total_gb) } else { None };
            let gpu_note = [num(s.gpu_temp.map(f64::from), "°C"), num(s.gpu_watts, "W")].into_iter().flatten().collect::<Vec<_>>().join(", "); let cpu_note = [num(s.cpu_temp.or(v.fans.as_ref().map(|f| f.cpu_temp).filter(|t| *t > 0)).map(f64::from), "°C"), num(s.cpu_watts, "W")].into_iter().flatten().collect::<Vec<_>>().join(", ");
            for (i, (name, val, sub, data)) in [("Graphics card", s.gpu, if v.graphics.nvidia_asleep { "NVIDIA is asleep".into() } else { gpu_note }, col(|s| s.gpu)), ("Processor", Some(s.cpu), cpu_note, col(|s| Some(s.cpu))), ("Memory", ram, format!("{:.1} of {:.0} GB", s.ram_used_gb, s.ram_total_gb), col(|s| Some(100.0 * s.ram_used_gb / s.ram_total_gb.max(0.1)))), ("Drive activity", s.disk, format!("{:.0} GB free of {:.0}", s.drive_free_gb, s.drive_total_gb), col(|s| s.disk))].into_iter().enumerate() {
                card(&mut c[i], "", |ui| { note(ui, name); draw::big(ui, pct(val), 28.0); ui.add(egui::Label::new(RichText::new(if sub.is_empty() { " " } else { &sub }).color(p.dim).size(13.0)).truncate()); draw::graph(ui, 38.0, 100.0, crate::brain::KEPT, &[(data, p.green)]); });
            }
        });
        ui.columns(2, |c| {
            card(&mut c[0], "Battery", |ui| { let b = &v.battery; match b.percent { None => note(ui, "No battery found."), Some(n) => { draw::big(ui, format!("{n}%"), 46.0); note(ui, battery_line(v)); if let Some(h) = &v.health && h.level() != Wear::Fine { warn(ui, format!("Your battery holds {}% of its original charge.", h.percent())); } } } });
            card(&mut c[1], "Graphics and controls", |ui| {
                note(ui, graphics_line(v)); ui.add_space(6.0); if let Some(b) = v.fans.as_ref().filter(|f| f.supported).and_then(|f| ["Office", "Balance", "Turbo", "Custom"].get(usize::try_from(f.laptop_mode).ok()?).copied()).or(v.button) { self.tick(ui, v.settings.follow_button, "Link with the performance button", |s, x| s.follow_button = x); note(ui, format!("The laptop is in {b}.")); }
                if self.has_keys { self.tick(ui, v.settings.mode_keys, "Ctrl + Alt + F1 to F4 change mode", |s, x| s.mode_keys = x); if !self.keys_note.is_empty() { warn(ui, self.keys_note.clone()); } }
            });
        });
    }

    fn battery(&mut self, ui: &mut Ui, v: &View) {
        if v.battery.percent.is_none() { card(ui, "Battery", |ui| note(ui, "No battery found, so there's nothing to look after here.")); }
        ui.columns(2, |c| { let s = &v.settings;
            if v.battery.percent.is_some() {
                let ui = &mut c[0];
                card(ui, "Battery health", |ui| match &v.health { None => note(ui, "This computer doesn't share its battery's condition."), Some(h) => { draw::big(ui, format!("{}%", h.percent()), 34.0); note(ui, format!("Holds {:.0} Wh of the {:.0} Wh it had when new{}.", h.full_wh, h.design_wh, if h.cycles > 0 { format!(", after {} charge cycles", h.cycles) } else { String::new() })); match h.level() { Wear::Fine => {} Wear::Worn => warn(ui, "It's worn, so it won't last as long as it did."), Wear::Poor => warn(ui, "It's badly worn. A new battery would make a big difference.") } } });
                card(ui, "Make the battery last longer", |ui| {
                    if let Some(f) = v.fans.as_ref().filter(|f| f.supported && f.charge_care >= 0) { ui.horizontal_wrapped(|ui| for (i, n) in ["Full charge", "Balanced", "Longest life"].into_iter().enumerate() { if ui.selectable_label(f.charge_care == i as i32, n).clicked() { self.act(Do::Care(i as i32)); } }); note(ui, "Stopping before 100% wears the battery less. Choose full charge before a long trip."); let once = s.care_after_full_charge >= 0; if once || f.charge_care > 0 { if ui.button(if once { "Go back to the limit now" } else { "Charge fully once" }).clicked() { self.act(Do::FullOnce); } } if once { note(ui, "Charging fully. The limit comes back when you unplug."); } }
                    else { note(ui, "GreenAnt can't set a charge limit on this computer. Its maker's app may have one."); }
                    self.tick(ui, s.charge_reminder, "Remind me to charge at 20%", |s, x| s.charge_reminder = x);
                });
                card(ui, "When unplugged", |ui| {
                    self.tick(ui, s.auto_saver, "Switch to Battery Saver when unplugged", |s, x| s.auto_saver = x); if v.can.refresh { self.tick(ui, s.lower_refresh, "Drop the built-in screen to 60 Hz in Battery Saver", |s, x| s.lower_refresh = x); }
                    if v.can.calm { self.tick(ui, s.calm_background_apps, "Slow down background apps in Battery Saver", |s, x| s.calm_background_apps = x); ui.collapsing(format!("Apps to slow down ({})", s.background_apps.len()), |ui| { ui.horizontal(|ui| { ui.add(TextEdit::singleline(&mut self.slow).hint_text("Program name").desired_width(150.0)); if ui.add_enabled(games::is_name(&self.slow), egui::Button::new("Add app")).clicked() { let n = std::mem::take(&mut self.slow); self.change(move |s| s.background_apps.push(n)); } }); for a in &s.background_apps { ui.horizontal(|ui| { let a2 = a.clone(); if ui.small_button("Remove").clicked() { self.change(move |s| s.background_apps.retain(|x| *x != a2)); } ui.label(a); }); } }); }
                    if v.can.brightness && let Some(b) = self.slide(ui, "bright", "Highest brightness in Battery Saver", s.battery_brightness, 10..=100, "%") { self.change(move |s| s.battery_brightness = b); }
                });
                card(ui, "Battery report", |ui| { self.tick(ui, s.keep_battery_history, "Keep a battery history file on this computer", |s, x| s.keep_battery_history = x); if v.report.is_empty() { note(ui, "One line a minute while unplugged. It stays here, and shows which set-up lasts longest."); } for r in &v.report { ui.label(&r.setup); note(ui, format!("{:.1} W over {} minutes. A full charge would last about {:.1} hours.", r.watts, r.minutes, r.hours_full)); } });
            }
            let ui = &mut c[1]; let g = &v.graphics;
            if g.nvidia && (g.low.is_some() || v.switch.low_driver.is_some()) { card(ui, "Before you switch graphics", |ui| {
                note(ui, match g.low { Some(l) => format!("{l} graphics are on, so the NVIDIA chip can sleep."), None => "NVIDIA is running everything. Hybrid mode in your laptop maker's app or BIOS lets it sleep, which usually helps battery life most. It needs a restart.".into() }); ui.add_space(4.0);
                if v.switch.other_systems.is_empty() { ui.label("✔ No other Windows found on this PC's drives."); } else { warn(ui, format!("This PC also has {}. After the switch, the start menu that lets you choose may not appear, and the PC may start the other Windows. First press Windows + R, type msconfig, open the Boot tab and set this Windows as the default.", v.switch.other_systems.join(" and "))); }
                match v.switch.low_driver { Some(true) => { ui.label("✔ Windows has a full driver for the Intel graphics."); } Some(false) => warn(ui, "Windows last ran the Intel graphics with a basic driver, which is slow and saves less power. Have Intel's graphics driver ready to install."), None => {} }
            }); }
            card(ui, "What's using the processor", |ui| { if v.busy.is_empty() { note(ui, "Nothing much right now."); } rows(ui, "busy", v.busy.iter().take(6).map(|b| (b.name.clone(), format!("{:.1}%", b.percent)))); });
            if g.nvidia { card(ui, "What's keeping NVIDIA awake", |ui| { if g.nvidia_asleep { note(ui, "Nothing. It's asleep and saving power."); } else if v.on_nvidia.is_empty() { note(ui, if cfg!(windows) { "No programs found using it." } else { "This system doesn't say which programs use it." }); } else { note(ui, if g.low.is_some() { "Closing these lets it sleep." } else { "NVIDIA runs the screen, so it stays on whatever you close." }); } rows(ui, "awake", v.on_nvidia.iter().take(8).map(|b| (b.name.clone(), format!("{:.0} MB", b.memory_mb)))); }); }
        });
    }

    fn fans(&mut self, ui: &mut Ui, v: &View) {
        let f = v.fans.as_ref().filter(|f| f.supported); let (ct, gt) = (f.map(|f| f.cpu_temp).filter(|t| *t > 0).or(v.sample.cpu_temp), f.map(|f| f.gpu_temp).filter(|t| *t > 0).or(v.sample.gpu_temp));
        card(ui, "", |ui| { ui.columns(4, |c| { let deg = |t: Option<i32>| t.map_or("–".into(), |t| format!("{t} °C")); let rpm = |r: Option<i32>| r.map_or("–".into(), |r| format!("{r} rpm")); for (i, (n, t)) in [("Processor", deg(ct)), ("Graphics card", deg(gt)), ("Processor fan", rpm(f.map(|f| f.fan1_rpm))), ("Graphics fan", rpm(f.map(|f| f.fan2_rpm)))].into_iter().enumerate() { note(&mut c[i], n); draw::big(&mut c[i], t, 24.0); } }); ui.add_space(6.0); self.tick(ui, v.settings.heat_alerts, "Warn me if the computer stays too hot", |s, x| s.heat_alerts = x); });
        card(ui, "Fan curves", |ui| {
            let Some(f) = f else { note(ui, if !v.service { "Fan control needs GreenAnt's optional fan service and a tested laptop. On other computers, use your maker's app or the BIOS. Temperatures and heat warnings still work here." } else if let Some(f) = &v.fans { if f.message.is_empty() { "The fan service is starting." } else { &f.message } } else { "The fan service isn't answering yet." }); return; };
            let load = |c: &Option<Vec<i32>>, floor| make_safe(c.as_deref(), floor); let (mut cpu, mut gpu) = self.fans.unwrap_or((load(&f.cpu, &CPU_FLOOR), load(&f.gpu, &GPU_FLOOR))); let before = (cpu, gpu);
            ui.horizontal_wrapped(|ui| { if ui.selectable_label(!self.graphics_curve, "Processor curve").clicked() { self.graphics_curve = false; } if ui.selectable_label(self.graphics_curve, "Graphics curve").clicked() { self.graphics_curve = true; } ui.separator(); for (n, c) in [("Quiet", &QUIET), ("Balanced", &DEFAULT), ("Cool", &COOL)] { if ui.button(n).clicked() { cpu = make_safe(Some(c), &CPU_FLOOR); gpu = make_safe(Some(c), &GPU_FLOOR); } } });
            ui.add_space(6.0); let (c, floor, t) = if self.graphics_curve { (&mut gpu, &GPU_FLOOR, gt) } else { (&mut cpu, &CPU_FLOOR, ct) }; if let Some((i, x)) = draw::curve(ui, c, floor, t.unwrap_or(0)) { c[i] = x; for j in 0..i { c[j] = c[j].min(x); } *c = make_safe(Some(c), floor); }
            if (cpu, gpu) != before { self.fans = Some((cpu, gpu)); } note(ui, "Changing fan settings is at your own risk. We're not responsible for any hardware damage."); note(ui, "Drag the points. The shaded part is the safety minimum, and the amber line is the temperature now.");
            ui.horizontal(|ui| { if main_button(ui, true, "Use these curves") { self.act(Do::Fans(true, cpu, gpu)); self.fans = None; } if ui.add_enabled(f.enabled, egui::Button::new("Give fans back to the laptop")).clicked() { self.act(Do::Fans(false, cpu, gpu)); self.fans = None; } }); note(ui, if !f.message.is_empty() { &f.message } else if f.applied { "Your curves are in use." } else { "The laptop is running its own fans." });
        });
    }

    fn lighting(&mut self, ui: &mut Ui, v: &View) {
        if v.lights.is_empty() { card(ui, "Lighting", |ui| { note(ui, if !v.looked_for_lights { "Looking for lights…" } else if cfg!(windows) { "No lights found that GreenAnt can change. For mice, keyboards and strips, check that Windows Settings > Personalisation > Dynamic Lighting is on." } else if cfg!(target_os = "macos") { "macOS doesn't let programs change RGB lights without a driver from their maker." } else { "No lights found that GreenAnt can change. Linux shows them once your system has a driver for them, and some need permission to change." }); if let Some(p) = &v.pc { for g in pc::light_gear(&p.usb) { ui.label(format!("{} may have lights set by its maker's app.", g.label())); } } }); return; }
        if !v.lights.iter().any(|l| l.id == self.light) { self.light = v.lights[0].id.clone(); self.colour = None; } let id = self.light.clone(); let p = paint_of(ui); let s = &v.settings;
        let own = |id: &str| Brain::<greenant_hw::ThisPc>::choice(s, id).cloned(); let show = |id: &str| own(id).and_then(|c| Some((hue(Rgb::parse(&c.colour)?), c.brightness))).unwrap_or((p.dim, 0));
        ui.columns(2, |c| {
            card(&mut c[0], "Your lights", |ui| for l in &v.lights { let on = l.id == id; let (h, b) = show(&l.id); let r = Frame::new().fill(if on { p.sel } else { p.card }).corner_radius(10).inner_margin(8).show(ui, |ui| { ui.set_width(ui.available_width()); ui.horizontal(|ui| { draw::device(ui, l.kind, vec2(84.0, 54.0), h, b); ui.vertical(|ui| { ui.add_space(8.0); ui.add(egui::Label::new(RichText::new(&l.name).strong()).selectable(false).truncate()); note(ui, own(&l.id).map_or("Not set yet".into(), |c| format!("{} at {}%", c.colour, c.brightness))); }); }); }).response.interact(Sense::click()); r.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, on, &l.name)); if r.clicked() { self.light = l.id.clone(); self.colour = None; } });
            card(&mut c[0], "Lighting profiles", |ui| {
                for name in s.light_profiles.keys() { ui.horizontal(|ui| { ui.with_layout(Layout::right_to_left(Align::Center), |ui| { let n = name.clone(); if ui.button("Delete").clicked() { let n = n.clone(); self.change(move |s| { s.light_profiles.remove(&n); }); } if ui.button("Use").clicked() { self.colour = None; self.act(Do::Profile(n)); } ui.with_layout(Layout::left_to_right(Align::Center), |ui| ui.add(egui::Label::new(name).truncate())); }); }); }
                ui.horizontal(|ui| { ui.add(TextEdit::singleline(&mut self.profile).hint_text("Name").desired_width(150.0).char_limit(40)); let name = self.profile.trim().to_string(); let ok = !name.is_empty() && !s.lights.is_empty() && (s.light_profiles.len() < MAX_PROFILES || s.light_profiles.contains_key(&name)); if ui.add_enabled(ok, egui::Button::new("Save profile")).clicked() { self.profile.clear(); self.change(move |s| { s.light_profiles.insert(name, s.lights.clone()); }); } });
            });
            let ui = &mut c[1]; let l = v.lights.iter().find(|l| l.id == id).unwrap_or(&v.lights[0]);
            card(ui, &l.name, |ui| {
                let now = own(&id).unwrap_or(LightChoice::new("#34D17B", 60)); let rgb = Rgb::parse(&now.colour).unwrap_or(Rgb(0x34, 0xD1, 0x7B)); let (mut col, mut hex) = self.colour.clone().unwrap_or(([rgb.0, rgb.1, rgb.2], now.colour.clone())); let mut c32 = Color32::from_rgb(col[0], col[1], col[2]);
                ui.vertical_centered(|ui| draw::device(ui, l.kind, vec2(200.0, 126.0), c32, now.brightness)); 
                if let Some(n) = draw::picker(ui, c32) { c32 = n; col = [c32.r(), c32.g(), c32.b()]; hex = Rgb(col[0], col[1], col[2]).hex(); self.colour = Some((col, hex.clone())); }
                ui.horizontal(|ui| { let l = ui.label("Colour code"); let r = ui.add(TextEdit::singleline(&mut hex).desired_width(90.0).char_limit(7)).labelled_by(l.id); if r.changed() { if let Some(c) = Rgb::parse(&hex) { col = [c.0, c.1, c.2]; } self.colour = Some((col, hex.clone())); } });
                let done = Rgb(col[0], col[1], col[2]).hex(); if self.colour.is_some() && done != now.colour && !ui.input(|i| i.pointer.any_down()) && Rgb::parse(&hex).is_some() { self.act(Do::Light(id.clone(), LightChoice::new(&done, now.brightness))); }
                if let Some(b) = self.slide(ui, "level", "Brightness", now.brightness, 0..=100, "%") { self.act(Do::Light(id.clone(), LightChoice::new(&done, b))); }
                if v.lights.len() > 1 && ui.button("Use for all lights").clicked() { self.act(Do::AllLights(LightChoice::new(&done, now.brightness))); }
                if l.needs_focus { note(ui, "Windows lets GreenAnt change this one only while GreenAnt is in front."); } if !v.light_problem.is_empty() { warn(ui, v.light_problem.clone()); }
            });
            card(ui, "Colours follow", |ui| { let names = ["Nothing, use my colours", "Performance mode", "Battery level", "Temperature"]; let mut f = s.follow; ComboBox::from_id_salt("follow").width(220.0).selected_text(names[f as usize]).show_ui(ui, |ui| for (x, n) in Follow::ALL.into_iter().zip(names) { ui.selectable_value(&mut f, x, n); }); if f != s.follow { self.change(move |s| s.follow = f); } note(ui, "Your own colours are kept, and come back when you choose nothing."); });
        });
    }

    fn games(&mut self, ui: &mut Ui, v: &View) {
        card(ui, "Your games", |ui| {
            note(ui, match &v.playing { Some(g) => format!("{g} is running, so its settings are on."), None if v.settings.games.is_empty() => "Add a game and GreenAnt changes mode and lights when it starts, then changes them back.".into(), None => "GreenAnt changes mode and lights when a game starts, then changes them back. This works while plugged in.".into() });
            for (i, g) in v.settings.games.iter().enumerate() { ui.separator(); ui.push_id(i, |ui| ui.horizontal_wrapped(|ui| {
                ui.add_sized([150.0, 20.0], egui::Label::new(RichText::new(&g.name).strong()).truncate()).on_hover_text(&g.exe); let mut n = g.clone();
                ComboBox::from_id_salt("mode").selected_text(n.mode.name()).show_ui(ui, |ui| for m in Mode::ALL { ui.selectable_value(&mut n.mode, m, m.name()); });
                ComboBox::from_id_salt("lights").selected_text(if n.lights.is_empty() { "Same lights" } else { &n.lights }.to_string()).show_ui(ui, |ui| { ui.selectable_value(&mut n.lights, String::new(), "Same lights"); for l in v.settings.light_profiles.keys() { ui.selectable_value(&mut n.lights, l.clone(), l); } });
                if v.can.refresh { check(ui, &mut n.fast_screen, "Fastest screen"); } if ui.button("Remove").clicked() { let e = g.exe.clone(); self.change(move |s| s.games.retain(|x| x.exe != e)); } else if n != *g { self.change(move |s| if let Some(x) = s.games.iter_mut().find(|x| x.exe == n.exe) { *x = n }); }
            })); }
        });
        card(ui, "Add a game", |ui| {
            note(ui, "Start the game, then pick it below. Or type its program name."); ui.horizontal(|ui| { let r = ui.add(TextEdit::singleline(&mut self.game).hint_text("Program name").desired_width(220.0)); let name = greenant_hw::programs::plain(self.game.trim()).to_string(); let go = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)); if ui.add_enabled(games::is_name(&name), egui::Button::new("Add game")).clicked() || go && games::is_name(&name) { self.game.clear(); self.add(name); } });
            let find = self.game.to_lowercase(); ScrollArea::vertical().id_salt("running").max_height(220.0).show(ui, |ui| for r in v.running.iter().filter(|r| r.contains(&find) && !v.settings.games.iter().any(|g| g.exe.eq_ignore_ascii_case(r))).take(200) { ui.horizontal(|ui| { if ui.small_button("Add").clicked() { self.add(r.clone()); } ui.label(r); }); });
        });
    }
    fn add(&mut self, exe: String) { self.change(move |s| s.games.push(GameRule::new(&exe, &exe))); }

    /// On Overview: one question before GreenAnt ever goes online by itself, then a short note when there's something new.
    fn update_card(&mut self, ui: &mut Ui, v: &View) {
        let (u, s) = (&v.updates, &v.settings);
        if s.update_hours < 0 { card(ui, "Check for updates automatically?", |ui| { note(ui, "Once a day, GreenAnt would ask greenant.app for its list of versions. It sends nothing about you or your computer."); ui.horizontal_wrapped(|ui| { if main_button(ui, true, "Yes, check daily") { self.act(Do::Update(Ask::Every(24))); } if ui.button("Only when I ask").clicked() { self.act(Do::Update(Ask::Every(0))); } }); }); ui.add_space(2.0); }
        else if u.waiting(s) && let Some(f) = &u.found { card(ui, &format!("GreenAnt {} is available", f.list.version), |ui| { ui.add(egui::Label::new(&f.list.summary).wrap()); ui.horizontal_wrapped(|ui| { if main_button(ui, true, "See the update") { self.go(Page::Updates); } if ui.button("Remind me tomorrow").clicked() { self.act(Do::Update(Ask::Later)); } }); }); ui.add_space(2.0); }
    }
    fn updates(&mut self, ui: &mut Ui, v: &View) {
        let (u, s) = (&v.updates, &v.settings); let new = u.found.as_ref().filter(|f| f.newer); let mb = |n: u64| format!("{:.1} MB", n as f64 / 1e6);
        if u.found.as_ref().is_some_and(|f| !f.supported) { warn(ui, "This version of GreenAnt is no longer supported. Please update."); }
        ui.columns(2, |c| {
            card(&mut c[0], &format!("You have GreenAnt {}", greenant_update::THIS), |ui| {
                match new {
                    Some(f) => { draw::big(ui, format!("{} is available", f.list.version), 18.0); note(ui, format!("{}, released {}, {}", match f.list.kind { greenant_update::list::Kind::Security => "Security update", greenant_update::list::Kind::Maintenance => "Fixes", _ => "New features" }, f.list.released, f.list.file().map_or(String::new(), |x| mb(x.size)))); ui.add(egui::Label::new(&f.list.summary).wrap()); }
                    None if u.found.is_some() => { ui.label("GreenAnt is up to date."); } None => note(ui, "Not checked yet."),
                }
                ui.add_space(4.0);
                match &u.stage {
                    Stage::Checking => note(ui, "Checking…"),
                    Stage::Downloading { have, size, left } => { let part = *have as f32 / (*size).max(1) as f32; ui.add(egui::ProgressBar::new(part).text(format!("{:.0}%", part * 100.0)).fill(paint_of(ui).green)); note(ui, format!("{} of {}{}. You can keep using GreenAnt.", mb(*have), mb(*size), match left { Some(n) if *n >= 90 => format!(", about {} minutes left", (n + 30) / 60), Some(n) => format!(", about {n} seconds left"), None => String::new() })); if ui.button("Pause").clicked() { self.act(Do::Update(Ask::Pause)); } }
                    Stage::Ready => { note(ui, "Downloaded and checked. GreenAnt closes for a few seconds, then opens again. Your settings are kept, and the laptop looks after its own fans until GreenAnt is back."); if v.playing.is_some() { warn(ui, "You're playing a game, so finish that first."); } ui.horizontal_wrapped(|ui| { if main_button(ui, v.playing.is_none(), "Restart and install") { self.act(Do::Update(Ask::Install)); } if ui.button("Remind me tomorrow").clicked() { self.act(Do::Update(Ask::Later)); } }); }
                    Stage::Installing | Stage::Restart => note(ui, "Getting the new version ready. GreenAnt will close and open again."),
                    Stage::Idle => { ui.horizontal_wrapped(|ui| { if new.is_some() { if u.can { if main_button(ui, true, "Download") { self.act(Do::Update(Ask::Download)); } } else if main_button(ui, true, "Open the download page") { self.out.push(Out::Open(DOWNLOADS)); } if ui.button("Remind me tomorrow").clicked() { self.act(Do::Update(Ask::Later)); } } if ui.button("Check for updates").clicked() { self.act(Do::Update(Ask::Check)); } }); if new.is_some() && !u.can { note(ui, "GreenAnt can't replace itself in this folder, so install this one by hand."); } }
                }
                if !u.note.is_empty() { ui.add_space(4.0); warn(ui, u.note.clone()); }
            });
            card(&mut c[0], "How updates work", |ui| {
                ui.horizontal_wrapped(|ui| for (h, t) in [(24, "Check daily"), (168, "Weekly"), (0, "Only when I ask")] { if ui.selectable_label(s.update_hours == h, t).clicked() && s.update_hours != h { self.act(Do::Update(Ask::Every(h))); } });
                let mut on = s.update_download; if check(ui, &mut on, "Download updates when they're found").changed() { self.act(Do::Update(Ask::Auto(on))); }
                note(ui, "Nothing is ever installed until you choose it. Each update must carry GreenAnt's signature, and if the new version doesn't start, your old one is put back.");
                note(ui, "Checking asks greenant.app for a list of versions, and downloads come from GitHub. They can see your internet address, as any website can. Nothing else about you is sent.");
            });
            if let Some(f) = new { card(&mut c[1], &format!("What's new in {}", f.list.version), |ui| for n in &f.list.notes { ui.add(egui::Label::new(format!("• {n}")).wrap()); }); }
            card(&mut c[1], "Earlier versions", |ui| { for p in u.found.iter().flat_map(|f| &f.list.history).take(5) { ui.label(RichText::new(format!("{}, {}", p.version, p.released)).strong()); for n in &p.notes { note(ui, format!("• {n}")); } } if ui.button("View all release notes").on_hover_text("Opens GitHub in your browser").clicked() { self.out.push(Out::Open(RELEASES)); } });
        });
    }
    fn startup(&mut self, ui: &mut Ui, v: &View) {
        if !v.startup_note.is_empty() { warn(ui, v.startup_note.clone()); }
        ui.columns(2, |c| {
            card(&mut c[0], "GreenAnt", |ui| { let mut on = v.autostart; if check(ui, &mut on, "Start GreenAnt when I sign in").changed() { self.act(Do::Autostart(on)); } note(ui, "It starts quietly and looks after your battery in the background."); });
            card(&mut c[0], "Starts for you", |ui| { note(ui, "Fewer means a faster start and longer battery life."); for a in v.startup.iter().filter(|a| a.mine) { let mut on = a.on; if check(ui, &mut on, &a.label).on_hover_text(&a.place).changed() { self.act(Do::Startup(a.clone(), on)); } } if !v.startup.iter().any(|a| a.mine) { note(ui, "Nothing found."); } });
            card(&mut c[1], "Starts for everyone on this computer", |ui| { note(ui, "These need an administrator, so change them in your system's settings."); for a in v.startup.iter().filter(|a| !a.mine) { ui.label(format!("{}{}", a.label, if a.on { "" } else { " (off)" })); } if !v.startup.iter().any(|a| !a.mine) { note(ui, "Nothing found."); } });
            card(&mut c[1], "Your GreenAnt settings", |ui| { note(ui, "Save your modes, games and lighting to a file in your home folder. Fan curves and the charge limit aren't included."); ui.horizontal_wrapped(|ui| { if ui.button("Save a backup").clicked() { self.act(Do::Backup); } if ui.button("Restore the newest backup").clicked() { self.out.push(Out::RestoreNewest); } }); note(ui, if v.backup_note.is_empty() { "You can also drop a backup file on this window." } else { &v.backup_note }); });
        });
    }

    fn pc(&mut self, ui: &mut Ui, v: &View) {
        let Some(pc) = &v.pc else { card(ui, "My PC", |ui| { note(ui, if v.scanning { "Looking at your PC…" } else { "Not scanned yet." }); if ui.add_enabled(!v.scanning, egui::Button::new("Scan now")).clicked() { self.act(Do::Scan(false)); } }); return; }; let tips = pc::advice(pc, &v.offers, pc::Date::today());
        card(ui, "", |ui| { draw::big(ui, pc.title(), 22.0); note(ui, format!("{}, {}, {:.0} GB memory", pc.system, pc.processor, pc.memory_gb)); ui.horizontal_wrapped(|ui| { if cfg!(windows) && main_button(ui, !v.scanning, "Check Windows Update") { self.act(Do::Scan(true)); } if ui.add_enabled(!v.scanning, egui::Button::new("Scan again")).clicked() { self.act(Do::Scan(false)); } if ui.button("Copy report").on_hover_text("Names and versions only, with no serial numbers").clicked() { ui.ctx().copy_text(pc::report(pc, &tips)); } }); if !v.scan_note.is_empty() { note(ui, v.scan_note.clone()); } });
        ui.columns(2, |c| {
            card(&mut c[0], "Drivers and devices to look at", |ui| for (i, t) in tips.iter().enumerate() { if i > 0 { ui.separator(); } let p = paint_of(ui); ui.label(RichText::new(&t.title).strong().color(if t.level == pc::Level::Good { p.ink } else { p.amber })); note(ui, t.text.clone()); if let (Some(l), Some(b)) = (t.link, &t.button) && ui.push_id(i, |ui| ui.button(b).clicked()).inner { self.out.push(Out::Open(l)); } });
            card(&mut c[1], "Lights", |ui| { for l in &v.lights { ui.label(format!("✔ {}", l.name)); } for g in pc::light_gear(&pc.usb).iter().filter(|g| !v.lights.iter().any(|l| g.is(&l.id) || l.name == g.name)) { ui.label(g.label()); note(ui, "May have lights, but only its maker's app can change them."); } if v.lights.is_empty() { note(ui, "None that GreenAnt can change."); } });
            card(&mut c[1], "Main devices", |ui| for d in pc.main_devices() { ui.label(&d.name); note(ui, format!("{}{}{}", d.part.name(), d.driver.as_ref().map_or(String::new(), |x| format!(", driver {x}")), d.date.map_or(String::new(), |x| format!(", {}", x.long())))); });
        });
    }
}

fn check(ui: &mut Ui, on: &mut bool, t: &str) -> egui::Response { let p = paint_of(ui); ui.scope(|ui| { let w = &mut ui.visuals_mut().widgets; for x in [&mut w.inactive, &mut w.hovered, &mut w.active] { x.corner_radius = CornerRadius::same(4); x.bg_stroke = Stroke::new(1.0, p.dim); if *on { x.bg_fill = p.green; x.fg_stroke = Stroke::new(2.0, p.on_green); } } ui.checkbox(on, RichText::new(t).color(p.ink)) }).inner }
fn rows(ui: &mut Ui, id: &str, r: impl Iterator<Item = (String, String)>) { Grid::new(id).num_columns(2).spacing([24.0, 6.0]).show(ui, |ui| for (a, b) in r { ui.label(a); note(ui, b); ui.end_row(); }); }
fn battery_line(v: &View) -> String {
    let b = &v.battery; if b.on_ac { return if b.percent == Some(100) { "Plugged in and full".into() } else { "Plugged in".into() }; }
    match time_left(b.remaining_wh, b.watts) { Some((h, m)) => format!("Using {:.0} W. About {h} h {m:02} min left.", b.watts), None => "On battery".into() }
}
fn graphics_line(v: &View) -> String {
    let g = &v.graphics; match (g.nvidia, g.low, g.nvidia_asleep) { (true, Some(l), true) => format!("{l} graphics are running the screen, and NVIDIA is asleep."), (true, Some(l), false) => format!("{l} and NVIDIA graphics are both on."), (true, None, _) => "NVIDIA is running everything.".into(), (false, Some(l), _) => format!("{l} graphics are running the screen."), _ => "Using this computer's own graphics.".into() }
}
fn graphs(ui: &mut Ui, v: &View) {
    let p = paint_of(ui); let blue = Color32::from_rgb(0x4C, 0x9A, 0xFF); type F = fn(&greenant_hw::sensors::Sample) -> Option<f64>; let get = |f: F| -> Vec<Option<f64>> { v.past.iter().map(f).collect() }; let s = &v.sample;
    let two = |a: Option<f64>, b: Option<f64>, u: &str| [num(a, u).map(|x| format!("processor {x}")), num(b, u).map(|x| format!("graphics {x}"))].into_iter().flatten().collect::<Vec<_>>().join(", ");
    let watts = v.past.iter().flat_map(|s| [s.cpu_watts, s.gpu_watts]).flatten().fold(50.0, f64::max); let watts = (watts / 25.0).ceil() * 25.0;
    let all: [(&str, String, f64, Vec<(Vec<Option<f64>>, Color32)>); 6] = [
        ("Graphics card", [Some(pct(s.gpu)), s.vram_used_gb.zip(s.vram_total_gb).map(|(a, b)| format!("{a:.1} of {b:.0} GB"))].into_iter().flatten().collect::<Vec<_>>().join(", "), 100.0, vec![(get(|s| s.gpu), p.green)]), ("Processor", pct(Some(s.cpu)), 100.0, vec![(get(|s| Some(s.cpu)), p.green)]),
        ("Memory", format!("{:.1} of {:.0} GB", s.ram_used_gb, s.ram_total_gb), 100.0, vec![(get(|s| Some(100.0 * s.ram_used_gb / s.ram_total_gb.max(0.1))), p.green)]), ("Drive activity", pct(s.disk), 100.0, vec![(get(|s| s.disk), p.green)]),
        ("Temperature", two(s.cpu_temp.map(f64::from), s.gpu_temp.map(f64::from), "°C"), 100.0, vec![(get(|s| s.cpu_temp.map(f64::from)), p.green), (get(|s| s.gpu_temp.map(f64::from)), blue)]), ("Power", two(s.cpu_watts, s.gpu_watts, "W"), watts, vec![(get(|s| s.cpu_watts), p.green), (get(|s| s.gpu_watts), blue)]),
    ];
    for pair in all.chunks(2) { ui.columns(2, |c| for (i, (name, now, top, lines)) in pair.iter().enumerate() { card(&mut c[i], name, |ui| { note(ui, if now.is_empty() { "This computer doesn't share this." } else { now }); draw::graph(ui, 120.0, *top, crate::brain::KEPT, lines); }); }); }
    note(ui, "About the last three minutes. Where a graph has two lines, green is the processor and blue is the graphics card.");
}
/// Lets you resize the window from its edges, since it has no system frame.
fn edges(ui: &mut Ui) {
    use egui::{CursorIcon as C, viewport::ResizeDirection as D}; let r = ui.ctx().content_rect(); let ctx = ui.ctx().clone(); if ctx.input(|i| i.viewport().maximized.unwrap_or(false)) { return; } let Some(at) = ctx.input(|i| i.pointer.hover_pos()) else { return };
    let (l, t, rr, b) = (at.x < r.left() + 5.0, at.y < r.top() + 5.0, at.x > r.right() - 5.0, at.y > r.bottom() - 5.0);
    let (d, c) = match (l, t, rr, b) { (true, true, ..) => (D::NorthWest, C::ResizeNwSe), (_, true, true, _) => (D::NorthEast, C::ResizeNeSw), (true, _, _, true) => (D::SouthWest, C::ResizeNeSw), (_, _, true, true) => (D::SouthEast, C::ResizeNwSe), (true, ..) => (D::West, C::ResizeHorizontal), (_, true, ..) => (D::North, C::ResizeVertical), (_, _, true, _) => (D::East, C::ResizeHorizontal), (.., true) => (D::South, C::ResizeVertical), _ => return };
    ctx.set_cursor_icon(c); if ctx.input(|i| i.pointer.primary_pressed()) { ctx.send_viewport_cmd(ViewportCommand::BeginResize(d)); }
}
pub fn style(ctx: &egui::Context) {
    for (t, dark) in [(egui::Theme::Dark, true), (egui::Theme::Light, false)] { ctx.set_visuals_of(t, draw::visuals(dark)); }
    ctx.all_styles_mut(|s| { s.spacing.item_spacing = vec2(8.0, 8.0); s.spacing.button_padding = vec2(12.0, 6.0); s.spacing.interact_size.y = 26.0; s.spacing.window_margin = Margin::same(8); s.visuals.menu_corner_radius = CornerRadius::same(8); for (_, f) in &mut s.text_styles { f.size = f.size.max(12.0) * 1.08; } });
}
fn reach(ui: &mut Ui, v: &View) { let p = paint_of(ui); for (n, r) in optimise::abilities(v) { let (mark, colour, why) = match r { Reach::Yes => ("✔", p.green, ""), Reach::Needs(w) => ("•", p.amber, w), Reach::No(w) => ("–", p.dim, w) }; ui.horizontal_wrapped(|ui| { ui.colored_label(colour, mark); ui.label(n); if !why.is_empty() { note(ui, if mark == "•" { format!("Needs {why}") } else { format!("No: {why}") }); } }); } }
