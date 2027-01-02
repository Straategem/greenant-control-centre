//! Where GreenAnt keeps its settings, always on this computer.
use std::path::{Path, PathBuf};
/// A "data" folder next to the program if there is one, so an installed or portable copy keeps everything together.
pub fn folder() -> Option<PathBuf> {
    let beside = std::env::current_exe().ok().and_then(|e| e.parent().map(|p| p.join("data"))).filter(|d| d.is_dir() && !d.components().any(|c| std::path::Path::new(c.as_os_str()).extension().is_some_and(|e| e == "app"))); // never inside a Mac app, which is replaced whole by an update
    beside.or_else(|| { #[cfg(windows)] let (a, b) = (std::env::var_os("LOCALAPPDATA"), None::<std::ffi::OsString>); #[cfg(not(windows))] let (a, b) = (std::env::var_os("XDG_CONFIG_HOME"), std::env::var_os("HOME")); usual(a.map(PathBuf::from), b.map(PathBuf::from), cfg!(target_os = "macos")) })
}
pub fn usual(base: Option<PathBuf>, home: Option<PathBuf>, mac: bool) -> Option<PathBuf> {
    let full = |p: &PathBuf| p.is_absolute(); let home = home.filter(full);
    if mac { return home.map(|h| h.join("Library/Application Support/GreenAnt")); }
    base.filter(full).map(|b| b.join("GreenAnt")).or(home.map(|h| h.join(".config/GreenAnt")))
}
/// Makes the folder, private to you on Mac and Linux.
pub fn make(dir: &Path) -> std::io::Result<()> {
    let mut b = std::fs::DirBuilder::new(); b.recursive(true);
    #[cfg(unix)] { use std::os::unix::fs::DirBuilderExt; b.mode(0o700); }
    b.create(dir)
}
