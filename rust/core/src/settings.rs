//! Your choices, in the same file format as earlier versions of GreenAnt, plus backups.
use crate::{follow::{Follow, Rgb}, games::{self, GameRule}, mode::Mode};
use serde::{Deserialize, Deserializer, Serialize, de::DeserializeOwned};
use serde_json::Value;
use std::{collections::{BTreeMap, HashSet}, fs, io::{self, Write}, path::Path};

pub const BALANCED_PLAN: &str = "381b4222-f694-41f0-9685-ff5bb260df2e";
pub const MAX_PROFILES: usize = 32;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct LightChoice { pub colour: String, pub brightness: i32 }
impl LightChoice { pub fn new(colour: &str, brightness: i32) -> Self { Self { colour: colour.into(), brightness } } }
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct GameLight { pub before: LightChoice, pub during: LightChoice }
pub type Lights = BTreeMap<String, LightChoice>;

/// Null, or something unreadable, becomes the default instead of losing every other setting.
pub fn or_default<'de, D: Deserializer<'de>, T: DeserializeOwned + Default>(d: D) -> Result<T, D::Error> { Ok(serde_json::from_value(Value::deserialize(d)?).unwrap_or_default()) }
/// Keeps the good entries of a list and drops the rest.
fn good_list<'de, D: Deserializer<'de>, T: DeserializeOwned>(d: D) -> Result<Vec<T>, D::Error> {
    Ok(match Value::deserialize(d)? { Value::Array(a) => a.into_iter().filter_map(|v| serde_json::from_value(v).ok()).collect(), _ => vec![] })
}
fn good_map<'de, D: Deserializer<'de>, T: DeserializeOwned>(d: D) -> Result<BTreeMap<String, T>, D::Error> { Ok(map_of(Value::deserialize(d)?)) }
fn map_of<T: DeserializeOwned>(v: Value) -> BTreeMap<String, T> { match v { Value::Object(o) => o.into_iter().filter_map(|(k, v)| Some((k, serde_json::from_value(v).ok()?))).collect(), _ => BTreeMap::new() } }
fn profiles<'de, D: Deserializer<'de>>(d: D) -> Result<BTreeMap<String, Lights>, D::Error> { Ok(map_of::<Value>(Value::deserialize(d)?).into_iter().map(|(k, v)| (k, map_of(v))).collect()) }
fn maybe_map<'de, D: Deserializer<'de>>(d: D) -> Result<Option<BTreeMap<String, GameLight>>, D::Error> { Ok(match Value::deserialize(d)? { v @ Value::Object(_) => Some(map_of(v)), _ => None }) }

/// How things were before the optimiser or an AI agent changed anything.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
pub struct Before { pub settings: Box<Settings>, pub mode: Option<Mode>, pub care: i32, pub fans_on: Option<bool>, pub cpu: Option<Vec<i32>>, pub gpu: Option<Vec<i32>> }
impl Default for Before { fn default() -> Self { Self { settings: Box::default(), mode: None, care: -1, fans_on: None, cpu: None, gpu: None } } }

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
pub struct Settings {
    #[serde(deserialize_with = "or_default")] pub selected: Option<Mode>,
    /// "Light", "Dark", or empty to follow the system.
    #[serde(deserialize_with = "or_default")] pub theme: String,
    pub auto_saver: bool, pub follow_button: bool, pub lower_refresh: bool, pub calm_background_apps: bool,
    /// Off unless you turn it on. It stays on this computer.
    pub keep_battery_history: bool,
    /// Processor watts for each mode, 0 = the laptop's own.
    #[serde(deserialize_with = "or_default")] pub watt_limits: Vec<i32>,
    /// Battery care to go back to after "charge fully once".
    pub care_after_full_charge: i32,
    pub charge_reminder: bool, pub health_warned: i32, pub battery_brightness: i32,
    #[serde(deserialize_with = "good_map")] pub lights: Lights,
    #[serde(deserialize_with = "profiles")] pub light_profiles: BTreeMap<String, Lights>,
    pub welcomed: bool, pub accepted_risk: bool,
    /// Whether the person has answered the full-control question, what they said, and whether their AI agent may use it.
    pub asked_control: bool, pub full_control: bool, pub agent: bool, #[serde(deserialize_with = "or_default")] pub before: Option<Before>, pub follow: Follow,
    #[serde(deserialize_with = "good_list")] pub games: Vec<GameRule>,
    pub mode_keys: bool, pub heat_alerts: bool,
    /// Hours between update checks. 0 = only when asked, -1 = the person hasn't chosen yet, so GreenAnt stays offline.
    pub update_hours: i32, pub update_download: bool, pub update_checked: u64, pub update_tried: u64, pub update_later: u64,
    /// The newest version ever listed, and the last one the person was told about.
    #[serde(deserialize_with = "or_default")] pub update_seen: String, #[serde(deserialize_with = "or_default")] pub update_told: String,
    #[serde(deserialize_with = "good_list")] pub background_apps: Vec<String>,
    // What to put back afterwards. On disk, so a crash or restart can't lose it.
    pub saver_active: bool,
    #[serde(deserialize_with = "or_default")] pub saved_plan: String,
    pub saved_refresh: i32, pub saved_brightness: i32, pub game_refresh: i32,
    #[serde(deserialize_with = "maybe_map")] pub game_lights: Option<BTreeMap<String, GameLight>>,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            selected: None, theme: String::new(), auto_saver: true, follow_button: true, lower_refresh: true, calm_background_apps: true, keep_battery_history: false, watt_limits: vec![25, 0, 0, 0], care_after_full_charge: -1,
            charge_reminder: true, health_warned: 0, battery_brightness: 40, lights: Lights::new(), light_profiles: BTreeMap::new(), welcomed: false, accepted_risk: false, asked_control: false, full_control: false, agent: false, before: None, follow: Follow::Off, games: vec![], mode_keys: false, heat_alerts: true, update_hours: -1, update_download: false, update_checked: 0, update_tried: 0, update_later: 0, update_seen: String::new(), update_told: String::new(),
            background_apps: ["EpicGamesLauncher", "EpicWebHelper", "EOSOverlayRenderer-Win64-Shipping", "steamwebhelper", "GalaxyClient", "EADesktop", "Battle.net", "OneDrive", "OneDrive.Sync.Service", "AdskAccessUIHost", "AdskIdentityManager", "iCloudHome"].map(String::from).to_vec(),
            saver_active: false, saved_plan: BALANCED_PLAN.into(), saved_refresh: 0, saved_brightness: -1, game_refresh: 0, game_lights: None,
        }
    }
}
/// GreenAnt and the parts each system needs are never slowed.
const NEVER_SLOW: &[&str] = &["greenant", "explorer", "dwm", "csrss", "winlogon", "lsass", "services", "svchost", "audiodg", "system", "systemd", "gnome-shell", "kwin_wayland", "xorg", "pipewire", "launchd", "windowserver", "finder", "coreaudiod"];

pub fn clean_apps(names: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut seen = HashSet::new();
    names.into_iter().map(|n| { let n = n.trim(); if n.to_ascii_lowercase().ends_with(".exe") { n[..n.len() - 4].to_string() } else { n.to_string() } })
        .filter(|n| games::is_name(n) && !NEVER_SLOW.contains(&n.to_lowercase().as_str()) && seen.insert(n.to_lowercase())).take(100).collect()
}
fn clean_lights(l: Lights) -> Lights { l.into_iter().filter(|(_, c)| Rgb::parse(&c.colour).is_some()).take(64).map(|(k, mut c)| { c.brightness = c.brightness.clamp(0, 100); (k, c) }).collect() }
/// Windows names plans by number, Linux by word.
fn is_plan(s: &str) -> bool { (1..=40).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') }

impl Settings {
    /// Makes anything a damaged or hand-edited file could hold safe to use.
    pub fn clean(&mut self) {
        self.battery_brightness = self.battery_brightness.clamp(10, 100); if ![-1, 0, 24, 168].contains(&self.update_hours) { self.update_hours = -1; }
        if !is_plan(&self.saved_plan) { self.saved_plan = BALANCED_PLAN.into(); }
        if self.watt_limits.len() != 4 { self.watt_limits = vec![25, 0, 0, 0]; }
        for w in &mut self.watt_limits { *w = (*w).clamp(0, 160); }
        self.lights = clean_lights(std::mem::take(&mut self.lights));
        self.light_profiles = std::mem::take(&mut self.light_profiles).into_iter().filter(|(k, _)| (1..=40).contains(&k.trim().chars().count())).map(|(k, v)| (k, clean_lights(v))).filter(|(_, v)| !v.is_empty()).take(MAX_PROFILES).collect();
        self.background_apps = clean_apps(std::mem::take(&mut self.background_apps));
        self.games = games::clean(std::mem::take(&mut self.games));
        self.agent &= self.full_control; if let Some(b) = &mut self.before { b.settings.before = None; b.settings.clean(); }
        if !(24..=1000).contains(&self.game_refresh) { self.game_refresh = 0; }
        if let Some(g) = &mut self.game_lights { g.retain(|_, l| Rgb::parse(&l.before.colour).is_some()); for l in g.values_mut() { l.before.brightness = l.before.brightness.clamp(0, 100); } }
    }
    pub fn parse(text: &str) -> Result<Settings, serde_json::Error> { let mut s: Settings = serde_json::from_str(text.trim_start_matches('\u{feff}'))?; s.clean(); Ok(s) }

    /// Copies what this computer needs to undo GreenAnt's own changes. It never goes in a backup.
    fn take_undo(&mut self, from: &Settings) {
        self.saver_active = from.saver_active; self.saved_plan.clone_from(&from.saved_plan); self.saved_refresh = from.saved_refresh; self.saved_brightness = from.saved_brightness; self.game_refresh = from.game_refresh;
        self.game_lights.clone_from(&from.game_lights); self.health_warned = from.health_warned; self.care_after_full_charge = from.care_after_full_charge; self.welcomed = from.welcomed; self.accepted_risk = from.accepted_risk;
        (self.asked_control, self.full_control, self.agent) = (from.asked_control, from.full_control, from.agent); self.before.clone_from(&from.before); // agreeing is for the person at this computer
        (self.update_hours, self.update_download, self.update_checked, self.update_tried, self.update_later) = (from.update_hours, from.update_download, from.update_checked, from.update_tried, from.update_later); self.update_seen.clone_from(&from.update_seen); self.update_told.clone_from(&from.update_told); // so is going online
        self.keep_battery_history = from.keep_battery_history; // only the person at this computer can turn on a record
    }
    /// Takes on the choices in a backup, keeping this computer's own way back.
    pub fn restore(&mut self, backup: Settings) { let here = std::mem::replace(self, backup); self.take_undo(&here); }
    pub fn backup(&self) -> String {
        let mut c = self.clone();
        for (id, l) in self.game_lights.iter().flatten() { if c.lights.get(id) == Some(&l.during) { c.lights.insert(id.clone(), l.before.clone()); } } // your colours, not the game's
        c.take_undo(&Settings::default());
        serde_json::to_string_pretty(&Backup { green_ant: 1, settings: Some(c) }).expect("settings always serialise")
    }
}
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Backup { green_ant: i64, settings: Option<Settings> }
/// None if the text isn't a GreenAnt backup.
pub fn read_backup(text: &str) -> Option<Settings> {
    if text.len() > 1_000_000 { return None; }
    let b: Backup = serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()?; if b.green_ant != 1 { return None; }
    let mut s = b.settings?; s.clean(); Some(s)
}

/// Writes beside the file, then swaps it in, so a crash can't leave half a file.
pub fn write_safely(file: &Path, data: &[u8]) -> io::Result<()> {
    let mut tmp = file.as_os_str().to_owned(); tmp.push(".tmp");
    { let mut f = fs::File::create(&tmp)?; f.write_all(data)?; f.sync_all()?; }
    fs::rename(&tmp, file)
}
pub enum Loaded { Fine(Box<Settings>), New(Box<Settings>), Damaged(Box<Settings>), Unreadable(Box<Settings>) }
/// Reads the settings file. A damaged one is kept beside it as ".bad".
pub fn load(file: &Path) -> Loaded {
    match fs::read_to_string(file) {
        Ok(t) => match Settings::parse(&t) { Ok(s) => Loaded::Fine(Box::new(s)), Err(_) => { let mut bad = file.as_os_str().to_owned(); bad.push(".bad"); _ = fs::copy(file, bad); Loaded::Damaged(Default::default()) } },
        Err(e) if e.kind() == io::ErrorKind::NotFound => Loaded::New(Default::default()),
        Err(_) => Loaded::Unreadable(Default::default()),
    }
}
impl Settings {
    /// Changes the lights to a saved profile while a game runs, remembering your own colours. Ends any earlier game's lights first.
    pub fn start_game_lights(&mut self, profile: &str) {
        self.end_game_lights(); let Some(p) = self.light_profiles.get(profile).cloned() else { return };
        let mut kept = BTreeMap::new(); for (id, during) in p { let before = self.lights.get(&id).cloned().unwrap_or_else(|| during.clone()); self.lights.insert(id.clone(), during.clone()); kept.insert(id, GameLight { before, during }); } self.game_lights = Some(kept);
    }
    /// Puts your colours back, except on any light you changed during the game.
    pub fn end_game_lights(&mut self) { for (id, l) in self.game_lights.take().into_iter().flatten() { if self.lights.get(&id) == Some(&l.during) { self.lights.insert(id, l.before); } } }
}
impl Settings { pub fn save(&self, file: &Path) -> io::Result<()> { write_safely(file, serde_json::to_string_pretty(self).expect("settings always serialise").as_bytes()) } }
