use std::time::Duration;

pub const CPU_HOT: i32 = 97;
pub const GPU_HOT: i32 = 87;
const NEEDED: u32 = 3;
const QUIET: Duration = Duration::from_secs(30 * 60);
const GAP: Duration = Duration::from_secs(2 * 60);

/// Decides when to warn about heat. Short spikes are normal on gaming laptops, so it only speaks up when heat lasts.
#[derive(Default)]
pub struct HeatWatch { cpu: u32, gpu: u32, said: Option<Duration>, last: Option<Duration> }
impl HeatWatch {
    /// Give it one reading at a time, with the time since GreenAnt started. A temperature of 0 means unknown.
    pub fn add(&mut self, cpu: i32, gpu: i32, gpu_slowed: bool, now: Duration) -> Option<String> {
        if self.last.is_some_and(|l| now.saturating_sub(l) > GAP) { self.cpu = 0; self.gpu = 0; } // it slept, or was on battery
        self.last = Some(now);
        self.cpu = if cpu >= CPU_HOT { self.cpu + 1 } else { 0 };
        self.gpu = if gpu >= GPU_HOT || gpu_slowed { self.gpu + 1 } else { 0 };
        let (c, g) = (self.cpu >= NEEDED, self.gpu >= NEEDED);
        if !c && !g || self.said.is_some_and(|s| now.saturating_sub(s) < QUIET) { return None; }
        self.said = Some(now);
        let what = match (c, g) { (true, true) => "The processor and graphics card have", (true, false) => "The processor has", _ => "The graphics card has" };
        let mut temps = vec![]; if c { temps.push(format!("processor {cpu} °C")); } if g && gpu > 0 { temps.push(format!("graphics {gpu} °C")); }
        let temps = if temps.is_empty() { String::new() } else { format!(" ({})", temps.join(", ")) };
        Some(format!("{what} stayed very hot{temps}, so the computer may be slowing down. Check the vents are clear, or try Balanced or a lower watt limit."))
    }
}
