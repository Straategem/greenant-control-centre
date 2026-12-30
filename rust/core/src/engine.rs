//! Decides which mode applies, applies it once per change, and restores exactly what was there.
use crate::{games::GameRule, mode::{Mode, decide}, settings::Settings};
use std::path::PathBuf;

/// What the engine needs from a computer. Each system does what it can, and says so by returning None or false for the rest.
pub trait Machine {
    fn current_mode(&self) -> Mode;
    fn set_mode(&self, m: Mode) -> bool;
    /// The power plan in use, by the system's own name for it.
    fn plan(&self) -> Option<String>;
    fn set_plan(&self, plan: &str) -> bool;
    /// Switches to the power plan for battery. None where the system has no plans GreenAnt may change.
    fn battery_plan(&self) -> Option<bool>;
    fn is_battery_plan(&self, plan: &str) -> bool;
    /// The built-in screen's refresh rate now.
    fn refresh(&self) -> Option<i32>;
    /// The lowest rate of at least 60 Hz, and the highest, at the present resolution.
    fn refresh_range(&self) -> Option<(i32, i32)>;
    fn set_refresh(&self, hz: i32) -> bool;
    fn brightness(&self) -> Option<i32>;
    fn set_brightness(&self, percent: i32) -> bool;
    /// Asks these programs to use less power, or stops asking. Returns how many were changed.
    fn calm(&self, apps: &[String], on: bool) -> usize;
}

pub struct Engine<M: Machine> {
    pub machine: M, pub settings: Settings, pub last_action: String,
    file: PathBuf, on_ac: Option<bool>, saver_off: bool, game_off: bool, fast: bool, applied: Option<Mode>, game: Option<GameRule>,
}
impl<M: Machine> Engine<M> {
    pub fn new(machine: M, mut settings: Settings, file: PathBuf) -> Self {
        if settings.selected.is_none() { settings.selected = Some(machine.current_mode()); } // first start keeps what's already in use
        Self { machine, settings, last_action: String::new(), file, on_ac: None, saver_off: false, game_off: false, fast: false, applied: None, game: None }
    }
    pub fn current(&self) -> Mode { self.applied.or(self.settings.selected).unwrap_or(Mode::Balanced) }
    pub fn playing(&self) -> Option<&GameRule> { self.game.as_ref() }
    /// False if the settings couldn't be written.
    pub fn save(&mut self) -> bool { match self.settings.save(&self.file) { Ok(()) => true, Err(e) => { self.last_action = format!("Your settings couldn't be saved: {e}"); false } } }

    pub fn choose(&mut self, m: Mode, on_ac: bool) {
        if on_ac && self.game.is_some() { self.game_off = true; } // your own choice wins until the game closes
        if !on_ac && self.settings.auto_saver { self.saver_off = m != Mode::Saver; } // lasts until the charger is next plugged in or out
        if on_ac || !self.settings.auto_saver || m != Mode::Saver { self.settings.selected = Some(m); }
        // The charger may have moved since the last look. Settle that first, or it would undo the choice just made.
        if self.on_ac != Some(on_ac) { if self.on_ac.is_some() { self.applied = None; } self.on_ac = Some(on_ac); }
        self.save(); self.update(on_ac);
    }
    pub fn set_game(&mut self, g: Option<GameRule>, on_ac: bool) {
        if self.game.as_ref().map(|x| &x.exe) != g.as_ref().map(|x| &x.exe) { self.game_off = false; }
        self.game = g; self.update(on_ac);
    }
    pub fn update(&mut self, on_ac: bool) {
        let fast = on_ac && self.game.as_ref().is_some_and(|g| g.fast_screen); if !fast { self.slow_screen(); }
        self.apply(on_ac); if fast && !self.settings.saver_active { self.fast_screen(); }
    }
    fn apply(&mut self, on_ac: bool) {
        if self.on_ac != Some(on_ac) { self.saver_off = false; if self.on_ac.is_some() { self.applied = None; } self.on_ac = Some(on_ac); }
        let game = self.game.as_ref().filter(|_| !self.game_off).map(|g| g.mode);
        let want = decide(on_ac, self.settings.auto_saver, self.saver_off, game, self.settings.selected.unwrap_or(Mode::Balanced));
        if self.applied == Some(want) && self.settings.saver_active == (want == Mode::Saver) { return; }
        if want == Mode::Saver { if !self.settings.saver_active && !self.enter() { return; } }
        else {
            if self.settings.saver_active { self.leave(); }
            if !self.machine.set_mode(want) { self.last_action = format!("{}: the system refused the change", want.name()); } else if self.applied.is_some() { self.last_action = format!("{} mode on", want.name()); }
        }
        self.applied = Some(want);
    }
    /// Records the way back before changing anything. If that can't be saved, nothing is changed.
    fn enter(&mut self) -> bool {
        let plan = self.machine.plan(); let (rate, bright) = (self.machine.refresh(), self.machine.brightness()); let s = &mut self.settings;
        if let Some(p) = plan.filter(|p| !self.machine.is_battery_plan(p)) { s.saved_plan = p; }
        s.saved_refresh = rate.unwrap_or(0); s.saved_brightness = bright.unwrap_or(-1); s.saver_active = true;
        if !self.save() { self.settings.saver_active = false; return false; }
        let mut did: Vec<String> = self.machine.battery_plan().map(|ok| if ok { "battery plan on".into() } else { "battery plan failed".into() }).into_iter().collect(); let s = &self.settings;
        if s.lower_refresh && let Some((low, _)) = self.machine.refresh_range() && low > 0 && low < s.saved_refresh { did.push(if self.machine.set_refresh(low) { format!("screen {low} Hz") } else { "screen rate failed".into() }); }
        if s.saved_brightness > s.battery_brightness { did.push(if self.machine.set_brightness(s.battery_brightness) { format!("brightness {}%", s.battery_brightness) } else { "brightness failed".into() }); }
        if s.calm_background_apps { let n = self.machine.calm(&s.background_apps, true); if n > 0 { did.push(format!("{n} background processes slowed")); } }
        self.last_action = if did.is_empty() { "Battery Saver on".into() } else { format!("Battery Saver on: {}", did.join(", ")) }; true
    }
    fn leave(&mut self) {
        let s = &self.settings; let mut did: Vec<String> = vec![]; if self.machine.plan().is_some() { did.push(if self.machine.set_plan(&s.saved_plan) { "your power plan is back".into() } else { "power plan failed".into() }); }
        if s.saved_refresh > 0 && self.machine.refresh().is_some() { did.push(if self.machine.set_refresh(s.saved_refresh) { format!("screen {} Hz", s.saved_refresh) } else { "screen rate failed".into() }); }
        if s.saved_brightness >= 0 { did.push(if self.machine.set_brightness(s.saved_brightness) { format!("brightness {}%", s.saved_brightness) } else { "brightness failed".into() }); }
        self.machine.calm(&s.background_apps, false); self.settings.saver_active = false; self.save();
        self.last_action = if did.is_empty() { "Battery Saver off".into() } else { format!("Battery Saver off: {}", did.join(", ")) };
    }
    fn fast_screen(&mut self) {
        if self.fast { return; } self.fast = true;
        let (Some(now), Some((_, top))) = (self.machine.refresh(), self.machine.refresh_range()) else { return }; if now <= 0 || top <= now { return; }
        if self.settings.game_refresh == 0 { self.settings.game_refresh = now; } if !self.save() { return; }
        if self.machine.set_refresh(top) { self.last_action = format!("Screen at {top} Hz for {}", self.game.as_ref().map_or("your game", |g| &g.name)); }
    }
    fn slow_screen(&mut self) {
        self.fast = false; if self.settings.game_refresh <= 0 { return; }
        self.machine.set_refresh(self.settings.game_refresh); self.settings.game_refresh = 0; self.save();
    }
    /// Call after changing Battery Saver's options, so they take effect straight away.
    pub fn apply_options(&mut self) {
        self.save(); let s = &self.settings; if !s.saver_active { return; }
        self.machine.calm(&s.background_apps, s.calm_background_apps); self.machine.set_brightness(s.battery_brightness.min(if s.saved_brightness < 0 { 100 } else { s.saved_brightness }));
        if s.saved_refresh > 0 && let Some((low, _)) = self.machine.refresh_range() { self.machine.set_refresh(if s.lower_refresh && low > 0 { low.min(s.saved_refresh) } else { s.saved_refresh }); }
    }
    /// Takes on the choices in a backup. What's needed to undo changes already made here stays as it is.
    pub fn use_backup(&mut self, backup: Settings, on_ac: bool) {
        let (mode, slowed) = (self.settings.selected, self.settings.background_apps.clone()); self.settings.restore(backup); self.settings.selected = self.settings.selected.or(mode);
        if self.settings.saver_active { let gone: Vec<_> = slowed.into_iter().filter(|a| !self.settings.background_apps.iter().any(|b| b.eq_ignore_ascii_case(a))).collect(); self.machine.calm(&gone, false); }
        self.game_off = false; self.saver_off = false; self.apply_options(); self.update(on_ac);
    }
    /// Puts everything back, for when GreenAnt exits.
    pub fn give_back(&mut self) { self.slow_screen(); if self.settings.saver_active { self.leave(); self.applied = None; } }
}
