//! Turns readings and your clicks into jobs. It touches no hardware itself, so all of it can be tested.
use greenant_core::{battery::{Health, Wear}, engine::{Engine, Machine}, fans::{Curve, FanRequest, FanStatus, effective_watts}, follow::{self, Follow, Rgb}, games, heat::HeatWatch, history, mode::Mode, pc::{Offer, Pc}, settings::{LightChoice, Settings}};
use greenant_hw::{OnNvidia, Battery, Can, Drive, Graphics, Startup, Switch, lights::Light, programs::Busy, sensors::Sample};
use std::{collections::{HashMap, HashSet, VecDeque}, time::Duration};

pub const KEPT: usize = 180;
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Page { #[default] Overview, Battery, Graphs, Fans, Lighting, Games, Startup, Pc }

/// Everything the window shows.
#[derive(Clone, Debug, Default)]
pub struct View {
    pub settings: Settings, pub mode: Mode0, pub last: String, pub battery: Battery, pub health: Option<Health>, pub graphics: Graphics, pub can: Can, pub sample: Sample, pub past: VecDeque<Sample>,
    pub service: bool, pub fans: Option<FanStatus>, pub button: Option<&'static str>, pub lights: Vec<Light>, pub looked_for_lights: bool, pub light_problem: String, pub playing: Option<String>,
    pub pc: Option<Pc>, pub offers: Vec<Offer>, pub scanning: bool, pub scan_note: String, pub startup: Vec<Startup>, pub startup_note: String, pub busy: Vec<Busy>, pub on_nvidia: Vec<OnNvidia>, pub running: Vec<String>, pub report: Vec<history::Row>, pub drives: Vec<Drive>, pub switch: Switch,
    pub warnings: Vec<String>, pub backup_note: String, pub notice: bool, pub autostart: bool, pub refresh: Option<i32>, pub brightness: Option<i32>,
}
/// Mode has no natural default, so the view starts at Balanced.
#[derive(Clone, Copy, Debug, PartialEq, Eq)] pub struct Mode0(pub Mode);
impl Default for Mode0 { fn default() -> Self { Mode0(Mode::Balanced) } }

type Change = Box<dyn FnOnce(&mut Settings) + Send>;
/// What you asked for in the window.
pub enum Do { Choose(Mode), Change(Change), Light(String, LightChoice), AllLights(LightChoice), Profile(String), Fans(bool, Curve, Curve), Care(i32), FullOnce, Scan(bool), Startup(Startup, bool), Backup, Restore(String), Dismiss(usize), Autostart(bool), Accept, Page(Page), Focus(bool), Quit }
/// What the runner should do next.
#[derive(Clone, Debug, PartialEq)]
pub enum Job { Ask(FanRequest), Paint { id: String, colour: Rgb, percent: i32, keep: bool }, Tell(String), Log(String), Scan(bool), Startup(Startup, bool), Autostart(bool), SaveBackup(String) }
#[derive(Clone, Debug, Default)]
pub struct Reading { pub battery: Battery, pub graphics: Graphics, pub sample: Sample, pub pressed: Option<Mode>, pub running: Option<HashSet<String>>, pub unix_seconds: u64 }

pub struct Brain<M: Machine> {
    pub engine: Engine<M>, pub view: View, pub page: Page, jobs: Vec<Job>, now: Duration, dirty: bool, focused: bool, painted: HashMap<String, (Rgb, i32)>,
    sent: Option<(usize, i32)>, sent_at: Duration, tries: u32, asking: bool, retry_at: Duration, misses: u32, polled: Option<Duration>, want_care: Option<i32>,
    heat: HeatWatch, heat_at: Option<Duration>, logged: Option<Duration>, on_ac: Option<bool>, reminded: bool,
}
impl<M: Machine> Brain<M> {
    pub fn new(engine: Engine<M>) -> Self {
        let mut b = Self { engine, view: View::default(), page: Page::Overview, jobs: vec![], now: Duration::ZERO, dirty: false, focused: true, painted: HashMap::new(), sent: None, sent_at: Duration::ZERO, tries: 0, asking: false, retry_at: Duration::ZERO, misses: 0, polled: None, want_care: None, heat: HeatWatch::default(), heat_at: None, logged: None, on_ac: None, reminded: false };
        if b.engine.settings.game_lights.is_some() { b.engine.settings.end_game_lights(); b.dirty = true; } // left over from a crash during a game
        b.show(); b
    }
    pub fn jobs(&mut self) -> Vec<Job> { std::mem::take(&mut self.jobs) }
    fn s(&self) -> &Settings { &self.engine.settings }
    fn ac(&self) -> bool { self.view.battery.on_ac }

    pub fn act(&mut self, d: Do) {
        match d {
            Do::Choose(m) => { let ac = self.ac(); self.engine.choose(m, ac); }
            Do::Change(f) => { f(&mut self.engine.settings); self.engine.settings.clean(); self.engine.apply_options(); let ac = self.ac(); self.engine.update(ac); }
            Do::Light(id, c) => self.light(id, c),
            Do::AllLights(c) => for l in self.view.lights.clone() { self.light(l.id, c.clone()); },
            Do::Profile(name) => if let Some(p) = self.s().light_profiles.get(&name).cloned() { self.engine.settings.follow = Follow::Off; for (id, c) in p { self.light(id, c); } },
            Do::Fans(on, cpu, gpu) => self.jobs.push(Job::Ask(FanRequest::set(on, &cpu, &gpu))),
            Do::Care(level) => { self.engine.settings.care_after_full_charge = -1; self.dirty = true; self.care(level); }
            Do::FullOnce => self.full_once(),
            Do::Scan(online) => if !self.view.scanning { self.view.scanning = true; self.view.scan_note = if online { "Asking Windows Update. This can take a few minutes." } else { "Looking at your PC…" }.into(); self.jobs.push(Job::Scan(online)); },
            Do::Startup(a, on) => self.jobs.push(Job::Startup(a, on)),
            Do::Backup => self.jobs.push(Job::SaveBackup(self.s().backup())),
            Do::Restore(text) => match greenant_core::settings::read_backup(&text) { Some(b) => { let ac = self.ac(); self.engine.use_backup(b, ac); self.painted.clear(); self.view.backup_note = "Your settings are back.".into(); } None => self.view.backup_note = "That file isn't a GreenAnt backup, so nothing was changed.".into() },
            Do::Dismiss(i) => if i < self.view.warnings.len() { self.view.warnings.remove(i); },
            Do::Autostart(on) => self.jobs.push(Job::Autostart(on)),
            Do::Accept => { self.engine.settings.accepted_risk = true; self.view.notice = false; self.engine.save(); }
            Do::Page(p) => self.page = p,
            Do::Focus(f) => { if f && !self.focused { let shared: Vec<_> = self.view.lights.iter().filter(|l| l.needs_focus).map(|l| l.id.clone()).collect(); for id in shared { self.painted.remove(&id); } } self.focused = f; }
            Do::Quit => self.quit(),
        }
        self.paint(); self.sync(); self.show();
    }
    fn light(&mut self, id: String, mut c: LightChoice) { if Rgb::parse(&c.colour).is_none() { return; } c.brightness = c.brightness.clamp(0, 100); self.engine.settings.lights.insert(id, c); self.dirty = true; }

    pub fn tick(&mut self, now: Duration, r: Reading) {
        self.now = now; let ac = r.battery.on_ac; let v = &mut self.view; v.battery = r.battery; v.graphics = r.graphics; v.sample = r.sample.clone(); v.past.push_back(r.sample); while v.past.len() > KEPT { v.past.pop_front(); }
        if let Some(m) = r.pressed && self.s().follow_button { self.engine.choose(m, ac); }
        if let Some(run) = r.running { self.game(&run, ac); } else { self.engine.update(ac); }
        self.battery_care(ac); self.watch_heat(); self.log(r.unix_seconds); self.paint(); self.sync(); self.poll();
        if self.dirty { self.dirty = !self.engine.save(); } self.on_ac = Some(ac); self.show();
    }
    fn game(&mut self, running: &HashSet<String>, ac: bool) {
        let g = games::pick(&self.s().games, running).cloned(); let (was, is) = (self.engine.playing().map(|g| g.exe.clone()), g.as_ref().map(|g| g.exe.clone()));
        if was != is { match &g { Some(g) if !g.lights.is_empty() => self.engine.settings.start_game_lights(&g.lights), _ => self.engine.settings.end_game_lights() } self.dirty = true; }
        self.engine.set_game(g, ac);
    }

    // ---- the laptop's own mode, through the optional service ----
    pub fn wanted(&self) -> (usize, i32) { let m = self.engine.current(); (m.laptop(), effective_watts(m.laptop(), self.s().watt_limits[m as usize])) }
    fn sync(&mut self) {
        if !self.view.service || !self.s().follow_button || self.asking || self.now < self.retry_at { return; }
        let want = self.wanted(); if self.sent != Some(want) { self.tries = 0; } else if self.tries > 0 { return; }
        self.send(want);
    }
    fn send(&mut self, want: (usize, i32)) { self.sent = Some(want); self.sent_at = self.now; self.tries += 1; self.asking = true; self.jobs.push(Job::Ask(FanRequest::mode(want.0, want.1))); }
    fn poll(&mut self) { let every = Duration::from_secs(if self.page == Page::Fans { 2 } else { 10 }); if self.view.service && !self.asking && self.polled.is_none_or(|p| self.now.saturating_sub(p) >= every) { self.polled = Some(self.now); self.asking = true; self.jobs.push(Job::Ask(FanRequest::status())); } }
    /// The service's answer, or None if there wasn't one.
    pub fn answered(&mut self, s: Option<FanStatus>) {
        self.asking = false; let good = s.as_ref().filter(|s| s.supported).cloned(); self.view.fans = s;
        match good {
            None => { self.sent = None; self.misses += 1; self.retry_at = self.now + Duration::from_secs(if self.misses < 4 { 5 } else { 30 }); } // it may still be starting
            Some(s) => {
                self.misses = 0; self.retry_at = self.now; // it's awake, so nothing needs to wait
                // The maker's app also reacts to its button and the charger, so put your mode back once if it changed.
                let want = self.wanted(); let late = self.now.saturating_sub(self.sent_at) >= Duration::from_secs(5);
                if self.s().follow_button && self.sent == Some(want) && (s.laptop_mode, s.watts) != (want.0 as i32, want.1) && late && self.tries < 2 { self.send(want); }
                if let Some(c) = self.want_care.take() && s.charge_care != c { self.view.last = "The laptop didn't accept that battery setting.".into(); self.engine.last_action = self.view.last.clone(); }
            }
        }
        self.sync(); self.show();
    }

    // ---- battery ----
    fn care(&mut self, level: i32) { if self.view.service && (0..=2).contains(&level) { self.want_care = Some(level); self.jobs.push(Job::Ask(FanRequest::care(level))); } }
    fn full_once(&mut self) {
        let back = self.s().care_after_full_charge; let now = self.view.fans.as_ref().map_or(-1, |f| f.charge_care);
        if back >= 0 { self.engine.settings.care_after_full_charge = -1; self.engine.save(); self.care(back); } else if now > 0 { self.engine.settings.care_after_full_charge = now; if self.engine.save() { self.care(0); } else { self.engine.settings.care_after_full_charge = -1; } } // the way back is saved first
    }
    fn battery_care(&mut self, ac: bool) {
        if self.on_ac == Some(true) && !ac { let back = self.s().care_after_full_charge; if back >= 0 { self.care(back); self.engine.settings.care_after_full_charge = -1; self.dirty = true; } }
        let Some(p) = self.view.battery.percent else { return }; if ac || p > 25 { self.reminded = false; } else if p <= 20 && !self.reminded && self.s().charge_reminder { self.reminded = true; self.tell(format!("Battery is at {p}%. Charging before it runs flat helps it last.")); }
    }
    pub fn health(&mut self, h: Option<Health>) {
        if let Some(h) = &h { let level = match h.level() { Wear::Fine => 0, Wear::Worn => 1, Wear::Poor => 2 }; if level > self.s().health_warned { self.engine.settings.health_warned = level; self.dirty = true; let limit = self.view.fans.as_ref().is_some_and(|f| f.charge_care > 0); self.tell(format!("Your battery holds {}% of its original charge.{}", h.percent(), if limit { " A charge limit may be part of it." } else { "" })); } }
        self.view.health = h; self.show();
    }
    fn watch_heat(&mut self) {
        if !self.ac() || !self.s().heat_alerts || self.heat_at.is_some_and(|h| self.now.saturating_sub(h) < Duration::from_secs(10)) { return; } self.heat_at = Some(self.now); let cpu = self.cpu_temp(); let s = &self.view.sample;
        if let Some(t) = self.heat.add(cpu, s.gpu_temp.unwrap_or(0), s.gpu_slowed, self.now) { self.tell(t); }
    }
    fn cpu_temp(&self) -> i32 { self.view.fans.as_ref().filter(|f| f.supported && f.cpu_temp > 0).map(|f| f.cpu_temp).or(self.view.sample.cpu_temp).unwrap_or(0) }
    fn log(&mut self, unix: u64) {
        let b = &self.view.battery; let Some(p) = b.percent else { return }; if b.on_ac || !self.s().keep_battery_history || b.watts <= 0.0 || self.logged.is_some_and(|l| self.now.saturating_sub(l) < Duration::from_secs(60)) { return; }
        let g = &self.view.graphics; let line = history::line(unix, p, b.watts, b.remaining_wh, self.engine.current().key(), g.low.is_some(), g.nvidia_asleep); self.logged = Some(self.now); self.jobs.push(Job::Log(line));
    }
    fn tell(&mut self, t: String) { self.jobs.push(Job::Tell(t.clone())); if !self.view.warnings.contains(&t) { self.view.warnings.push(t); } if self.view.warnings.len() > 4 { self.view.warnings.remove(0); } }
    pub fn warn(&mut self, t: String) { self.tell(t); }

    // ---- lights ----
    pub fn lights(&mut self, l: Vec<Light>) { let here: HashSet<_> = l.iter().map(|x| x.id.clone()).collect(); self.painted.retain(|k, _| here.contains(k)); self.view.lights = l; self.view.looked_for_lights = true; self.paint(); }
    pub fn light_failed(&mut self, id: &str, why: &str) { self.view.light_problem = format!("{}: {why}", self.view.lights.iter().find(|l| l.id == id).map_or("Light", |l| &l.name)); }
    /// Your saved colour. Windows may write the same device path in different letter cases.
    pub fn choice<'a>(s: &'a Settings, id: &str) -> Option<&'a LightChoice> { s.lights.get(id).or_else(|| s.lights.iter().find(|(k, _)| k.eq_ignore_ascii_case(id)).map(|x| x.1)) }
    fn paint(&mut self) {
        let mut hot = self.cpu_temp().max(self.view.sample.gpu_temp.unwrap_or(0)); if hot <= 0 { hot = 0; }
        let following = follow::colour(self.s().follow, self.engine.current(), self.view.battery.percent, hot);
        for l in self.view.lights.clone() {
            if l.needs_focus && !self.focused { continue; } let own = Self::choice(self.s(), &l.id); let bright = own.map_or(60, |c| c.brightness);
            let Some(c) = following.or_else(|| own.and_then(|c| Rgb::parse(&c.colour))) else { continue }; if self.painted.get(&l.id) == Some(&(c, bright)) { continue; }
            self.painted.insert(l.id.clone(), (c, bright)); self.jobs.push(Job::Paint { id: l.id, colour: c, percent: bright, keep: following.is_none() });
        }
    }

    /// Puts back everything that only makes sense while GreenAnt is running.
    fn quit(&mut self) {
        self.engine.settings.end_game_lights(); self.engine.give_back(); self.engine.save();
        if self.view.service && self.s().follow_button && let Some(f) = self.view.fans.as_ref().filter(|f| f.supported && f.watts > 0) && let Ok(m) = usize::try_from(f.laptop_mode) && m < 4 && f.watts != effective_watts(m, 0) { self.asking = true; self.sent = Some(self.wanted()); self.jobs.push(Job::Ask(FanRequest::mode(m, 0))); }
        else { self.asking = true; }
    }
    fn show(&mut self) { self.view.settings = self.engine.settings.clone(); self.view.mode = Mode0(self.engine.current()); self.view.last = self.engine.last_action.clone(); self.view.playing = self.engine.playing().map(|g| g.name.clone()); }
}
