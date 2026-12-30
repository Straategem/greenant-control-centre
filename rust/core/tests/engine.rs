//! Runs the engine on a pretend laptop, including crashes and charger changes at awkward moments.
use greenant_core::{engine::{Engine, Machine}, games::GameRule, mode::Mode, settings::{self, Loaded, Settings}};
use std::{cell::RefCell, path::PathBuf, rc::Rc};

#[derive(Clone, Debug, PartialEq)]
struct State { mode: Mode, plan: String, hz: i32, bright: i32, calm: Vec<String> }
#[derive(Clone)] struct Fake { s: Rc<RefCell<State>>, screen: bool }
impl Fake { fn new() -> Self { Self { s: Rc::new(RefCell::new(State { mode: Mode::Performance, plan: "mine".into(), hz: 240, bright: 70, calm: vec![] })), screen: true } } fn now(&self) -> State { self.s.borrow().clone() } }
impl Machine for Fake {
    fn current_mode(&self) -> Mode { self.now().mode } fn set_mode(&self, m: Mode) -> bool { self.s.borrow_mut().mode = m; true }
    fn plan(&self) -> Option<String> { Some(self.now().plan) } fn set_plan(&self, p: &str) -> bool { self.s.borrow_mut().plan = p.into(); true }
    fn battery_plan(&self) -> Option<bool> { Some(self.set_plan("green")) } fn is_battery_plan(&self, p: &str) -> bool { p == "green" }
    fn refresh(&self) -> Option<i32> { self.screen.then(|| self.now().hz) } fn refresh_range(&self) -> Option<(i32, i32)> { self.screen.then_some((60, 240)) }
    fn set_refresh(&self, hz: i32) -> bool { if self.screen { self.s.borrow_mut().hz = hz; } self.screen }
    fn brightness(&self) -> Option<i32> { self.screen.then(|| self.now().bright) } fn set_brightness(&self, p: i32) -> bool { if self.screen { self.s.borrow_mut().bright = p; } self.screen }
    fn calm(&self, a: &[String], on: bool) -> usize { let mut s = self.s.borrow_mut(); if on { s.calm = a.to_vec(); } else { s.calm.retain(|x| !a.contains(x)); } a.len() }
}
struct T { dir: PathBuf, file: PathBuf }
impl T {
    fn new(n: &str) -> T { let dir = std::env::temp_dir().join(format!("greenant-engine-{n}-{}", std::process::id())); std::fs::create_dir_all(&dir).unwrap(); T { file: dir.join("settings.json"), dir } }
    fn engine(&self, f: &Fake) -> Engine<Fake> { let s = match settings::load(&self.file) { Loaded::Fine(s) | Loaded::New(s) => *s, _ => panic!() }; Engine::new(f.clone(), s, self.file.clone()) }
}
impl Drop for T { fn drop(&mut self) { _ = std::fs::remove_dir_all(&self.dir); } } // made by this test

#[test] fn unplugging_saves_and_plugging_in_restores() {
    let (t, f) = (T::new("plug"), Fake::new()); let mut e = t.engine(&f); let before = f.now(); assert_eq!(e.settings.selected, Some(Mode::Performance), "first start keeps what's in use");
    e.update(true); assert_eq!(f.now(), before); e.update(false); let s = f.now(); assert_eq!((s.plan.as_str(), s.hz, s.bright, e.current()), ("green", 60, 40, Mode::Saver)); assert!(!s.calm.is_empty());
    e.update(false); e.update(true); assert_eq!(f.now(), before); assert!(!e.settings.saver_active);
}
#[test] fn a_crash_on_battery_loses_nothing() {
    let (t, f) = (T::new("crash"), Fake::new()); let before = f.now(); let mut e = t.engine(&f); e.update(true); e.update(false); drop(e);
    let mut e = t.engine(&f); assert!(e.settings.saver_active); e.update(false); assert_eq!((e.settings.saved_plan.as_str(), e.settings.saved_refresh, e.settings.saved_brightness), ("mine", 240, 70), "the way back isn't overwritten");
    drop(e); let mut e = t.engine(&f); e.update(true); assert_eq!(f.now(), before);
}
#[test] fn nothing_changes_if_the_way_back_cannot_be_saved() {
    let (t, f) = (T::new("disk"), Fake::new()); let before = f.now(); let mut e = Engine::new(f.clone(), Settings::default(), t.dir.join("missing").join("settings.json")); e.update(true); let before2 = f.now(); assert_eq!(before.hz, before2.hz); e.update(false); assert_eq!(f.now(), before2); assert!(e.last_action.contains("couldn't be saved"));
}
#[test] fn your_choice_on_battery_lasts_until_the_charger_moves() {
    let (t, f) = (T::new("choice"), Fake::new()); let mut e = t.engine(&f); e.update(true); e.update(false); e.choose(Mode::Quiet, false); assert_eq!((e.current(), f.now().plan.as_str(), f.now().hz), (Mode::Quiet, "mine", 240)); e.update(false); assert_eq!(e.current(), Mode::Quiet);
    e.update(true); e.update(false); assert_eq!(e.current(), Mode::Saver); e.choose(Mode::Saver, false); e.update(true); assert_eq!(e.current(), Mode::Quiet, "Battery Saver doesn't replace your plugged-in mode");
}
#[test] fn choosing_just_as_the_charger_moves() {
    let (t, f) = (T::new("race"), Fake::new()); let mut e = t.engine(&f); e.update(true); e.choose(Mode::Balanced, false); assert_eq!(e.current(), Mode::Balanced); e.update(false); assert_eq!(e.current(), Mode::Balanced);
}
#[test] fn games_take_over_and_hand_back() {
    let (t, f) = (T::new("game"), Fake::new()); f.s.borrow_mut().hz = 120; let mut e = t.engine(&f); e.choose(Mode::Quiet, true); let mut g = GameRule::new("G", "g"); g.fast_screen = true;
    e.set_game(Some(g.clone()), true); assert_eq!((e.current(), f.now().hz), (Mode::Performance, 240)); e.choose(Mode::Balanced, true); e.set_game(Some(g.clone()), true); assert_eq!(e.current(), Mode::Balanced, "your choice wins while it runs");
    e.set_game(None, true); assert_eq!((e.current(), f.now().hz), (Mode::Balanced, 120)); e.set_game(Some(g), true); e.update(false); assert_eq!((e.current(), f.now().hz, e.settings.saved_refresh), (Mode::Saver, 60, 120), "unplugged mid-game"); e.set_game(None, false); e.update(true); assert_eq!(f.now().hz, 120);
}
#[test] fn exit_gives_everything_back() { let (t, f) = (T::new("exit"), Fake::new()); let before = f.now(); let mut e = t.engine(&f); e.update(true); e.update(false); e.give_back(); assert_eq!(f.now(), before); assert!(!t.engine(&f).settings.saver_active); }
#[test] fn a_computer_without_a_screen_or_plans() { let (t, mut f) = (T::new("bare"), Fake::new()); f.screen = false; let mut e = t.engine(&f); e.update(true); e.update(false); assert_eq!(e.settings.saved_brightness, -1); e.update(true); assert_eq!(f.now().bright, 70); }
#[test] fn options_and_backups_apply_while_saving() {
    let (t, f) = (T::new("options"), Fake::new()); let mut e = t.engine(&f); e.update(true); e.update(false); e.settings.battery_brightness = 90; e.apply_options(); assert_eq!(f.now().bright, 70, "never brighter than it was"); e.settings.lower_refresh = false; e.apply_options(); assert_eq!(f.now().hz, 240);
    let b = Settings { selected: Some(Mode::Quiet), background_apps: vec!["one".into()], ..Settings::default() }; e.use_backup(b, false); assert_eq!((f.now().calm, f.now().hz), (vec!["one".to_string()], 60)); e.update(true); assert_eq!((e.current(), f.now().hz, f.now().bright, f.now().calm.len()), (Mode::Quiet, 240, 70, 0));
}
