use crate::mode::Mode;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

/// What to change while a game is running. `exe` is the program's file name without ".exe".
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct GameRule {
    #[serde(default)] pub name: String, pub exe: String,
    #[serde(default = "fast")] pub mode: Mode,
    #[serde(default, deserialize_with = "crate::settings::or_default")] pub lights: String,
    #[serde(default)] pub fast_screen: bool,
}
fn fast() -> Mode { Mode::Performance }
pub const MAX_GAMES: usize = 100;

impl GameRule {
    pub fn new(name: &str, exe: &str) -> Self { Self { name: name.into(), exe: exe.into(), mode: Mode::Performance, lights: String::new(), fast_screen: false } }
}
/// A plain file name that is safe on every system.
pub fn is_name(s: &str) -> bool { !s.trim().is_empty() && s.chars().count() <= 120 && !s.chars().any(|c| c.is_control() || "<>:\"/\\|?*".contains(c)) }

pub fn clean(rules: Vec<GameRule>) -> Vec<GameRule> {
    let mut seen = HashSet::new();
    rules.into_iter().filter(|r| is_name(&r.exe) && seen.insert(r.exe.to_lowercase())).take(MAX_GAMES)
        .map(|mut r| { let n: String = r.name.trim().chars().take(60).collect(); r.name = if n.is_empty() { r.exe.clone() } else { n }; r }).collect()
}
/// The first listed game that is running. `running` holds program names in lower case.
pub fn pick<'a>(rules: &'a [GameRule], running: &HashSet<String>) -> Option<&'a GameRule> { rules.iter().find(|r| running.contains(&r.exe.to_lowercase())) }
