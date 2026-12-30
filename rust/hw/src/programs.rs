//! Which programs are running, and which use the most processor time.
use std::collections::{HashMap, HashSet};
use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System};

#[derive(Clone, Debug, PartialEq)]
pub struct Busy { pub name: String, pub percent: f64 }
#[derive(Default)] pub struct Programs { sys: System, looked: bool }
/// The name people know a program by, without ".exe".
pub fn plain(name: &str) -> &str { if name.len() > 4 && name.is_char_boundary(name.len() - 4) && name[name.len() - 4..].eq_ignore_ascii_case(".exe") { &name[..name.len() - 4] } else { name } }
impl Programs {
    /// The names of everything running, in lower case.
    pub fn running(&mut self) -> HashSet<String> { let mut s = System::new(); s.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing()); s.processes().values().map(|p| plain(&p.name().to_string_lossy()).to_lowercase()).collect() }
    /// Busiest first, as a share of the whole processor. The first look has nothing to compare with.
    pub fn busy(&mut self) -> Option<Vec<Busy>> {
        self.sys.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing().with_cpu()); if !std::mem::replace(&mut self.looked, true) { return None; }
        let threads = std::thread::available_parallelism().map_or(1, |n| n.get()) as f64; let mut by: HashMap<String, f64> = HashMap::new();
        for p in self.sys.processes().values().filter(|p| p.pid().as_u32() != 0 && p.thread_kind().is_none()) { *by.entry(plain(&p.name().to_string_lossy()).to_string()).or_default() += f64::from(p.cpu_usage()) / threads; }
        let mut v: Vec<_> = by.into_iter().filter(|(_, p)| *p >= 0.5).map(|(name, percent)| Busy { name, percent }).collect(); v.sort_by(|a, b| b.percent.total_cmp(&a.percent)); Some(v)
    }
}
/// The ids of every running program with one of these names.
pub fn ids(names: &[String]) -> Vec<u32> {
    let want: HashSet<String> = names.iter().map(|n| n.to_lowercase()).collect(); let mut s = System::new(); s.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing());
    s.processes().values().filter(|p| p.thread_kind().is_none() && want.contains(&plain(&p.name().to_string_lossy()).to_lowercase())).map(|p| p.pid().as_u32()).collect()
}
