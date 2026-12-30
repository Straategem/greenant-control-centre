//! Ctrl + Alt + F1 to F4. Windows tells GreenAnt about these four combinations only; it never sees any other key you press.
#[cfg(not(windows))] pub struct Keys;
#[cfg(not(windows))] impl Keys { pub const HERE: bool = false; pub fn listen(_: impl Fn(usize) + Send + 'static) -> (Keys, Vec<usize>) { (Keys, vec![]) } }
#[cfg(windows)] pub use win::Keys;
#[cfg(windows)]
mod win {
    // SAFETY for this file: Windows' own functions, used on one thread that owns its hot keys and message queue. The thread always ends before Keys is gone.
    use std::{ffi::c_void, mem::zeroed, ptr::null_mut, sync::mpsc::channel, thread::{self, JoinHandle}};
    #[repr(C)] struct Message { window: *mut c_void, kind: u32, w: usize, l: isize, time: u32, x: i32, y: i32, private: u32 }
    #[link(name = "user32", kind = "raw-dylib")] unsafe extern "system" { fn RegisterHotKey(w: *mut c_void, id: i32, mods: u32, key: u32) -> i32; fn UnregisterHotKey(w: *mut c_void, id: i32) -> i32; fn GetMessageW(m: *mut Message, w: *mut c_void, lo: u32, hi: u32) -> i32; fn PeekMessageW(m: *mut Message, w: *mut c_void, lo: u32, hi: u32, remove: u32) -> i32; fn PostThreadMessageW(id: u32, kind: u32, w: usize, l: isize) -> i32; }
    #[link(name = "kernel32", kind = "raw-dylib")] unsafe extern "system" { fn GetCurrentThreadId() -> u32; }
    const HOTKEY: u32 = 0x312; const QUIT: u32 = 0x12;
    pub struct Keys { id: u32, thread: Option<JoinHandle<()>> }
    impl Keys {
        pub const HERE: bool = true;
        /// Calls `pressed` with 0 to 3. Also returns the ones another program already uses.
        pub fn listen(pressed: impl Fn(usize) + Send + 'static) -> (Keys, Vec<usize>) {
            let (tx, rx) = channel();
            let thread = thread::spawn(move || unsafe {
                let mut m: Message = zeroed(); PeekMessageW(&mut m, null_mut(), 0, 0, 0); // makes the queue, so a stop can't be missed
                let taken: Vec<usize> = (0..4).filter(|i| RegisterHotKey(null_mut(), *i as i32 + 1, 0x4000 | 1 | 2, 0x70 + *i as u32) == 0).collect(); _ = tx.send((GetCurrentThreadId(), taken));
                while GetMessageW(&mut m, null_mut(), 0, 0) > 0 { if m.kind == HOTKEY && (1..=4).contains(&m.w) { pressed(m.w - 1); } }
                for i in 1..=4 { UnregisterHotKey(null_mut(), i); }
            });
            let (id, taken) = rx.recv().unwrap_or_default(); (Keys { id, thread: Some(thread) }, taken)
        }
    }
    impl Drop for Keys { fn drop(&mut self) { if self.id != 0 { unsafe { PostThreadMessageW(self.id, QUIT, 0, 0); } if let Some(t) = self.thread.take() { _ = t.join(); } } } }
}
