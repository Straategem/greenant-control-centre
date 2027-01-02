//! Getting the list and the download. A broken download carries on where it stopped.
use crate::{Source, list::{File, Found, List, judge, read, to_hex}, this, Version};
use aws_lc_rs::digest::{Context, SHA256};
use std::{fs, io::{Read, Write}, path::{Path, PathBuf}, time::Duration};
use ureq::Agent;

fn agent(s: &Source) -> Agent {
    let t = |n| Some(Duration::from_secs(n));
    // The same name for everyone, with no version or system in it.
    Agent::config_builder().https_only(s.https_only).max_redirects(0).max_redirects_will_error(false).user_agent("GreenAnt").http_status_as_error(false).timeout_connect(t(15)).timeout_recv_response(t(30)).timeout_per_read(t(45)).timeout_recv_body(t(3600)).build().into()
}
/// Where a download may be passed on to, if it's one of GitHub's own addresses.
pub fn onward(s: &Source, to: &str) -> bool { to.strip_prefix("https://").and_then(|r| r.split_once('/')).is_some_and(|(h, _)| s.hosts.contains(&h)) }
const OFFLINE: &str = "GreenAnt couldn't reach the update server. Check your connection and try again.";

pub fn check(s: &Source, seen: Option<&Version>) -> Result<Found, String> {
    let mut r = agent(s).get(&s.list).call().map_err(|_| OFFLINE)?; if r.status() != 200 { return Err(format!("The update server answered with {}. Try again later.", r.status().as_u16())); }
    let text = r.body_mut().with_config().limit(262_144).read_to_string().map_err(|_| OFFLINE)?; judge(read(&text, &s.keys)?, &this(), seen)
}
pub fn hash(file: &Path) -> std::io::Result<String> { let mut f = fs::File::open(file)?; let mut c = Context::new(&SHA256); let mut b = vec![0; 1 << 16]; loop { let n = f.read(&mut b)?; if n == 0 { return Ok(to_hex(c.finish().as_ref())); } c.update(&b[..n]); } }
/// Whether this file is exactly the one in the signed list.
pub fn genuine(p: &Path, f: &File) -> bool { fs::metadata(p).is_ok_and(|m| m.len() == f.size) && hash(p).is_ok_and(|h| h.eq_ignore_ascii_case(&f.sha256)) }
pub fn place(dir: &Path, l: &List) -> Option<PathBuf> { Some(dir.join(format!("{}-{}", l.version, l.file()?.name))) }

/// Downloads and checks. `go` hears how much has arrived, and can stop it by returning false; what has arrived is kept for next time.
pub fn download(s: &Source, l: &List, dir: &Path, go: &dyn Fn(u64) -> bool) -> Result<PathBuf, String> {
    let (f, done, url) = l.file().zip(place(dir, l)).zip(l.address(s)).map(|((f, p), u)| (f, p, u)).ok_or("This update has no download for your system.")?;
    if genuine(&done, f) { return Ok(done); } _ = fs::remove_file(&done); let disk = |e: std::io::Error| format!("The update couldn't be saved: {e}");
    fs::create_dir_all(dir).map_err(disk)?; let mut part = done.clone().into_os_string(); part.push(".part"); let part = PathBuf::from(part);
    let mut have = fs::metadata(&part).map_or(0, |m| m.len()); if have > f.size { _ = fs::remove_file(&part); have = 0; }
    if have < f.size {
        let (a, mut url, mut hops) = (agent(s), url, 0);
        let mut r = loop {
            let mut q = a.get(&url); if have > 0 { q = q.header("Range", format!("bytes={have}-")); } let r = q.call().map_err(|_| OFFLINE)?; if !r.status().is_redirection() { break r; }
            let to = r.headers().get("location").and_then(|v| v.to_str().ok()).filter(|t| onward(s, t)).ok_or("The download server pointed somewhere unexpected, so GreenAnt didn't follow.")?.to_string(); hops += 1; if hops > 4 { return Err(OFFLINE.into()); } url = to;
        };
        let on = r.status() == 206 && r.headers().get("content-range").and_then(|v| v.to_str().ok()).is_some_and(|v| v.starts_with(&format!("bytes {have}-")) && v.ends_with(&format!("/{}", f.size)));
        if !on && r.status() != 200 { if have > 0 { _ = fs::remove_file(&part); } return Err(format!("The download server answered with {}. Try again later.", r.status().as_u16())); }
        if !on { have = 0; } let mut out = fs::OpenOptions::new().create(true).write(true).append(on).truncate(!on).open(&part).map_err(disk)?;
        let mut body = r.body_mut().as_reader().take(f.size - have + 1); let mut b = vec![0; 1 << 16];
        loop {
            if !go(have) { return Err("Download paused.".into()); }
            let n = match body.read(&mut b) { Ok(n) => n, Err(_) => return Err("The download was interrupted. Try again and it will carry on from where it stopped.".into()) };
            if n == 0 { break; } out.write_all(&b[..n]).map_err(disk)?; have += n as u64;
        }
        out.sync_all().map_err(disk)?; if have < f.size { return Err("The download stopped early. Try again and it will carry on from where it stopped.".into()); }
    }
    if !genuine(&part, f) { _ = fs::remove_file(&part); return Err("The download didn't match the signed update, so it was deleted. Nothing was installed.".into()); }
    fs::rename(&part, &done).map_err(disk)?; go(f.size); Ok(done)
}
