//! Clicks through the real window code with a pretend computer.
use eframe::egui::{self, Theme, accesskit::Role}; use egui_kittest::{Harness, kittest::Queryable}; use greenant::{brain::{Do, Page, View}, demo, updates::{Ask, Stage, pretend}, window::{self, Out, Window}}; use greenant_core::{mode::Mode, settings::Settings}; use std::sync::Arc;
const PAGES: [Page; 10] = [Page::Overview, Page::Battery, Page::Graphs, Page::Fans, Page::Lighting, Page::Games, Page::Startup, Page::Pc, Page::Optimise, Page::Updates];
fn open(v: View, page: Page, theme: Theme, size: [f32; 2]) -> Harness<'static, Window> { let mut w = Window::default(); w.view = Arc::new(v); w.page = page; w.has_keys = true; let mut styled = false; let mut h = Harness::builder().with_size(size).with_theme(theme).build_ui_state(move |ui, w: &mut Window| { if !styled { window::style(ui.ctx()); styled = true; } w.show(ui); }, w); h.run_steps(4); h }
fn page(p: Page) -> Harness<'static, Window> { open(demo::view(), p, Theme::Dark, [1080.0, 1400.0]) }
fn press(h: &mut Harness<'static, Window>, label: &str) -> Vec<Out> { h.state_mut().out.clear(); h.get_all_by_label(label).next().unwrap_or_else(|| panic!("no {label}")).click(); h.run_steps(3); std::mem::take(&mut h.state_mut().out) }
fn after(o: Vec<Out>) -> Settings { let mut s = demo::view().settings; let mut n = 0; for x in o { if let Out::Do(Do::Change(f)) = x { f(&mut s); n += 1; } } assert_eq!(n, 1, "expected one change"); s }
fn is(o: &[Out], f: impl Fn(&Do) -> bool) -> bool { o.iter().any(|x| matches!(x, Out::Do(d) if f(d))) }

#[test] fn every_page_draws_with_and_without_everything() {
    for theme in [Theme::Dark, Theme::Light] { for size in [[860.0, 560.0], [1080.0, 740.0], [2400.0, 1300.0]] { for p in PAGES { for v in [demo::view(), View { settings: Settings { asked_control: true, ..Default::default() }, ..Default::default() }] { let h = open(v, p, theme, size); assert!(h.query_by_label("Support").is_some()); assert!(h.state().out.is_empty(), "{p:?} did something by itself"); } } } }
}
#[test] fn modes_and_pages() {
    let mut h = page(Page::Overview); for m in Mode::ALL { assert!(is(&press(&mut h, m.name()), |d| matches!(d, Do::Choose(x) if *x == m))); } for (n, p) in [("Graphs", Page::Graphs), ("Lighting", Page::Lighting), ("Games", Page::Games), ("Startup", Page::Startup), ("Fans", Page::Fans), ("My PC", Page::Pc), ("Overview", Page::Overview)] { assert!(is(&press(&mut h, n), |d| matches!(d, Do::Page(x) if *x == p))); assert_eq!(h.state().page, p); }
}
#[test] fn links_go_only_where_they_should() { let mut h = page(Page::Overview); for (n, to) in [("Support", window::SUPPORT), ("Report a bug", window::BUG), ("♥ Donate", window::DONATE)] { let o = press(&mut h, n); assert!(matches!(o.as_slice(), [Out::Open(x)] if *x == to)); } assert!(matches!(press(&mut h, "Close").as_slice(), [Out::Close])); }
#[test] fn options_change_the_right_setting() {
    let mut h = page(Page::Battery); assert!(!after(press(&mut h, "Switch to Battery Saver when unplugged")).auto_saver); assert!(!after(press(&mut h, "Slow down background apps in Battery Saver")).calm_background_apps); assert!(!after(press(&mut h, "Drop the built-in screen to 60 Hz in Battery Saver")).lower_refresh); assert!(!after(press(&mut h, "Remind me to charge at 20%")).charge_reminder); assert!(after(press(&mut h, "Keep a battery history file on this computer")).keep_battery_history);
    assert!(is(&press(&mut h, "Longest life"), |d| matches!(d, Do::Care(2)))); assert!(is(&press(&mut h, "Charge fully once"), |d| matches!(d, Do::FullOnce)));
    let mut h = page(Page::Overview); assert!(!after(press(&mut h, "Link with the performance button")).follow_button); assert!(after(press(&mut h, "Ctrl + Alt + F1 to F4 change mode")).mode_keys); assert_eq!(after(press(&mut h, "Light")).theme, "Light"); let mut h = page(Page::Fans); assert!(!after(press(&mut h, "Warn me if the computer stays too hot")).heat_alerts);
}
#[test] fn a_slider_reports_once_when_you_let_go() {
    let mut h = page(Page::Battery); let r = h.get_by_role_and_label(Role::Slider, "Highest brightness in Battery Saver").rect(); h.state_mut().out.clear(); let y = r.center().y; let x = |f: f32| egui::pos2(r.left() + r.width() * f, y);
    h.hover_at(x(0.34)); h.run_steps(1); h.drag_at(x(0.34)); h.run_steps(1); for f in [0.5, 0.7, 0.8] { h.hover_at(x(f)); h.run_steps(1); } assert!(h.state().out.is_empty()); h.drop_at(x(0.8)); h.run_steps(3); let o = std::mem::take(&mut h.state_mut().out); let b = after(o).battery_brightness; assert!((70..=95).contains(&b), "{b}");
}
#[test] fn lighting() {
    let mut h = page(Page::Lighting); assert!(press(&mut h, "Gaming mouse").is_empty()); let o = press(&mut h, "Use for all lights"); assert!(is(&o, |d| matches!(d, Do::AllLights(c) if c.colour == "#FF5A36" && c.brightness == 80))); assert!(is(&press(&mut h, "Use"), |d| matches!(d, Do::Profile(n) if n == "Evening"))); assert!(after(press(&mut h, "Delete")).light_profiles.is_empty());
    { let b = h.get_all_by_role(Role::TextInput).last().unwrap(); b.focus(); b.type_text("x"); } h.run_steps(3); assert!(!is(&h.state().out, |d| matches!(d, Do::Light(..))), "a half-typed code must not be sent");
}
#[test] fn games_startup_and_pc() {
    let mut h = page(Page::Games); assert_eq!(after(press(&mut h, "Add")).games.last().unwrap().exe, "browser"); assert_eq!(after(press(&mut h, "Remove")).games.len(), 1); let mut h = page(Page::Startup); assert!(is(&press(&mut h, "Game launcher"), |d| matches!(d, Do::Startup(a, false) if a.label == "Game launcher"))); assert!(is(&press(&mut h, "Start GreenAnt when I sign in"), |d| matches!(d, Do::Autostart(true)))); assert!(is(&press(&mut h, "Save a backup"), |d| matches!(d, Do::Backup))); assert!(matches!(press(&mut h, "Restore the newest backup").as_slice(), [Out::RestoreNewest]));
    let mut h = page(Page::Pc); assert!(is(&press(&mut h, "Scan again"), |d| matches!(d, Do::Scan(false)))); if cfg!(windows) { assert!(is(&press(&mut h, "Check Windows Update"), |d| matches!(d, Do::Scan(true)))); }
}
#[test] fn fan_curves_are_always_safe() {
    let mut h = page(Page::Fans); for n in ["Quiet", "Balanced", "Cool"] { press(&mut h, n); let o = press(&mut h, "Use these curves"); assert!(is(&o, |d| matches!(d, Do::Fans(true, c, g) if *c == greenant_core::fans::make_safe(Some(c), &greenant_core::fans::CPU_FLOOR) && *g == greenant_core::fans::make_safe(Some(g), &greenant_core::fans::GPU_FLOOR)))); }
}
#[test] fn the_risk_notice_comes_first() {
    for theme in [Theme::Dark, Theme::Light] { for size in [[860.0, 560.0], [1080.0, 740.0]] {
        let mut h = open(View { notice: true, ..demo::view() }, Page::Overview, theme, size); assert!(h.query_by_label("Overview").is_none() && h.query_by_label("Performance").is_none(), "nothing else can be used yet"); for t in window::NOTICE { assert!(h.query_by_label(t).is_some()); }
        assert!(is(&press(&mut h, "I understand and accept"), |d| matches!(d, Do::Accept))); assert!(matches!(press(&mut h, "Quit").as_slice(), [Out::Quit]));
    } }
    let h = page(Page::Fans); assert!(h.query_by_label_contains("at your own risk").is_some());
}
#[test] fn full_control_is_asked_once_and_never_assumed() {
    for theme in [Theme::Dark, Theme::Light] { for size in [[860.0, 560.0], [1080.0, 740.0]] { for mut v in [demo::view(), View::default()] {
        v.settings.asked_control = false; v.settings.full_control = false; let mut h = open(v, Page::Overview, theme, size); assert!(h.state().out.is_empty() && h.query_by_label("Lighting").is_none()); for t in window::CONTROL { assert!(h.query_by_label(t).is_some()); }
        assert!(is(&press(&mut h, "Not now"), |d| matches!(d, Do::Control(false)))); assert!(is(&press(&mut h, "I agree to full control"), |d| matches!(d, Do::Control(true)))); assert_eq!(h.state().page, Page::Optimise);
    } } }
}
#[test] fn optimise_page() {
    let mut h = page(Page::Optimise); press(&mut h, "Most speed"); assert!(is(&press(&mut h, "Make these changes"), |d| matches!(d, Do::Optimise(greenant::optimise::Goal::Speed)))); assert!(is(&press(&mut h, "Let my AI agent use GreenAnt"), |d| matches!(d, Do::Agent(true)))); assert!(h.query_by_label(window::AGENT).is_some() && h.query_by_label("Put everything back").is_none()); assert!(is(&press(&mut h, "I agree to full control"), |d| matches!(d, Do::Control(false))));
    let mut v = demo::view(); v.settings.full_control = false; let mut h = open(v, Page::Optimise, Theme::Dark, [1080.0, 1400.0]); press(&mut h, "Most speed"); assert!(press(&mut h, "Make these changes").is_empty()); assert!(press(&mut h, "Let my AI agent use GreenAnt").is_empty());
    let mut v = demo::view(); v.settings.before = Some(Default::default()); let mut h = open(v, Page::Optimise, Theme::Light, [1080.0, 1400.0]); assert!(is(&press(&mut h, "Put everything back"), |d| matches!(d, Do::Undo))); assert!(is(&press(&mut h, "Keep the changes"), |d| matches!(d, Do::Keep)));
}
#[test] fn updates() {
    let asks = |h: &mut Harness<'static, Window>, l: &str, a: Ask| { let o = press(h, l); assert!(is(&o, |d| matches!(d, Do::Update(x) if *x == a)), "{l}"); };
    let mut h = page(Page::Updates); asks(&mut h, "Download", Ask::Download) ; asks(&mut h, "Remind me tomorrow", Ask::Later); asks(&mut h, "Check for updates", Ask::Check); asks(&mut h, "Weekly", Ask::Every(168)); asks(&mut h, "Download updates when they're found", Ask::Auto(true)); assert!(matches!(press(&mut h, "View all release notes").as_slice(), [Out::Open(x)] if *x == window::RELEASES)); assert!(h.query_by_label("What's new in 99.0.0").is_some());
    let with = |stage, playing: Option<&str>, can| { let mut v = demo::view(); v.updates.stage = stage; v.updates.can = can; v.playing = playing.map(String::from); open(v, Page::Updates, Theme::Light, [1080.0, 1000.0]) };
    asks(&mut with(Stage::Downloading { have: 4, size: 10, left: Some(20) }, None, true), "Pause", Ask::Pause); asks(&mut with(Stage::Ready, None, true), "Restart and install", Ask::Install); assert!(press(&mut with(Stage::Ready, Some("Space Racer"), true), "Restart and install").is_empty(), "not during a game"); assert!(matches!(press(&mut with(Stage::Idle, None, false), "Open the download page").as_slice(), [Out::Open(x)] if *x == window::DOWNLOADS));
    let mut v = demo::view(); v.updates = pretend("0.0.1"); let h = open(v, Page::Updates, Theme::Dark, [1080.0, 1000.0]); assert!(h.query_by_label("GreenAnt is up to date.").is_some() && h.query_by_label("Download").is_none());
    let mut h = page(Page::Overview); assert!(is(&press(&mut h, "See the update"), |d| matches!(d, Do::Page(Page::Updates)))); let mut v = demo::view(); v.settings.update_hours = -1; let mut h = open(v, Page::Overview, Theme::Dark, [1080.0, 1000.0]); asks(&mut h, "Yes, check daily", Ask::Every(24)); asks(&mut h, "Only when I ask", Ask::Every(0));
}
#[test] fn the_title_says_which_beta_this_is() {
    let mut n = env!("CARGO_PKG_VERSION").split('.'); let shown = format!("{}.{} BETA", n.next().unwrap(), n.next().unwrap()); assert_eq!(greenant::SHOWN, shown); assert_eq!(greenant::TITLE, format!("GreenAnt Control Centre {shown}"));
    let h = open(demo::view(), Page::Overview, Theme::Dark, [1080.0, 1000.0]); assert!(h.query_by_label(&shown).is_some());
}
