//! Swapping in a checked update, and swapping back if the new version doesn't start properly.
//! The version you already had does the swap and watches the new one, so a broken update can't get in the way of its own repair.
use crate::{Version, fetch::genuine, list::List, this};
use serde::{Deserialize, Serialize};
use std::{fs, io::Read, path::{Path, PathBuf}, process::{Child, Command, Stdio}, sync::mpsc::channel, thread::sleep, time::{Duration, Instant, SystemTime, UNIX_EPOCH}};

/// How the program is started to do the swap, and how the new version is started afterwards.
pub const FINISH: &str = "--finish-update"; pub const UPDATED: &str = "--updated";
const STAGE: &str = ".greenant-update"; const KEEP: &str = "keep"; // marks a folder that holds the only good copy

#[derive(Debug, Serialize, Deserialize)]
struct Plan { target: PathBuf, fresh: PathBuf, spare: PathBuf, version: Version, from: Version }
/// How the last update went, for the next start to tell the person.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Outcome { pub version: Version, pub from: Version, pub problem: Option<String> }

/// What gets replaced: the program, or on a Mac the whole app.
pub fn target() -> Option<PathBuf> { target_of(&std::env::current_exe().ok()?, cfg!(target_os = "macos")) }
pub fn target_of(exe: &Path, mac: bool) -> Option<PathBuf> { if mac { exe.ancestors().find(|p| p.extension().is_some_and(|e| e == "app")).map(Path::to_path_buf) } else { Some(exe.into()) } }
fn program(target: &Path) -> PathBuf { if target.extension().is_some_and(|e| e == "app") { target.join("Contents/MacOS/greenant") } else { target.into() } }
fn stage(target: &Path) -> Option<PathBuf> { Some(target.parent()?.join(STAGE)) }
/// Each update unpacks into a folder of its own, because an AI app may still be running the earlier version from an older one.
fn clear(stage: &Path) { for e in fs::read_dir(stage).into_iter().flatten().flatten() { if !e.path().join(KEEP).exists() { _ = fs::remove_dir_all(e.path()); } } _ = fs::remove_dir(stage); }
/// Whether this copy can replace itself. Not if it's in a protected folder, or run straight from a Mac download.
pub fn possible(target: &Path) -> bool {
    if target.to_string_lossy().contains("/AppTranslocation/") { return false; } let Some(d) = target.parent() else { return false };
    let t = d.join(format!(".greenant-test-{}", std::process::id())); let ok = fs::write(&t, b"").is_ok(); _ = fs::remove_file(t); ok
}
/// On Mac and Linux, lets a program outlive the one that started it, even if the system started that one at sign-in.
fn alone(c: &mut Command) -> &mut Command { #[cfg(unix)] { use std::os::unix::process::CommandExt; c.process_group(0); } c }
fn quiet(c: &mut Command) -> &mut Command { #[cfg(windows)] { use std::os::windows::process::CommandExt; c.creation_flags(0x0800_0000); } c }
/// Runs a tool and gives back what it printed, or None if it fails or takes too long.
fn run(c: &mut Command, limit: Duration) -> Option<String> {
    let mut k = quiet(c).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?; let mut o = k.stdout.take()?; let r = std::thread::spawn(move || { let mut s = String::new(); _ = o.read_to_string(&mut s); s }); let t = Instant::now();
    loop { match k.try_wait() { Ok(Some(s)) => return s.success().then(|| r.join().unwrap_or_default()), Ok(None) if t.elapsed() < limit => sleep(Duration::from_millis(10)), _ => { _ = k.kill(); _ = k.wait(); return None; } } }
}
/// Uses the unpacker that comes with each system, and only on a file that has already been checked.
fn unpack(file: &Path, to: &Path) -> bool {
    let mut c = if cfg!(windows) { let mut c = Command::new(PathBuf::from(std::env::var_os("SystemRoot").unwrap_or("C:\\Windows".into())).join("System32\\tar.exe")); c.arg("-xf").arg(file).arg("-C").arg(to); c }
        else if cfg!(target_os = "macos") { let mut c = Command::new("/usr/bin/ditto"); c.arg("-x").arg("-k").arg(file).arg(to); c }
        else { let mut c = Command::new(if Path::new("/usr/bin/tar").exists() { "/usr/bin/tar" } else { "/bin/tar" }); c.arg("-xzf").arg(file).arg("-C").arg(to); c };
    run(&mut c, Duration::from_secs(120)).is_some()
}
fn inside(stage: &Path) -> PathBuf { stage.join(if cfg!(windows) { "GreenAnt/GreenAnt.exe" } else if cfg!(target_os = "macos") { "GreenAnt.app" } else { "greenant/greenant" }) }

/// Checks the download again, unpacks it beside the program and makes sure it runs. Nothing in use has changed yet.
pub fn prepare(dir: &Path, l: &List, file: &Path, target: &Path) -> Result<(), String> {
    let f = l.file().ok_or("This update has no download for your system.")?; if l.version <= this() { return Err("That version isn't newer than this one, so nothing was changed.".into()); }
    if !genuine(file, f) { _ = fs::remove_file(file); return Err("The download no longer matches the signed update, so it was deleted. Nothing was installed.".into()); }
    if !possible(target) { return Err("GreenAnt can't replace itself in this folder. Use the download page instead.".into()); }
    let s = stage(target).ok_or("GreenAnt couldn't find its own folder.")?; clear(&s); let s = s.join(format!("{}-{}", l.version, SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis()))); fs::create_dir_all(&s).map_err(|e| format!("There was no room to unpack the update: {e}"))?;
    let stop = |w: &str| { _ = fs::remove_dir_all(&s); if let Some(p) = s.parent() { _ = fs::remove_dir(p); } Err(w.to_string()) };
    if !unpack(file, &s) { return stop("The update couldn't be unpacked. Nothing was changed."); } let fresh = inside(&s);
    if run(Command::new(program(&fresh)).arg("--version"), Duration::from_secs(30)).is_none_or(|v| v.trim() != format!("GreenAnt {}", l.version)) { return stop("The new version didn't run on this computer, so nothing was changed."); }
    let spare = s.join("previous").join(target.file_name().ok_or("GreenAnt couldn't find its own name.")?); let p = Plan { target: target.into(), fresh, spare, version: l.version.clone(), from: this() };
    _ = fs::remove_file(dir.join("healthy")); fs::write(dir.join("plan.json"), serde_json::to_vec(&p).map_err(|e| e.to_string())?).map_err(|e| format!("The update couldn't be prepared: {e}"))
}
/// Starts the swap. It waits for this program to close first, which it knows from the pipe closing.
pub fn start() -> bool {
    let Ok(e) = std::env::current_exe() else { return false }; let Ok(mut c) = alone(quiet(Command::new(e).arg(FINISH).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()))).spawn() else { return false }; std::mem::forget(c.stdin.take()); true
}
fn moved(from: &Path, to: &Path) -> std::io::Result<()> { let t = Instant::now(); loop { match fs::rename(from, to) { Err(_) if t.elapsed() < Duration::from_secs(8) && from.exists() => sleep(Duration::from_millis(150)), r => return r } } } // a virus scanner can hold a new file for a moment
fn launch(target: &Path, arg: Option<&str>) -> Option<Child> { alone(Command::new(program(target)).args(arg).current_dir(target.parent()?).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null())).spawn().ok() }

/// Puts `fresh` where the program is, keeping the old one as `spare`. On Linux there's never a moment without a program there.
fn swap(p: &Plan) -> bool {
    if p.spare.parent().is_none_or(|d| fs::create_dir_all(d).is_err()) { return false; }
    if cfg!(target_os = "linux") { return fs::copy(&p.target, &p.spare).is_ok() && fs::rename(&p.fresh, &p.target).is_ok(); }
    moved(&p.target, &p.spare).is_ok() && (moved(&p.fresh, &p.target).is_ok() || { _ = moved(&p.spare, &p.target); false })
}
/// Brings back the settings from before, but keeps what's needed to undo anything the new version had already changed on the computer.
pub fn settings_back(before: &Path, now: &Path) {
    let read = |p: &Path| fs::read(p).ok().and_then(|t| serde_json::from_slice::<serde_json::Value>(&t).ok()); let Some(mut b) = read(before) else { return };
    if let (Some(b), Some(n)) = (b.as_object_mut(), read(now).as_ref().and_then(|n| n.as_object())) { for k in ["SaverActive", "SavedPlan", "SavedRefresh", "SavedBrightness", "GameRefresh", "GameLights", "CareAfterFullCharge"] { if let Some(v) = n.get(k) { b.insert(k.into(), v.clone()); } } }
    let tmp = now.with_extension("json.back"); if serde_json::to_vec_pretty(&b).is_ok_and(|t| fs::write(&tmp, t).is_ok()) { _ = fs::rename(&tmp, now); }
}
/// The swap itself. `dir` is the updates folder and `settings` the settings file. Returns whether the new version is in place.
/// Whatever goes wrong, it ends by opening a version that works.
pub fn finish(dir: &Path, settings: &Path, patience: Duration) -> bool {
    let (tx, rx) = channel(); std::thread::spawn(move || { _ = std::io::stdin().read_to_end(&mut vec![]); _ = tx.send(()); }); let closed = rx.recv_timeout(Duration::from_secs(90)).is_ok();
    let plan = fs::read(dir.join("plan.json")).ok().and_then(|t| serde_json::from_slice::<Plan>(&t).ok()).filter(|p| p.from == this()); _ = fs::remove_file(dir.join("plan.json"));
    let Some(p) = plan else { if closed && let Some(t) = target() { launch(&t, None); } return false };
    let done = |problem: Option<String>| { let ok = problem.is_none(); _ = fs::write(dir.join("outcome.json"), serde_json::to_vec(&Outcome { version: p.version.clone(), from: p.from.clone(), problem }).unwrap_or_default()); ok };
    if !closed { return done(Some("GreenAnt didn't close in time, so nothing was changed.".into())); }
    let unchanged = |why: &str| { let r = done(Some(format!("{why}, so nothing was changed."))); launch(&p.target, None); r };
    if !p.fresh.exists() { return unchanged("The unpacked update had gone, perhaps removed by a virus scanner"); }
    let before = dir.join("settings-before.json"); _ = fs::remove_file(&before); if settings.exists() && fs::copy(settings, &before).is_err() { return unchanged("Your settings couldn't be backed up"); }
    let keep = || if let Some(d) = p.spare.parent().and_then(Path::parent) { _ = fs::write(d.join(KEEP), ""); };
    if !swap(&p) { if p.target.exists() { return unchanged("The new version couldn't be put in place"); } keep(); let r = done(Some(format!("The update failed part way. Your earlier version is kept at {}.", p.spare.display()))); launch(&p.spare, None); return r; }
    let mut child = launch(&p.target, Some(UPDATED)); let t = Instant::now(); let well = || fs::read_to_string(dir.join("healthy")).is_ok_and(|v| v.trim() == p.version.to_string());
    while let Some(c) = &mut child && t.elapsed() < patience { if well() { papers(&p); return done(None); } if !matches!(c.try_wait(), Ok(None)) { break; } sleep(Duration::from_millis(100)); }
    // It closed, hung or never started: put everything back.
    if let Some(mut c) = child { _ = c.kill(); _ = c.wait(); }
    let broken = p.fresh.with_extension("broken"); let back = if cfg!(target_os = "linux") { fs::rename(&p.spare, &p.target).is_ok() } else { moved(&p.target, &broken).is_ok() && moved(&p.spare, &p.target).is_ok() }; if before.exists() { settings_back(&before, settings); } if !back { keep(); }
    let r = done(Some(if back { format!("GreenAnt {} didn't start properly, so {} and your settings were put back.", p.version, p.from) } else { format!("GreenAnt {} didn't start properly and {} couldn't be put back. It's kept at {}.", p.version, p.from, p.spare.display()) }));
    launch(if back { &p.target } else { &p.spare }, None); r
}
/// Renews the licence and privacy note beside the program, but only if they're GreenAnt's own unchanged copies. Anything else there is yours.
fn papers(p: &Plan) { if let (Some(from), Some(to)) = (p.fresh.parent(), p.target.parent()) { for (n, ours) in [("LICENSE", include_str!("../../../LICENSE")), ("PRIVACY.md", include_str!("../../../PRIVACY.md"))] { if fs::read_to_string(to.join(n)).is_ok_and(|t| same(&t, ours)) { _ = fs::copy(from.join(n), to.join(n)); } } } }
pub fn same(a: &str, b: &str) -> bool { a.replace('\r', "") == b.replace('\r', "") }

/// The new version says it's working.
pub fn healthy(dir: &Path) { _ = fs::write(dir.join("healthy"), crate::THIS); }
/// How the last update went, told once.
pub fn outcome(dir: &Path) -> Option<Outcome> { let f = dir.join("outcome.json"); let o = serde_json::from_slice(&fs::read(&f).ok()?).ok(); _ = fs::remove_file(f); o }
/// Clears away what a finished update left: the unpacked folder and old downloads.
pub fn tidy(dir: &Path, target: &Path) {
    if let Some(s) = stage(target) { clear(&s); }
    for e in fs::read_dir(dir).into_iter().flatten().flatten() { let n = e.file_name().to_string_lossy().into_owned(); if let Some((v, _)) = n.split_once("-GreenAnt-") && Version::parse(v).is_ok_and(|v| v <= this()) { _ = fs::remove_file(e.path()); } }
}
