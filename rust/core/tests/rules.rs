//! The same checks as the C# version, plus a few the rewrite needs.
use greenant_core::{battery::*, fans::*, follow::{self, Follow, Rgb}, games::{self, GameRule}, heat::HeatWatch, history, mode::{Mode, decide}, settings::{self, *}};
use std::{collections::HashSet, time::Duration};

#[test] fn which_mode_wins() {
    use Mode::*;
    assert_eq!(decide(false, true, false, None, Performance), Saver, "unplugged goes to Battery Saver");
    assert_eq!(decide(false, true, false, Some(Performance), Quiet), Saver, "Battery Saver beats a game");
    assert_eq!(decide(false, true, true, Some(Performance), Quiet), Quiet, "your choice on battery stays");
    assert_eq!(decide(false, false, false, Some(Performance), Balanced), Balanced, "automatic saving off");
    assert_eq!(decide(true, true, false, Some(Performance), Quiet), Performance, "game mode when plugged in");
    assert_eq!(decide(true, true, false, None, Quiet), Quiet);
    for m in Mode::ALL { assert_eq!(Mode::from_laptop(m.laptop() as i64), Some(m)); }
    assert_eq!(Mode::from_laptop(-1), None);
}
#[test] fn games_are_found_and_cleaned() {
    let (a, mut b) = (GameRule::new("A", "alpha"), GameRule::new("B", "Beta")); b.mode = Mode::Balanced; let rules = [a.clone(), b.clone()];
    let run = |n: &[&str]| n.iter().map(|s| s.to_string()).collect::<HashSet<_>>();
    assert_eq!(games::pick(&rules, &run(&[])), None); assert_eq!(games::pick(&rules, &run(&["beta"])), Some(&b)); assert_eq!(games::pick(&rules, &run(&["beta", "alpha"])), Some(&a));
    let bad = vec![a, GameRule::new("dup", "ALPHA"), GameRule::new("", "..\\evil"), GameRule::new("", "../evil"), GameRule::new("x", "")]; assert_eq!(games::clean(bad).len(), 1);
    assert_eq!(games::clean(vec![GameRule::new("  ", "gamma")])[0].name, "gamma"); assert_eq!(games::clean((0..300).map(|i| GameRule::new("", &format!("g{i}"))).collect()).len(), 100);
}
#[test] fn heat_warnings() {
    fn feed(h: &mut HeatWatch, t: &mut u64, n: usize, cpu: i32, gpu: i32, slow: bool, step: u64) -> Option<String> { let mut s = None; for _ in 0..n { *t += step; s = h.add(cpu, gpu, slow, Duration::from_secs(*t)).or(s); } s }
    let new = HeatWatch::default; let t = &mut 0;
    assert_eq!(feed(&mut new(), t, 2, 100, 60, false, 20), None, "a short spike is ignored");
    assert!(feed(&mut new(), t, 3, 98, 60, false, 20).unwrap().starts_with("The processor has")); assert!(feed(&mut new(), t, 3, 60, 80, true, 20).unwrap().starts_with("The graphics card has"));
    assert_eq!(feed(&mut new(), t, 20, 0, 0, false, 20), None); assert_eq!(feed(&mut new(), t, 6, 99, 60, false, 600), None, "a gap starts the count again");
    let mut h = new(); feed(&mut h, t, 3, 99, 60, false, 20); assert_eq!(feed(&mut h, t, 30, 99, 60, false, 20), None, "doesn't nag"); assert!(feed(&mut h, t, 90, 99, 60, false, 20).is_some());
    let mut h = new(); feed(&mut h, t, 2, 99, 60, false, 20); feed(&mut h, t, 1, 80, 60, false, 20); assert_eq!(feed(&mut h, t, 2, 99, 60, false, 20), None, "cooling resets the count");
}
#[test] fn fan_curves_are_always_safe() {
    let mut x: u64 = 7; let mut next = || { x ^= x << 13; x ^= x >> 7; x ^= x << 17; (x % 250) as i32 - 50 };
    for floor in [CPU_FLOOR, GPU_FLOOR] { for _ in 0..5000 {
        let w: Vec<i32> = (0..STEPS).map(|_| next()).collect(); let c = make_safe(Some(&w), &floor); assert_eq!(c[STEPS - 1], 100);
        for i in 0..STEPS { assert!(c[i] >= floor[i] && c[i] <= 100 && (c[i] == 0 || c[i] >= SLOWEST_SPIN) && (i == 0 || c[i] >= c[i - 1]), "{w:?} gave {c:?}"); }
        assert_eq!(make_safe(Some(&c), &floor), c, "a safe curve isn't changed");
    } }
    assert_eq!(make_safe(Some(&[1, 2]), &CPU_FLOOR), make_safe(None, &CPU_FLOOR)); assert_eq!(make_safe(Some(&[i32::MIN; STEPS]), &CPU_FLOOR)[10], 100); assert_eq!(make_safe(Some(&[i32::MAX; STEPS]), &CPU_FLOOR), [100; STEPS]);
}
#[test] fn watt_limits_only_lower() {
    for m in 0..4 { assert_eq!(effective_watts(m, 999), effective_watts(m, 0)); assert_eq!(effective_watts(m, 1), MIN_WATTS); assert_eq!(effective_watts(m, -5), effective_watts(m, 0)); for w in 1..MAX_WATTS[m] { assert!(effective_watts(m, w) <= MAX_WATTS[m]); } }
    assert!(tested_model("AFTERSHOCK PC", "Rift 16X ")); assert!(!tested_model("AFTERSHOCK PC", "Other")); assert!(!tested_model("", ""));
}
#[test] fn talks_to_the_existing_service() {
    let v: serde_json::Value = serde_json::to_value(FanRequest::mode(2, 90)).unwrap(); assert_eq!((v["Cmd"].as_str(), v["Mode"].as_i64(), v["Watts"].as_i64()), (Some("mode"), Some(2), Some(90)));
    let s: FanStatus = serde_json::from_str(r#"{"Supported":true,"Message":"","Enabled":false,"Applied":false,"CpuTemp":61,"GpuTemp":50,"Fan1Rpm":2100,"Fan2Rpm":0,"Fan1Pct":30,"Fan2Pct":0,"Cpu":null,"Gpu":[1,2],"LaptopMode":2,"ChargeCare":0,"Watts":0}"#).unwrap();
    assert_eq!((s.supported, s.cpu_temp, s.fan1_rpm, s.laptop_mode, s.gpu), (true, 61, 2100, 2, Some(vec![1, 2])));
}
#[test] fn battery_health_and_time() {
    assert_eq!([80, 79, 60, 59].map(Wear::of), [Wear::Fine, Wear::Worn, Wear::Worn, Wear::Poor]); assert_eq!(Health { design_wh: 100.0, full_wh: 73.2, cycles: 0 }.percent(), 73);
    assert_eq!(time_left(60.0, 40.0), Some((1, 30))); assert_eq!(time_left(60.0, 0.0), None); assert_eq!(time_left(f64::NAN, 5.0), None); assert_eq!(time_left(99.0, 0.2), None);
}
#[test] fn battery_history() {
    let t = format!("{}t,90,20.0,50,Saver,True,True\nt,89,30.0,50,Saver,True,True\nt,88,60.0,50,Performance,False,False\nbroken\nt,1,x,1,a,b,c\nt,1,NaN,1,a,b,c\n", history::HEADER); let r = history::report(&t, 100.0);
    assert_eq!(r.len(), 2); assert_eq!((r[0].setup.as_str(), r[0].minutes, r[0].watts, r[0].hours_full), ("Battery Saver, Intel graphics on", 2, 25.0, 4.0)); assert_eq!(r[1].setup, "Performance, NVIDIA only"); assert!(history::report(&t, 0.0).is_empty());
    let d = Dir::new("history"); let f = d.0.join("h.csv"); let rows: String = (0..100).map(|i| format!("{i}\n")).collect(); std::fs::write(&f, format!("{}{rows}", history::HEADER)).unwrap();
    history::trim(&f, 1_000_000).unwrap(); assert_eq!(std::fs::read_to_string(&f).unwrap().lines().count(), 101); history::trim(&f, 100).unwrap(); let t = std::fs::read_to_string(&f).unwrap(); assert!(t.starts_with(history::HEADER)); assert_eq!(t.lines().last(), Some("99")); assert!(t.lines().count() < 60);
    history::trim(&d.0.join("missing"), 1).unwrap();
}
#[test] fn lights_that_follow() {
    use Follow::{Battery, Off, Temperature}; let c = |f, m, b, t| follow::colour(f, m, b, t).map(Rgb::hex); let q = Mode::Quiet;
    assert_eq!(c(Off, q, Some(50), 60), None); assert_eq!(c(Follow::Mode, Mode::Performance, None, 0).unwrap(), "#A000FF");
    assert_eq!(c(Battery, q, Some(0), 0).unwrap(), "#FF0000"); assert_eq!(c(Battery, q, Some(100), 0).unwrap(), "#00FF00"); assert_eq!(c(Battery, q, Some(50), 0).unwrap(), "#FFFF00"); assert_eq!(c(Battery, q, Some(255), 0), None); assert_eq!(c(Battery, q, None, 0), None);
    assert_eq!(c(Temperature, q, None, 99).unwrap(), "#FF0000"); assert!(c(Temperature, q, None, 40).unwrap().ends_with("FF")); assert_eq!(c(Temperature, q, None, 0), None);
    for bad in ["", "#12345", "#1234567", "#GGGGGG", "123456", "#ééé"] { assert_eq!(Rgb::parse(bad), None, "{bad}"); } assert_eq!(Rgb::parse("#0a0B0c"), Some(Rgb(10, 11, 12)));
}
#[test] fn settings_survive_damage() {
    let s = Settings::parse(r##"{"Selected":9,"Theme":null,"BatteryBrightness":-4,"SavedPlan":"no pe;","WattLimits":[1],"Follow":77,"Games":[null,{"Exe":"ok","Mode":2,"Name":"","Lights":null},{"Exe":"bad","Mode":9}],"Lights":{"a":{"Colour":"#010203","Brightness":500},"b":{"Colour":"red","Brightness":1},"c":null},
        "LightProfiles":{" ":{},"P":{"a":{"Colour":"#010203","Brightness":5},"z":null}},"BackgroundApps":["OneDrive.exe","onedrive","explorer","a/b",null],"GameRefresh":5000,"SomethingNew":1}"##).unwrap();
    assert_eq!((s.selected, s.battery_brightness, s.saved_plan.as_str(), s.watt_limits.clone(), s.follow, s.game_refresh), (None, 10, BALANCED_PLAN, vec![25, 0, 0, 0], Follow::Off, 0));
    assert_eq!((s.games.len(), s.games[0].name.as_str(), s.games[0].mode), (1, "ok", Mode::Balanced)); assert_eq!((s.lights.len(), s.lights["a"].brightness), (1, 100)); assert_eq!(s.light_profiles.len(), 1); assert_eq!(s.background_apps, ["OneDrive"]);
    assert!(Settings::parse("hello").is_err()); assert_eq!(Settings::parse("{}").unwrap(), { let mut d = Settings::default(); d.clean(); d });
}
#[test] fn settings_files() {
    let d = Dir::new("settings"); let f = d.0.join("settings.json"); assert!(matches!(settings::load(&f), Loaded::New(_)));
    let mut s = Settings::default(); s.selected = Some(Mode::Performance); s.games.push(GameRule::new("G", "gexe")); s.game_lights = Some([("k".to_string(), GameLight { before: LightChoice::new("#010203", 10), during: LightChoice::new("#040506", 20) })].into());
    s.save(&f).unwrap(); let Loaded::Fine(back) = settings::load(&f) else { panic!() }; assert_eq!(*back, s); let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&f).unwrap()).unwrap(); assert_eq!((v["Selected"].as_i64(), v["CareAfterFullCharge"].as_i64(), v["Games"][0]["FastScreen"].as_bool()), (Some(3), Some(-1), Some(false)));
    std::fs::write(&f, "{oops").unwrap(); assert!(matches!(settings::load(&f), Loaded::Damaged(_))); assert_eq!(std::fs::read_to_string(d.0.join("settings.json.bad")).unwrap(), "{oops");
}
#[test] fn backups() {
    let mut s = Settings::parse(r#"{"Selected":3,"Theme":"Light","WattLimits":[30,40,0,0],"Follow":2,"SaverActive":true,"SavedPlan":"11111111-2222-3333-4444-555555555555","SavedRefresh":240,"SavedBrightness":70,"GameRefresh":165,"Welcomed":true}"#).unwrap();
    s.lights.insert("k".into(), LightChoice::new("#040506", 20)); s.game_lights = Some([("k".to_string(), GameLight { before: LightChoice::new("#010203", 10), during: LightChoice::new("#040506", 20) })].into());
    let got = read_backup(&s.backup()).unwrap(); assert_eq!((got.selected, got.watt_limits[1], got.follow, got.lights["k"].colour.as_str()), (Some(Mode::Performance), 40, Follow::Battery, "#010203"));
    assert_eq!((got.saver_active, got.saved_refresh, got.saved_brightness, got.game_refresh, got.welcomed, got.game_lights.is_none()), (false, 0, -1, 0, false, true)); assert_eq!(s.lights["k"].colour, "#040506");
    let mut here = Settings::parse(r#"{"SaverActive":true,"SavedRefresh":240}"#).unwrap(); here.restore(got); assert_eq!((here.saver_active, here.saved_refresh, here.theme.as_str()), (true, 240, "Light"));
    for bad in ["", "hello", r#"{"a":1}"#, r#"{"Selected":3}"#, r#"{"GreenAnt":1}"#, r#"{"GreenAnt":2,"Settings":{}}"#, &" ".repeat(1_000_001)] { assert!(read_backup(bad).is_none()); }
    let r = read_backup(r#"{"GreenAnt":1,"Settings":{"WattLimits":null,"Follow":77,"Games":null,"Lights":null,"BackgroundApps":null}}"#).unwrap(); assert_eq!((r.watt_limits.len(), r.follow), (4, Follow::Off));
}
struct Dir(std::path::PathBuf);
impl Dir { fn new(n: &str) -> Dir { let p = std::env::temp_dir().join(format!("greenant-{n}-{}", std::process::id())); std::fs::create_dir_all(&p).unwrap(); Dir(p) } }
impl Drop for Dir { fn drop(&mut self) { _ = std::fs::remove_dir_all(&self.0); } } // made by this test
