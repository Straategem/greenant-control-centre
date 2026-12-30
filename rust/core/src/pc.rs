//! What a scan of a computer found, and what to do about it.
use std::{collections::BTreeSet, fmt::Write};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Os { Windows, Mac, Linux }
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Part { Graphics, Network, Bluetooth, Sound, Storage, Other }
impl Part { pub fn name(self) -> &'static str { match self { Part::Graphics => "Graphics", Part::Network => "Network", Part::Bluetooth => "Bluetooth", Part::Sound => "Sound", Part::Storage => "Storage", Part::Other => "Other" } } }

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Date { pub year: i32, pub month: u32, pub day: u32 }
impl Date {
    pub const fn new(year: i32, month: u32, day: u32) -> Date { Date { year, month, day } }
    /// "20250314…"
    pub fn parse(s: &str) -> Option<Date> {
        let n = |r| s.get(r).filter(|t: &&str| t.bytes().all(|b| b.is_ascii_digit())).and_then(|t| t.parse::<u32>().ok());
        let d = Date::new(n(0..4)? as i32, n(4..6)?, n(6..8)?); ((1..=12).contains(&d.month) && (1..=31).contains(&d.day)).then_some(d)
    }
    /// Counting from 1 January 1970.
    pub fn from_days(days: i64) -> Date {
        let z = days + 719_468; let era = z.div_euclid(146_097); let doe = z.rem_euclid(146_097); let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365; let doy = doe - (365 * yoe + yoe / 4 - yoe / 100); let mp = (5 * doy + 2) / 153;
        let month = if mp < 10 { mp + 3 } else { mp - 9 }; Date::new((yoe + era * 400 + i64::from(month <= 2)) as i32, month as u32, (doy - (153 * mp + 2) / 5 + 1) as u32)
    }
    pub fn today() -> Date { Date::from_days(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| (d.as_secs() / 86_400) as i64)) }
    pub fn months_until(self, to: Date) -> i32 { (to.year - self.year) * 12 + to.month as i32 - self.month as i32 - i32::from(to.day < self.day) }
    pub fn long(self) -> String { format!("{} {}", ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"][self.month as usize - 1], self.year) }
}
/// One device. `id` is how the system names the hardware model. It is never a serial number.
#[derive(Clone, Debug, PartialEq)]
pub struct Device { pub part: Part, pub name: String, pub maker: String, pub id: String, pub driver: Option<String>, pub date: Option<Date>, pub problem: Option<String> }
/// A USB device by maker and model number.
#[derive(Clone, Debug, PartialEq)]
pub struct Usb { pub maker: u16, pub model: u16, pub name: String }
/// It holds no serial numbers, user names or network addresses, so it's safe to show others.
#[derive(Clone, Debug)]
pub struct Pc { pub os: Os, pub system: String, pub maker: String, pub model: String, pub processor: String, pub threads: usize, pub memory_gb: f64, pub battery: bool, pub devices: Vec<Device>, pub usb: Vec<Usb> }
impl Pc {
    pub fn title(&self) -> String { let t = format!("{} {}", self.maker, self.model); if t.trim().is_empty() { "This computer".into() } else { t.trim().into() } }
    /// The devices people care about, without the hundreds of small parts inside every computer.
    pub fn main_devices(&self) -> Vec<&Device> {
        let mut seen = BTreeSet::new(); let mut v: Vec<_> = self.devices.iter().filter(|d| d.part != Part::Other && d.problem.is_none() && (d.part == Part::Graphics || d.maker != "Microsoft") && seen.insert((d.part, d.name.as_str()))).collect();
        v.sort_by_key(|d| (d.part, d.name.as_str())); v
    }
}
/// Tidies a name. Makers leave placeholders in their firmware, and those are worse than nothing.
pub fn tidy(s: &str) -> String {
    let s = s.replace("(R)", "").replace("(TM)", "").replace(['®', '™'], "").split_whitespace().collect::<Vec<_>>().join(" ");
    const JUNK: &[&str] = &["to be filled by o.e.m.", "system manufacturer", "system product name", "default string", "o.e.m.", "oem", "not specified", "not applicable", "none", "unknown", "invalid", "x.x"];
    if JUNK.contains(&s.to_lowercase().as_str()) { String::new() } else { s }
}

/// A driver the system's own updates have ready for a device.
#[derive(Clone, Debug, PartialEq)]
pub struct Offer { pub id: String, pub name: String, pub maker: String, pub date: Date, pub kind: String }
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level { Good, Look, Fix }
/// `link` is a page or system setting that opens only when you click it.
#[derive(Clone, Debug, PartialEq)]
pub struct Tip { pub level: Level, pub title: String, pub text: String, pub link: Option<&'static str>, pub button: Option<String> }
impl Tip { fn new(level: Level, title: &str, text: impl Into<String>) -> Tip { Tip { level, title: title.into(), text: text.into(), link: None, button: None } } fn link(mut self, l: &'static str, b: impl Into<String>) -> Tip { self.link = Some(l); self.button = Some(b.into()); self } }

pub const OPTIONAL_UPDATES: &str = "ms-settings:windowsupdate-optionalupdates";
/// Graphics makers release drivers several times a year. After this long it's worth a look.
const OLD_MONTHS: i32 = 12;

pub fn advice(pc: &Pc, offers: &[Offer], today: Date) -> Vec<Tip> {
    let mut tips = vec![]; let mut seen = BTreeSet::new();
    for d in &pc.devices { let Some(p) = &d.problem else { continue }; if !seen.insert((&d.name, p)) { continue; }
        tips.push(if pc.os == Os::Windows { Tip::new(Level::Fix, &d.name, format!("{p}. Look for its driver in Windows' optional updates, or on the support page for your PC.")).link(OPTIONAL_UPDATES, "Open optional updates") } else { Tip::new(Level::Fix, &d.name, format!("{p}. Look for a driver in your system's updates.")) }); }
    let better = newer(pc, offers);
    for (d, o) in &better { tips.push(Tip::new(Level::Look, &d.name, format!("Windows Update has a newer driver, from {}. Yours is from {}.", o.date.long(), d.date.map_or_else(String::new, Date::long))).link(OPTIONAL_UPDATES, "Open optional updates")); }
    for d in pc.devices.iter().filter(|d| d.part == Part::Graphics && d.problem.is_none() && !better.iter().any(|(b, _)| std::ptr::eq(*b, *d))) {
        if pc.os == Os::Linux && d.driver.as_deref().is_some_and(|x| x.starts_with("nouveau")) { tips.push(Tip::new(Level::Look, &d.name, "It's using the basic open-source driver. NVIDIA's own driver is usually faster in games and saves more power. Install it with your system's driver tool.")); }
        else if let Some(age) = d.date.map(|x| x.months_until(today)).filter(|a| *a >= OLD_MONTHS) {
            let old = if age < 24 { format!("{age} months") } else { format!("{} years", age / 12) }; let t = Tip::new(Level::Look, &d.name, format!("Its driver is {old} old, so there's probably a newer one."));
            tips.push(match maker_page(&format!("{} {}", d.name, d.maker)) { Some((n, l)) => t.link(l, format!("Open {n}'s driver page")), None => t });
        }
    }
    if pc.os == Os::Mac { tips.push(Tip::new(Level::Good, "Drivers come with macOS", "Apple updates them in System Settings, under General, then Software Update.")); }
    if tips.iter().all(|t| t.level == Level::Good) { tips.insert(0, Tip::new(Level::Good, "Nothing needs attention", "Every device GreenAnt can see is working.")); }
    tips.sort_by_key(|t| std::cmp::Reverse(t.level)); tips
}
/// Only drivers that match a device in this computer and are newer than the one it has. Windows also lists older ones, and those would be a step back.
pub fn newer<'a>(pc: &'a Pc, offers: &'a [Offer]) -> Vec<(&'a Device, &'a Offer)> {
    let mut out: Vec<(&Device, &Offer)> = vec![];
    for o in offers.iter().filter(|o| !o.id.is_empty() && !o.kind.eq_ignore_ascii_case("Extension")) {
        let id = o.id.to_lowercase(); let Some(d) = pc.devices.iter().find(|d| d.date.is_some() && d.id.to_lowercase().starts_with(&id)) else { continue }; if d.date.is_none_or(|x| o.date <= x) { continue; }
        match out.iter_mut().find(|(b, _)| std::ptr::eq(*b, d)) { Some(b) => if o.date > b.1.date { b.1 = o; }, None => out.push((d, o)) }
    }
    out
}
fn maker_page(s: &str) -> Option<(&'static str, &'static str)> {
    let s = s.to_lowercase(); let has = |w: &[&str]| w.iter().any(|x| s.contains(x));
    if has(&["nvidia"]) { Some(("NVIDIA", "https://www.nvidia.com/drivers/")) } else if has(&["amd", "radeon", "advanced micro"]) { Some(("AMD", "https://www.amd.com/en/support/download/drivers.html")) } else if has(&["intel"]) { Some(("Intel", "https://www.intel.com/content/www/us/en/download-center/home.html")) } else { None }
}

/// A plugged-in device from a maker known for RGB lighting.
#[derive(Clone, Debug, PartialEq)]
pub struct Gear { pub maker: &'static str, pub name: String, pub maker_id: u16, pub model_id: u16 }
impl Gear {
    pub fn is(&self, device_id: &str) -> bool { let d = device_id.to_uppercase(); d.contains(&format!("VID_{:04X}", self.maker_id)) && d.contains(&format!("PID_{:04X}", self.model_id)) }
    pub fn label(&self) -> String { if self.name.starts_with(self.maker) { self.name.clone() } else { format!("{} {}", self.maker, self.name) } }
}
const MAKERS: &[(u16, &str)] = &[(0x046D, "Logitech"), (0x1532, "Razer"), (0x1B1C, "Corsair"), (0x1038, "SteelSeries"), (0x0951, "HyperX"), (0x03F0, "HP or HyperX"), (0x0B05, "ASUS"), (0x1462, "MSI"), (0x0DB0, "MSI"), (0x1E71, "NZXT"), (0x2516, "Cooler Master"), (0x264A, "Thermaltake"), (0x0CF2, "Lian Li"), (0x3633, "DeepCool"),
    (0x26CE, "ASRock"), (0x1044, "Gigabyte"), (0x0414, "Gigabyte"), (0x187C, "Alienware"), (0x1E7D, "Roccat"), (0x3434, "Keychron"), (0x31E3, "Wooting"), (0x048D, "ITE (built-in lights)")];
const NO_LIGHTS: &[&str] = &["receiver", "webcam", "camera", "dongle", "hub", "storage", "card reader", "unifying", "printer", "laserjet", "officejet", "deskjet"];

pub fn light_gear(usb: &[Usb]) -> Vec<Gear> {
    let mut out: Vec<Gear> = vec![]; let mut done = BTreeSet::new();
    for u in usb { let Some((_, maker)) = MAKERS.iter().find(|m| m.0 == u.maker) else { continue }; if !done.insert((u.maker, u.model)) { continue; }
        let mut names: Vec<&str> = vec![]; for x in usb.iter().filter(|x| (x.maker, x.model) == (u.maker, u.model) && !x.name.is_empty() && !x.name.starts_with("USB ") && !x.name.starts_with("HID")) { if !names.contains(&x.name.as_str()) { names.push(&x.name); } }
        let named = !names.is_empty(); names.retain(|n| { let n = n.to_lowercase(); !NO_LIGHTS.iter().any(|x| n.contains(x)) }); if named && names.is_empty() { continue; }
        let names = if named { names.into_iter().map(String::from).collect() } else { vec![format!("{maker} device")] }; out.extend(names.into_iter().map(|name| Gear { maker, name, maker_id: u.maker, model_id: u.model })); }
    out
}
/// Plain text to read or paste into a problem report. Names and versions only.
pub fn report(pc: &Pc, tips: &[Tip]) -> String {
    let mut s = format!("{}\n{}\n{}, {} threads, {:.0} GB memory, {}\n\nWhat to do\n", pc.title(), pc.system, pc.processor, pc.threads, pc.memory_gb, if pc.battery { "battery" } else { "no battery" });
    for t in tips { _ = writeln!(s, "  {} {}: {}", match t.level { Level::Good => "[ok]", Level::Look => "[look]", Level::Fix => "[fix]" }, t.title, t.text); }
    s.push_str("\nDevices\n"); for d in pc.main_devices() { _ = writeln!(s, "  {}: {}{}{}", d.part.name(), d.name, d.driver.as_ref().map_or_else(String::new, |v| format!(", driver {v}")), d.date.map_or_else(String::new, |x| format!(", {}-{:02}-{:02}", x.year, x.month, x.day))); }
    s.push_str("\nMay have lights\n"); let g = light_gear(&pc.usb); for x in &g { _ = writeln!(s, "  {} ({:04X}:{:04X})", x.label(), x.maker_id, x.model_id); } if g.is_empty() { s.push_str("  None found over USB\n"); } s
}
