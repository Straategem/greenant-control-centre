//! Starting GreenAnt when you sign in, for you only. Off unless you turn it on.
use std::path::Path;
#[cfg(unix)] use std::{fs, path::PathBuf};

fn exe() -> Option<String> { std::env::current_exe().ok()?.to_str().map(String::from) }
#[cfg(windows)] const RUN: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
#[cfg(windows)] pub fn is_on() -> bool { exe().is_some_and(|e| windows_registry::CURRENT_USER.open(RUN).and_then(|k| k.get_string("GreenAnt")).is_ok_and(|v| v.to_lowercase().contains(&e.to_lowercase()))) }
#[cfg(windows)] pub fn set(on: bool) -> bool {
    let Some(e) = exe() else { return false }; let Ok(k) = windows_registry::CURRENT_USER.create(RUN) else { return false };
    if on { k.set_string("GreenAnt", format!("\"{e}\" --hidden")).is_ok() } else { k.remove_value("GreenAnt").is_ok() }
}
#[cfg(unix)] fn file(home: &Path) -> PathBuf { home.join(if cfg!(target_os = "macos") { "Library/LaunchAgents/app.greenant.plist" } else { ".config/autostart/greenant.desktop" }) }
#[cfg(unix)] fn home() -> Option<PathBuf> { std::env::var_os("HOME").map(PathBuf::from).filter(|h| h.is_absolute()) }
#[cfg(unix)] pub fn is_on() -> bool { home().zip(exe()).is_some_and(|(h, e)| fs::read_to_string(file(&h)).is_ok_and(|t| t == entry(&e, cfg!(target_os = "macos")).unwrap_or_default())) }
#[cfg(unix)] pub fn set(on: bool) -> bool {
    let (Some(h), Some(e)) = (home(), exe()) else { return false }; let f = file(&h); if !on { return fs::remove_file(f).is_ok(); }
    let Some(t) = entry(&e, cfg!(target_os = "macos")) else { return false }; f.parent().is_some_and(|d| fs::create_dir_all(d).is_ok()) && fs::write(f, t).is_ok()
}
/// The file each system reads at sign-in. None if the program sits in a folder whose name can't be written safely.
pub fn entry(exe: &str, mac: bool) -> Option<String> {
    if !Path::new(exe).has_root() || exe.chars().any(|c| c.is_control()) { return None; }
    if mac { let e = exe.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;"); return Some(format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\"><dict><key>Label</key><string>app.greenant</string><key>ProgramArguments</key><array><string>{e}</string><string>--hidden</string></array><key>RunAtLoad</key><true/></dict></plist>\n")); }
    if exe.contains(['"', '\\', '`', '$', '%']) { return None; } Some(format!("[Desktop Entry]\nType=Application\nName=GreenAnt Control Centre\nExec=\"{exe}\" --hidden\nIcon=greenant\nTerminal=false\n"))
}
