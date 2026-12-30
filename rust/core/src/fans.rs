//! Fan curves and processor watt limits: the safety rules. The laptop service applies them again itself, so nothing the app sends can get around them.
use serde::{Deserialize, Serialize};

pub const STEPS: usize = 11;
pub type Curve = [i32; STEPS];
/// Each step starts at this temperature in °C. The first covers everything cooler than the second.
pub const TEMPS: Curve = [0, 50, 55, 60, 65, 70, 75, 80, 85, 90, 95];
/// The slowest speed allowed at each step. Full speed is forced when very hot.
pub const CPU_FLOOR: Curve = [0, 0, 0, 25, 25, 30, 40, 50, 65, 80, 100];
pub const GPU_FLOOR: Curve = [0, 0, 0, 25, 30, 40, 50, 65, 80, 100, 100];
pub const DEFAULT: Curve = [0, 30, 30, 35, 40, 50, 60, 70, 80, 90, 100];
/// Below this a fan may stall, so it is either off or at least this fast.
pub const SLOWEST_SPIN: i32 = 25;

pub fn make_safe(wanted: Option<&[i32]>, floor: &Curve) -> Curve {
    let mut c: Curve = wanted.and_then(|w| w.try_into().ok()).unwrap_or(DEFAULT);
    for i in 0..STEPS {
        c[i] = c[i].clamp(floor[i], 100);
        if c[i] > 0 && c[i] < SLOWEST_SPIN { c[i] = SLOWEST_SPIN; }
        if i > 0 { c[i] = c[i].max(c[i - 1]); } // hotter never means slower
    }
    c
}

/// Laptops someone has tested for fan, watt and charge control. Add a model only after checking its table layout and restore on real hardware.
pub fn tested_model(maker: &str, model: &str) -> bool { matches!((maker.trim(), model.trim()), ("AFTERSHOCK PC", "Rift 16X")) }

pub const MIN_WATTS: i32 = 20;
pub const CUSTOM_WATTS: i32 = 75;
/// The maker's own limit for Office, Balance, Turbo and Custom. A limit can only ever lower the heat, because each mode's fans are set up for it.
pub const MAX_WATTS: [i32; 4] = [45, 75, 160, 75];
/// What the laptop ends up with. 0 means the mode's own limit, with nothing added.
pub fn effective_watts(laptop_mode: usize, watts: i32) -> i32 {
    if watts <= 0 || watts >= MAX_WATTS[laptop_mode] { if laptop_mode == 3 { CUSTOM_WATTS } else { 0 } } else { watts.max(MIN_WATTS) }
}

/// What the app asks the laptop service for: "status", "set", "mode" or "care".
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
pub struct FanRequest { pub cmd: String, pub enabled: bool, pub cpu: Option<Vec<i32>>, pub gpu: Option<Vec<i32>>, pub mode: i32, pub watts: i32 }
impl FanRequest {
    pub fn status() -> Self { Self { cmd: "status".into(), mode: -1, ..Default::default() } }
    pub fn mode(laptop_mode: usize, watts: i32) -> Self { Self { cmd: "mode".into(), mode: laptop_mode as i32, watts, ..Default::default() } }
    pub fn care(level: i32) -> Self { Self { cmd: "care".into(), mode: level, ..Default::default() } }
    pub fn set(enabled: bool, cpu: &Curve, gpu: &Curve) -> Self { Self { cmd: "set".into(), enabled, cpu: Some(cpu.to_vec()), gpu: Some(gpu.to_vec()), mode: -1, watts: 0 } }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
pub struct FanStatus {
    pub supported: bool, pub message: String, pub enabled: bool, pub applied: bool, pub cpu_temp: i32, pub gpu_temp: i32,
    pub fan1_rpm: i32, pub fan2_rpm: i32, pub fan1_pct: i32, pub fan2_pct: i32, pub cpu: Option<Vec<i32>>, pub gpu: Option<Vec<i32>>,
    pub laptop_mode: i32, pub charge_care: i32, pub watts: i32,
}
impl Default for FanStatus {
    fn default() -> Self { Self { supported: false, message: String::new(), enabled: false, applied: false, cpu_temp: 0, gpu_temp: 0, fan1_rpm: 0, fan2_rpm: 0, fan1_pct: 0, fan2_pct: 0, cpu: None, gpu: None, laptop_mode: -1, charge_care: -1, watts: 0 } }
}
