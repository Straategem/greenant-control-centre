use greenant_hw::{keys::Keys, single::One};
#[test] fn only_one_runs_and_the_second_wakes_it() {
    let dir = std::env::temp_dir().join(format!("greenant-one-{}", std::process::id())); std::fs::create_dir_all(&dir).unwrap();
    #[cfg(windows)] let claim = || { let n = format!("Local\\GreenAntTest{}", std::process::id()); std::thread::spawn(move || { let o = One::named(&n); o.map(|o| { let a = o.asked_to_show(); std::mem::forget(o); a }) }).join().unwrap() };
    #[cfg(windows)] { let first = One::named(&format!("Local\\GreenAntTest{}", std::process::id())).unwrap(); assert!(!first.asked_to_show()); assert!(claim().is_none()); assert!(first.asked_to_show()); assert!(!first.asked_to_show()); }
    #[cfg(unix)] { let first = One::claim(&dir).unwrap(); assert!(!first.asked_to_show()); assert!(One::claim(&dir).is_none()); assert!(first.asked_to_show()); assert!(!first.asked_to_show()); drop(first); assert!(One::claim(&dir).is_some()); }
    std::fs::remove_dir_all(dir).unwrap();
}
#[allow(clippy::drop_non_drop)] // only Windows has something to stop
#[test] fn hot_keys_stop_cleanly() { for _ in 0..3 { let (k, taken) = Keys::listen(|_| {}); assert!(taken.len() <= 4); drop(k); } }
