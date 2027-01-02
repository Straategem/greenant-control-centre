//! Checks a release the way the app will, with the real key, website and GitHub. Run after signing: `live FOLDER latest.json`, and once the website is published: `live FOLDER`.
use greenant_update::{Source, fetch::{check, download, genuine}, list::read};
fn main() -> Result<(), String> {
    let mut a = std::env::args().skip(1); let d = std::path::PathBuf::from(a.next().ok_or("Which folder?")?); std::fs::create_dir_all(&d).map_err(|e| e.to_string())?; let s = Source::real();
    let l = match a.next() { Some(f) => read(&std::fs::read_to_string(f).map_err(|e| e.to_string())?, &s.keys)?, None => { let f = check(&s, None)?; println!("the live list is genuine; newer than this code: {}, supported: {}", f.newer, f.supported); f.list } };
    let p = download(&s, &l, &d, &|_| true)?; println!("{} downloaded from GitHub, genuine: {}", l.version, l.file().is_some_and(|f| genuine(&p, f))); Ok(())
}
