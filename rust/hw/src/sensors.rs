use crate::{nvidia::{Nvidia, Reading}, sys};
use sysinfo::{Disks, System};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sample { pub cpu: f64, pub ram_used_gb: f64, pub ram_total_gb: f64, pub gpu: Option<f64>, pub disk: Option<f64>, pub drive_free_gb: f64, pub drive_total_gb: f64, pub cpu_temp: Option<i32>, pub cpu_watts: Option<f64>, pub gpu_temp: Option<i32>, pub gpu_watts: Option<f64>, pub vram_used_gb: Option<f64>, pub vram_total_gb: Option<f64>, pub gpu_slowed: bool }
/// What only the system itself can say.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Own { pub gpu: Option<f64>, pub disk: Option<f64>, pub cpu_temp: Option<i32>, pub cpu_watts: Option<f64>, pub gpu_temp: Option<i32>, pub gpu_watts: Option<f64> }

pub struct Sensors { sys: System, disks: Disks, own: sys::Counters, nvidia: Option<Nvidia>, tried: bool }
impl Default for Sensors { fn default() -> Self { Self { sys: System::new(), disks: Disks::new_with_refreshed_list(), own: Default::default(), nvidia: None, tried: false } } }
impl Sensors {
    /// `may_wake_nvidia` should be false on battery, or while the chip sleeps.
    pub fn read(&mut self, may_wake_nvidia: bool) -> Sample {
        self.sys.refresh_cpu_usage(); self.sys.refresh_memory(); let own = self.own.read();
        if !may_wake_nvidia { self.nvidia = None; self.tried = false; } else if self.nvidia.is_none() && !self.tried { self.tried = true; self.nvidia = Nvidia::open(); }
        let n = self.nvidia.as_ref().map_or_else(Reading::default, Nvidia::read); const GB: f64 = (1u64 << 30) as f64;
        self.disks.refresh(false); let home = if cfg!(windows) { std::env::var("SystemDrive").unwrap_or("C:".into()) + "\\" } else { "/".into() };
        let (free, total) = self.disks.iter().find(|d| d.mount_point().as_os_str().eq_ignore_ascii_case(&home)).map_or((0.0, 0.0), |d| (d.available_space() as f64 / GB, d.total_space() as f64 / GB));
        Sample { cpu: f64::from(self.sys.global_cpu_usage()).clamp(0.0, 100.0), ram_used_gb: self.sys.used_memory() as f64 / GB, ram_total_gb: self.sys.total_memory() as f64 / GB, gpu: own.gpu.or(n.use_percent).map(|g| g.clamp(0.0, 100.0)), disk: own.disk.map(|d| d.clamp(0.0, 100.0)), drive_free_gb: free, drive_total_gb: total,
            cpu_temp: own.cpu_temp, cpu_watts: own.cpu_watts, gpu_temp: n.temp.or(own.gpu_temp), gpu_watts: n.watts.or(own.gpu_watts), vram_used_gb: n.used_gb, vram_total_gb: n.total_gb, gpu_slowed: n.slowed }
    }
}
