//! Turns readings and your clicks into jobs. It touches no hardware itself, so all of it can be tested.
use crate::{agent::{self, Answer, Request}, optimise::{self, Goal, Reach, Step}, updates::{self, Ask, Updates}};
use greenant_core::{battery::{Health, Wear}, engine::{Engine, Machine}, fans::{CPU_FLOOR, Curve, DEFAULT, FanRequest, FanStatus, GPU_FLOOR, MAX_WATTS, effective_watts, make_safe}, follow::{self, Follow, Rgb}, games, heat::HeatWatch, history, mode::Mode, pc::{Offer, Pc}, settings::{Before, LightChoice, Settings}};
use greenant_hw::{OnNvidia, Battery, Can, Drive, Graphics, Startup, Switch, lights::Light, programs::Busy, sensors::Sample};
use serde_json::{Value, json};
use std::{collections::{HashMap, HashSet, VecDeque}, time::Duration};

pub const KEPT: usize = 180;
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Page { #[default] Overview, Battery, Graphs, Fans, Lighting, Games, Startup, Pc, Optimise, Updates }

/// Everything the window shows.
#[derive(Clone, Debug, Default)]
pub struct View {
    pub settings: Settings, pub mode: Mode0, pub last: String, pub battery: Battery, pub health: Option<Health>, pub graphics: Graphics, pub can: Can, pub sample: Sample, pub past: VecDeque<Sample>,
    pub service: bool, pub fans: Option<FanStatus>, pub button: Option<&'static str>, pub lights: Vec<Light>, pub looked_for_lights: bool, pub light_problem: String, pub playing: Option<String>,
    pub pc: Option<Pc>, pub offers: Vec<Offer>, pub scanning: bool, pub scan_note: String, pub startup: Vec<Startup>, pub startup_note: String, pub busy: Vec<Busy>, pub on_nvidia: Vec<OnNvidia>, pub running: Vec<String>, pub report: Vec<history::Row>, pub drives: Vec<Drive>, pub switch: Switch,
    pub warnings: Vec<String>, pub backup_note: String, pub notice: bool, pub agent_log: Vec<String>, pub autostart: bool, pub refresh: Option<i32>, pub brightness: Option<i32>, pub updates: Updates,
}
/// Mode has no natural default, so the view starts at Balanced.
#[derive(Clone, Copy, Debug, PartialEq, Eq)] pub struct Mode0(pub Mode);
impl Default for Mode0 { fn default() -> Self { Mode0(Mode::Balanced) } }

type Change = Box<dyn FnOnce(&mut Settings) + Send>;
/// What you asked for in the window.
pub enum Do { Choose(Mode), Change(Change), Light(String, LightChoice), AllLights(LightChoice), Profile(String), Fans(bool, Curve, Curve), Care(i32), FullOnce, Scan(bool), Startup(Startup, bool), Backup, Restore(String), Dismiss(usize), Autostart(bool), Accept, Control(bool), Agent(bool), Optimise(Goal), Undo, Keep, Update(Ask), Page(Page), Focus(bool), Quit }
/// What the runner should do next.
#[derive(Clone, Debug, PartialEq)]
pub enum Job { Ask(FanRequest), Paint { id: String, colour: Rgb, percent: i32, keep: bool }, Tell(String), Log(String), Scan(bool), Startup(Startup, bool), Autostart(bool), SaveBackup(String), Update(updates::Work) }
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
            Do::Control(on) => { let s = &mut self.engine.settings; s.asked_control = true; s.full_control = on; s.agent &= on; self.engine.save(); }
            Do::Agent(on) => { let s = &mut self.engine.settings; s.agent = on && s.full_control; self.engine.save(); }
            Do::Optimise(g) => { _ = self.optimise(g); }
            Do::Undo => { _ = self.undo(); }
            Do::Keep => { self.engine.settings.before = None; self.engine.save(); }
            Do::Update(a) => self.update(a),
            Do::Page(p) => self.page = p,
            Do::Focus(f) => { if f && !self.focused { let shared: Vec<_> = self.view.lights.iter().filter(|l| l.needs_focus).map(|l| l.id.clone()).collect(); for id in shared { self.painted.remove(&id); } } self.focused = f; }
            Do::Quit => self.quit(),
        }
        self.paint(); self.sync(); self.show();
    }

    // ---- the optimiser and your AI agent ----
    /// Saves the way back first. Nothing is changed if that can't be saved.
    fn remember(&mut self) -> Result<(), String> {
        if !self.s().full_control { return Err("The person hasn't agreed to full control. They can do that on GreenAnt's Optimise page.".into()); } if self.s().before.is_some() { return Ok(()); }
        let f = self.view.fans.as_ref().filter(|f| f.supported); let b = Before { settings: Box::new(Settings { before: None, ..self.s().clone() }), mode: self.s().selected, care: f.map_or(-1, |f| f.charge_care), fans_on: f.map(|f| f.enabled), cpu: f.and_then(|f| f.cpu.clone()), gpu: f.and_then(|f| f.gpu.clone()) };
        self.engine.settings.before = Some(b); if self.engine.save() { Ok(()) } else { self.engine.settings.before = None; Err("The way back couldn't be saved, so nothing was changed.".into()) }
    }
    fn optimise(&mut self, g: Goal) -> Result<Vec<Step>, String> {
        let steps = optimise::plan(g, &self.view); if steps.is_empty() { self.engine.last_action = "Already set up for that.".into(); return Ok(steps); } self.remember()?;
        for s in &steps { s.apply(&mut self.engine.settings); } self.settled(); if steps.contains(&Step::Care) { self.care(1); }
        self.engine.last_action = format!("Set up for {}: {} change{}", g.name().to_lowercase(), steps.len(), if steps.len() == 1 { "" } else { "s" }); Ok(steps)
    }
    /// Uses the settings as they now are.
    fn settled(&mut self) { self.engine.settings.clean(); self.engine.apply_options(); let ac = self.ac(); self.engine.update(ac); }
    fn undo(&mut self) -> bool {
        let Some(b) = self.engine.settings.before.take() else { return false }; let ac = self.ac(); let last = b.settings.care_after_full_charge; self.engine.use_backup(*b.settings, ac);
        self.engine.settings.care_after_full_charge = last; self.painted.clear(); if (0..=2).contains(&b.care) && self.view.fans.as_ref().is_some_and(|f| f.charge_care != b.care) { self.care(b.care); }
        if let Some(on) = b.fans_on && self.view.fans.as_ref().is_some_and(|f| f.enabled != on || on && (f.cpu != b.cpu || f.gpu != b.gpu)) { self.jobs.push(Job::Ask(FanRequest::set(on, &make_safe(b.cpu.as_deref(), &CPU_FLOOR), &make_safe(b.gpu.as_deref(), &GPU_FLOOR)))); }
        self.engine.save(); self.engine.last_action = "Everything is back as it was.".into(); true
    }
    /// What an AI agent asked for. It can only do what's listed here, and only once the person has allowed it.
    pub fn agent(&mut self, r: Request) -> Answer {
        if !self.s().agent || !self.s().full_control { return Err("The person hasn't allowed an AI agent. They can turn it on in GreenAnt, on the Optimise page.".into()); }
        let a = agent::fits(&r).and_then(|()| self.agent_does(&r)); let said = match (&a, r.tool.as_str()) { (Ok(_), "greenant_status") => "Read this computer's status".into(), (Ok(v), _) => v.as_str().unwrap_or("Made a change").to_string(), (Err(e), _) => format!("Refused: {e}") };
        if a.is_ok() && r.tool != "greenant_status" { self.engine.last_action = format!("AI agent: {said}"); } self.view.agent_log.insert(0, said); self.view.agent_log.truncate(20); self.paint(); self.sync(); self.show(); a
    }
    fn agent_does(&mut self, r: &Request) -> Answer {
        let a = &r.args; let text = |k: &str| a[k].as_str().unwrap_or("").to_string(); let mode = |s: &str| match s { "saver" => Ok(Mode::Saver), "quiet" => Ok(Mode::Quiet), "balanced" => Ok(Mode::Balanced), "performance" => Ok(Mode::Performance), _ => Err("mode must be saver, quiet, balanced or performance".to_string()) };
        let tested = self.view.fans.as_ref().is_some_and(|f| f.supported); let need = |ok: bool, what: &str| if ok { Ok(()) } else { Err(format!("GreenAnt can't change {what} on this computer.")) }; let ac = self.ac();
        match r.tool.as_str() {
            "greenant_status" => Ok(self.status()),
            "greenant_optimise" => { let g = Goal::parse(&text("goal")).ok_or("goal must be battery, everyday or speed")?; let s = self.optimise(g)?; Ok(if s.is_empty() { "Already set up for that.".into() } else { s.iter().map(|s| s.text()).collect::<Vec<_>>().join("; ").into() }) }
            "greenant_undo" => Ok(if self.undo() { "Everything is back as it was." } else { "There was nothing to undo." }.into()),
            "greenant_set_mode" => { let m = mode(&text("mode"))?; need(self.view.can.modes, "modes")?; self.remember()?; self.engine.choose(m, ac); Ok(format!("Changed to {}", m.name()).into()) }
            "greenant_set_watts" => { let m = mode(&text("mode"))?; let w = a["watts"].as_i64().filter(|w| (0..=160).contains(w)).ok_or("watts must be a whole number from 0 to 160")? as i32; need(tested, "watt limits")?; self.remember()?; self.engine.settings.watt_limits[m as usize] = w; self.settled(); let real = effective_watts(m.laptop(), w); Ok(if w == 0 { format!("{} now uses the laptop's own limit", m.name()) } else { format!("{} is now limited to {} W", m.name(), if real == 0 { MAX_WATTS[m.laptop()] } else { real }) }.into()) }
            "greenant_battery" => {
                need(self.view.battery.percent.is_some(), "battery options")?; let care = match a.get("charge_limit") { None => None, Some(v) => Some(match v.as_str() { Some("full") => 0, Some("balanced") => 1, Some("longest_life") => 2, _ => return Err("charge_limit must be full, balanced or longest_life".into()) }) };
                let light = match a.get("brightness") { None => None, Some(v) => Some(v.as_i64().filter(|b| (10..=100).contains(b)).ok_or("brightness must be a whole number from 10 to 100")? as i32) }; let mut on = [None; 3];
                for (o, k) in on.iter_mut().zip(["saver_when_unplugged", "lower_refresh", "slow_background_apps"]) { if let Some(v) = a.get(k) { *o = Some(v.as_bool().ok_or(format!("{k} must be true or false"))?); } }
                if care.is_none() && light.is_none() && on == [None; 3] { return Err("Say which battery option to change.".into()); } if care.is_some() { need(tested, "the charge limit")?; } self.remember()?;
                let s = &mut self.engine.settings; if let Some(v) = on[0] { s.auto_saver = v; } if let Some(v) = on[1] { s.lower_refresh = v; } if let Some(v) = on[2] { s.calm_background_apps = v; } if let Some(b) = light { s.battery_brightness = b; } self.settled(); if let Some(c) = care { self.engine.settings.care_after_full_charge = -1; self.engine.save(); self.care(c); } Ok("Changed the battery options".into())
            }
            "greenant_fans" => { let c = match text("curve").as_str() { "quiet" => Some(QUIET), "balanced" => Some(DEFAULT), "cool" => Some(COOL), "laptop" => None, _ => return Err("curve must be quiet, balanced, cool or laptop".into()) }; need(tested, "fans")?; self.remember()?; let w = c.unwrap_or(DEFAULT); self.jobs.push(Job::Ask(FanRequest::set(c.is_some(), &make_safe(Some(&w), &CPU_FLOOR), &make_safe(Some(&w), &GPU_FLOOR)))); Ok(if c.is_some() { format!("Asked for the {} fan curve", text("curve")) } else { "Gave the fans back to the laptop".into() }.into()) }
            "greenant_lights" => { let c = text("colour"); if Rgb::parse(&c).is_none() || !c.starts_with('#') { return Err("colour must look like #33D17A".into()); } let b = a["brightness"].as_i64().filter(|b| (0..=100).contains(b)).ok_or("brightness must be a whole number from 0 to 100")? as i32; need(!self.view.lights.is_empty(), "lights")?; self.remember()?; for l in self.view.lights.clone() { self.light(l.id, LightChoice::new(&c, b)); } self.engine.settings.follow = Follow::Off; self.engine.save(); Ok(format!("Set the lights to {c} at {b}%").into()) }
            _ => Err("GreenAnt has no tool with that name.".into()),
        }
    }
    fn status(&self) -> Value {
        let v = &self.view; let s = self.s(); let (x, b) = (&v.sample, &v.battery);
        json!({ "computer": v.pc.as_ref().map(|p| json!({ "model": p.title(), "system": p.system, "processor": p.processor, "memory_gb": p.memory_gb, "main_devices": p.main_devices().iter().map(|d| json!({ "name": d.name, "driver": d.driver })).collect::<Vec<_>>() })),
            "mode": self.engine.current().name(), "game_running": v.playing.is_some(), "battery": b.percent.map(|p| json!({ "percent": p, "plugged_in": b.on_ac, "watts_being_used": b.watts })),
            "now": { "processor_percent": x.cpu, "processor_c": x.cpu_temp, "processor_watts": x.cpu_watts, "graphics_percent": x.gpu, "graphics_c": x.gpu_temp, "graphics_watts": x.gpu_watts, "memory_used_gb": x.ram_used_gb, "memory_gb": x.ram_total_gb, "drive_free_gb": x.drive_free_gb },
            "fans": v.fans.as_ref().filter(|f| f.supported).map(|f| json!({ "processor_rpm": f.fan1_rpm, "graphics_rpm": f.fan2_rpm, "custom_curve": f.enabled, "charge_limit": (["full", "balanced", "longest_life"].get(f.charge_care.max(0) as usize)) })),
            "can_control": optimise::abilities(v).into_iter().map(|(n, r)| json!({ "what": n, "here": match r { Reach::Yes => "yes".to_string(), Reach::Needs(w) => format!("needs {w}"), Reach::No(w) => format!("no: {w}") } })).collect::<Vec<_>>(),
            "settings": { "saver_when_unplugged": s.auto_saver, "lower_refresh": s.lower_refresh, "slow_background_apps": s.calm_background_apps, "brightness": s.battery_brightness, "watt_limits": { "saver": s.watt_limits[0], "quiet": s.watt_limits[1], "balanced": s.watt_limits[2], "performance": s.watt_limits[3] } },
            "graphics": { "nvidia": v.graphics.nvidia, "nvidia_asleep": v.graphics.nvidia_asleep, "low_power_chip": v.graphics.low }, "busy_programs": v.busy.iter().map(|b| json!({ "name": b.name, "percent": b.percent })).collect::<Vec<_>>(), "starts_at_sign_in": v.startup.iter().filter(|a| a.on).map(|a| &a.label).collect::<Vec<_>>(),
            "suggestions": { "battery": words(Goal::Battery, v), "everyday": words(Goal::Everyday, v), "speed": words(Goal::Speed, v) }, "can_undo": s.before.is_some() })
    }
    fn light(&mut self, id: String, mut c: LightChoice) { if Rgb::parse(&c.colour).is_none() { return; } c.brightness = c.brightness.clamp(0, 100); self.engine.settings.lights.insert(id, c); self.dirty = true; }

    pub fn tick(&mut self, now: Duration, r: Reading) {
        self.now = now; let ac = r.battery.on_ac; let v = &mut self.view; v.battery = r.battery; v.graphics = r.graphics; v.sample = r.sample.clone(); v.past.push_back(r.sample); while v.past.len() > KEPT { v.past.pop_front(); }
        if let Some(m) = r.pressed && self.s().follow_button { self.engine.choose(m, ac); }
        if let Some(run) = r.running { self.game(&run, ac); } else { self.engine.update(ac); }
        self.battery_care(ac); self.watch_heat(); self.log(r.unix_seconds); self.watch_updates(r.unix_seconds); self.paint(); self.sync(); self.poll();
        if self.dirty { self.dirty = !self.engine.save(); } self.on_ac = Some(ac); self.show();
    }
    // ---- updates. Nothing here runs until the person has chosen to check, or asks ----
    fn update(&mut self, a: Ask) { let w = self.view.updates.ask(a, &mut self.engine.settings); self.engine.save(); self.jobs.extend(w.map(Job::Update)); }
    fn watch_updates(&mut self, unix: u64) { let (w, tell, save) = self.view.updates.tick(unix, &mut self.engine.settings); self.dirty |= save; self.jobs.extend(w.map(Job::Update)); self.jobs.extend(tell.map(Job::Tell)); }
    pub fn update_news(&mut self, n: updates::News) { let w = self.view.updates.hear(n, &mut self.engine.settings); self.engine.save(); self.jobs.extend(w.map(Job::Update)); self.show(); }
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
fn words(g: Goal, v: &View) -> Vec<String> { optimise::plan(g, v).iter().map(|s| s.text()).collect() }
/// Ready-made curves. The safety minimums still apply on top.
pub const QUIET: Curve = [0, 0, 0, 25, 30, 40, 50, 60, 70, 85, 100];
pub const COOL: Curve = [30, 40, 45, 50, 60, 70, 80, 90, 100, 100, 100];
