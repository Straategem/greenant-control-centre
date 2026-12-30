//! Linux: the plain files the kernel provides, and tools that come with the desktop. The folder can be changed, so the reading can be tested anywhere.
use crate::{Battery, Can, Drive, Graphics, Startup, run::{find, run}, sensors::Own};
use greenant_core::{battery::Health, engine::Machine, mode::Mode, pc::{Device, Offer, Os, Part, Pc, Usb, tidy}};
use std::{collections::HashMap, fs, path::{Path, PathBuf}, time::Instant};

pub struct Root(pub PathBuf);
impl Default for Root { fn default() -> Self { Root("/".into()) } }
fn one(p: impl AsRef<Path>) -> String { fs::read_to_string(p).ok().and_then(|t| t.lines().next().map(|l| l.trim().to_string())).unwrap_or_default() }
fn number(p: impl AsRef<Path>) -> Option<f64> { one(p).parse().ok() }
fn folders(p: impl AsRef<Path>) -> Vec<PathBuf> { let mut v: Vec<_> = fs::read_dir(p).into_iter().flatten().flatten().map(|e| e.path()).collect(); v.sort(); v }
fn target(p: PathBuf) -> Option<String> { let t = fs::read_link(&p).ok().or_else(|| p.is_dir().then_some(p))?; Some(t.file_name()?.to_string_lossy().into_owned()) }
fn hex(s: &str) -> String { s.trim_start_matches("0x").to_lowercase() }
fn part(class: &str) -> Option<Part> { match (class.get(2..4)?, class.get(2..6)?) { ("03", _) => Some(Part::Graphics), ("02", _) => Some(Part::Network), (_, "0401" | "0403") => Some(Part::Sound), ("01", _) => Some(Part::Storage), _ => None } }

/// The system's own list of device names, if it has one. Keys are the maker, then maker and model together.
pub fn names(text: &str) -> HashMap<String, String> {
    let mut all = HashMap::new(); let mut maker = String::new(); let mut short = String::new();
    for l in text.lines() {
        if l.starts_with("C ") { break; } if l.starts_with('#') || l.starts_with("\t\t") { continue; }
        if let Some(m) = l.strip_prefix('\t') { if let (Some(id), Some(n)) = (m.get(..4), m.get(4..)) { all.insert(maker.clone() + id, format!("{short} {}", n.trim())); } }
        else if let (Some(id), Some(n)) = (l.get(..4), l.get(4..)) { let n = n.trim(); maker = id.into(); short = if n.contains("NVIDIA") { "NVIDIA".into() } else if n.contains("[AMD") { "AMD".into() } else { n.replace(" Corporation", "").replace(" Co., Ltd.", "") }; all.insert(maker.clone(), n.into()); }
    }
    all
}
impl Root {
    fn at(&self, p: &str) -> PathBuf { self.0.join(p) }
    pub fn scan(&self) -> Pc {
        let text = |p: &str| fs::read_to_string(self.at(p)).unwrap_or_default(); let (cpu, mem, release) = (text("proc/cpuinfo"), text("proc/meminfo"), text("etc/os-release")); let kernel = one(self.at("proc/sys/kernel/osrelease"));
        let ids = ["usr/share/hwdata/pci.ids", "usr/share/misc/pci.ids"].iter().find_map(|p| fs::read(self.at(p)).ok()).map(|b| names(&String::from_utf8_lossy(&b))).unwrap_or_default(); let mut devices = vec![];
        for d in folders(self.at("sys/bus/pci/devices")) {
            let (v, m) = (hex(&one(d.join("vendor"))), hex(&one(d.join("device")))); let Some(part) = part(&one(d.join("class"))) else { continue }; let driver = target(d.join("driver")); let maker = ids.get(&v).cloned().unwrap_or_default();
            let version = driver.as_ref().map(|k| { let x = one(self.at(&format!("sys/module/{k}/version"))); if x.is_empty() { format!("{k}, part of Linux {kernel}") } else { format!("{k} {x}") } });
            devices.push(Device { part, name: ids.get(&(v.clone() + &m)).cloned().unwrap_or_else(|| format!("{} device {v}:{m}", if maker.is_empty() { "Unknown" } else { &maker })), maker, id: format!("{v}:{m}"), problem: (driver.is_none() && part != Part::Storage).then(|| "No driver is running it".into()), driver: version, date: None });
        }
        let n = |s: String| u16::from_str_radix(&s, 16).unwrap_or(0); let usb = folders(self.at("sys/bus/usb/devices")).iter().map(|d| Usb { maker: n(one(d.join("idVendor"))), model: n(one(d.join("idProduct"))), name: one(d.join("product")) }).filter(|u| u.maker != 0).collect();
        let kb: f64 = mem.lines().find_map(|l| l.strip_prefix("MemTotal:")).and_then(|l| l.trim().trim_end_matches("kB").trim().parse().ok()).unwrap_or(0.0);
        let nice = release.lines().find_map(|l| l.strip_prefix("PRETTY_NAME=")).unwrap_or("Linux").trim_matches('"');
        Pc { os: Os::Linux, system: format!("{nice}, Linux {kernel}"), maker: tidy(&one(self.at("sys/class/dmi/id/sys_vendor"))), model: tidy(&one(self.at("sys/class/dmi/id/product_name"))), processor: tidy(cpu.lines().find(|l| l.starts_with("model name")).and_then(|l| l.split_once(':')).map_or("", |x| x.1)),
            threads: std::thread::available_parallelism().map_or(1, |n| n.get()), memory_gb: (kb / 1048576.0).round(), battery: !self.batteries().is_empty(), devices, usb }
    }
    /// Not a mouse's or a headset's.
    fn batteries(&self) -> Vec<PathBuf> { folders(self.at("sys/class/power_supply")).into_iter().filter(|d| one(d.join("type")) == "Battery" && one(d.join("scope")) != "Device").collect() }
    pub fn battery(&self) -> Battery {
        let all = self.batteries(); if all.is_empty() { return Battery::default(); } let mut b = Battery { on_ac: true, percent: None, ..Default::default() }; let mut percents = vec![];
        for d in &all {
            let get = |n: &str| number(d.join(n)).map(|v| v / 1e6); let volts = get("voltage_now").or_else(|| get("voltage_min_design")).unwrap_or(0.0); let wh = |e: &str, c: &str| get(e).or_else(|| get(c).map(|a| a * volts)).unwrap_or(0.0);
            b.remaining_wh += wh("energy_now", "charge_now"); b.full_wh += wh("energy_full", "charge_full"); if one(d.join("status")) == "Discharging" { b.on_ac = false; b.watts += wh("power_now", "current_now").abs(); } if let Some(p) = number(d.join("capacity")) { percents.push(p); }
        }
        // Some batteries pause at a limit while plugged in, so trust the charger's own word when there is one.
        let mains: Vec<_> = folders(self.at("sys/class/power_supply")).into_iter().filter(|d| matches!(one(d.join("type")).as_str(), "Mains" | "USB")).filter_map(|d| number(d.join("online"))).collect(); if mains.iter().any(|m| *m > 0.0) { b.on_ac = true; b.watts = 0.0; }
        b.percent = if b.full_wh > 0.0 && all.len() > 1 { Some((100.0 * b.remaining_wh / b.full_wh).round() as i32) } else { percents.first().map(|p| *p as i32) }.map(|p| p.clamp(0, 100)); b
    }
    pub fn health(&self) -> Option<Health> {
        let mut h = Health { design_wh: 0.0, full_wh: 0.0, cycles: 0 };
        for d in self.batteries() { let get = |n: &str| number(d.join(n)).map(|v| v / 1e6).filter(|v| *v > 0.0); let volts = get("voltage_min_design").or_else(|| get("voltage_now")).unwrap_or(1.0);
            let Some((full, design)) = get("energy_full").zip(get("energy_full_design")).or_else(|| get("charge_full").zip(get("charge_full_design")).map(|(a, b)| (a * volts, b * volts))) else { continue }; h.full_wh += full; h.design_wh += design; h.cycles = h.cycles.max(number(d.join("cycle_count")).unwrap_or(0.0) as u32); }
        (h.design_wh > 0.0).then_some(h)
    }
    pub fn graphics(&self) -> Graphics {
        let mut g = Graphics::default(); for d in folders(self.at("sys/bus/pci/devices")) { if part(&one(d.join("class"))) != Some(Part::Graphics) { continue; }
            match hex(&one(d.join("vendor"))).as_str() { "8086" => g.low = Some("Intel"), "1002" => g.low = g.low.or(Some("AMD")), "10de" => { g.nvidia = true; g.nvidia_asleep = one(d.join("power/runtime_status")) == "suspended"; } _ => {} } } g
    }
    pub fn backlight(&self) -> Option<(String, f64, f64)> { let mut v = folders(self.at("sys/class/backlight")); v.sort_by_key(|d| match one(d.join("type")).as_str() { "firmware" => 0, "platform" => 1, _ => 2 }); let d = v.first()?; Some((d.file_name()?.to_string_lossy().into_owned(), number(d.join("brightness"))?, number(d.join("max_brightness")).filter(|m| *m > 0.0)?)) }
    /// Processor and AMD or Intel graphics readings. The kernel gives temperatures in thousandths and power in millionths.
    pub fn own(&self) -> Own {
        let mut o = Own::default();
        for d in folders(self.at("sys/class/hwmon")) { let t = || number(d.join("temp1_input")).map(|t| (t / 1000.0).round() as i32); match one(d.join("name")).as_str() { "coretemp" | "k10temp" | "zenpower" | "cpu_thermal" => o.cpu_temp = o.cpu_temp.or(t()), "amdgpu" => { o.gpu_temp = o.gpu_temp.max(t()); o.gpu_watts = o.gpu_watts.or(number(d.join("power1_average")).or_else(|| number(d.join("power1_input"))).map(|w| w / 1e6)); } _ => {} } }
        o.gpu = folders(self.at("sys/class/drm")).iter().filter_map(|d| number(d.join("device/gpu_busy_percent"))).reduce(f64::max); o
    }
    /// Milliseconds the busiest whole drive has spent working since the computer started.
    pub fn disk_busy(&self) -> HashMap<String, f64> { fs::read_to_string(self.at("proc/diskstats")).unwrap_or_default().lines().filter_map(|l| { let c: Vec<_> = l.split_whitespace().collect(); let n = *c.get(2)?; self.at(&format!("sys/block/{n}")).exists().then_some(())?; (!n.starts_with("loop") && !n.starts_with("ram") && !n.starts_with("zram")).then_some(())?; Some((n.to_string(), c.get(12)?.parse().ok()?)) }).collect() }
}
#[derive(Default)] pub struct Counters { last: Option<(Instant, HashMap<String, f64>)> }
impl Counters { pub fn read(&mut self) -> Own { let r = Root::default(); let mut o = r.own(); let (now, busy) = (Instant::now(), r.disk_busy()); if let Some((t, was)) = &self.last { let ms = now.duration_since(*t).as_secs_f64() * 1000.0; if ms > 0.0 { o.disk = busy.iter().filter_map(|(k, v)| Some(100.0 * (v - was.get(k)?) / ms)).reduce(f64::max); } } self.last = Some((now, busy)); o } }

/// The current rate and every rate the built-in screen offers at its present size, from xrandr's list.
pub fn xrandr(text: &str) -> Option<(String, String, f64, Vec<f64>)> {
    let mut name = None; for l in text.lines() {
        if !l.starts_with(' ') { let n = l.split(' ').next()?; name = (l.contains(" connected") && ["eDP", "LVDS", "DSI"].iter().any(|p| n.starts_with(p))).then(|| n.to_string()); continue; }
        if let Some(n) = &name && l.contains('*') { let mut w = l.split_whitespace(); let size = w.next()?; let mut now = 0.0; let mut all = vec![]; for r in w { let v: f64 = r.trim_matches(['*', '+']).parse().unwrap_or(0.0); if v > 0.0 { if r.contains('*') { now = v; } all.push(v); } } return Some((n.clone(), size.into(), now, all)); }
    } None
}
/// The lowest rate of at least 60, and the highest. Panels often say 59.94 or 59.98 for 60.
pub fn range(rates: &[f64]) -> Option<(i32, i32)> { let mut r: Vec<i32> = rates.iter().map(|x| x.round() as i32).filter(|x| *x >= 60).collect(); r.sort(); Some((*r.first()?, *r.last()?)) }

#[derive(Default)] pub struct ThisPc;
fn profile(m: Mode) -> &'static str { match m { Mode::Saver | Mode::Quiet => "power-saver", Mode::Balanced => "balanced", Mode::Performance => "performance" } }
fn profiles(args: &[&str]) -> Option<String> { run(&find("powerprofilesctl")?, args) }
/// xrandr only sees the real screen in an X11 session.
fn screen() -> Option<(String, String, f64, Vec<f64>)> { if std::env::var("XDG_SESSION_TYPE").is_ok_and(|s| s != "x11") { return None; } xrandr(&run(&find("xrandr")?, &["--current"])?) }
impl Machine for ThisPc {
    fn current_mode(&self) -> Mode { match self.plan().as_deref() { Some("power-saver") => Mode::Quiet, Some("performance") => Mode::Performance, _ => Mode::Balanced } }
    fn set_mode(&self, m: Mode) -> bool { profiles(&["set", profile(m)]).is_some() || m == Mode::Performance && !profiles(&["list"]).is_some_and(|l| l.contains("performance:")) && self.set_plan("balanced") } // not every computer has a performance profile
    fn plan(&self) -> Option<String> { profiles(&["get"]).map(|s| s.trim().to_string()).filter(|s| !s.is_empty()) }
    fn set_plan(&self, p: &str) -> bool { matches!(p, "power-saver" | "balanced" | "performance") && profiles(&["set", p]).is_some() }
    fn battery_plan(&self) -> Option<bool> { self.plan().map(|_| self.set_plan("power-saver")) }
    fn is_battery_plan(&self, _: &str) -> bool { false } // the system's own profiles are all yours
    fn refresh(&self) -> Option<i32> { screen().map(|s| s.2.round() as i32) }
    fn refresh_range(&self) -> Option<(i32, i32)> { range(&screen()?.3) }
    fn set_refresh(&self, hz: i32) -> bool { let Some((name, size, _, all)) = screen() else { return false }; let Some(r) = all.into_iter().filter(|r| r.round() as i32 == hz).reduce(f64::max) else { return false }; find("xrandr").and_then(|x| run(&x, &["--output", &name, "--mode", &size, "--rate", &format!("{r:.2}")])).is_some() }
    fn brightness(&self) -> Option<i32> { Root::default().backlight().map(|(_, now, max)| (100.0 * now / max).round() as i32) }
    /// Asks the login service, which lets whoever is sitting at the computer do this without admin rights.
    fn set_brightness(&self, percent: i32) -> bool { let Some((name, _, max)) = Root::default().backlight() else { return false }; let v = (max * f64::from(percent.clamp(5, 100)) / 100.0).round().max(1.0) as u64; find("busctl").and_then(|b| run(&b, &["call", "org.freedesktop.login1", "/org/freedesktop/login1/session/auto", "org.freedesktop.login1.Session", "SetBrightness", "ssu", "backlight", &name, &v.to_string()])).is_some() }
    fn calm(&self, _: &[String], _: bool) -> usize { 0 } // Linux doesn't let a program undo this without admin rights, so GreenAnt leaves programs alone
}
pub fn can() -> Can { Can { modes: ThisPc.plan().is_some(), refresh: screen().is_some(), brightness: Root::default().backlight().is_some(), calm: false } }
pub fn battery() -> Battery { Root::default().battery() }
pub fn battery_health() -> Option<Health> { Root::default().health() }
pub fn graphics() -> Graphics { Root::default().graphics() }
pub fn scan() -> Pc { Root::default().scan() }
pub fn driver_offers(_: bool) -> Option<Vec<Offer>> { None } // drivers arrive with the system's own updates
pub fn drives() -> Vec<Drive> { vec![] } // drive health needs admin rights on Linux

/// Autostart entries, as the desktop standard describes them: yours override the system's.
pub fn startup_in(home: &Path, system: &Path) -> Vec<Startup> {
    let mut all: HashMap<String, Startup> = HashMap::new();
    for (dir, mine) in [(system, false), (home, true)] { for f in folders(dir) { let Some(id) = f.file_name().map(|n| n.to_string_lossy().into_owned()).filter(|n| n.ends_with(".desktop")) else { continue }; let t = fs::read_to_string(&f).unwrap_or_default();
        let get = |k: &str| t.lines().skip_while(|l| l.trim() != "[Desktop Entry]").skip(1).take_while(|l| !l.starts_with('[')).find_map(|l| l.strip_prefix(k)?.trim_start().strip_prefix('=').map(|v| v.trim().to_string())); if !mine && get("NoDisplay").as_deref() == Some("true") { continue; } // parts of the desktop
        let label = get("Name").or_else(|| all.get(&id).map(|s| s.label.clone())).unwrap_or_else(|| id.trim_end_matches(".desktop").into()); all.insert(id.clone(), Startup { on: get("Hidden").as_deref() != Some("true") && get("X-GNOME-Autostart-enabled").as_deref() != Some("false"), label, mine, place: f.to_string_lossy().into_owned(), id }); } }
    all.into_values().collect()
}
/// Changes only your own copy, and only the lines that switch it on or off.
pub fn set_startup_file(file: &Path, on: bool) -> bool {
    let Ok(t) = fs::read_to_string(file) else { return false }; let mut out = vec![]; let mut done = false; let mut inside = false;
    for l in t.lines() { if l.starts_with('[') { inside = l.trim() == "[Desktop Entry]"; } if inside && (l.starts_with("Hidden=") || l.starts_with("X-GNOME-Autostart-enabled=")) { continue; } out.push(l.to_string()); if inside && !done && l.trim() == "[Desktop Entry]" { out.push(format!("Hidden={}", !on)); done = true; } }
    done && greenant_core::settings::write_safely(file, (out.join("\n") + "\n").as_bytes()).is_ok()
}
fn autostart() -> Option<PathBuf> { std::env::var_os("XDG_CONFIG_HOME").filter(|v| !v.is_empty()).map(PathBuf::from).or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".config"))).map(|c| c.join("autostart")) }
pub fn startup_apps() -> Vec<Startup> { autostart().map(|h| startup_in(&h, Path::new("/etc/xdg/autostart"))).unwrap_or_default() }
pub fn set_startup(a: &Startup, on: bool) -> bool { set_startup_file(Path::new(&a.place), on) }
