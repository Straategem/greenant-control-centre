//! Finds lights and changes their colour. Nothing is saved to a device's own memory.
use greenant_core::follow::Rgb;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind { LaptopKeyboard, LaptopBar, Keyboard, Mouse, Headset, Controller, Computer, Strip }
/// `needs_focus`: the system only lets the program in front change it.
#[derive(Clone, Debug, PartialEq)]
pub struct Light { pub id: String, pub name: String, pub kind: Kind, pub needs_focus: bool }

pub fn kind_of(name: &str) -> Kind {
    let n = name.to_lowercase(); let has = |w: &[&str]| w.iter().any(|w| n.contains(w));
    if has(&["keyboard", "kbd", " tkl", "keypad"]) { Kind::Keyboard } else if has(&["headset", "headphone"]) { Kind::Headset } else if has(&["mouse"]) { Kind::Mouse } else if has(&["controller", "gamepad"]) { Kind::Controller } else if has(&["strip", "lamp", "light bar", "bulb"]) { Kind::Strip } else { Kind::Computer }
}
/// The commands for the ITE keyboard chip: per-key mode at a brightness, then six rows of blue, green and red.
pub fn keyboard_row(c: Rgb) -> [u8; 65] { let mut r = [0; 65]; r[2..23].fill(c.2); r[23..44].fill(c.1); r[44..65].fill(c.0); r }

#[cfg(target_os = "linux")] pub use leds::Lights;
#[cfg(windows)] pub use win::Lights;
/// macOS gives programs no way to set these.
#[cfg(target_os = "macos")] #[derive(Default)] pub struct Lights;
#[cfg(target_os = "macos")] impl Lights { pub fn find(&mut self) -> Vec<Light> { vec![] } pub fn set(&mut self, _: &str, _: Rgb, _: i32, _: bool) -> Result<(), String> { Err("macOS doesn't let programs change this light".into()) } }

/// Colour lights the Linux kernel already controls. Many systems only let an admin change them, so only the ones you can change are listed.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub mod leds {
    use super::*;
    use std::{fs, path::PathBuf};
    pub struct Lights { pub root: PathBuf }
    impl Default for Lights { fn default() -> Self { Lights { root: "/sys/class/leds".into() } } }
    impl Lights {
        pub fn find(&mut self) -> Vec<Light> {
            let mut v: Vec<Light> = fs::read_dir(&self.root).into_iter().flatten().flatten().filter_map(|d| { let id = d.file_name().into_string().ok()?; let p = d.path(); let can = |f: &str| fs::OpenOptions::new().write(true).open(p.join(f)).is_ok(); (can("multi_intensity") && can("brightness")).then(|| { let laptop = id.contains("kbd_backlight"); Light { name: if laptop { "Laptop keyboard".into() } else { id.replace([':', '_'], " ").trim().to_string() }, kind: if laptop { Kind::LaptopKeyboard } else { kind_of(&id) }, needs_focus: false, id } }) }).collect();
            v.sort_by(|a, b| a.id.cmp(&b.id)); v
        }
        pub fn set(&mut self, id: &str, c: Rgb, percent: i32, _keep: bool) -> Result<(), String> {
            if id.is_empty() || id == "." || id == ".." || id.contains(['/', '\0']) { return Err("that isn't a light".into()); }
            let p = self.root.join(id); let read = |f: &str| fs::read_to_string(p.join(f)).unwrap_or_default(); let max: i64 = read("max_brightness").trim().parse().unwrap_or(255);
            let parts: Vec<String> = read("multi_index").split_whitespace().map(|n| match n { "red" => c.0, "green" => c.1, "blue" => c.2, _ => 0 }.to_string()).collect(); if parts.is_empty() { return Err("that light has no colours".into()); }
            fs::write(p.join("multi_intensity"), parts.join(" ")).and_then(|()| fs::write(p.join("brightness"), (max * i64::from(percent.clamp(0, 100)) / 100).to_string())).map_err(|e| e.to_string())
        }
    }
}

#[cfg(windows)]
mod win {
    use super::*;
    use std::{collections::HashMap, ffi::c_void, fs::{File, OpenOptions}, io::Write, os::windows::{fs::OpenOptionsExt, io::AsRawHandle}, ptr::null};
    use windows::{Devices::{Enumeration::DeviceInformation, Lights::{LampArray, LampArrayKind}}, UI::Color, core::{GUID, HSTRING}};
    #[repr(C)] #[derive(Default)] struct Caps { usage: u16, page: u16, input: u16, output: u16, feature: u16, rest: [u16; 27] }
    #[link(name = "hid", kind = "raw-dylib")] unsafe extern "system" { fn HidD_GetHidGuid(g: *mut GUID); fn HidD_GetPreparsedData(h: *mut c_void, d: *mut isize) -> u8; fn HidD_FreePreparsedData(d: isize) -> u8; fn HidP_GetCaps(d: isize, c: *mut Caps) -> i32; fn HidD_SetFeature(h: *mut c_void, b: *const u8, n: u32) -> u8; }
    #[link(name = "cfgmgr32", kind = "raw-dylib")] unsafe extern "system" { fn CM_Get_Device_Interface_List_SizeW(n: *mut u32, g: *const GUID, d: *const u16, f: u32) -> u32; fn CM_Get_Device_Interface_ListW(g: *const GUID, d: *const u16, b: *mut u16, n: u32, f: u32) -> u32; }

    /// Any device that supports Windows Dynamic Lighting, and the ITE light chips built into many Uniwill/Tongfang laptops.
    #[derive(Default)] pub struct Lights { arrays: HashMap<String, LampArray>, built_in: HashMap<String, bool> }
    impl Lights {
        pub fn find(&mut self) -> Vec<Light> {
            self.built_in = built_in(); let mut v: Vec<Light> = self.built_in.iter().map(|(id, key)| Light { id: id.clone(), name: if *key { "Laptop keyboard" } else { "Laptop light bar" }.into(), kind: if *key { Kind::LaptopKeyboard } else { Kind::LaptopBar }, needs_focus: false }).collect();
            let mut seen = HashMap::new(); for (id, name) in dynamic().unwrap_or_default() { let a = match self.arrays.remove(&id) { Some(a) => a, None => match LampArray::FromIdAsync(&HSTRING::from(&id)).and_then(|o| o.join()) { Ok(a) => a, Err(_) => continue } };
                let kind = match a.LampArrayKind() { Ok(LampArrayKind::Keyboard) => Kind::Keyboard, Ok(LampArrayKind::Mouse) => Kind::Mouse, Ok(LampArrayKind::GameController) => Kind::Controller, Ok(LampArrayKind::Chassis) => Kind::Computer, _ => kind_of(&name) }; v.push(Light { id: id.clone(), name, kind, needs_focus: true }); seen.insert(id, a); }
            self.arrays = seen; v.sort_by(|a, b| (a.needs_focus, &a.name).cmp(&(b.needs_focus, &b.name))); v
        }
        /// `keep` also saves it as the device's own colour in Windows, so it stays when GreenAnt isn't in front.
        pub fn set(&mut self, id: &str, c: Rgb, percent: i32, keep: bool) -> Result<(), String> {
            let percent = percent.clamp(0, 100);
            if let Some(key) = self.built_in.get(id) { return if *key { keyboard(id, c, percent as u8) } else { bar(id, c, percent as u8) }.map_err(|e| e.to_string()); }
            let a = self.arrays.get(id).ok_or("it isn't connected")?; a.SetBrightnessLevel(f64::from(percent) / 100.0).and_then(|()| a.SetColor(Color { A: 255, R: c.0, G: c.1, B: c.2 })).map_err(|e| e.message().to_string())?;
            if keep { remember(id, c, percent as u32); } Ok(())
        }
    }
    fn dynamic() -> windows::core::Result<Vec<(String, String)>> { let all = DeviceInformation::FindAllAsyncAqsFilter(&LampArray::GetDeviceSelector()?)?.join()?; (0..all.Size()?).map(|i| { let d = all.GetAt(i)?; Ok((d.Id()?.to_string(), d.Name()?.to_string())) }).collect() }
    fn remember(id: &str, c: Rgb, percent: u32) {
        let key = id.strip_prefix(r"\\?\").unwrap_or(id); if key.contains('\\') { return; } let Ok(k) = windows_registry::CURRENT_USER.options().read().write().open(format!("Software\\Microsoft\\Lighting\\Devices\\{key}")) else { return };
        let _ = (k.set_u32("UseSystemAccentColor", 0), k.set_u32("EffectType", 0), k.set_u32("Brightness", percent), k.set_u32("Color", 0xFF00_0000 | u32::from(c.2) << 16 | u32::from(c.1) << 8 | u32::from(c.0)));
    }
    /// Device path, and whether it's the keyboard. SAFETY: Windows gives the size first, and each handle is closed by File.
    fn built_in() -> HashMap<String, bool> { unsafe {
        let (mut g, mut n) = (GUID::zeroed(), 0); HidD_GetHidGuid(&mut g); if CM_Get_Device_Interface_List_SizeW(&mut n, &g, null(), 0) != 0 { return HashMap::new(); } let mut b = vec![0u16; n as usize]; if CM_Get_Device_Interface_ListW(&g, null(), b.as_mut_ptr(), n, 0) != 0 { return HashMap::new(); }
        b.split(|c| *c == 0).filter(|s| !s.is_empty()).map(String::from_utf16_lossy).filter_map(|p| { let u = p.to_uppercase(); let key = u.contains("VID_048D&PID_600B"); if !key && !u.contains("VID_048D&PID_7001") { return None; } let h = OpenOptions::new().access_mode(0).share_mode(3).open(&p).ok()?; let mut d = 0; if HidD_GetPreparsedData(h.as_raw_handle(), &mut d) == 0 { return None; }
            let mut c = Caps::default(); let ok = HidP_GetCaps(d, &mut c) == 0x11_0000 && (c.page, c.feature, c.output) == (0xFF03, 9, 65); HidD_FreePreparsedData(d); ok.then_some((p, key)) }).collect() } }
    fn open(id: &str) -> std::io::Result<File> { OpenOptions::new().read(true).write(true).share_mode(3).open(id) }
    fn feature(h: &File, command: &[u8]) -> std::io::Result<()> { let mut f = [0u8; 9]; f[1..=command.len()].copy_from_slice(command); if unsafe { HidD_SetFeature(h.as_raw_handle(), f.as_ptr(), 9) } != 0 { Ok(()) } else { Err(std::io::Error::other("the light controller didn't accept the command")) } }
    fn bar(id: &str, c: Rgb, percent: u8) -> std::io::Result<()> { let h = open(id)?; feature(&h, &[0x14, 0, 1, c.0, c.1, c.2])?; feature(&h, &[0x08, 0x22, 1, 1, percent, 1]) }
    fn keyboard(id: &str, c: Rgb, percent: u8) -> std::io::Result<()> { let mut h = open(id)?; feature(&h, &[0x08, 0x02, 0x33, 0, percent / 2])?; for n in 0..6 { feature(&h, &[0x16, 0, n])?; h.write_all(&keyboard_row(c))?; } Ok(()) }
}
