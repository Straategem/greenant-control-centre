//! Follows the performance button on Uniwill/Tongfang-built laptops (AfterShock, XMG, Eluktronics and others).
//! The maker's own software records the chosen mode in a settings file. GreenAnt only reads it.
use greenant_core::mode::Mode;
use std::path::{Path, PathBuf};

pub struct Button { file: PathBuf, pub last: i64 }
impl Button {
    pub fn find() -> Option<Button> { #[cfg(windows)] { Self::find_in(Path::new("C:\\Program Files\\OEM")) } #[cfg(not(windows))] { None } }
    pub fn find_in(root: &Path) -> Option<Button> {
        let file = std::fs::read_dir(root).ok()?.flatten().map(|d| d.path().join("AiStoneService").join("MyControlCenter").join("UserPofiles").join("MainOption.json")).find(|f| f.is_file())?;
        let last = read(&file).unwrap_or(-1); Some(Button { file, last })
    }
    pub fn name(&self) -> Option<&'static str> { usize::try_from(self.last).ok().and_then(|i| ["Office", "Balance", "Turbo", "Custom"].get(i).copied()) }
    /// The new mode, once each time the button is pressed. A half-written file is simply read again next time.
    pub fn pressed(&mut self) -> Option<Mode> { let m = read(&self.file)?; if m == self.last { return None; } self.last = m; Mode::from_laptop(m) }
}
fn read(file: &Path) -> Option<i64> { if std::fs::metadata(file).ok()?.len() > 1_000_000 { return None; } let t = std::fs::read_to_string(file).ok()?; serde_json::from_str::<serde_json::Value>(t.trim_start_matches('\u{feff}')).ok()?.get("OperatingMode")?.as_i64().filter(|m| (0..=3).contains(m)) }
