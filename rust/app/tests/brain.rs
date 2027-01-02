use greenant::brain::*; use greenant_core::{battery::Health, engine::{Engine, Machine}, fans::{DEFAULT, FanRequest, FanStatus}, follow::{Follow, Rgb}, games::GameRule, mode::Mode, settings::{LightChoice, Settings}};
use greenant_hw::{Battery, lights::{Kind, Light}, sensors::Sample}; use std::{cell::Cell, time::Duration};
#[derive(Default)] struct Fake { mode: Cell<Option<Mode>>, saver: Cell<bool> }
impl Machine for Fake {
    fn current_mode(&self) -> Mode { Mode::Balanced } fn set_mode(&self, m: Mode) -> bool { self.mode.set(Some(m)); true } fn plan(&self) -> Option<String> { Some("mine".into()) } fn set_plan(&self, _: &str) -> bool { self.saver.set(false); true } fn battery_plan(&self) -> Option<bool> { self.saver.set(true); Some(true) }
    fn is_battery_plan(&self, p: &str) -> bool { p == "saver" } fn refresh(&self) -> Option<i32> { None } fn refresh_range(&self) -> Option<(i32, i32)> { None } fn set_refresh(&self, _: i32) -> bool { false } fn brightness(&self) -> Option<i32> { None } fn set_brightness(&self, _: i32) -> bool { false } fn calm(&self, _: &[String], _: bool) -> usize { 0 }
}
struct Rig { b: Brain<Fake>, t: u64, dir: std::path::PathBuf }
impl Drop for Rig { fn drop(&mut self) { _ = std::fs::remove_dir_all(&self.dir); } }
fn rig(name: &str, s: Settings) -> Rig { let dir = std::env::temp_dir().join(format!("greenant-brain-{name}-{}", std::process::id())); std::fs::create_dir_all(&dir).unwrap(); Rig { b: Brain::new(Engine::new(Fake::default(), s, dir.join("settings.json"))), t: 0, dir } }
fn at(ac: bool, percent: i32) -> Reading { Reading { battery: Battery { on_ac: ac, percent: Some(percent), watts: 30.0, remaining_wh: 40.0, full_wh: 70.0 }, unix_seconds: 1_798_675_200, ..Default::default() } }
impl Rig {
    fn tick(&mut self, secs: u64, r: Reading) -> Vec<Job> { self.t += secs; self.b.tick(Duration::from_secs(self.t), r); self.b.jobs() }
    fn act(&mut self, d: Do) -> Vec<Job> { self.b.act(d); self.b.jobs() }
    fn reply(&mut self, mode: i32, watts: i32, care: i32) -> Vec<Job> { self.b.answered(Some(FanStatus { supported: true, laptop_mode: mode, watts, charge_care: care, ..Default::default() })); self.b.jobs() }
}
fn modes(j: &[Job]) -> Vec<(i32, i32)> { j.iter().filter_map(|j| match j { Job::Ask(r) if r.cmd == "mode" => Some((r.mode, r.watts)), _ => None }).collect() }
fn paints(j: &[Job]) -> Vec<(&str, Rgb, i32, bool)> { j.iter().filter_map(|j| match j { Job::Paint { id, colour, percent, keep } => Some((id.as_str(), *colour, *percent, *keep)), _ => None }).collect() }
fn tells(j: &[Job]) -> usize { j.iter().filter(|j| matches!(j, Job::Tell(_))).count() }
fn light(id: &str, focus: bool) -> Light { Light { id: id.into(), name: id.into(), kind: Kind::Keyboard, needs_focus: focus } }
fn c(s: &str) -> LightChoice { LightChoice::new(s, 50) }

#[test] fn unplugging_saves_battery_and_tells_the_laptop() {
    let mut r = rig("unplug", Settings::default()); r.b.view.service = true; let j = r.tick(1, at(true, 90)); assert_eq!(modes(&j), [(1, 0)]); r.reply(1, 0, 0);
    let j = r.tick(1, at(false, 90)); assert_eq!((r.b.view.mode.0, r.b.engine.machine.saver.get()), (Mode::Saver, true)); assert_eq!(modes(&j), [(3, 25)]); r.reply(3, 25, 0);
    let j = r.tick(1, at(true, 90)); assert_eq!((r.b.view.mode.0, r.b.engine.machine.saver.get(), modes(&j)), (Mode::Balanced, false, vec![(1, 0)]));
}
#[test] fn the_laptop_is_corrected_once_not_forever() {
    let mut r = rig("once", Settings::default()); r.b.view.service = true; assert_eq!(modes(&r.tick(1, at(true, 90))), [(1, 0)]); assert_eq!(modes(&r.reply(1, 0, 0)), []);
    r.tick(10, at(true, 90)); assert_eq!(modes(&r.reply(2, 0, 0)), [(1, 0)]); r.reply(2, 0, 0); for _ in 0..5 { r.tick(10, at(true, 90)); assert_eq!(modes(&r.reply(2, 0, 0)), []); }
    assert_eq!(modes(&r.act(Do::Choose(Mode::Performance))), [(2, 0)]); // a new choice starts again
}
#[test] fn no_service_or_a_silent_one() {
    let mut r = rig("none", Settings::default()); assert!(r.tick(1, at(true, 90)).is_empty()); r.b.view.service = true; assert_eq!(modes(&r.tick(1, at(true, 90))).len(), 1); r.b.answered(None); r.b.jobs();
    assert_eq!(modes(&r.tick(4, at(true, 90))), []); r.b.answered(None); r.b.jobs(); assert_eq!(modes(&r.tick(31, at(true, 90))), [(1, 0)]); // it may just be starting
    let mut off = rig("unlinked", Settings { follow_button: false, ..Default::default() }); off.b.view.service = true; let j = off.tick(1, at(true, 90)); assert_eq!((modes(&j).len(), j.len()), (0, 1)); // only asks how it is
}
#[test] fn the_button_changes_mode() { let mut r = rig("button", Settings::default()); r.tick(1, at(true, 90)); r.tick(1, Reading { pressed: Some(Mode::Performance), ..at(true, 90) }); assert_eq!(r.b.view.mode.0, Mode::Performance); r.act(Do::Change(Box::new(|s| s.follow_button = false))); r.tick(1, Reading { pressed: Some(Mode::Quiet), ..at(true, 90) }); assert_eq!(r.b.view.mode.0, Mode::Performance); }
#[test] fn lights_are_painted_once_and_only_when_allowed() {
    let mut r = rig("lights", Settings::default()); r.b.lights(vec![light("a", false), light("B", true)]); assert!(r.b.jobs().is_empty()); let j = r.act(Do::AllLights(c("#010203"))); assert_eq!(paints(&j), [("a", Rgb(1, 2, 3), 50, true), ("B", Rgb(1, 2, 3), 50, true)]); assert!(paints(&r.tick(1, at(true, 90))).is_empty());
    r.act(Do::Focus(false)); let j = r.act(Do::AllLights(c("#040506"))); assert_eq!(paints(&j).len(), 1); assert_eq!(paints(&r.act(Do::Focus(true))), [("B", Rgb(4, 5, 6), 50, true)]);
    r.b.lights(vec![]); r.b.lights(vec![light("A", false)]); assert_eq!(paints(&r.b.jobs()).len(), 1); // plugged back in, and its path in another case
    assert!(paints(&r.act(Do::Light("a".into(), c("red")))).is_empty());
}
#[test] fn following_keeps_your_colours() {
    let mut r = rig("follow", Settings::default()); r.b.lights(vec![light("a", false)]); r.act(Do::Light("a".into(), c("#112233"))); let j = r.act(Do::Change(Box::new(|s| s.follow = Follow::Mode))); assert_eq!(paints(&j), [("a", Rgb(0, 255, 0x40), 50, false)]);
    assert_eq!(paints(&r.act(Do::Choose(Mode::Performance)))[0].1, Rgb(0xA0, 0, 255)); assert_eq!(paints(&r.act(Do::Change(Box::new(|s| s.follow = Follow::Off)))), [("a", Rgb(0x11, 0x22, 0x33), 50, true)]);
}
#[test] fn games() {
    let mut s = Settings::default(); s.games.push(GameRule { lights: "Red".into(), ..GameRule::new("Doom", "doom") }); s.light_profiles.insert("Red".into(), [("a".to_string(), c("#FF0000"))].into()); s.lights.insert("a".into(), c("#0000FF"));
    let mut r = rig("games", s); r.b.lights(vec![light("a", false)]); r.b.jobs(); let run = |x: &[&str]| Reading { running: Some(x.iter().map(|s| s.to_string()).collect()), ..at(true, 90) };
    let j = r.tick(1, run(&["doom"])); assert_eq!((r.b.view.mode.0, r.b.view.playing.as_deref(), paints(&j)[0].1), (Mode::Performance, Some("Doom"), Rgb(255, 0, 0))); assert!(paints(&r.tick(1, run(&["doom"]))).is_empty());
    let j = r.tick(1, run(&[])); assert_eq!((r.b.view.mode.0, paints(&j)[0].1, r.b.view.playing.clone()), (Mode::Balanced, Rgb(0, 0, 255), None));
}
#[test] fn battery_reminder_and_history() {
    let mut r = rig("remind", Settings { keep_battery_history: true, ..Default::default() }); assert_eq!(tells(&r.tick(1, at(false, 21))), 0); assert_eq!(tells(&r.tick(1, at(false, 20))), 1); assert_eq!(tells(&r.tick(1, at(false, 19))), 0); r.tick(1, at(true, 50)); assert_eq!(tells(&r.tick(1, at(false, 18))), 1);
    let j = r.tick(60, at(false, 18)); assert_eq!(j, [Job::Log("2026-12-31 00:00:00Z,18,30.0,40.0,Saver,False,False\n".into())]); assert!(r.tick(5, at(false, 18)).is_empty()); assert!(r.tick(60, at(true, 18)).is_empty());
}
#[test] fn full_charge_once_comes_back() {
    let mut r = rig("once-full", Settings::default()); r.b.view.service = true; r.tick(1, at(true, 90)); r.reply(1, 0, 2); let cares = |j: &[Job]| j.iter().filter_map(|j| match j { Job::Ask(q) if q.cmd == "care" => Some(q.mode), _ => None }).collect::<Vec<_>>();
    assert_eq!(cares(&r.act(Do::FullOnce)), [0]); assert_eq!(r.b.view.settings.care_after_full_charge, 2); r.reply(1, 0, 0); r.tick(1, at(true, 100)); assert_eq!(cares(&r.tick(1, at(false, 100))), [2]); assert_eq!(r.b.view.settings.care_after_full_charge, -1); assert!(cares(&r.act(Do::Care(7))).is_empty());
}
#[test] fn heat_and_health_warn_once() {
    let mut r = rig("heat", Settings::default()); let hot = || Reading { sample: Sample { cpu_temp: Some(99), ..Default::default() }, ..at(true, 90) }; let n: usize = (0..20).map(|_| tells(&r.tick(10, hot()))).sum(); assert_eq!(n, 1); assert_eq!(r.b.view.warnings.len(), 1); r.act(Do::Dismiss(0)); r.act(Do::Dismiss(9)); assert!(r.b.view.warnings.is_empty());
    let h = Some(Health { design_wh: 100.0, full_wh: 50.0, cycles: 0 }); r.b.health(h.clone()); assert_eq!(tells(&r.b.jobs()), 1); r.b.health(h); assert_eq!(tells(&r.b.jobs()), 0);
}
#[test] fn quitting_puts_everything_back() { let mut r = rig("quit", Settings::default()); r.b.view.service = true; r.tick(1, at(false, 90)); r.reply(3, 25, 0); assert_eq!(modes(&r.act(Do::Quit)), [(3, 0)]); assert!(!r.b.engine.machine.saver.get()); }
#[test] fn bad_backups_change_nothing() { let mut r = rig("backup", Settings::default()); let j = r.act(Do::Backup); let Job::SaveBackup(t) = &j[0] else { panic!() }; r.act(Do::Restore("junk".into())); assert!(r.b.view.backup_note.contains("isn't")); r.act(Do::Restore(t.clone())); assert!(r.b.view.backup_note.contains("back")); assert_eq!(r.act(Do::Fans(true, DEFAULT, DEFAULT)), [Job::Ask(FanRequest::set(true, &DEFAULT, &DEFAULT))]); }
#[test] fn accepting_the_risk_is_remembered_and_never_comes_from_a_backup() {
    let mut r = rig("risk", Settings::default()); assert!(!r.b.engine.settings.accepted_risk); r.act(Do::Accept); assert!(!r.b.view.notice); assert!(std::fs::read_to_string(r.dir.join("settings.json")).unwrap().contains("\"AcceptedRisk\": true"));
    let theirs = Settings { accepted_risk: true, ..Default::default() }.backup(); let mut n = rig("risk2", Settings::default()); n.act(Do::Restore(theirs)); assert!(!n.b.engine.settings.accepted_risk);
}
#[test] fn a_busy_service_is_asked_again_soon_but_a_dead_one_rarely() {
    let mut r = rig("busy", Settings::default()); r.b.view.service = true; let mut asked = vec![]; // it never answers in time
    for t in 0..200 { let j = r.tick(1, at(true, 90)); if !modes(&j).is_empty() { asked.push(t); } if j.iter().any(|j| matches!(j, Job::Ask(_))) { r.b.answered(None); assert!(modes(&r.b.jobs()).is_empty(), "never straight away"); } }
    assert!(asked[0] == 0 && asked[1] <= 12 && asked.len() < 10, "{asked:?}"); while !r.tick(1, at(true, 90)).iter().any(|j| matches!(j, Job::Ask(_))) {} assert_eq!(modes(&r.reply(2, 0, 0)), [(1, 0)], "asked as soon as it wakes");
}

// ---- the optimiser and AI agents ----
use greenant::{agent::Request, optimise::{Goal, Step, plan}}; use serde_json::{Value, json};
fn agreed() -> Settings { Settings { asked_control: true, full_control: true, agent: true, auto_saver: false, heat_alerts: false, selected: Some(Mode::Performance), watt_limits: vec![0, 30, 40, 90], ..Default::default() } }
fn ready(name: &str, s: Settings) -> Rig { let mut r = rig(name, s); r.b.view.service = true; r.b.view.can = greenant_hw::Can { modes: true, refresh: true, brightness: true, calm: true }; r.tick(1, at(true, 90)); let w = r.b.wanted(); r.reply(w.0 as i32, w.1, 0); r }
fn ask(r: &mut Rig, tool: &str, args: Value) -> Result<Value, String> { r.b.agent(Request { tool: tool.into(), args }) }
fn cares(j: &[Job]) -> Vec<i32> { j.iter().filter_map(|j| match j { Job::Ask(r) if r.cmd == "care" => Some(r.mode), _ => None }).collect() }

#[test] fn nothing_is_optimised_without_agreement() {
    let mut r = ready("noagree", Settings { full_control: false, agent: false, ..agreed() }); let was = r.b.engine.settings.clone(); assert!(r.act(Do::Optimise(Goal::Battery)).is_empty()); assert_eq!(r.b.engine.settings, was);
    r.act(Do::Agent(true)); assert!(!r.b.engine.settings.agent, "an agent needs full control first"); r.act(Do::Control(true)); r.act(Do::Agent(true)); assert!(r.b.engine.settings.agent); r.act(Do::Control(false)); assert!(!r.b.engine.settings.agent, "withdrawing also stops the agent");
}
#[test] fn optimising_can_be_put_back_even_after_a_restart() {
    let mut r = ready("undo", agreed()); let was = r.b.engine.settings.clone(); let j = r.act(Do::Optimise(Goal::Battery)); assert_eq!(cares(&j), [1]);
    let s = r.b.engine.settings.clone(); assert!(s.auto_saver && s.heat_alerts && s.watt_limits == [25, 30, 40, 90] && s.selected == Some(Mode::Quiet) && s.before.is_some()); assert_eq!(r.b.engine.machine.mode.get(), Some(Mode::Quiet)); r.reply(0, 30, 1); assert_eq!(plan(Goal::Battery, &r.b.view), []);
    r.act(Do::Optimise(Goal::Speed)); assert_eq!(r.b.engine.settings.watt_limits[3], 0); r.reply(2, 0, 1); // a second change keeps the first way back
    let greenant_core::settings::Loaded::Fine(disk) = greenant_core::settings::load(&r.dir.join("settings.json")) else { panic!("not saved") }; let mut again = ready("undo2", *disk); again.reply(2, 0, 1); let j = again.act(Do::Undo); assert_eq!(cares(&j), [0]); assert_eq!(again.b.engine.settings, was); assert_eq!(again.b.engine.machine.mode.get(), Some(Mode::Performance));
    assert!(again.act(Do::Undo).is_empty()); assert_eq!(again.b.engine.settings, was);
}
#[test] fn optimising_on_battery_stays_in_battery_saver() {
    let mut r = ready("onbattery", Settings { auto_saver: true, ..agreed() }); r.tick(1, at(false, 80)); assert_eq!(r.b.view.mode.0, Mode::Saver); r.act(Do::Optimise(Goal::Battery)); assert_eq!(r.b.view.mode.0, Mode::Saver); r.act(Do::Undo); assert_eq!(r.b.view.mode.0, Mode::Saver); r.tick(1, at(true, 80)); assert_eq!(r.b.view.mode.0, Mode::Performance);
}
#[test] fn plans_only_promise_what_this_computer_can_do() {
    let v = View { settings: agreed(), ..Default::default() }; for g in Goal::ALL { assert_eq!(plan(g, &v), [Step::HeatAlerts]); }
}
#[test] fn an_agent_needs_permission_and_stays_inside_the_limits() {
    let mut r = ready("agentno", Settings { agent: false, ..agreed() }); for t in ["greenant_status", "greenant_undo", "greenant_set_mode"] { assert!(ask(&mut r, t, json!({ "mode": "quiet" })).is_err()); } assert!(r.b.engine.settings.before.is_none());
    let mut r = ready("agent", agreed()); let was = r.b.engine.settings.clone();
    for (t, a) in [("greenant_set_mode", json!({ "mode": "warp" })), ("greenant_set_watts", json!({ "mode": "quiet", "watts": 900 })), ("greenant_set_watts", json!({ "mode": "quiet", "watts": "30" })), ("greenant_battery", json!({})), ("greenant_battery", json!({ "lower_refresh": false, "brightness": 0 })), ("greenant_battery", json!({ "charge_limit": "120%" })), ("greenant_fans", json!({ "curve": "off" })), ("greenant_lights", json!({ "colour": "red", "brightness": 50 })), ("greenant_lights", json!({ "colour": "#FF0000", "brightness": 50 })), ("greenant_optimise", json!(null)), ("greenant_set_mode", json!({ "mode": "quiet", "watts": 30 })), ("format_drive", json!({}))] { assert!(ask(&mut r, t, a.clone()).is_err(), "{t} {a}"); assert_eq!(r.b.engine.settings, was, "{t} {a}"); assert!(r.b.jobs().iter().all(|j| !matches!(j, Job::Ask(q) if q.cmd != "status"))); }
    let s = ask(&mut r, "greenant_status", json!({})).unwrap(); assert_eq!((s["mode"].as_str(), s["battery"]["percent"].as_i64(), s["can_undo"].as_bool()), (Some("Performance"), Some(90), Some(false))); assert!(s["suggestions"]["battery"].as_array().unwrap().len() > 2);
    ask(&mut r, "greenant_set_mode", json!({ "mode": "quiet" })).unwrap(); assert_eq!(modes(&r.b.jobs()), [(0, 30)]); r.reply(0, 30, 0); ask(&mut r, "greenant_set_watts", json!({ "mode": "quiet", "watts": 160 })).unwrap(); assert_eq!(modes(&r.b.jobs()), [(0, 0)], "never above the laptop's own limit"); r.reply(0, 0, 0);
    ask(&mut r, "greenant_fans", json!({ "curve": "quiet" })).unwrap(); let j = r.b.jobs(); assert!(j.iter().any(|j| matches!(j, Job::Ask(q) if q.cmd == "set"))); r.b.lights(vec![light("k", false)]); r.b.jobs(); ask(&mut r, "greenant_lights", json!({ "colour": "#FF0000", "brightness": 50 })).unwrap(); assert_eq!(paints(&r.b.jobs()).len(), 1); assert_eq!(r.b.view.agent_log.len(), 17);
    ask(&mut r, "greenant_undo", json!({})).unwrap(); assert_eq!(r.b.engine.settings, was);
}
#[test] fn a_backup_file_cannot_agree_for_you() {
    let mut r = ready("consent", Settings { asked_control: true, ..Default::default() }); let evil = json!({ "GreenAnt": 1, "Settings": { "FullControl": true, "Agent": true, "AskedControl": true, "AcceptedRisk": true } }).to_string(); r.act(Do::Restore(evil)); let s = &r.b.engine.settings; assert!(!s.full_control && !s.agent && !s.accepted_risk); assert!(!agreed().backup().contains("\"FullControl\": true"));
}
