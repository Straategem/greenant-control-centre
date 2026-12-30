//! Windows: its own power, screen, battery, registry and counter functions.
// SAFETY for this file: Windows' own functions, declared as its headers do (the two "overlay" power calls are undocumented), with sizes passed alongside every buffer and every handle closed.
use crate::{Battery, Can, Drive, Graphics, Startup, programs, run::run, sensors::Own};
use greenant_core::{battery::Health, engine::Machine, mode::Mode, pc::{Date, Device, Offer, Os, Part, Pc, Usb, tidy}, settings::BALANCED_PLAN};
use std::{cell::RefCell, collections::HashMap, ffi::c_void, mem::{size_of, zeroed}, path::{Path, PathBuf}, ptr::{null, null_mut}};
use windows::core::GUID;
use windows_registry::{CURRENT_USER, Key, LOCAL_MACHINE, Type};
use wmi::{Variant, WMIConnection};

const BATTERY_PLAN: &str = "6b7c5a1e-0f52-4a0e-8b1d-4752414e5401"; // GreenAnt's own plan. Yours are never edited
const EFFICIENT: GUID = GUID::from_u128(0x961cc777_2547_4f9d_8174_7d86181b8a7a);
const BEST: GUID = GUID::from_u128(0xded574b5_45a0_4f42_8737_46345c09c238);
const DISPLAY_CLASS: &str = "{4d36e968-e325-11ce-bfc1-08002be10318}";
fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain([0]).collect() }
fn text(b: &[u16]) -> String { String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(b.len())]) }
fn list(b: &[u16]) -> Vec<String> { b.split(|c| *c == 0).filter(|s| !s.is_empty()).map(String::from_utf16_lossy).collect() }

// ---- questions to Windows' own management service ----
type Row = HashMap<String, Variant>;
thread_local! { static WMI: RefCell<HashMap<&'static str, WMIConnection>> = RefCell::new(HashMap::new()); }
fn with<T>(space: &'static str, f: impl FnOnce(&WMIConnection) -> Option<T>) -> Option<T> { WMI.with_borrow_mut(|m| { if !m.contains_key(space) { m.insert(space, WMIConnection::with_namespace_path(space).ok()?); } f(&m[space]) }) }
fn rows(space: &'static str, q: &str) -> Vec<Row> { with(space, |c| c.raw_query(q).ok()).unwrap_or_default() }
fn t(r: &Row, k: &str) -> String { match r.get(k) { Some(Variant::String(s)) => s.clone(), _ => String::new() } }
fn n(r: &Row, k: &str) -> f64 { match r.get(k) { Some(Variant::UI1(v)) => f64::from(*v), Some(Variant::UI2(v)) => f64::from(*v), Some(Variant::UI4(v)) => f64::from(*v), Some(Variant::UI8(v)) => *v as f64, Some(Variant::I2(v)) => f64::from(*v), Some(Variant::I4(v)) => f64::from(*v), Some(Variant::I8(v)) => *v as f64, Some(Variant::String(s)) => s.parse().unwrap_or(0.0), _ => 0.0 } }

// ---- power ----
#[link(name = "powrprof", kind = "raw-dylib")] unsafe extern "system" { fn PowerGetActiveScheme(root: *mut c_void, id: *mut *mut GUID) -> u32; fn PowerSetActiveScheme(root: *mut c_void, id: *const GUID) -> u32; fn PowerSetActiveOverlayScheme(id: GUID) -> u32; fn PowerGetEffectiveOverlayScheme(id: *mut GUID) -> u32; }
#[repr(C)] #[derive(Default)] struct PowerStatus { ac: u8, flag: u8, percent: u8, saver: u8, left: u32, full: u32 }
#[repr(C)] struct Throttle { version: u32, control: u32, state: u32 }
#[link(name = "kernel32", kind = "raw-dylib")] unsafe extern "system" {
    fn LocalFree(p: *mut c_void) -> *mut c_void; fn GetSystemPowerStatus(s: *mut PowerStatus) -> i32; fn OpenProcess(access: u32, inherit: i32, id: u32) -> *mut c_void; fn CloseHandle(h: *mut c_void) -> i32; fn SetProcessInformation(h: *mut c_void, class: i32, s: *const Throttle, size: u32) -> i32;
    fn DeviceIoControl(h: *mut c_void, code: u32, i: *const c_void, il: u32, o: *mut c_void, ol: u32, got: *mut u32, ov: *mut c_void) -> i32;
    fn GetSystemDirectoryW(b: *mut u16, n: u32) -> u32; fn GetDriveTypeW(root: *const u16) -> u32;
}
fn guid(s: &str) -> Option<GUID> { u128::from_str_radix(&s.replace('-', ""), 16).ok().filter(|_| s.len() == 36).map(GUID::from_u128) }
fn powercfg(args: &[&str]) -> Option<String> { run(&(system() + "\\powercfg.exe"), args) }
/// Asked of Windows itself, because any program can change the environment variables.
fn system() -> String { let mut b = [0u16; 260]; let n = unsafe { GetSystemDirectoryW(b.as_mut_ptr(), 260) } as usize; if n == 0 || n >= 260 { "C:\\Windows\\System32".into() } else { text(&b[..n]) } }
/// Looking at a file on another computer would make Windows connect to it, so only built-in drives are ever read.
pub fn is_local(file: &str) -> bool { let b = file.as_bytes(); b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && b[2] == b'\\' && unsafe { GetDriveTypeW(wide(&file[..3]).as_ptr()) } == 3 }
/// Creates the separate battery plan once.
fn make_battery_plan() -> bool {
    let g = BATTERY_PLAN; if powercfg(&["/list"]).is_some_and(|l| l.to_lowercase().contains(g)) { return true; } if powercfg(&["/duplicatescheme", BALANCED_PLAN, g]).is_none() { return false; }
    powercfg(&["/changename", g, "GreenAnt Battery Saver", "Used by GreenAnt Control Centre on battery"]);
    for (s, name, v) in [("SUB_PROCESSOR", "PERFBOOSTMODE", "0"), ("SUB_PROCESSOR", "PERFEPP", "90"), ("SUB_PROCESSOR", "PERFEPP1", "90"), ("SUB_PROCESSOR", "PROCTHROTTLEMIN", "5"), ("SUB_PROCESSOR", "SCHEDPOLICY", "4"), ("SUB_PROCESSOR", "SHORTSCHEDPOLICY", "4"), ("SUB_PCIEXPRESS", "ASPM", "2"), ("SUB_ENERGYSAVER", "ESBATTTHRESHOLD", "100"), ("SUB_ENERGYSAVER", "ESBRIGHTNESS", "100")] { powercfg(&["/setacvalueindex", g, s, name, v]); powercfg(&["/setdcvalueindex", g, s, name, v]); }
    powercfg(&["/setdcvalueindex", g, "SUB_VIDEO", "VIDEOIDLE", "180"]); powercfg(&["/setdcvalueindex", g, "SUB_SLEEP", "STANDBYIDLE", "600"]); true
}

// ---- screen ----
#[repr(C)] #[derive(Clone, Copy)] struct DisplayDevice { cb: u32, name: [u16; 32], text: [u16; 128], flags: u32, id: [u16; 128], key: [u16; 128] }
#[repr(C)] #[derive(Clone, Copy)] struct DevMode { device: [u16; 32], spec: u16, driver: u16, size: u16, extra: u16, fields: u32, x: i32, y: i32, orientation: u32, fixed: u32, colour: [i16; 5], form: [u16; 32], log: u16, bits: u32, width: u32, height: u32, flags: u32, hz: u32, rest: [u32; 8] }
#[link(name = "user32", kind = "raw-dylib")] unsafe extern "system" { fn EnumDisplayDevicesW(dev: *const u16, i: u32, d: *mut DisplayDevice, flags: u32) -> i32; fn EnumDisplaySettingsW(dev: *const u16, mode: u32, m: *mut DevMode) -> i32; fn ChangeDisplaySettingsExW(dev: *const u16, m: *const DevMode, w: *mut c_void, flags: u32, l: *const c_void) -> i32; }
fn device(on: *const u16, i: u32) -> Option<DisplayDevice> { unsafe { let mut d: DisplayDevice = zeroed(); d.cb = size_of::<DisplayDevice>() as u32; (EnumDisplayDevicesW(on, i, &mut d, 0) != 0).then_some(d) } }
fn mode(dev: &[u16], i: u32) -> Option<DevMode> { unsafe { let mut m: DevMode = zeroed(); m.size = size_of::<DevMode>() as u16; (EnumDisplaySettingsW(dev.as_ptr(), i, &mut m) != 0).then_some(m) } }
/// The built-in screen's name to Windows. 11 = embedded DisplayPort, 6 = LVDS, 0x80000000 = internal.
fn panel() -> Option<Vec<u16>> {
    let id = rows("root\\wmi", "SELECT InstanceName,VideoOutputTechnology FROM WmiMonitorConnectionParams").iter().find(|r| matches!(n(r, "VideoOutputTechnology") as i64 & 0xFFFF_FFFF, 11 | 6 | 0x8000_0000)).and_then(|r| t(r, "InstanceName").split('\\').nth(1).map(str::to_lowercase))?;
    for i in 0.. { let a = device(null(), i)?; if a.flags & 1 == 0 { continue; } for j in 0.. { let Some(m) = device(a.name.as_ptr(), j) else { break }; if text(&m.id).to_lowercase().contains(&id) { return Some(a.name.to_vec()); } } } None
}

#[derive(Default)] pub struct ThisPc;
impl Machine for ThisPc {
    fn current_mode(&self) -> Mode { let mut g = GUID::zeroed(); if unsafe { PowerGetEffectiveOverlayScheme(&mut g) } != 0 { return Mode::Balanced; } if g == EFFICIENT { Mode::Quiet } else if g == BEST { Mode::Performance } else { Mode::Balanced } }
    fn set_mode(&self, m: Mode) -> bool { unsafe { PowerSetActiveOverlayScheme(match m { Mode::Quiet => EFFICIENT, Mode::Performance => BEST, _ => GUID::zeroed() }) == 0 } }
    fn plan(&self) -> Option<String> { unsafe { let mut p = null_mut(); if PowerGetActiveScheme(null_mut(), &mut p) != 0 || p.is_null() { return None; } let g = *p; LocalFree(p.cast()); Some(format!("{g:?}").to_lowercase()) } }
    fn set_plan(&self, p: &str) -> bool { guid(p).is_some_and(|g| unsafe { PowerSetActiveScheme(null_mut(), &g) == 0 }) }
    fn battery_plan(&self) -> Option<bool> { Some(make_battery_plan() && self.set_plan(BATTERY_PLAN)) }
    fn is_battery_plan(&self, p: &str) -> bool { p.eq_ignore_ascii_case(BATTERY_PLAN) }
    fn refresh(&self) -> Option<i32> { mode(&panel()?, u32::MAX).map(|m| m.hz as i32) }
    fn refresh_range(&self) -> Option<(i32, i32)> { let p = panel()?; let now = mode(&p, u32::MAX)?; let all: Vec<i32> = (0..).map_while(|i| mode(&p, i)).filter(|m| (m.width, m.height) == (now.width, now.height) && m.hz >= 60).map(|m| m.hz as i32).collect(); Some((*all.iter().min()?, *all.iter().max()?)) }
    fn set_refresh(&self, hz: i32) -> bool { let Some(p) = panel() else { return false }; let Some(mut m) = mode(&p, u32::MAX) else { return false }; if hz < 24 { return false; } if m.hz == hz as u32 { return true; } m.hz = hz as u32; m.fields = 0x40_0000;
        unsafe { ChangeDisplaySettingsExW(p.as_ptr(), &m, null_mut(), 2, null()) == 0 && ChangeDisplaySettingsExW(p.as_ptr(), &m, null_mut(), 0, null()) == 0 } } // a test first
    fn brightness(&self) -> Option<i32> { rows("root\\wmi", "SELECT CurrentBrightness FROM WmiMonitorBrightness").first().map(|r| n(r, "CurrentBrightness") as i32) }
    fn set_brightness(&self, percent: i32) -> bool {
        #[derive(serde::Deserialize)] struct WmiMonitorBrightnessMethods { #[serde(rename = "__Path")] path: String }
        #[derive(serde::Serialize)] #[allow(non_snake_case)] struct To { Timeout: u32, Brightness: u8 }
        with("root\\wmi", |c| { let m: Vec<WmiMonitorBrightnessMethods> = c.query().ok()?; c.exec_instance_method::<WmiMonitorBrightnessMethods, ()>(&m.first()?.path, "WmiSetBrightness", To { Timeout: 1, Brightness: percent.clamp(5, 100) as u8 }).ok() }).is_some()
    }
    /// Windows' "efficiency mode": the program keeps running, on slower, cheaper processor settings.
    fn calm(&self, apps: &[String], on: bool) -> usize { programs::ids(apps).into_iter().filter(|p| unsafe { let h = OpenProcess(0x200, 0, *p); if h.is_null() { return false; } let s = Throttle { version: 1, control: u32::from(on), state: u32::from(on) }; let ok = SetProcessInformation(h, 4, &s, 12) != 0; CloseHandle(h); ok }).count() }
}
pub fn can() -> Can { Can { modes: true, refresh: ThisPc.refresh_range().is_some_and(|(a, b)| a < b), brightness: ThisPc.brightness().is_some(), calm: true } }

// ---- battery, straight from its driver ----
#[link(name = "cfgmgr32", kind = "raw-dylib")] unsafe extern "system" {
    fn CM_Get_Device_Interface_List_SizeW(n: *mut u32, class: *const GUID, dev: *const u16, flags: u32) -> u32; fn CM_Get_Device_Interface_ListW(class: *const GUID, dev: *const u16, b: *mut u16, n: u32, flags: u32) -> u32;
    fn CM_Get_Device_ID_List_SizeW(n: *mut u32, filter: *const u16, flags: u32) -> u32; fn CM_Get_Device_ID_ListW(filter: *const u16, b: *mut u16, n: u32, flags: u32) -> u32; fn CM_Locate_DevNodeW(node: *mut u32, id: *const u16, flags: u32) -> u32;
    fn CM_Get_DevNode_PropertyW(node: u32, key: *const PropKey, kind: *mut u32, b: *mut u8, n: *mut u32, flags: u32) -> u32;
}
#[repr(C)] struct PropKey { set: GUID, id: u32 }
#[repr(C)] #[derive(Default)] struct BatteryInfo { can: u32, tech: u32, chemistry: u32, design: u32, full: u32, alert1: u32, alert2: u32, bias: u32, cycles: u32 }
#[repr(C)] #[derive(Default)] struct BatteryNow { state: u32, capacity: u32, volts: u32, rate: i32 }
fn ask<I, O: Default>(f: &std::fs::File, code: u32, i: &I) -> Option<O> { use std::os::windows::io::AsRawHandle; let mut o = O::default(); let mut got = 0; (unsafe { DeviceIoControl(f.as_raw_handle(), code, (i as *const I).cast(), size_of::<I>() as u32, (&mut o as *mut O).cast(), size_of::<O>() as u32, &mut got, null_mut()) } != 0).then_some(o) }
fn batteries() -> Vec<(BatteryInfo, Option<BatteryNow>)> {
    let class = GUID::from_u128(0x72631e54_78a4_11d0_bcf7_00aa00b7b32a); let mut size = 0; if unsafe { CM_Get_Device_Interface_List_SizeW(&mut size, &class, null(), 0) } != 0 { return vec![]; } let mut b = vec![0; size as usize]; if unsafe { CM_Get_Device_Interface_ListW(&class, null(), b.as_mut_ptr(), size, 0) } != 0 { return vec![]; }
    list(&b).iter().filter_map(|p| { let f = std::fs::OpenOptions::new().read(true).write(true).open(p).ok()?; let tag: u32 = ask(&f, 0x294040, &0u32).filter(|t| *t != 0)?; let info: BatteryInfo = ask(&f, 0x294044, &[tag, 0, 0])?;
        (info.can & 0x4000_0000 == 0 && !matches!(info.design, 0 | u32::MAX) && !matches!(info.full, 0 | u32::MAX)).then(|| { let now = ask(&f, 0x29404C, &[tag, 0, 0, 0, 0]); (info, now) }) }).collect() // some report in relative units, which can't be compared
}
pub fn battery_health() -> Option<Health> { let all = batteries(); (!all.is_empty()).then(|| Health { design_wh: all.iter().map(|b| f64::from(b.0.design)).sum::<f64>() / 1000.0, full_wh: all.iter().map(|b| f64::from(b.0.full)).sum::<f64>() / 1000.0, cycles: all.iter().map(|b| b.0.cycles.min(100_000)).max().unwrap_or(0) }) }
pub fn battery() -> Battery {
    let mut s = PowerStatus::default(); if unsafe { GetSystemPowerStatus(&mut s) } == 0 || s.flag != 255 && s.flag & 128 != 0 { return Battery::default(); } let on_ac = s.ac != 0; let mut b = Battery { on_ac, percent: (s.percent <= 100).then_some(i32::from(s.percent)), ..Default::default() };
    for (i, now) in batteries() { b.full_wh += f64::from(i.full) / 1000.0; if let Some(x) = now { if x.capacity != u32::MAX { b.remaining_wh += f64::from(x.capacity) / 1000.0; } if !on_ac && x.rate != i32::MIN && x.rate < 0 { b.watts += f64::from(-x.rate) / 1000.0; } } } b
}

// ---- graphics ----
/// From Plug and Play data, so looking never wakes the NVIDIA chip.
pub fn graphics() -> Graphics {
    let mut g = Graphics::default(); let class = wide(DISPLAY_CLASS); const PRESENT: u32 = 0x300; let mut size = 0; if unsafe { CM_Get_Device_ID_List_SizeW(&mut size, class.as_ptr(), PRESENT) } != 0 { return g; } let mut b = vec![0; size as usize]; if unsafe { CM_Get_Device_ID_ListW(class.as_ptr(), b.as_mut_ptr(), size, PRESENT) } != 0 { return g; }
    for id in list(&b) { if id.contains("VEN_8086") { g.low = Some("Intel"); } if id.contains("VEN_1002") { g.low = Some("AMD"); } if !id.contains("VEN_10DE") { continue; } g.nvidia = true;
        unsafe { let mut node = 0; if CM_Locate_DevNodeW(&mut node, wide(&id).as_ptr(), 0) != 0 { continue; } let key = PropKey { set: GUID::from_u128(0xa45c254e_df1c_4efd_8020_67d146a850e0), id: 32 }; let mut d = [0u8; 128]; let (mut len, mut kind) = (128, 0);
            if CM_Get_DevNode_PropertyW(node, &key, &mut kind, d.as_mut_ptr(), &mut len, 0) == 0 && len >= 8 { g.nvidia_asleep = i32::from_le_bytes([d[4], d[5], d[6], d[7]]) == 4; } } } // D3: asleep
    g
}

// ---- counters ----
#[link(name = "pdh", kind = "raw-dylib")] unsafe extern "system" { fn PdhOpenQueryW(src: *const u16, user: usize, q: *mut isize) -> u32; fn PdhAddEnglishCounterW(q: isize, path: *const u16, user: usize, c: *mut isize) -> u32; fn PdhCollectQueryData(q: isize) -> u32; fn PdhCloseQuery(q: isize) -> u32; fn PdhGetFormattedCounterArrayW(c: isize, fmt: u32, size: *mut u32, n: *mut u32, b: *mut c_void) -> u32; }
#[repr(C)] #[derive(Clone, Copy)] struct Value { status: u32, value: f64 }
#[repr(C)] #[derive(Clone, Copy)] struct Item { name: *const u16, v: Value }
struct Query { q: isize, c: Vec<isize> }
impl Query {
    fn new(paths: &[&str]) -> Query { unsafe { let mut q = 0; if PdhOpenQueryW(null(), 0, &mut q) != 0 { return Query { q: 0, c: vec![0; paths.len()] }; } Query { q, c: paths.iter().map(|p| { let mut c = 0; if PdhAddEnglishCounterW(q, wide(p).as_ptr(), 0, &mut c) == 0 { c } else { 0 } }).collect() } } }
    fn collect(&self) { if self.q != 0 { unsafe { PdhCollectQueryData(self.q); } } }
    fn values(&self, i: usize) -> Vec<(String, f64)> { unsafe {
        let (mut size, mut count) = (0, 0); if self.c[i] == 0 || PdhGetFormattedCounterArrayW(self.c[i], 0x200, &mut size, &mut count, null_mut()) != 0x8000_07D2 { return vec![]; } let mut b = vec![0u64; (size as usize).div_ceil(8)]; if PdhGetFormattedCounterArrayW(self.c[i], 0x200, &mut size, &mut count, b.as_mut_ptr().cast()) != 0 { return vec![]; }
        std::slice::from_raw_parts(b.as_ptr().cast::<Item>(), count as usize).iter().filter(|x| x.v.status <= 1).map(|x| (windows::core::PCWSTR(x.name).to_string().unwrap_or_default(), x.v.value)).collect() } } // names point into the buffer
}
impl Drop for Query { fn drop(&mut self) { if self.q != 0 { unsafe { PdhCloseQuery(self.q); } } } }
#[derive(Default)] pub struct Counters { q: Option<Query> }
impl Counters {
    pub fn read(&mut self) -> Own {
        let q = self.q.get_or_insert_with(|| Query::new(&["\\GPU Engine(*)\\Utilization Percentage", "\\PhysicalDisk(_Total)\\% Idle Time", "\\Energy Meter(*)\\Power"])); q.collect();
        // Every program on each engine added up, then the busiest engine, as Task Manager does
        let mut engines: HashMap<String, f64> = HashMap::new(); for (n, v) in q.values(0) { if let Some(i) = n.find("_luid") { *engines.entry(n[i..].into()).or_default() += v; } }
        Own { gpu: engines.into_values().reduce(f64::max), disk: q.values(1).first().map(|v| 100.0 - v.1), cpu_watts: q.values(2).iter().find(|v| v.0.to_lowercase().contains("package0_pkg")).map(|v| v.1 / 1000.0).filter(|w| *w > 0.0), ..Default::default() }
    }
}
#[derive(Clone, Debug, PartialEq)] pub struct OnNvidia { pub name: String, pub percent: f64, pub memory_mb: f64 }
/// Which programs are using the NVIDIA chip, without waking it.
#[derive(Default)] pub struct NvidiaApps { q: Option<Query> }
impl NvidiaApps {
    pub fn read(&mut self) -> Vec<OnNvidia> {
        let ids = luids(); if ids.is_empty() { return vec![]; } let q = self.q.get_or_insert_with(|| Query::new(&["\\GPU Engine(*)\\Utilization Percentage", "\\GPU Process Memory(*)\\Dedicated Usage"])); q.collect();
        let pid = |n: &str| { let l = n.to_lowercase(); if !ids.iter().any(|i| l.contains(i)) { return None; } l.strip_prefix("pid_")?.split('_').next()?.parse::<u32>().ok() }; let mut by: HashMap<u32, (f64, f64)> = HashMap::new();
        for (n, v) in q.values(0) { if let Some(p) = pid(&n) { let e = by.entry(p).or_default(); e.0 = e.0.max(v); } } for (n, v) in q.values(1) { if let Some(p) = pid(&n) { by.entry(p).or_default().1 += v / 1048576.0; } }
        let mut s = sysinfo::System::new(); s.refresh_processes_specifics(sysinfo::ProcessesToUpdate::All, true, sysinfo::ProcessRefreshKind::nothing()); let mut all: HashMap<String, (f64, f64)> = HashMap::new();
        for (p, (u, m)) in by { if u < 0.1 && m < 1.0 { continue; } let name = if p == 0 || p == 4 { "Windows".into() } else { let Some(x) = s.process(sysinfo::Pid::from_u32(p)) else { continue }; let n = programs::plain(&x.name().to_string_lossy()).to_string(); if matches!(n.to_lowercase().as_str(), "dwm" | "csrss" | "winlogon" | "system") { "Windows".into() } else { n } }; let e = all.entry(name).or_default(); e.0 += u; e.1 += m; }
        let mut v: Vec<_> = all.into_iter().map(|(name, (percent, memory_mb))| OnNvidia { name, percent, memory_mb }).collect(); v.sort_by(|a, b| b.percent.round().total_cmp(&a.percent.round()).then(b.memory_mb.total_cmp(&a.memory_mb))); v
    }
}
fn luids() -> Vec<String> { let Ok(k) = LOCAL_MACHINE.open("SOFTWARE\\Microsoft\\DirectX") else { return vec![] }; k.keys().into_iter().flatten().filter_map(|n| { let a = k.open(n).ok()?; if a.get_u32("VendorId").ok()? != 0x10DE { return None; } let id = a.get_u64("AdapterLuid").ok()?; Some(format!("luid_0x{:08x}_0x{:08x}", id >> 32, id & 0xFFFF_FFFF)) }).collect() }

// ---- scan ----
fn hidden(id: &str) -> bool { let i = id.to_uppercase(); i.starts_with("ROOT\\") || i.starts_with("SWD\\") || i.starts_with("BTH") } // paired Bluetooth devices often carry a person's name
pub fn part_of(class: &str) -> Part { match class.to_uppercase().as_str() { "DISPLAY" => Part::Graphics, "NET" => Part::Network, "BLUETOOTH" => Part::Bluetooth, "MEDIA" => Part::Sound, "SCSIADAPTER" | "HDC" => Part::Storage, _ => Part::Other } }
/// Windows' own fault codes. Switched off on purpose (22) and unplugged (45) aren't faults.
pub fn problem(code: i32) -> Option<String> { Some(match code { 0 | 22 | 45 => return None, 28 => "No driver is installed".into(), 10 | 43 => "Windows stopped it because it wasn't working".into(), 14 => "Needs a restart to work".into(), 1 | 18 | 31 | 37 | 39 | 52 => "Its driver isn't working".into(), c => format!("Windows reports a problem (code {c})") }) }
/// NVIDIA's own version is the last five digits of the one Windows shows: 32.0.15.7283 is 572.83.
pub fn version(name: &str, v: &str) -> String { let d = v.replace('.', ""); if name.contains("NVIDIA") && name.contains("GeForce") && d.len() >= 9 && d.bytes().all(|b| b.is_ascii_digit()) { let l = &d[d.len() - 5..]; format!("{}.{}", &l[..3], &l[3..]) } else { v.into() } }
pub fn usb_id(id: &str) -> Option<(u16, u16)> { let u = id.to_uppercase(); let at = |k: &str| u16::from_str_radix(u.get(u.find(k)? + 4..)?.get(..4)?, 16).ok(); Some((at("VID_")?, at("PID_")?)) }
pub fn scan() -> Pc {
    const CIM: &str = "root\\cimv2"; let first = |q: &str| rows(CIM, q).into_iter().next().unwrap_or_default(); let (sys, board, cpu, os) = (first("SELECT Manufacturer,Model,TotalPhysicalMemory FROM Win32_ComputerSystem"), first("SELECT Manufacturer,Product FROM Win32_BaseBoard"), first("SELECT Name FROM Win32_Processor"), first("SELECT Caption,BuildNumber FROM Win32_OperatingSystem"));
    let (mut maker, mut model) = (tidy(&t(&sys, "Manufacturer")), tidy(&t(&sys, "Model"))); if model.is_empty() { (maker, model) = (tidy(&t(&board, "Manufacturer")), tidy(&t(&board, "Product"))); } let (mut devices, mut usb) = (vec![], vec![]); // home-built computers
    for d in rows(CIM, "SELECT DeviceName,DeviceID,HardWareID,DeviceClass,DriverVersion,DriverDate,DriverProviderName FROM Win32_PnPSignedDriver") { let name = tidy(&t(&d, "DeviceName")); if name.is_empty() || hidden(&t(&d, "DeviceID")) { continue; } devices.push(Device { part: part_of(&t(&d, "DeviceClass")), maker: t(&d, "DriverProviderName"), id: t(&d, "HardWareID"), driver: Some(version(&name, &t(&d, "DriverVersion"))), date: Date::parse(&t(&d, "DriverDate")), problem: None, name }); }
    for d in rows(CIM, "SELECT Name,DeviceID,PNPClass,ConfigManagerErrorCode FROM Win32_PnPEntity") { let (id, name) = (t(&d, "DeviceID"), tidy(&t(&d, "Name"))); if let Some(u) = usb_id(&id) && !hidden(&id) { usb.push(Usb { maker: u.0, model: u.1, name: name.clone() }); }
        if let Some(p) = problem(n(&d, "ConfigManagerErrorCode") as i32) && !hidden(&id) { devices.push(Device { part: part_of(&t(&d, "PNPClass")), name: if name.is_empty() { "Unknown device".into() } else { name }, maker: String::new(), id, driver: None, date: None, problem: Some(p) }); } }
    Pc { os: Os::Windows, system: format!("{} (build {})", t(&os, "Caption").replace("Microsoft ", "").trim(), t(&os, "BuildNumber")), maker, model, processor: tidy(&t(&cpu, "Name")), threads: std::thread::available_parallelism().map_or(1, |n| n.get()), memory_gb: (n(&sys, "TotalPhysicalMemory") / f64::from(1 << 30)).round(), battery: battery().percent.is_some(), devices, usb }
}
/// The maker and model of the main board, which is how tested laptops are recognised.
pub fn board() -> (String, String) { LOCAL_MACHINE.open("HARDWARE\\DESCRIPTION\\System\\BIOS").map(|k| (k.get_string("BaseBoardManufacturer").unwrap_or_default(), k.get_string("BaseBoardProduct").unwrap_or_default())).unwrap_or_default() }
/// Asks the Windows Update that's built into Windows. GreenAnt never connects to anything itself.
pub fn driver_offers(online: bool) -> Option<Vec<Offer>> {
    use windows::{Win32::{Foundation::VARIANT_BOOL, System::{Com::{CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize}, UpdateAgent::{IUpdateSession, IWindowsDriverUpdate, UpdateSession}}}, core::{BSTR, Interface}};
    std::thread::spawn(move || unsafe { if CoInitializeEx(None, COINIT_MULTITHREADED).is_err() { return None; }
        let ask = || -> windows::core::Result<Vec<Offer>> { let s: IUpdateSession = CoCreateInstance(&UpdateSession, None, CLSCTX_ALL)?; s.SetClientApplicationID(&BSTR::from("GreenAnt"))?; let f = s.CreateUpdateSearcher()?; f.SetOnline(VARIANT_BOOL::from(online))?; let u = f.Search(&BSTR::from("IsInstalled=0 and Type='Driver'"))?.Updates()?; let mut v = vec![];
            for i in 0..u.Count()? { let d: IWindowsDriverUpdate = u.get_Item(i)?.cast()?; let since = d.DriverVerDate()?.max(0.0) as u64; v.push(Offer { id: d.DriverHardwareID()?.to_string(), name: d.DriverModel()?.to_string(), maker: d.DriverProvider()?.to_string(), date: Date::from_days(since.min(200_000) as i64 - 25_569), kind: d.DriverClass()?.to_string() }); } Ok(v) };
        let r = ask().ok(); CoUninitialize(); r }).join().ok()?
}
/// Windows' own word on each built-in drive. 1 = warning, 2 = unhealthy. Detailed wear figures need admin rights.
pub fn drives() -> Vec<Drive> { rows("root\\Microsoft\\Windows\\Storage", "SELECT FriendlyName,HealthStatus,BusType FROM MSFT_PhysicalDisk").iter().filter(|d| n(d, "BusType") != 7.0).map(|d| Drive { name: t(d, "FriendlyName").trim().to_string(), failing: match n(d, "HealthStatus") as i32 { 1 => Some(false), 2 => Some(true), _ => None } }).collect() }

// ---- before a graphics change ----
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)] pub enum LowDriver { #[default] None, Basic, Ready }
/// Other Windows installs, by drive. After a graphics change the computer may start one of these instead.
pub fn other_windows() -> Vec<String> { let mine = std::env::var("SystemDrive").unwrap_or("C:".into()).to_uppercase(); ('A'..='Z').map(|c| format!("{c}:")).filter(|d| *d != mine && is_local(&format!("{d}\\")) && Path::new(&format!("{d}\\Windows\\System32\\winload.efi")).is_file()).collect() }
/// Windows remembers the driver it last used for the Intel chip, even while the chip is switched off.
pub fn intel_driver() -> LowDriver { let Ok(pci) = LOCAL_MACHINE.open("SYSTEM\\CurrentControlSet\\Enum\\PCI") else { return LowDriver::None }; pci.keys().into_iter().flatten().filter(|n| n.to_uppercase().starts_with("VEN_8086")).filter_map(|n| pci.open(n).ok()).flat_map(|c| c.keys().map(|k| k.collect::<Vec<_>>()).unwrap_or_default().into_iter().filter_map(move |i| c.open(i).ok()).collect::<Vec<_>>()).filter(|k| k.get_string("ClassGUID").is_ok_and(|g| g.eq_ignore_ascii_case(DISPLAY_CLASS))).map(|k| if k.get_string("Service").is_ok_and(|s| !s.is_empty() && !s.eq_ignore_ascii_case("BasicDisplay")) { LowDriver::Ready } else { LowDriver::Basic }).max().unwrap_or_default() }

// ---- programs that start with Windows ----
const RUN: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run"; const APPROVED: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\";
/// Windows marks a switched-off entry with an odd first byte. No mark means on.
pub fn is_on(mark: Option<&[u8]>) -> bool { mark.and_then(<[u8]>::first).is_none_or(|b| b & 1 == 0) }
pub fn mark(on: bool, filetime: u64) -> [u8; 12] { let mut b = [0; 12]; b[0] = if on { 2 } else { 3 }; if !on { b[4..].copy_from_slice(&filetime.to_le_bytes()); } b }
fn state(root: &Key, place: &str, id: &str) -> Option<Vec<u8>> { root.open(format!("{APPROVED}{place}")).ok()?.get_value(id).ok().map(|v| v.to_vec()) }
pub fn startup_apps() -> Vec<Startup> {
    let mut all = vec![]; for (root, path, place, mine) in [(CURRENT_USER, RUN, "Run", true), (LOCAL_MACHINE, RUN, "Run", false), (LOCAL_MACHINE, "Software\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\Run", "Run32", false)] { let Ok(k) = root.open(path) else { continue }; for (id, v) in k.values().into_iter().flatten() { let cmd = String::try_from(v).unwrap_or_default(); if !id.is_empty() && !cmd.is_empty() { all.push(Startup { label: label(&id, &cmd), on: is_on(state(root, place, &id).as_deref()), mine, place: place.into(), id }); } } }
    for (root, dir, mine) in [(CURRENT_USER, "APPDATA", true), (LOCAL_MACHINE, "ProgramData", false)] { let Some(d) = std::env::var_os(dir) else { continue }; for f in std::fs::read_dir(PathBuf::from(d).join("Microsoft\\Windows\\Start Menu\\Programs\\Startup")).into_iter().flatten().flatten() { let id = f.file_name().to_string_lossy().into_owned(); if id.eq_ignore_ascii_case("desktop.ini") { continue; } all.push(Startup { label: Path::new(&id).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or(id.clone()), on: is_on(state(root, "StartupFolder", &id).as_deref()), mine, place: "StartupFolder".into(), id }); } } all
}
pub fn set_startup(a: &Startup, on: bool) -> bool { let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos() as u64 / 100 + 116_444_736_000_000_000); CURRENT_USER.create(format!("{APPROVED}{}", a.place)).is_ok_and(|k| k.set_bytes(&a.id, Type::Bytes, &mark(on, now)).is_ok()) && is_on(state(CURRENT_USER, &a.place, &a.id).as_deref()) == on }
/// The program in a command line.
pub fn exe_of(cmd: &str) -> Option<String> { let mut c = cmd.trim().to_string(); while let Some(a) = c.find('%') { let Some(b) = c[a + 1..].find('%') else { break }; let Ok(v) = std::env::var(&c[a + 1..a + 1 + b]) else { break }; if v.contains('%') { break; } c.replace_range(a..a + b + 2, &v); } if let Some(r) = c.strip_prefix('"') { return r.split_once('"').map(|x| x.0.to_string()).filter(|s| !s.is_empty()); } let i = c.to_ascii_lowercase().find(".exe")?; (i > 0).then(|| c[..i + 4].to_string()) }
#[link(name = "version", kind = "raw-dylib")] unsafe extern "system" { fn GetFileVersionInfoSizeW(f: *const u16, z: *mut u32) -> u32; fn GetFileVersionInfoW(f: *const u16, z: u32, n: u32, b: *mut c_void) -> i32; fn VerQueryValueW(b: *const c_void, sub: *const u16, p: *mut *const c_void, n: *mut u32) -> i32; }
/// Some entries have names like "GoogleChromeAutoLaunch_A822CA…", so prefer the program's own description.
fn label(id: &str, cmd: &str) -> String { exe_of(cmd).filter(|e| Path::new(e).file_stem().is_some_and(|s| !["rundll32", "cmd", "powershell", "pwsh", "wscript", "cscript", "mshta", "explorer"].contains(&s.to_string_lossy().to_lowercase().as_str()))).filter(|e| is_local(e)).and_then(|e| description(&e)).unwrap_or_else(|| id.into()) }
fn description(file: &str) -> Option<String> { unsafe {
    let f = wide(file); let size = GetFileVersionInfoSizeW(f.as_ptr(), null_mut()); if size == 0 { return None; } let mut b = vec![0u32; (size as usize).div_ceil(4)]; if GetFileVersionInfoW(f.as_ptr(), 0, size, b.as_mut_ptr().cast()) == 0 { return None; } let (mut p, mut len) = (null(), 0);
    let get = |k: &str, p: &mut *const c_void, len: &mut u32| VerQueryValueW(b.as_ptr().cast(), wide(k).as_ptr(), p, len) != 0 && *len > 0; if !get("\\VarFileInfo\\Translation", &mut p, &mut len) || len < 4 { return None; } let (l, c) = (*p.cast::<u16>(), *p.cast::<u16>().add(1));
    if !get(&format!("\\StringFileInfo\\{l:04x}{c:04x}\\FileDescription"), &mut p, &mut len) { return None; } let (start, end) = (b.as_ptr() as usize, b.as_ptr() as usize + b.len() * 4); if (p as usize) < start || (p as usize).checked_add(len as usize * 2).is_none_or(|e| e > end) { return None; } // never trust a length from the file itself
    let s = text(std::slice::from_raw_parts(p.cast::<u16>(), len as usize)).trim().to_string(); (1..=60).contains(&s.chars().count()).then_some(s) } }

#[link(name = "shell32", kind = "raw-dylib")] unsafe extern "system" { fn ShellExecuteW(w: *mut c_void, verb: *const u16, file: *const u16, args: *const u16, dir: *const u16, show: i32) -> isize; }
pub fn open(page: &'static str) -> bool { (page.starts_with("https://") || page.starts_with("ms-settings:")) && unsafe { ShellExecuteW(null_mut(), wide("open").as_ptr(), wide(page).as_ptr(), null(), null(), 1) } > 32 }

// ---- before a graphics change ----
#[link(name = "kernel32", kind = "raw-dylib")] unsafe extern "system" { fn GetVolumeInformationW(root: *const u16, name: *mut u16, len: u32, serial: *mut u32, max: *mut u32, flags: *mut u32, fs: *mut u16, fs_len: u32) -> i32; }
/// Other Windows installs, by drive, and whether Windows has a full driver for the Intel chip. It remembers the last one even while the chip is off.
pub fn switch_check() -> crate::Switch {
    let mine = system().chars().next().unwrap_or('C');
    let other_systems = ('A'..='Z').filter(|c| *c != mine).filter_map(|c| { let root = format!("{c}:\\"); if !is_local(&root) || !Path::new(&root).join("Windows\\System32\\winload.efi").is_file() { return None; }
        let mut b = [0u16; 64]; let ok = unsafe { GetVolumeInformationW(wide(&root).as_ptr(), b.as_mut_ptr(), 64, null_mut(), null_mut(), null_mut(), null_mut(), 0) } != 0; let label = text(&b); Some(if ok && !label.is_empty() { format!("{label} ({c}:)") } else { format!("{c}:") }) }).collect();
    let mut low_driver = None;
    if let Ok(pci) = LOCAL_MACHINE.open("SYSTEM\\CurrentControlSet\\Enum\\PCI") { for chip in pci.keys().into_iter().flatten().filter(|k| k.to_uppercase().starts_with("VEN_8086")) { let Ok(chip) = pci.open(&chip) else { continue };
        for i in chip.keys().into_iter().flatten() { let Ok(k) = chip.open(&i) else { continue }; if !k.get_string("ClassGUID").is_ok_and(|c| c.eq_ignore_ascii_case(DISPLAY_CLASS)) { continue; }
            let full = k.get_string("Service").is_ok_and(|s| !s.is_empty() && !s.eq_ignore_ascii_case("BasicDisplay")); low_driver = Some(full || low_driver == Some(true)); } } }
    crate::Switch { other_systems, low_driver }
}

// ---- notifications ----
#[repr(C)] struct NotifyIcon { size: u32, window: *mut c_void, id: u32, flags: u32, message: u32, icon: *mut c_void, tip: [u16; 128], state: u32, mask: u32, info: [u16; 256], version: u32, title: [u16; 64], info_flags: u32, guid: GUID, big: *mut c_void }
#[link(name = "shell32", kind = "raw-dylib")] unsafe extern "system" { fn Shell_NotifyIconW(what: u32, d: *mut NotifyIcon) -> i32; }
#[link(name = "user32", kind = "raw-dylib")] unsafe extern "system" { fn CreateWindowExW(ex: u32, class: *const u16, name: *const u16, style: u32, x: i32, y: i32, w: i32, h: i32, parent: *mut c_void, menu: *mut c_void, inst: *mut c_void, p: *mut c_void) -> *mut c_void; fn DestroyWindow(w: *mut c_void) -> i32; fn LoadIconW(inst: *mut c_void, name: usize) -> *mut c_void; }
#[link(name = "kernel32", kind = "raw-dylib")] unsafe extern "system" { fn GetModuleHandleW(name: *const u16) -> *mut c_void; }
/// Shows a Windows notification for a few seconds. Call it on a thread of its own.
pub fn notify(text: &str) -> bool {
    unsafe {
        let w = CreateWindowExW(0, wide("STATIC").as_ptr(), null(), 0, 0, 0, 0, 0, -3isize as *mut c_void, null_mut(), null_mut(), null_mut()); if w.is_null() { return false; } // a window only for messages, never seen
        let mut d: NotifyIcon = zeroed(); d.size = size_of::<NotifyIcon>() as u32; d.window = w; d.id = 1; d.flags = 2 | 4 | 0x10; let own = LoadIconW(GetModuleHandleW(null()), 1); d.icon = if own.is_null() { LoadIconW(null_mut(), 32516) } else { own };
        let put = |to: &mut [u16], s: &str| { let n = to.len() - 1; for (a, b) in to[..n].iter_mut().zip(s.encode_utf16()) { *a = b; } }; put(&mut d.tip, "GreenAnt"); put(&mut d.title, "GreenAnt"); put(&mut d.info, text);
        let ok = Shell_NotifyIconW(0, &mut d) != 0; if ok { std::thread::sleep(std::time::Duration::from_secs(8)); Shell_NotifyIconW(2, &mut d); } DestroyWindow(w); ok
    }
}
