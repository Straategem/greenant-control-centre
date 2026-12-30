//! Makes sure only one GreenAnt runs, because two would fight over the settings. Starting it again shows the first one's window.
#[cfg(windows)] pub use win::One;
#[cfg(unix)] pub use unix::One;

#[cfg(windows)]
mod win {
    // SAFETY for this file: two named objects in this sign-in session only, closed when dropped. The earlier GreenAnt uses the same names, so the two never run together.
    use std::{ffi::c_void, path::Path, ptr::null};
    #[link(name = "kernel32", kind = "raw-dylib")] unsafe extern "system" {
        fn CreateMutexW(a: *const c_void, own: i32, name: *const u16) -> *mut c_void; fn CreateEventW(a: *const c_void, manual: i32, set: i32, name: *const u16) -> *mut c_void; fn SetEvent(h: *mut c_void) -> i32; fn WaitForSingleObject(h: *mut c_void, ms: u32) -> u32; fn CloseHandle(h: *mut c_void) -> i32;
    }
    pub struct One { lock: *mut c_void, show: *mut c_void }
    impl One {
        /// None if GreenAnt is already running. It's asked to show itself.
        pub fn claim(_: &Path) -> Option<One> { Self::named("Local\\GreenAntControlCentre") }
        pub fn named(name: &str) -> Option<One> {
            let w = |s: String| -> Vec<u16> { s.encode_utf16().chain([0]).collect() };
            unsafe { let one = One { lock: CreateMutexW(null(), 0, w(name.into()).as_ptr()), show: CreateEventW(null(), 0, 0, w(format!("{name}.Show")).as_ptr()) }; if one.lock.is_null() || one.show.is_null() { return None; }
                match WaitForSingleObject(one.lock, 0) { 0 | 0x80 => Some(one), _ => { SetEvent(one.show); None } } }
        }
        pub fn asked_to_show(&self) -> bool { unsafe { WaitForSingleObject(self.show, 0) == 0 } }
    }
    impl Drop for One { fn drop(&mut self) { for h in [self.lock, self.show] { if !h.is_null() { unsafe { CloseHandle(h); } } } } }
}
#[cfg(unix)]
mod unix {
    use std::{fs::{self, File, OpenOptions}, path::{Path, PathBuf}};
    pub struct One { _lock: File, show: PathBuf }
    impl One {
        /// None if GreenAnt is already running. It's asked to show itself.
        pub fn claim(dir: &Path) -> Option<One> { let f = OpenOptions::new().create(true).truncate(false).write(true).open(dir.join("running.lock")).ok()?; let show = dir.join("show"); if f.try_lock().is_err() { _ = File::create(show); return None; } _ = fs::remove_file(&show); Some(One { _lock: f, show }) }
        pub fn asked_to_show(&self) -> bool { self.show.exists() && fs::remove_file(&self.show).is_ok() }
    }
}
