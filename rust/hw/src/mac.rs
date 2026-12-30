//! macOS: the tools and libraries that come with it. The parts that read text are tested on every system.
use crate::{Battery, Drive};
use greenant_core::{battery::Health, pc::{Device, Os, Part, Pc, Usb, tidy}};
use serde_json::Value;

/// "key" = value, as ioreg prints it.
pub fn ioreg<'a>(text: &'a str, key: &str) -> Option<&'a str> { let k = format!("\"{key}\" = "); text.lines().find_map(|l| l.trim_start_matches([' ', '|']).strip_prefix(&k)).map(str::trim) }
/// Negative numbers are printed as very large ones.
fn whole(text: &str, key: &str) -> Option<f64> { let v = ioreg(text, key)?; v.parse::<i64>().ok().or_else(|| v.parse::<u64>().ok().map(|u| u as i64)).map(|n| n as f64) }
pub fn battery_from(t: &str) -> Battery {
    if ioreg(t, "BatteryInstalled") != Some("Yes") { return Battery::default(); } let volts = whole(t, "Voltage").unwrap_or(0.0) / 1000.0; let on_ac = ioreg(t, "ExternalConnected") != Some("No");
    let raw = |a: &str, b: &str| whole(t, a).or_else(|| whole(t, b)).unwrap_or(0.0) * volts / 1000.0; let amps = whole(t, "InstantAmperage").or_else(|| whole(t, "Amperage")).unwrap_or(0.0) / 1000.0;
    let percent = whole(t, "CurrentCapacity").zip(whole(t, "MaxCapacity")).filter(|m| m.1 > 0.0).map(|(c, m)| (100.0 * c / m).round().clamp(0.0, 100.0) as i32);
    Battery { on_ac, percent, watts: if on_ac { 0.0 } else { (-amps * volts).max(0.0) }, remaining_wh: raw("AppleRawCurrentCapacity", "CurrentCapacity"), full_wh: raw("AppleRawMaxCapacity", "MaxCapacity") }
}
pub fn health_from(t: &str) -> Option<Health> { let volts = whole(t, "Voltage")? / 1000.0; let (full, design) = (whole(t, "AppleRawMaxCapacity")?, whole(t, "DesignCapacity")?); (full > 0.0 && design > 0.0).then(|| Health { design_wh: design * volts / 1000.0, full_wh: full * volts / 1000.0, cycles: whole(t, "CycleCount").unwrap_or(0.0).max(0.0) as u32 }) }
/// How busy the graphics chip is, from `"Device Utilization %"=12` in the middle of a long line.
pub fn gpu_from(t: &str) -> Option<f64> { t.match_indices("\"Device Utilization %\"=").filter_map(|(i, k)| t[i + k.len()..].split(|c: char| !c.is_ascii_digit()).next()?.parse().ok()).reduce(f64::max) }
fn text(v: &Value, k: &str) -> String { v[k].as_str().unwrap_or("").to_string() }
/// "0x046d  (Logitech Inc.)"
fn id(s: &str) -> u16 { s.strip_prefix("0x").map(|h| h.chars().take_while(char::is_ascii_hexdigit).collect::<String>()).and_then(|h| u16::from_str_radix(&h, 16).ok()).unwrap_or(0) }
fn walk(e: &Value, all: &mut Vec<Usb>) { let v = id(&(text(e, "vendor_id") + &text(e, "USBDeviceKeyVendorID"))); if v != 0 { all.push(Usb { maker: v, model: id(&(text(e, "product_id") + &text(e, "USBDeviceKeyProductID"))), name: text(e, "_name") }); } for c in e["_items"].as_array().into_iter().flatten() { walk(c, all); } }
pub fn scan_from(json: &str, model: &str, cpu: &str, bytes: f64, version: &str, battery: bool) -> Pc {
    let top: Value = serde_json::from_str(json).unwrap_or(Value::Null); let list = |k: &str| top[k].as_array().cloned().unwrap_or_default(); let nice = list("SPHardwareDataType").first().map(|h| text(h, "machine_name")).unwrap_or_default(); let mut usb = vec![];
    let devices = list("SPDisplaysDataType").iter().map(|g| { let n = text(g, "sppci_model"); Device { part: Part::Graphics, name: if n.is_empty() { text(g, "_name") } else { n }, maker: "Apple".into(), id: text(g, "spdisplays_device-id"), driver: Some(format!("part of macOS {version}")), date: None, problem: None } }).collect();
    for k in ["SPUSBDataType", "SPUSBHostDataType"] { for u in list(k) { walk(&u, &mut usb); } }
    Pc { os: Os::Mac, system: format!("macOS {version}"), maker: "Apple".into(), model: if nice.is_empty() { model.into() } else { format!("{nice} ({model})") }, processor: tidy(cpu), threads: std::thread::available_parallelism().map_or(1, |n| n.get()), memory_gb: (bytes / f64::from(1 << 30)).round(), battery, devices, usb }
}
pub fn drives_from(json: &str) -> Vec<Drive> { let top: Value = serde_json::from_str(json).unwrap_or(Value::Null); let mut v = vec![]; for k in ["SPNVMeDataType", "SPSerialATADataType"] { for c in top[k].as_array().into_iter().flatten() { for d in c["_items"].as_array().into_iter().flatten() { let s = text(d, "smart_status"); if !s.is_empty() { v.push(Drive { name: tidy(&text(d, "_name")), failing: (s == "Failing").then_some(true) }); } } } } v }

#[cfg(target_os = "macos")] pub use real::*;
#[cfg(target_os = "macos")]
mod real {
    use super::*;
    use crate::{Can, Graphics, Startup, programs, run::run, sensors::Own};
    use greenant_core::{engine::Machine, mode::Mode, pc::Offer};
    use std::{ffi::c_void, path::Path, ptr::null};
    const IOREG: &str = "/usr/sbin/ioreg";
    fn power() -> String { run(IOREG, &["-r", "-n", "AppleSmartBattery", "-w0"]).unwrap_or_default() }
    pub fn battery() -> Battery { battery_from(&power()) }
    pub fn battery_health() -> Option<Health> { health_from(&power()) }
    pub fn graphics() -> Graphics { Graphics::default() }
    pub fn scan() -> Pc { let ctl = |n: &str| run("/usr/sbin/sysctl", &["-n", n]).unwrap_or_default().trim().to_string(); scan_from(&run("/usr/sbin/system_profiler", &["-json", "-detailLevel", "mini", "SPHardwareDataType", "SPDisplaysDataType", "SPUSBDataType", "SPUSBHostDataType"]).unwrap_or_default(), &ctl("hw.model"), &ctl("machdep.cpu.brand_string"), ctl("hw.memsize").parse().unwrap_or(0.0), run("/usr/bin/sw_vers", &["-productVersion"]).unwrap_or_default().trim(), battery().percent.is_some()) }
    pub fn driver_offers(_: bool) -> Option<Vec<Offer>> { None } // drivers come with macOS
    pub fn drives() -> Vec<Drive> { drives_from(&run("/usr/sbin/system_profiler", &["-json", "SPNVMeDataType", "SPSerialATADataType"]).unwrap_or_default()) }
    pub fn startup_apps() -> Vec<Startup> { vec![] } // macOS keeps this list private, so the window links to Login Items in System Settings
    pub fn set_startup(_: &Startup, _: bool) -> bool { false }
    pub fn can() -> Can { Can { modes: false, refresh: ThisPc.refresh_range().is_some_and(|(a, b)| a < b), brightness: ThisPc.brightness().is_some(), calm: Path::new("/usr/sbin/taskpolicy").exists() } }
    #[derive(Default)] pub struct Counters;
    impl Counters { pub fn read(&mut self) -> Own { Own { gpu: run(IOREG, &["-r", "-d", "1", "-c", "IOAccelerator", "-w0"]).and_then(|t| gpu_from(&t)), ..Default::default() } } }

    #[link(name = "CoreGraphics", kind = "framework")] unsafe extern "C" {
        fn CGGetOnlineDisplayList(max: u32, ids: *mut u32, n: *mut u32) -> i32; fn CGDisplayIsBuiltin(d: u32) -> u32; fn CGDisplayCopyDisplayMode(d: u32) -> *const c_void; fn CGDisplayCopyAllDisplayModes(d: u32, o: *const c_void) -> *const c_void;
        fn CGDisplayModeGetRefreshRate(m: *const c_void) -> f64; fn CGDisplayModeGetWidth(m: *const c_void) -> usize; fn CGDisplayModeGetHeight(m: *const c_void) -> usize; fn CGDisplayModeGetPixelWidth(m: *const c_void) -> usize; fn CGDisplayModeIsUsableForDesktopGUI(m: *const c_void) -> bool; fn CGDisplaySetDisplayMode(d: u32, m: *const c_void, o: *const c_void) -> i32;
    }
    #[link(name = "CoreFoundation", kind = "framework")] unsafe extern "C" { fn CFArrayGetCount(a: *const c_void) -> isize; fn CFArrayGetValueAtIndex(a: *const c_void, i: isize) -> *const c_void; fn CFRelease(o: *const c_void); }
    struct Owned(*const c_void); impl Drop for Owned { fn drop(&mut self) { if !self.0.is_null() { /* SAFETY: we own one reference */ unsafe { CFRelease(self.0) } } } }
    // SAFETY for this block: Apple's public display functions, used as declared, with every copied object released.
    fn built_in() -> Option<u32> { unsafe { let mut ids = [0; 16]; let mut n = 0; if CGGetOnlineDisplayList(16, ids.as_mut_ptr(), &mut n) != 0 { return None; } ids[..n as usize].iter().copied().find(|d| CGDisplayIsBuiltin(*d) != 0) } }
    /// Calls `f` with each mode of the present size, and its rate.
    fn same_size(d: u32, mut f: impl FnMut(*const c_void, i32)) { unsafe { let now = Owned(CGDisplayCopyDisplayMode(d)); let all = Owned(CGDisplayCopyAllDisplayModes(d, null())); if now.0.is_null() || all.0.is_null() { return; } let size = |m| (CGDisplayModeGetWidth(m), CGDisplayModeGetHeight(m), CGDisplayModeGetPixelWidth(m));
        for i in 0..CFArrayGetCount(all.0) { let m = CFArrayGetValueAtIndex(all.0, i); if size(m) == size(now.0) && CGDisplayModeIsUsableForDesktopGUI(m) { f(m, CGDisplayModeGetRefreshRate(m).round() as i32); } } } }
    fn light<T>(name: &[u8], f: impl FnOnce(u32, libloading::Symbol<T>) -> Option<i32>) -> Option<i32> { let d = built_in()?; unsafe { let l = libloading::Library::new("/System/Library/PrivateFrameworks/DisplayServices.framework/DisplayServices").ok()?; f(d, l.get(name).ok()?) } }
    #[derive(Default)] pub struct ThisPc;
    impl Machine for ThisPc {
        fn current_mode(&self) -> Mode { Mode::Balanced }
        fn set_mode(&self, _: Mode) -> bool { true } // macOS manages this itself. The window doesn't offer modes here
        fn plan(&self) -> Option<String> { None } fn set_plan(&self, _: &str) -> bool { false } fn battery_plan(&self) -> Option<bool> { None } fn is_battery_plan(&self, _: &str) -> bool { false }
        fn refresh(&self) -> Option<i32> { let d = built_in()?; unsafe { let m = Owned(CGDisplayCopyDisplayMode(d)); if m.0.is_null() { return None; } Some(CGDisplayModeGetRefreshRate(m.0).round() as i32).filter(|r| *r > 0) } }
        fn refresh_range(&self) -> Option<(i32, i32)> { let mut v = vec![]; same_size(built_in()?, |_, r| if r >= 60 { v.push(r) }); Some((*v.iter().min()?, *v.iter().max()?)) }
        fn set_refresh(&self, hz: i32) -> bool { let Some(d) = built_in() else { return false }; if self.refresh() == Some(hz) { return true; } let mut ok = false; same_size(d, |m, r| if r == hz && !ok { ok = unsafe { CGDisplaySetDisplayMode(d, m, null()) } == 0 }); ok }
        fn brightness(&self) -> Option<i32> { light::<unsafe extern "C" fn(u32, *mut f32) -> i32>(b"DisplayServicesGetBrightness", |d, f| { let mut v = 0.0; (unsafe { f(d, &mut v) } == 0).then_some((v * 100.0).round() as i32) }) }
        fn set_brightness(&self, p: i32) -> bool { light::<unsafe extern "C" fn(u32, f32) -> i32>(b"DisplayServicesSetBrightness", |d, f| (unsafe { f(d, p.clamp(5, 100) as f32 / 100.0) } == 0).then_some(1)).is_some() }
        fn calm(&self, apps: &[String], on: bool) -> usize { programs::ids(apps).iter().filter(|p| run("/usr/sbin/taskpolicy", &[if on { "-b" } else { "-B" }, "-p", &p.to_string()]).is_some()).count() }
    }
}
