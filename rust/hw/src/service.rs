//! Talks to GreenAnt's optional Windows service, the only part with admin rights. Other systems have none.
use greenant_core::fans::{FanRequest, FanStatus};
#[cfg(not(windows))] pub fn installed() -> bool { false }
#[cfg(not(windows))] pub fn ask(_: &FanRequest) -> Option<FanStatus> { None }
#[cfg(windows)] pub use real::{ask, installed};

/// One request and one reply, each a line of text. A reply this long isn't from GreenAnt.
pub const MAX_REPLY: usize = 16 * 1024;
pub fn read_reply(r: &mut impl std::io::Read) -> Option<FanStatus> {
    let (mut all, mut b) = (vec![], [0u8; 1024]);
    loop { let n = r.read(&mut b).ok()?; all.extend_from_slice(&b[..n]); if let Some(end) = all.iter().position(|c| *c == b'\n') { return serde_json::from_slice(&all[..end]).ok(); } if n == 0 || all.len() > MAX_REPLY { return None; } }
}

#[cfg(windows)]
mod real {
    use super::*;
    use std::{ffi::c_void, fs::{File, OpenOptions}, io::Write, os::windows::{fs::OpenOptionsExt, io::AsRawHandle}, ptr::null, sync::mpsc, time::{Duration, Instant}};
    #[repr(C)] #[derive(Default)] struct Status { kind: u32, state: u32, accepts: u32, exit: u32, specific: u32, check: u32, wait: u32, pid: u32, flags: u32 }
    #[link(name = "kernel32", kind = "raw-dylib")] unsafe extern "system" { fn GetNamedPipeServerProcessId(h: *mut c_void, pid: *mut u32) -> i32; }
    #[link(name = "advapi32", kind = "raw-dylib")] unsafe extern "system" { fn OpenSCManagerW(m: *const u16, d: *const u16, access: u32) -> *mut c_void; fn OpenServiceW(m: *mut c_void, name: *const u16, access: u32) -> *mut c_void; fn QueryServiceStatusEx(s: *mut c_void, level: i32, st: *mut Status, size: u32, need: *mut u32) -> i32; fn CloseServiceHandle(h: *mut c_void) -> i32; }

    /// Some(process) if the service is installed. The process is 0 while it's stopped.
    fn process() -> Option<u32> {
        let name: Vec<u16> = "GreenAntFan\0".encode_utf16().collect();
        // SAFETY: both handles are checked and closed, and Status has the size passed with it.
        unsafe {
            let m = OpenSCManagerW(null(), null(), 1); if m.is_null() { return None; }
            let s = OpenServiceW(m, name.as_ptr(), 4); let (mut st, mut need) = (Status::default(), 0);
            let ok = !s.is_null() && QueryServiceStatusEx(s, 0, &mut st, size_of::<Status>() as u32, &mut need) != 0;
            if !s.is_null() { CloseServiceHandle(s); } CloseServiceHandle(m); ok.then_some(st.pid)
        }
    }
    pub fn installed() -> bool { process().is_some() }
    fn open(until: Instant) -> Option<File> {
        loop {
            // The service may learn who is asking, but can never act as you.
            match OpenOptions::new().read(true).write(true).security_qos_flags(0x1_0000).open(r"\\.\pipe\GreenAnt.Fan") {
                Ok(f) => return Some(f),
                Err(e) if e.raw_os_error() == Some(231) && Instant::now() < until => std::thread::sleep(Duration::from_millis(50)), // busy
                Err(_) => return None,
            }
        }
    }
    /// Another program could pretend to be the service while it's stopped, so ask Windows which program really runs it.
    fn is_ours(f: &File) -> bool { let mut pid = 0u32; let asked = unsafe { GetNamedPipeServerProcessId(f.as_raw_handle(), &mut pid) }; asked != 0 && pid != 0 && process() == Some(pid) }
    /// None if the service isn't there or didn't answer in time.
    pub fn ask(r: &FanRequest) -> Option<FanStatus> {
        let mut text = serde_json::to_vec(r).ok()?; text.push(b'\n'); let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || { let go = || { let mut f = open(Instant::now() + Duration::from_secs(3))?; if !is_ours(&f) { return None; } f.write_all(&text).ok()?; read_reply(&mut f) }; let _ = tx.send(go()); });
        rx.recv_timeout(Duration::from_secs(12)).ok()?
    }
}
