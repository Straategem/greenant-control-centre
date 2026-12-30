//! Battery history: one line a minute on battery, only if you turn it on, and only on this computer.
use std::{collections::BTreeMap, fs, io, path::Path};

pub const HEADER: &str = "time,percent,watts,remaining_wh,mode,intel_present,nvidia_asleep\n";
#[derive(Clone, Debug, PartialEq)]
pub struct Row { pub setup: String, pub minutes: usize, pub watts: f64, pub hours_full: f64 }

/// One line of the file. The time is UTC.
pub fn line(unix_seconds: u64, percent: i32, watts: f64, remaining_wh: f64, mode: &str, low_power_chip: bool, nvidia_asleep: bool) -> String {
    let (d, t) = (crate::pc::Date::from_days((unix_seconds / 86_400) as i64), unix_seconds % 86_400); let yes = |b| if b { "True" } else { "False" };
    format!("{}-{:02}-{:02} {:02}:{:02}:{:02}Z,{percent},{watts:.1},{remaining_wh:.1},{mode},{},{}\n", d.year, d.month, d.day, t / 3600, t / 60 % 60, t % 60, yes(low_power_chip), yes(nvidia_asleep))
}
/// Average power use for each kind of set-up, lowest first.
pub fn report(text: &str, full_wh: f64) -> Vec<Row> {
    if full_wh <= 0.0 { return vec![]; }
    let mut groups: BTreeMap<String, (usize, f64)> = BTreeMap::new();
    for line in text.lines().skip(1) {
        let c: Vec<_> = line.split(',').collect(); if c.len() < 7 { continue; }
        let Some(w) = c[2].parse::<f64>().ok().filter(|w| w.is_finite() && *w > 0.0) else { continue };
        let mode = if c[4] == "Saver" { "Battery Saver" } else { c[4] };
        let g = groups.entry(format!("{mode}, {}", if c[5] == "True" { "Intel graphics on" } else { "NVIDIA only" })).or_default(); g.0 += 1; g.1 += w;
    }
    let mut rows: Vec<_> = groups.into_iter().map(|(setup, (n, sum))| { let watts = sum / n as f64; Row { setup, minutes: n, watts, hours_full: full_wh / watts } }).collect();
    rows.sort_by(|a, b| a.watts.total_cmp(&b.watts)); rows
}
/// Keeps the newer half once the file is large, which takes hundreds of hours on battery.
pub fn trim(file: &Path, max: u64) -> io::Result<()> {
    if fs::metadata(file).map(|m| m.len()).unwrap_or(0) <= max { return Ok(()); }
    let text = fs::read_to_string(file)?; let lines: Vec<_> = text.lines().collect(); let from = (lines.len() / 2).max(1);
    let mut out = String::from(lines[0]); for l in &lines[from.min(lines.len())..] { out.push('\n'); out.push_str(l); } out.push('\n');
    crate::settings::write_safely(file, out.as_bytes())
}
