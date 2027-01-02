//! Does the brain's jobs on background threads, so the window never waits and battery switching carries on while it's hidden.
use crate::agent;
use crate::{brain::{Brain, Do, Job, Page, Reading, View}, updates::{News, Worker}};
use greenant_core::{battery::Health, engine::Engine, fans::{FanRequest, FanStatus}, follow::Rgb, history, pc::{Date, Offer, Pc}, settings::{self, Loaded, write_safely}};
use greenant_hw::{self as hw, Drive, KeepingAwake, Startup, ThisPc, button::Button, lights::{Light, Lights}, programs::Programs, sensors::Sensors, service};
use std::{fs, io::Write, path::{Path, PathBuf}, sync::{Arc, Mutex, atomic::{AtomicBool, Ordering}, mpsc::{Receiver, RecvTimeoutError, Sender, channel}}, thread, time::{Duration, Instant, SystemTime, UNIX_EPOCH}};

pub enum Msg { Do(Do), Shown(bool), Answer(Option<FanStatus>), Lights(Vec<Light>), LightFailed(String, String), Scanned(Pc), Offers(Option<Vec<Offer>>), Health(Option<Health>), Startup(Vec<Startup>, String), Drives(Vec<Drive>), Update(News) }
enum Paint { Find, Set(String, Rgb, i32, bool) }
#[derive(Clone)]
pub struct Link { pub tx: Sender<Msg>, view: Arc<Mutex<Arc<View>>>, done: Arc<AtomicBool> }
impl Link {
    pub fn view(&self) -> Arc<View> { self.view.lock().unwrap_or_else(|e| e.into_inner()).clone() }
    pub fn send(&self, d: Do) { _ = self.tx.send(Msg::Do(d)); }
    /// Puts everything back, waiting at most a few seconds.
    pub fn quit(&self) { self.send(Do::Quit); let start = Instant::now(); while !self.done.load(Ordering::Acquire) && start.elapsed() < Duration::from_secs(15) { thread::sleep(Duration::from_millis(20)); } }
}

/// `changed` is called when there's something new to show.
pub fn start(dir: PathBuf, updated: bool, changed: impl Fn() + Send + 'static) -> std::io::Result<Link> {
    let (tx, rx) = channel(); let link = Link { tx, view: Arc::default(), done: Arc::default() }; let mine = link.clone();
    thread::Builder::new().name("brain".into()).spawn(move || {
        let log = dir.join("errors.log"); let old = std::panic::take_hook(); std::panic::set_hook(Box::new(move |i| { note_error(&log, &i.to_string()); old(i); }));
        for _ in 0..4 { if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| work(&dir, updated, &mine, &rx, &changed))).is_ok() { return; } thread::sleep(Duration::from_secs(1)); } // the settings on disk hold the way back, so starting again is safe
        mine.done.store(true, Ordering::Release);
    })?; Ok(link)
}
fn work(dir: &Path, updated: bool, link: &Link, rx: &Receiver<Msg>, changed: &dyn Fn()) {
    let mut file = dir.join("settings.json"); let mut warn = None;
    let s = match settings::load(&file) {
        Loaded::Fine(s) | Loaded::New(s) => s,
        Loaded::Damaged(s) => { warn = Some("Your settings file was damaged, so GreenAnt started fresh. The old file is kept beside it, ending in .bad."); s }
        Loaded::Unreadable(s) => { file = dir.join("settings-new.json"); warn = Some("Your settings file couldn't be read, so GreenAnt is using fresh settings and leaving that file alone."); s }
    };
    let mut b = Brain::new(Engine::new(ThisPc::default(), *s, file)); b.view.can = hw::can(); b.view.service = service::installed(); if let Some(w) = warn { b.warn(w.into()); }
    b.view.autostart = hw::autostart::is_on(); let mut button = Button::find(); b.view.button = button.as_ref().map(|b| b.name().unwrap_or("Custom"));
    let publish = |b: &Brain<ThisPc>| *link.view.lock().unwrap_or_else(|e| e.into_inner()) = Arc::new(b.view.clone());
    // Until the risk notice is accepted, GreenAnt only waits. Nothing on the computer changes.
    b.view.notice = !b.engine.settings.accepted_risk;
    while b.view.notice {
        publish(&b); changed();
        match rx.recv() { Ok(Msg::Do(Do::Accept)) => b.act(Do::Accept), Ok(Msg::Do(Do::Change(f))) => { f(&mut b.engine.settings); b.view.settings = b.engine.settings.clone(); } Ok(Msg::Do(Do::Quit)) | Err(_) => { link.done.store(true, Ordering::Release); return; } _ => {} }
    }
    let updates = { let tx = link.tx.clone(); Worker::new(dir, updated, move |n| _ = tx.send(Msg::Update(n))) }; b.view.updates.can = updates.can();
    let ask = asker(link.tx.clone()); let paint = painter(link.tx.clone()); _ = paint.send(Paint::Find); let ts = |f: fn() -> Msg| { let tx = link.tx.clone(); thread::spawn(move || _ = tx.send(f())); };
    ts(|| Msg::Health(hw::battery_health())); ts(|| Msg::Drives(hw::drives())); let s = &b.engine.settings; let (first, tell) = (!s.welcomed || !s.asked_control, s.agent); if first || tell { b.act(Do::Scan(false)); b.engine.settings.welcomed = true; } if tell { ts(|| Msg::Startup(hw::startup_apps(), String::new())); } agent::forget(dir);
    let log = dir.join("battery-history.csv"); _ = history::trim(&log, 4_000_000);
    let start = Instant::now(); let (mut sensors, mut programs, mut awake) = (Sensors::default(), Programs::default(), KeepingAwake::default());
    let (mut shown, mut next, mut n, mut page, mut r) = (true, Instant::now(), 0u64, None, Reading::default()); let mut light_look = Instant::now();
    loop {
        let msg = match rx.recv_timeout(next.saturating_duration_since(Instant::now())) { Ok(m) => Some(m), Err(RecvTimeoutError::Timeout) => None, Err(RecvTimeoutError::Disconnected) => Some(Msg::Do(Do::Quit)) };
        match msg {
            None => {
                n += 1; next = Instant::now() + Duration::from_secs(if shown { 1 } else { 3 }); r.battery = hw::battery(); r.unix_seconds = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
                if n % 5 == 1 { r.graphics = hw::graphics(); b.view.service = service::installed(); }
                if shown || n % 4 == 1 { r.sample = sensors.read(r.battery.on_ac && !r.graphics.nvidia_asleep); }
                r.pressed = button.as_mut().and_then(Button::pressed); if r.pressed.is_some() { b.view.button = button.as_ref().and_then(Button::name); }
                let games = !b.engine.settings.games.is_empty() || b.engine.playing().is_some(); r.running = (n % 3 == 1 && games).then(|| programs.running());
                b.tick(start.elapsed(), r.clone());
                agent::serve(dir, |q| { if q.tool == "greenant_status" && let Some(v) = programs.busy() { b.view.busy = v; } b.agent(q) });
                if shown && (n % 5 == 0 || page != Some(b.page)) { extras(&mut b, &mut programs, &mut awake, &log); }
                if n % 20 == 0 { b.view.refresh = greenant_core::engine::Machine::refresh(&b.engine.machine); if light_look.elapsed() > Duration::from_secs(60) { light_look = Instant::now(); _ = paint.send(Paint::Find); } }
            }
            Some(Msg::Do(Do::Quit)) => { b.act(Do::Quit); for j in b.jobs() { match j { Job::Ask(r) => _ = service::ask(&r), Job::Log(l) => add_line(&log, &l), _ => {} } } link.done.store(true, Ordering::Release); return; }
            Some(Msg::Do(d)) => b.act(d),
            Some(Msg::Shown(s)) => { if s && !shown { next = Instant::now(); } shown = s; }
            Some(Msg::Answer(a)) => b.answered(a),
            Some(Msg::Lights(l)) => b.lights(l),
            Some(Msg::LightFailed(id, why)) => b.light_failed(&id, &why),
            Some(Msg::Scanned(pc)) => { b.view.pc = Some(pc); b.view.scanning = false; b.view.scan_note.clear(); }
            Some(Msg::Offers(o)) => { b.view.scanning = false; b.view.scan_note = match &o { None => "Windows Update couldn't be asked just now.", Some(o) if o.is_empty() => "Windows Update has no newer drivers to offer.", Some(_) => "Checked with Windows Update." }.into(); b.view.offers = o.unwrap_or_default(); }
            Some(Msg::Health(h)) => b.health(h),
            Some(Msg::Update(n)) => b.update_news(n),
            Some(Msg::Startup(l, note)) => { b.view.startup = l; b.view.startup_note = note; }
            Some(Msg::Drives(d)) => { if let Some(w) = hw::drive_warning(&d) { b.warn(w); } b.view.drives = d; }
        }
        if page != Some(b.page) { page = Some(b.page); if b.page == Page::Startup { ts(|| Msg::Startup(hw::startup_apps(), String::new())); } if matches!(b.page, Page::Pc | Page::Optimise) && b.view.pc.is_none() { b.act(Do::Scan(false)); } extras(&mut b, &mut programs, &mut awake, &log); }
        for j in b.jobs() { match j {
            Job::Ask(r) => _ = ask.send(r),
            Job::Paint { id, colour, percent, keep } => _ = paint.send(Paint::Set(id, colour, percent, keep)),
            Job::Tell(t) => _ = thread::spawn(move || hw::notify(&t)),
            Job::Log(l) => add_line(&log, &l),
            Job::Scan(false) => ts(|| Msg::Scanned(hw::scan())), Job::Scan(true) => ts(|| Msg::Offers(hw::driver_offers(true))),
            Job::Startup(a, on) => { let tx = link.tx.clone(); thread::spawn(move || { let ok = hw::set_startup(&a, on); _ = tx.send(Msg::Startup(hw::startup_apps(), if ok { String::new() } else { format!("{} couldn't be changed.", a.label) })); }); }
            Job::Autostart(on) => { if !hw::autostart::set(on) { b.view.startup_note = "That couldn't be changed.".into(); } b.view.autostart = hw::autostart::is_on(); }
            Job::Update(w) => updates.begin(w),
            Job::SaveBackup(t) => b.view.backup_note = match save_backup(&t) { Some(p) => format!("Saved to {p}"), None => "The backup couldn't be saved.".into() },
        } }
        publish(&b); if shown { changed(); }
    }
}
/// Keeps errors in a small file on this computer. It never goes anywhere, and your user name is left out.
pub fn note_error(log: &Path, text: &str) {
    let text = match home().and_then(|h| h.to_str().map(String::from)).filter(|h| h.len() > 3) { Some(h) => text.replace(&h, "~"), None => text.into() }; if fs::metadata(log).is_ok_and(|m| m.len() > 200_000) { _ = fs::remove_file(log); }
    if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(log) { let d = Date::today(); _ = writeln!(f, "{}-{:02}-{:02} {} {text}", d.year, d.month, d.day, env!("CARGO_PKG_VERSION")); }
}
fn extras(b: &mut Brain<ThisPc>, programs: &mut Programs, awake: &mut KeepingAwake, log: &Path) {
    match b.page {
        Page::Battery => { if let Some(v) = programs.busy() { b.view.busy = v; } b.view.on_nvidia = if b.view.graphics.nvidia { awake.read() } else { vec![] }; let full = b.view.battery.full_wh; b.view.report = fs::read_to_string(log).map(|t| history::report(&t, full)).unwrap_or_default(); b.view.switch = hw::switch_check(); }
        Page::Games => { let mut v: Vec<_> = programs.running().into_iter().collect(); v.sort(); b.view.running = v; }
        _ => {}
    }
}
fn add_line(file: &Path, line: &str) {
    let new = !file.exists(); if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(file) { _ = f.write_all(if new { format!("{}{line}", history::HEADER) } else { line.into() }.as_bytes()); }
}
/// One request at a time, in order.
fn asker(tx: Sender<Msg>) -> Sender<FanRequest> { let (a, rx) = channel::<FanRequest>(); thread::spawn(move || for r in rx { if tx.send(Msg::Answer(service::ask(&r))).is_err() { break; } }); a }
fn painter(tx: Sender<Msg>) -> Sender<Paint> {
    let (a, rx) = channel(); thread::spawn(move || { let mut l = Lights::default(); for p in rx { let sent = match p { Paint::Find => tx.send(Msg::Lights(l.find())), Paint::Set(id, c, percent, keep) => match l.set(&id, c, percent, keep) { Ok(()) => Ok(()), Err(e) => tx.send(Msg::LightFailed(id, e)) } }; if sent.is_err() { break; } } }); a
}

// ---- backups sit in your home folder, where they're easy to find ----
fn home() -> Option<PathBuf> { std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from).filter(|p| p.is_absolute()) }
fn save_backup(text: &str) -> Option<String> { let d = Date::today(); let p = home()?.join(format!("GreenAnt backup {}-{:02}-{:02}.json", d.year, d.month, d.day)); write_safely(&p, text.as_bytes()).ok()?; Some(p.file_name()?.to_string_lossy().into_owned() + " in your home folder") }
/// The newest backup in your home folder.
pub fn newest_backup() -> Option<PathBuf> { newest_in(&home()?) }
pub fn newest_in(dir: &Path) -> Option<PathBuf> { fs::read_dir(dir).ok()?.flatten().map(|e| e.path()).filter(|p| p.is_file() && p.file_name().is_some_and(|n| { let n = n.to_string_lossy(); n.starts_with("GreenAnt backup ") && n.ends_with(".json") })).max() }
/// Reads a backup, refusing anything far too big to be one.
pub fn read_file(p: &Path) -> String { if fs::metadata(p).is_ok_and(|m| m.is_file() && m.len() < 1_000_000) { fs::read_to_string(p).unwrap_or_default() } else { String::new() } }
