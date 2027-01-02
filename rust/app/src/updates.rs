//! Decides when to look for updates and what to show, and does the slow parts in the background. GreenAnt stays offline until the person chooses otherwise.
use greenant_core::settings::Settings;
use greenant_update::{Source, Version, fetch, install::{self, Outcome}, list::{Found, List}, this};
use std::{fs, path::{Path, PathBuf}, sync::{Arc, atomic::{AtomicBool, Ordering}}, thread, time::{Duration, Instant}};

const DAY: u64 = 86_400; const HOUR: u64 = 3_600;
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Stage { #[default] Idle, Checking, Downloading { have: u64, size: u64, left: Option<u64> }, Ready, Installing, Restart }
/// What the window shows.
#[derive(Clone, Debug, Default)]
pub struct Updates { pub stage: Stage, pub found: Option<Found>, pub note: String, pub can: bool, pub now: u64, pub next: u64, pub by_hand: bool }
/// What the person asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ask { Check, Download, Pause, Install, Later, Every(i32), Auto(bool), NoRestart }
/// What the background should do.
#[derive(Clone, Debug, PartialEq)]
pub enum Work { Check(Option<Version>), Download(List), Pause, Install(List) }
/// What the background found out.
pub enum News { Checked(Result<Found, String>), Arriving { have: u64, size: u64, left: Option<u64> }, Downloaded(Result<(), String>), Prepared(Result<(), String>), Last(Outcome) }

impl Updates {
    fn new(&self) -> Option<&Found> { self.found.as_ref().filter(|f| f.newer) }
    /// Whether to show the small mark in the menu.
    pub fn waiting(&self, s: &Settings) -> bool { self.new().is_some() && self.now >= s.update_later }
    fn look(&mut self, s: &Settings, by_hand: bool) -> Option<Work> { self.by_hand = by_hand; self.stage = Stage::Checking; self.note.clear(); Some(Work::Check(Version::parse(&s.update_seen).ok())) }
    fn fetch(&mut self) -> Option<Work> { let l = self.new().filter(|_| self.can)?.list.clone(); self.stage = Stage::Downloading { have: 0, size: l.file()?.size, left: None }; self.note.clear(); Some(Work::Download(l)) }

    pub fn ask(&mut self, a: Ask, s: &mut Settings) -> Option<Work> {
        match (a, &self.stage) {
            (Ask::Check, Stage::Idle) => return self.look(s, true),
            (Ask::Download, Stage::Idle) => return self.fetch(),
            (Ask::Pause, Stage::Downloading { .. }) => return Some(Work::Pause),
            (Ask::Install, Stage::Ready) => { let l = self.new()?.list.clone(); self.stage = Stage::Installing; self.note.clear(); return Some(Work::Install(l)); }
            (Ask::NoRestart, _) => { self.stage = Stage::Ready; self.note = "GreenAnt couldn't restart itself. Nothing was changed.".into(); }
            (Ask::Later, _) => { s.update_later = self.now + DAY; s.update_told.clear(); }
            (Ask::Every(h), _) => { s.update_hours = h; self.next = 0; }
            (Ask::Auto(on), _) => { s.update_download = on; if on && self.stage == Stage::Idle { return self.fetch(); } }
            _ => {}
        } None
    }
    /// Once a tick. Gives back work to start, something to tell the person, and whether the settings changed.
    pub fn tick(&mut self, unix: u64, s: &mut Settings) -> (Option<Work>, Option<String>, bool) {
        self.now = unix; let mut save = false; if s.update_later > unix + 2 * DAY { s.update_later = 0; save = true; } if s.update_checked.max(s.update_tried) > unix { (s.update_checked, s.update_tried) = (0, 0); save = true; } // the clock was changed
        if s.update_hours > 0 && self.stage == Stage::Idle && unix >= self.next {
            // Looks at each start, but not more than once an hour however often it's opened.
            let wait = if self.found.is_none() { HOUR } else { s.update_hours as u64 * HOUR }; let due = (s.update_checked + wait).max(s.update_tried + HOUR); if unix >= due { return (self.look(s, false), None, save); } self.next = due;
        }
        if self.waiting(s) && let Some(f) = self.new() { let n = f.list.version.to_string(); if s.update_told != n { let t = format!("GreenAnt {n} is available. {}", f.list.summary); s.update_told = n; return (None, Some(t), true); } } (None, None, save)
    }
    pub fn hear(&mut self, n: News, s: &mut Settings) -> Option<Work> {
        match n {
            News::Checked(r) => {
                self.stage = Stage::Idle; self.next = 0; s.update_tried = self.now;
                match r { Ok(f) => { s.update_checked = self.now; s.update_seen = f.list.version.to_string(); self.found = Some(f); if s.update_download { return self.fetch(); } } Err(e) => if self.by_hand { self.note = e; } else if !e.contains("couldn't reach") { self.note = e; } }
            }
            News::Arriving { have, size, left } => if matches!(self.stage, Stage::Downloading { .. }) { self.stage = Stage::Downloading { have, size, left }; },
            News::Downloaded(r) => match r { Ok(()) => self.stage = Stage::Ready, Err(e) => { self.stage = Stage::Idle; self.note = e; } },
            News::Prepared(r) => match r { Ok(()) => self.stage = Stage::Restart, Err(e) => { self.stage = Stage::Idle; self.note = e; } },
            News::Last(o) => self.note = o.problem.unwrap_or_else(|| format!("Updated from {} to {}.", o.from, o.version)),
        } None
    }
}

/// Does the slow parts on their own threads, and reports back.
pub struct Worker { dir: PathBuf, target: Option<PathBuf>, stop: Arc<AtomicBool>, say: Arc<dyn Fn(News) + Send + Sync> }
impl Worker {
    pub fn new(dir: &Path, updated: bool, say: impl Fn(News) + Send + Sync + 'static) -> Worker {
        let w = Worker { dir: dir.join("updates"), target: install::target(), stop: Arc::default(), say: Arc::new(say) };
        let (d, t, say) = (w.dir.clone(), w.target.clone(), w.say.clone()); thread::spawn(move || {
            // After an update, the earlier version writes how it went a moment after this one starts.
            let start = Instant::now(); loop { if let Some(o) = install::outcome(&d) { say(News::Last(o)); break; } if !updated || start.elapsed() > Duration::from_secs(20) { break; } thread::sleep(Duration::from_millis(500)); }
            if !updated && d.is_dir() && let Some(t) = t { install::tidy(&d, &t); } // a fresh update keeps the earlier version until the next start
        }); w
    }
    pub fn can(&self) -> bool { self.target.as_deref().is_some_and(install::possible) }
    pub fn begin(&self, w: Work) {
        let (say, dir, stop, target) = (self.say.clone(), self.dir.clone(), self.stop.clone(), self.target.clone());
        match w {
            Work::Pause => stop.store(true, Ordering::Relaxed),
            Work::Check(seen) => _ = thread::spawn(move || say(News::Checked(fetch::check(&Source::here(), seen.as_ref())))),
            Work::Download(l) => { stop.store(false, Ordering::Relaxed); _ = thread::spawn(move || {
                let size = l.file().map_or(0, |f| f.size); let start = Instant::now(); let (first, last) = (std::cell::Cell::new(None), std::cell::Cell::new(Duration::ZERO));
                let r = fetch::download(&Source::here(), &l, &dir, &|have| { let t = start.elapsed(); let from = first.get().unwrap_or_else(|| { first.set(Some(have)); have }); if have == size || t.saturating_sub(last.get()) > Duration::from_millis(250) { last.set(t); let rate = (have - from) as f64 / t.as_secs_f64().max(0.01); say(News::Arriving { have, size, left: (t.as_secs() >= 3 && rate > 1000.0).then(|| ((size - have) as f64 / rate) as u64) }); } !stop.load(Ordering::Relaxed) }); say(News::Downloaded(r.map(|_| ())));
            }); }
            Work::Install(l) => _ = thread::spawn(move || say(News::Prepared(match (fetch::place(&dir, &l), target) { (Some(f), Some(t)) => fs::create_dir_all(&dir).map_err(|e| e.to_string()).and_then(|()| install::prepare(&dir, &l, &f, &t)), _ => Err("This update has no download for your system.".into()) }))),
        }
    }
}
/// For pretend computers and tests.
pub fn pretend(version: &str) -> Updates {
    use greenant_update::list::{File, Kind, Past, SYSTEM}; let v = |s| Version::parse(s).expect("a version"); let l = List { version: v(version), released: "2027-01-02".into(), kind: Kind::Feature, summary: "Automatic updates that you control.".into(), notes: ["Checks for updates when you choose", "Downloads carry on if they're interrupted", "Goes back by itself if a new version doesn't start"].map(String::from).to_vec(), oldest_supported: None, files: [(SYSTEM.to_string(), File { name: "GreenAnt-example.zip".into(), size: 10_400_000, sha256: "0".repeat(64) })].into(), history: vec![Past { version: v("0.5.0-beta"), released: "2027-01-02".into(), notes: vec!["A scan the first time you open it".into(), "An optimiser with undo".into()] }] };
    Updates { found: Some(Found { newer: l.version > this(), supported: true, list: l }), can: true, now: 1_800_000_000, ..Default::default() }
}
