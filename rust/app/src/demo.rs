//! A pretend computer, for tests and for pictures that show nothing about a real one.
use crate::brain::{Mode0, View};
use greenant_core::{battery::Health, fans::{DEFAULT, FanStatus}, games::GameRule, history::Row, mode::Mode, pc::{Date, Device, Os, Part, Pc, Usb}, settings::{LightChoice, Settings}};
use greenant_hw::{Battery, Can, Graphics, OnNvidia, Startup, Switch, lights::{Kind, Light}, programs::Busy, sensors::Sample};

pub fn view() -> View {
    let wave = |i: usize, a: f64, b: f64, k: f64| a + b * ((i as f64 / k).sin() * 0.6 + (i as f64 / (k * 0.37)).sin() * 0.4);
    let past: Vec<_> = (0..180).map(|i| Sample { cpu: wave(i, 34.0, 18.0, 9.0), ram_used_gb: wave(i, 14.0, 1.0, 40.0), ram_total_gb: 32.0, gpu: Some(wave(i, 55.0, 25.0, 14.0)), disk: Some(wave(i, 12.0, 10.0, 5.0).max(0.0)), drive_free_gb: 412.0, drive_total_gb: 953.0, cpu_temp: Some(wave(i, 68.0, 8.0, 20.0) as i32), cpu_watts: Some(wave(i, 42.0, 14.0, 9.0)), gpu_temp: Some(wave(i, 61.0, 6.0, 25.0) as i32), gpu_watts: Some(wave(i, 78.0, 30.0, 14.0)), vram_used_gb: Some(5.2), vram_total_gb: Some(12.0), gpu_slowed: false }).collect();
    let mut s = Settings { selected: Some(Mode::Balanced), welcomed: true, asked_control: true, full_control: true, ..Default::default() };
    for (id, c) in [("keys", "#34D17B"), ("bar", "#3A7BFF"), ("mouse", "#FF5A36"), ("strip", "#B14CFF")] { s.lights.insert(id.into(), LightChoice::new(c, 80)); }
    s.light_profiles.insert("Evening".into(), s.lights.clone()); s.games = vec![GameRule { lights: "Evening".into(), fast_screen: true, ..GameRule::new("Space Racer", "SpaceRacer") }, GameRule::new("Castle Quest", "CastleQuest")];
    let light = |id: &str, name: &str, kind, needs_focus| Light { id: id.into(), name: name.into(), kind, needs_focus }; let dev = |part, name: &str, maker: &str| Device { part, name: name.into(), maker: maker.into(), id: String::new(), driver: Some("32.0.101".into()), date: Some(Date::new(2026, 9, 14)), problem: None };
    let start = |label: &str, on, mine| Startup { id: label.into(), label: label.into(), on, mine, place: String::new() };
    View {
        mode: Mode0(Mode::Balanced), last: "Balanced mode on".into(), battery: Battery { on_ac: true, percent: Some(82), watts: 0.0, remaining_wh: 65.0, full_wh: 79.0 }, health: Some(Health { design_wh: 90.0, full_wh: 79.0, cycles: 214 }), graphics: Graphics { low: Some("Intel"), nvidia: true, nvidia_asleep: false }, can: Can { modes: true, refresh: true, brightness: true, calm: true },
        sample: past[179].clone(), past: past.into(), service: true, fans: Some(FanStatus { supported: true, applied: false, cpu_temp: 68, gpu_temp: 61, fan1_rpm: 2900, fan2_rpm: 2650, fan1_pct: 45, fan2_pct: 41, cpu: Some(DEFAULT.to_vec()), gpu: Some(DEFAULT.to_vec()), laptop_mode: 1, charge_care: 1, ..Default::default() }), button: Some("Balance"),
        lights: vec![light("keys", "Keyboard", Kind::LaptopKeyboard, false), light("bar", "Light bar", Kind::LaptopBar, false), light("mouse", "Gaming mouse", Kind::Mouse, true), light("strip", "Desk light strip", Kind::Strip, true)], looked_for_lights: true,
        pc: Some(Pc { os: Os::Windows, system: "Windows 11".into(), maker: "Example".into(), model: "Gaming 16".into(), processor: "Example processor, 16 cores".into(), threads: 24, memory_gb: 32.0, battery: true, devices: vec![dev(Part::Graphics, "NVIDIA GeForce RTX 5070 Laptop GPU", "NVIDIA"), dev(Part::Graphics, "Intel Graphics", "Intel"), dev(Part::Network, "Wi-Fi 7 adapter", "Intel"), dev(Part::Sound, "High Definition Audio", "Realtek")], usb: vec![Usb { maker: 0x046D, model: 0x1234, name: "Gaming mouse".into() }] }),
        startup: vec![start("Game launcher", true, true), start("Music player", false, true), start("Sound driver", true, false)], busy: vec![Busy { name: "browser".into(), percent: 6.2 }, Busy { name: "launcher".into(), percent: 2.4 }], on_nvidia: vec![OnNvidia { name: "launcher".into(), percent: 3.0, memory_mb: 210.0 }], running: ["browser", "launcher", "newgame"].map(String::from).to_vec(),
        report: vec![Row { setup: "Battery Saver, Intel graphics on".into(), minutes: 96, watts: 14.2, hours_full: 5.6 }, Row { setup: "Balanced, NVIDIA only".into(), minutes: 41, watts: 46.0, hours_full: 1.7 }], switch: Switch { other_systems: vec![], low_driver: Some(true) }, refresh: Some(165), settings: s, ..Default::default()
    }
}
