//! A practice server on this computer, good and bad updates, and every way a download can go wrong.
use greenant_update::{Source, Version, fetch::{check, download, genuine, onward}, install::{possible, prepare, same, settings_back, target_of, tidy}, list::{Envelope, File, Kind, List, PURPOSE, Past, SYSTEM, judge, read, to_hex}, this};
use aws_lc_rs::{digest::{SHA256, digest}, rand::SystemRandom, signature::{Ed25519KeyPair, KeyPair}};
use std::{cell::Cell, collections::BTreeMap, fs, io::{BufRead, BufReader, Write}, net::TcpListener, path::PathBuf, sync::{Arc, Mutex}};

fn key() -> (Ed25519KeyPair, [u8; 32]) { let k = Ed25519KeyPair::from_pkcs8(Ed25519KeyPair::generate_pkcs8(&SystemRandom::new()).unwrap().as_ref()).unwrap(); let p = k.public_key().as_ref().try_into().unwrap(); (k, p) }
fn v(s: &str) -> Version { Version::parse(s).unwrap() }
fn list(version: &str, data: &[u8]) -> List { List { version: v(version), released: "2027-01-02".into(), kind: Kind::Security, summary: "Better".into(), notes: vec!["A fix".into()], oldest_supported: None, files: BTreeMap::from([(SYSTEM.to_string(), File { name: "GreenAnt-test.zip".into(), size: data.len() as u64, sha256: to_hex(digest(&SHA256, data).as_ref()) })]), history: vec![Past { version: v("0.4.0-beta"), released: "2026-12-30".into(), notes: vec!["First".into()] }] } }
fn sign_as(k: &Ed25519KeyPair, purpose: &[u8], l: &List) -> String { let signed = serde_json::to_string(l).unwrap(); serde_json::to_string(&Envelope { signature: to_hex(k.sign(&[purpose, signed.as_bytes()].concat()).as_ref()), signed }).unwrap() }
fn sign(k: &Ed25519KeyPair, l: &List) -> String { sign_as(k, PURPOSE, l) }
fn folder(n: &str) -> PathBuf { let d = std::env::temp_dir().join(format!("greenant-update-{n}-{}", std::process::id())); _ = fs::remove_dir_all(&d); fs::create_dir_all(&d).unwrap(); d }

#[derive(Clone, Copy, PartialEq)] enum Mood { Good, NoRange, CutShort, Missing, WrongRange, Elsewhere }
/// Serves the list and one file, and notes what was asked for.
fn server(text: String, data: Vec<u8>, mood: Arc<Mutex<Mood>>) -> (String, Arc<Mutex<Vec<String>>>) {
    let l = TcpListener::bind("127.0.0.1:0").unwrap(); let at = format!("http://{}/", l.local_addr().unwrap()); let log = Arc::new(Mutex::new(vec![])); let notes = log.clone();
    std::thread::spawn(move || for s in l.incoming().flatten() {
        let mut s = s; let mut r = BufReader::new(s.try_clone().unwrap()); let mut ask = String::new(); loop { let mut line = String::new(); if r.read_line(&mut line).unwrap_or(0) < 3 { break; } ask += &line; } let low = ask.to_lowercase(); let mood = *mood.lock().unwrap();
        let from = low.split("range: bytes=").nth(1).and_then(|t| t.split('-').next()).and_then(|n| n.parse::<usize>().ok()); notes.lock().unwrap().push(ask);
        let (head, body) = if low.starts_with("get /latest.json") && mood != Mood::Elsewhere { ("200 OK".to_string(), text.clone().into_bytes()) } else if mood == Mood::Elsewhere { ("302 Found\r\nLocation: https://example.com/x".into(), vec![]) } else if mood == Mood::Missing { ("404 Not Found".into(), b"no".to_vec()) } else { match from { Some(n) if mood != Mood::NoRange => { let say = if mood == Mood::WrongRange { 0 } else { n }; (format!("206 Partial Content\r\nContent-Range: bytes {say}-{}/{}", data.len() - 1, data.len()), data[n..].to_vec()) } _ => ("200 OK".into(), data.clone()) } };
        let send = if mood == Mood::CutShort && !low.starts_with("get /latest") { body.len() / 2 } else { body.len() }; _ = write!(s, "HTTP/1.1 {head}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len()); _ = s.write_all(&body[..send]);
    }); (at, log)
}
fn source(at: &str, k: [u8; 32]) -> Source { Source { list: format!("{at}latest.json"), files: at.into(), keys: vec![k], https_only: false, hosts: &[] } }

#[test] fn only_a_list_signed_by_greenant_counts() {
    let ((k, p), (other, spare)) = (key(), key()); let l = list("99.0.0", b"x"); let good = sign(&k, &l); assert_eq!(read(&good, &[p]).unwrap(), l); assert!(read(&sign(&other, &l), &[p]).is_err()); assert!(read(&sign(&other, &l), &[p, spare]).is_ok(), "the spare key counts too"); assert!(read(&good, &[]).is_err());
    assert!(read(&good.replace("99.0.0", "99.0.1"), &[p]).is_err(), "changed after signing"); assert!(read(&sign_as(&k, b"", &l), &[p]).is_err(), "signed for something else");
    for t in ["", "{}", "[]", "{\"signed\":\"{}\",\"signature\":\"\"}", "{\"signed\":\"{}\",\"signature\":\"zz\"}", "{\"signed\":\"{}\",\"signature\":\"é1\"}"] { assert!(read(t, &[p]).is_err(), "{t}"); }
}
#[test] fn a_signed_list_still_has_to_make_sense() {
    let (k, p) = key(); for name in ["../evil.zip", "a/b.zip", "a\\b.zip", "", ".hidden", "a b", "https:x"] { let mut l = list("99.0.0", b"x"); l.files.get_mut(SYSTEM).unwrap().name = name.into(); assert!(read(&sign(&k, &l), &[p]).is_err(), "{name}"); }
    let mut l = list("99.0.0", b"x"); l.files.get_mut(SYSTEM).unwrap().size = u64::MAX; assert!(read(&sign(&k, &l), &[p]).is_err()); let mut l = list("99.0.0", b"x"); l.files.get_mut(SYSTEM).unwrap().sha256 = "00".into(); assert!(read(&sign(&k, &l), &[p]).is_err()); let mut l = list("99.0.0", b"x"); l.notes.push("a\u{1b}[2J".into()); assert!(read(&sign(&k, &l), &[p]).is_err());
}
#[test] fn versions_only_go_forwards() {
    let now = v("0.4.1-beta"); let f = |s: &str, seen: Option<&str>| judge(list(s, b"x"), &now, seen.map(v).as_ref()); assert!(f("0.4.2-beta", None).unwrap().newer); assert!(f("0.4.10-beta", None).unwrap().newer); assert!(f("0.4.1", None).unwrap().newer, "a full release follows its beta");
    for old in ["0.4.1-beta", "0.4.0-beta", "0.3.9"] { assert!(!f(old, None).unwrap().newer, "{old}"); } assert!(f("0.4.2-beta", Some("0.4.3-beta")).is_err(), "an old list replayed"); assert!(f("0.4.3-beta", Some("0.4.3-beta")).unwrap().newer);
    let mut l = list("0.4.2-beta", b"x"); l.oldest_supported = Some(v("0.4.2-beta")); assert!(!judge(l.clone(), &now, None).unwrap().supported); l.oldest_supported = Some(now.clone()); assert!(judge(l.clone(), &now, None).unwrap().supported); l.files.clear(); assert!(!judge(l, &now, None).unwrap().newer, "nothing for this system");
}
#[test] fn the_real_source_is_fixed_and_encrypted() {
    let s = Source::real(); assert!(s.https_only && s.list == "https://greenant.app/updates/latest.json"); assert_eq!(list("0.4.2-beta", b"x").address(&s).unwrap(), "https://github.com/Straategem/greenant-control-centre/releases/download/v0.4.2-beta/GreenAnt-test.zip"); let (at, log) = server(String::new(), vec![], Arc::new(Mutex::new(Mood::Good))); assert!(check(&Source { https_only: true, ..source(&at, [0; 32]) }, None).is_err()); assert!(log.lock().unwrap().is_empty(), "never asked without encryption");
}
#[test] fn finds_downloads_and_says_nothing_about_you() {
    let (k, p) = key(); let data: Vec<u8> = (0..300_000u32).map(|i| (i * 7) as u8).collect(); let l = list("99.0.0", &data); let (at, log) = server(sign(&k, &l), data.clone(), Arc::new(Mutex::new(Mood::Good))); let s = source(&at, p); let d = folder("good"); let found = check(&s, None).unwrap(); assert!(found.newer && found.supported);
    let seen = Cell::new(0); let f = download(&s, &found.list, &d, &|n| { assert!(n >= seen.get()); seen.set(n); true }).unwrap(); assert_eq!(fs::read(&f).unwrap(), data); assert_eq!(seen.get(), data.len() as u64); let asked = log.lock().unwrap().len(); download(&s, &l, &d, &|_| true).unwrap(); assert_eq!(log.lock().unwrap().len(), asked, "already here, so not fetched again");
    for a in log.lock().unwrap().iter() { for line in a.lines().skip(1) { let h = line.split(':').next().unwrap().to_lowercase(); assert!(["host", "user-agent", "accept", "accept-encoding", "connection", ""].contains(&h.trim()), "sent {line}"); } assert!(a.to_lowercase().contains("user-agent: greenant\r\n"), "{a}"); assert!(!a.contains(&this().to_string())); } _ = fs::remove_dir_all(d);
}
#[test] fn a_broken_download_carries_on() {
    let (k, p) = key(); let data: Vec<u8> = (0..400_000u32).map(|i| (i / 3) as u8).collect(); let l = list("99.0.0", &data); let mood = Arc::new(Mutex::new(Mood::CutShort)); let (at, log) = server(sign(&k, &l), data.clone(), mood.clone()); let s = source(&at, p);
    for (n, then) in [("resume", Mood::Good), ("no-range", Mood::NoRange), ("wrong-range", Mood::WrongRange)] { let d = folder(n); *mood.lock().unwrap() = Mood::CutShort; assert!(download(&s, &l, &d, &|_| true).is_err()); let part = d.join("99.0.0-GreenAnt-test.zip.part"); assert_eq!(fs::metadata(&part).unwrap().len(), 200_000); *mood.lock().unwrap() = then; log.lock().unwrap().clear();
        let r = download(&s, &l, &d, &|_| true); if then == Mood::WrongRange { assert!(r.is_err()); assert!(!part.exists(), "a server that answers oddly means starting again"); *mood.lock().unwrap() = Mood::Good; assert!(download(&s, &l, &d, &|_| true).is_ok()); } else { assert_eq!(fs::read(r.unwrap()).unwrap(), data); assert!(log.lock().unwrap()[0].to_lowercase().contains("range: bytes=200000-")); } _ = fs::remove_dir_all(d); }
    let d = folder("pause"); let calls = Cell::new(0); assert!(download(&s, &l, &d, &|_| { calls.set(calls.get() + 1); calls.get() < 3 }).unwrap_err().contains("paused")); *mood.lock().unwrap() = Mood::Missing; assert!(download(&s, &l, &d, &|_| true).unwrap_err().contains("404")); *mood.lock().unwrap() = Mood::Good; assert!(download(&s, &l, &d, &|_| true).is_ok()); _ = fs::remove_dir_all(d);
}
#[test] fn a_swapped_download_is_refused() {
    let (k, p) = key(); let good = vec![1u8; 5000]; let l = list("99.0.0", &good); for bad in [vec![2u8; 5000], vec![1u8; 4999], vec![1u8; 9000]] { let (at, _) = server(sign(&k, &l), bad, Arc::new(Mutex::new(Mood::Good))); let d = folder("bad"); assert!(download(&source(&at, p), &l, &d, &|_| true).is_err()); assert!(!d.join("99.0.0-GreenAnt-test.zip").exists()); _ = fs::remove_dir_all(d); }
}
#[test] fn nothing_is_installed_unless_it_is_genuine() {
    let d = folder("install"); let t = d.join("app").join("GreenAnt.exe"); fs::create_dir_all(t.parent().unwrap()).unwrap(); fs::write(&t, b"the old one").unwrap(); let f = d.join("99.0.0-GreenAnt-test.zip"); let l = list("99.0.0", b"real"); let same = || assert_eq!(fs::read(&t).unwrap(), b"the old one");
    fs::write(&f, b"fake").unwrap(); assert!(prepare(&d, &l, &f, &t).unwrap_err().contains("no longer matches")); assert!(!f.exists()); same();
    fs::write(&f, b"real").unwrap(); assert!(genuine(&f, l.file().unwrap())); assert!(prepare(&d, &l, &f, &t).unwrap_err().contains("couldn't be unpacked"), "signed, but not a real package"); same(); assert!(!d.join("app/.greenant-update").exists(), "left something behind"); assert!(!d.join("plan.json").exists());
    assert!(prepare(&d, &list("0.0.1", b"real"), &f, &t).unwrap_err().contains("isn't newer")); same(); assert!(possible(&t) && !possible(&d.join("missing/GreenAnt.exe"))); _ = fs::remove_dir_all(d);
    assert_eq!(target_of("/Applications/GreenAnt.app/Contents/MacOS/greenant".as_ref(), true), Some("/Applications/GreenAnt.app".into())); assert_eq!(target_of("/tmp/greenant".as_ref(), true), None); assert!(!possible("/private/var/folders/x/AppTranslocation/1/d/GreenAnt.app".as_ref()));
}
#[test] fn follows_only_to_github() {
    let s = Source::real(); for ok in ["https://release-assets.githubusercontent.com/a?b", "https://github.com/x"] { assert!(onward(&s, ok)); } for no in ["http://github.com/x", "https://github.com.evil.com/x", "https://evil.com/github.com/", "https://a@evil.com/x", "https://github.com:1/x", "https://github.com", "/x", "//evil.com/x", "https://github.com@evil.com/x"] { assert!(!onward(&s, no), "{no}"); }
    let (k, p) = key(); let l = list("99.0.0", b"x"); let (at, log) = server(sign(&k, &l), b"x".to_vec(), Arc::new(Mutex::new(Mood::Elsewhere))); let d = folder("elsewhere"); assert!(check(&source(&at, p), None).is_err(), "the list is never passed on"); assert!(download(&source(&at, p), &l, &d, &|_| true).unwrap_err().contains("unexpected")); assert_eq!(log.lock().unwrap().len(), 2); _ = fs::remove_dir_all(d);
}
#[test] fn going_back_keeps_the_way_to_undo() {
    let d = folder("settings"); let (b, n) = (d.join("before.json"), d.join("settings.json")); fs::write(&b, r#"{"BatteryBrightness":63,"SaverActive":false,"SavedRefresh":0,"SavedPlan":"a"}"#).unwrap(); fs::write(&n, r#"{"BatteryBrightness":10,"SaverActive":true,"SavedRefresh":165,"SavedPlan":"b","New":1}"#).unwrap(); settings_back(&b, &n);
    let v: serde_json::Value = serde_json::from_slice(&fs::read(&n).unwrap()).unwrap(); assert_eq!(v, serde_json::json!({"BatteryBrightness":63,"SaverActive":true,"SavedRefresh":165,"SavedPlan":"b"})); fs::write(&n, "half a fi").unwrap(); settings_back(&b, &n); assert!(fs::read_to_string(&n).unwrap().contains("63"), "a broken file is replaced"); _ = fs::remove_dir_all(d); assert!(same("a\r\nb", "a\nb") && !same("my licence", "MIT"));
}
#[test] fn tidying_never_removes_the_only_good_copy() {
    let d = folder("tidy"); let t = d.join("GreenAnt.exe"); let s = d.join(".greenant-update"); for n in ["one/previous", "two/previous"] { fs::create_dir_all(s.join(n)).unwrap(); } fs::write(s.join("one/keep"), "").unwrap(); fs::write(d.join("0.0.1-GreenAnt-test.zip"), "").unwrap(); fs::write(d.join("99.0.0-GreenAnt-test.zip"), "").unwrap(); fs::write(d.join("my-GreenAnt-notes.txt"), "").unwrap(); tidy(&d, &t);
    assert!(s.join("one/previous").exists() && !s.join("two").exists()); assert!(!d.join("0.0.1-GreenAnt-test.zip").exists() && d.join("99.0.0-GreenAnt-test.zip").exists() && d.join("my-GreenAnt-notes.txt").exists()); fs::remove_file(s.join("one/keep")).unwrap(); tidy(&d, &t); assert!(!s.exists()); _ = fs::remove_dir_all(d);
}
/// Copies already on people's computers only trust this key. If this fails, they could never update again.
#[test] fn the_list_published_for_0_4_1_is_still_trusted() {
    let text = include_str!("fixtures/latest-0.4.1.json"); let keys = Source::real().keys; let l = greenant_update::list::read(text, &keys).unwrap(); assert_eq!(l.version.to_string(), "0.4.1-beta"); assert_eq!(l.files.len(), 3);
    for (a, b) in [("0.4.1-beta", "9.4.1-beta"), ("\"signature\":\"1", "\"signature\":\"2")] { assert!(text.contains(a)); assert!(greenant_update::list::read(&text.replace(a, b), &keys).is_err(), "{a}"); }
}
