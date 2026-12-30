//! Everything that reads or changes a real computer. Nothing here needs admin rights, and nothing connects to a network.
use greenant_core::{battery::Health, pc::{Offer, Pc}};

pub mod autostart;
pub mod button;
pub mod keys;
pub mod lights;
pub mod linux;
pub mod mac;
pub mod nvidia;
pub mod place;
pub mod programs;
pub mod run;
pub mod sensors;
pub mod service;
pub mod single;
#[cfg(windows)]
pub mod windows;

#[cfg(target_os = "linux")]
use linux as sys;
#[cfg(target_os = "macos")]
use mac as sys;
#[cfg(windows)]
use windows as sys;

pub use sys::ThisPc;

#[derive(Clone, Debug, PartialEq)]
pub struct Battery { pub on_ac: bool, pub percent: Option<i32>, pub watts: f64, pub remaining_wh: f64, pub full_wh: f64 }
impl Default for Battery { fn default() -> Self { Self { on_ac: true, percent: None, watts: 0.0, remaining_wh: 0.0, full_wh: 0.0 } } }

/// Which graphics chips are here. `low` is the maker of the low-power chip inside the processor.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Graphics { pub low: Option<&'static str>, pub nvidia: bool, pub nvidia_asleep: bool }

/// What GreenAnt can change on this system without admin rights. The window only offers these.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Can { pub modes: bool, pub refresh: bool, pub brightness: bool, pub calm: bool }

#[derive(Clone, Debug, PartialEq)]
pub struct Drive { pub name: String, pub failing: Option<bool> }
/// Some(false) in `failing` means it may be starting to fail, Some(true) that it is failing.
pub fn drive_warning(d: &[Drive]) -> Option<String> { d.iter().find_map(|d| d.failing.map(|bad| format!("Your system says {} {}. Copy anything important to another drive now.", d.name, if bad { "is failing" } else { "may be starting to fail" }))) }

/// A program that starts when you sign in. `mine` means it can be changed without admin rights.
#[derive(Clone, Debug, PartialEq)]
pub struct Startup { pub id: String, pub label: String, pub on: bool, pub mine: bool, pub place: String }

pub fn battery() -> Battery { sys::battery() }
pub fn battery_health() -> Option<Health> { sys::battery_health() }
/// Never wakes a sleeping NVIDIA chip.
pub fn graphics() -> Graphics { sys::graphics() }
pub fn scan() -> Pc { sys::scan() }
/// Drivers the system's own updates have ready. `online` lets the system contact its maker first. None means it couldn't answer.
pub fn driver_offers(online: bool) -> Option<Vec<Offer>> { sys::driver_offers(online) }
pub fn drives() -> Vec<Drive> { sys::drives() }
pub fn startup_apps() -> Vec<Startup> { let mut v = sys::startup_apps(); v.sort_by_key(|s| (!s.on, s.label.to_lowercase())); v }
pub fn set_startup(app: &Startup, on: bool) -> bool { app.mine && sys::set_startup(app, on) }
pub fn can() -> Can { sys::can() }

/// A program using the NVIDIA chip, so it can't sleep.
#[derive(Clone, Debug, PartialEq)]
pub struct OnNvidia { pub name: String, pub percent: f64, pub memory_mb: f64 }
/// Only Windows can say which programs these are without waking the chip.
#[derive(Default)] pub struct KeepingAwake { #[cfg(windows)] apps: windows::NvidiaApps }
impl KeepingAwake { pub fn read(&mut self) -> Vec<OnNvidia> { #[cfg(windows)] { self.apps.read().into_iter().map(|a| OnNvidia { name: a.name, percent: a.percent, memory_mb: a.memory_mb }).collect() } #[cfg(not(windows))] { vec![] } } }

/// Asks the system to open one of GreenAnt's own fixed pages in your browser or settings. Only ever called when you click.
pub fn open_page(page: &'static str) -> bool {
    #[cfg(windows)] { windows::open(page) }
    #[cfg(target_os = "macos")] { run::run("/usr/bin/open", &[page]).is_some() }
    #[cfg(target_os = "linux")] { run::run("/usr/bin/xdg-open", &[page]).is_some() }
}
/// Shows a system notification where the system has a simple way to. The window always shows it too.
pub fn notify(text: &str) {
    #[cfg(windows)] { windows::notify(text); }
    #[cfg(target_os = "macos")] { run::run("/usr/bin/osascript", &["-e", "on run argv", "-e", "display notification (item 1 of argv) with title \"GreenAnt\"", "-e", "end run", text]); }
    #[cfg(target_os = "linux")] { run::run("/usr/bin/notify-send", &["--app-name=GreenAnt", "--", "GreenAnt", text]); }
}

/// Things to check before a graphics change. `low_driver`: Some(true) is a full driver, Some(false) a basic one. Reads only.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Switch { pub other_systems: Vec<String>, pub low_driver: Option<bool> }
pub fn switch_check() -> Switch { #[cfg(windows)] { windows::switch_check() } #[cfg(not(windows))] { Switch::default() } }
