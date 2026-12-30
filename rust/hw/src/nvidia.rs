//! Temperature, power and memory from NVIDIA's own library, which comes with its driver on Windows and Linux.
use libloading::{Library, Symbol};
use std::ffi::c_void;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Reading { pub use_percent: Option<f64>, pub temp: Option<i32>, pub watts: Option<f64>, pub used_gb: Option<f64>, pub total_gb: Option<f64>, pub slowed: bool }
#[repr(C)] #[derive(Default)] struct Mem { total: u64, free: u64, used: u64 }
#[repr(C)] #[derive(Default)] struct Use { gpu: u32, memory: u32 }

/// While this exists it can keep the NVIDIA chip awake, so drop it on battery.
pub struct Nvidia { lib: Library, device: *mut c_void }
impl Nvidia {
    pub fn open() -> Option<Nvidia> {
        // SAFETY: NVIDIA's library from the system folder only, called as its public header declares.
        unsafe {
            #[cfg(windows)] let lib: Library = libloading::os::windows::Library::load_with_flags("nvml.dll", libloading::os::windows::LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?.into();
            #[cfg(not(windows))] let lib = Library::new("libnvidia-ml.so.1").ok()?;
            let init: Symbol<unsafe extern "C" fn() -> i32> = lib.get(b"nvmlInit_v2").ok()?; if init() != 0 { return None; }
            let mut n = Nvidia { lib, device: std::ptr::null_mut() }; let mut d = std::ptr::null_mut();
            { let get: Symbol<unsafe extern "C" fn(u32, *mut *mut c_void) -> i32> = n.lib.get(b"nvmlDeviceGetHandleByIndex_v2").ok()?; if get(0, &mut d) != 0 { return None; } }
            n.device = d; Some(n)
        }
    }
    fn ask<T: Default>(&self, name: &[u8]) -> Option<T> {
        // SAFETY: only used for functions that take a device and one output of type T.
        unsafe { let f: Symbol<unsafe extern "C" fn(*mut c_void, *mut T) -> i32> = self.lib.get(name).ok()?; let mut v = T::default(); (f(self.device, &mut v) == 0).then_some(v) }
    }
    pub fn read(&self) -> Reading {
        // SAFETY: sensor 0 is the chip itself.
        let temp = unsafe { self.lib.get::<unsafe extern "C" fn(*mut c_void, i32, *mut u32) -> i32>(b"nvmlDeviceGetTemperature").ok().and_then(|f| { let mut t = 0; (f(self.device, 0, &mut t) == 0).then_some(t as i32) }) };
        let mem = self.ask::<Mem>(b"nvmlDeviceGetMemoryInfo"); let gb = |b: u64| b as f64 / f64::from(1 << 30);
        Reading { use_percent: self.ask::<Use>(b"nvmlDeviceGetUtilizationRates").map(|u| f64::from(u.gpu)), temp, watts: self.ask::<u32>(b"nvmlDeviceGetPowerUsage").map(|m| f64::from(m) / 1000.0), used_gb: mem.as_ref().map(|m| gb(m.used)), total_gb: mem.as_ref().map(|m| gb(m.total)),
            slowed: self.ask::<u64>(b"nvmlDeviceGetCurrentClocksThrottleReasons").is_some_and(|w| w & 0x60 != 0) } // by heat
    }
}
impl Drop for Nvidia { fn drop(&mut self) { /* SAFETY: matches the start in open */ unsafe { if let Ok(f) = self.lib.get::<unsafe extern "C" fn() -> i32>(b"nvmlShutdown") { f(); } } } }
