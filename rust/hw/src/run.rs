//! Runs a tool that comes with the system, by its full path, and never through a shell.
use std::{io::Read, process::{Command, Stdio}, time::{Duration, Instant}};

/// Its output, or None if it's missing, fails, or takes longer than 20 seconds.
pub fn run(tool: &str, args: &[&str]) -> Option<String> { run_for(tool, args, Duration::from_secs(20)) }
pub fn run_for(tool: &str, args: &[&str], limit: Duration) -> Option<String> {
    let mut c = Command::new(tool); c.args(args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).env("LC_ALL", "C");
    #[cfg(windows)] { use std::os::windows::process::CommandExt; c.creation_flags(0x0800_0000); } // no console window
    let mut child = c.spawn().ok()?; let mut out = child.stdout.take()?;
    let reader = std::thread::spawn(move || { let mut b = vec![]; _ = out.read_to_end(&mut b); b });
    let start = Instant::now();
    loop {
        match child.try_wait() { Ok(Some(s)) => return s.success().then(|| String::from_utf8_lossy(&reader.join().unwrap_or_default()).into_owned()), Ok(None) if start.elapsed() < limit => std::thread::sleep(Duration::from_millis(5)), _ => { _ = child.kill(); _ = child.wait(); return None; } }
    }
}
/// The first of these places that has the tool. Only system folders, so a planted copy elsewhere is never run.
pub fn find(name: &str) -> Option<String> { ["/usr/bin", "/bin", "/usr/sbin", "/sbin", "/run/current-system/sw/bin"].iter().map(|d| format!("{d}/{name}")).find(|p| std::path::Path::new(p).is_file()) }
