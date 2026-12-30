use greenant_core::{fans::FanRequest, follow::Rgb, mode::Mode};
use greenant_hw::{button::Button, lights::*, place, service};
use std::{fs, path::PathBuf};
fn temp(name: &str) -> PathBuf { let d = std::env::temp_dir().join(format!("greenant-{name}-{}", std::process::id())); let _ = fs::remove_dir_all(&d); fs::create_dir_all(&d).unwrap(); d }

#[test] fn button_presses() {
    let d = temp("button"); assert!(Button::find_in(&d).is_none()); let p = d.join("Maker/AiStoneService/MyControlCenter/UserPofiles"); fs::create_dir_all(&p).unwrap(); let f = p.join("MainOption.json");
    fs::write(&f, "\u{feff}{\"OperatingMode\":0}").unwrap(); let mut b = Button::find_in(&d).unwrap(); assert_eq!((b.name(), b.pressed()), (Some("Office"), None));
    fs::write(&f, r#"{"OperatingMode":2}"#).unwrap(); assert_eq!((b.pressed(), b.pressed(), b.name()), (Some(Mode::Performance), None, Some("Turbo")));
    for bad in ["", "{\"Oper", "[]", r#"{"OperatingMode":9}"#, r#"{"OperatingMode":"1"}"#] { fs::write(&f, bad).unwrap(); assert_eq!(b.pressed(), None); } fs::write(&f, r#"{"OperatingMode":3}"#).unwrap(); assert_eq!(b.pressed(), Some(Mode::Saver)); fs::remove_dir_all(d).unwrap();
}
#[cfg(unix)] #[test] fn linux_lights() {
    let d = temp("leds"); let l = d.join("rgb:kbd_backlight"); fs::create_dir_all(&l).unwrap(); fs::create_dir_all(d.join("input3::capslock")).unwrap(); for (f, t) in [("multi_index", "red green blue\n"), ("multi_intensity", "0 0 0"), ("max_brightness", "200\n"), ("brightness", "0")] { fs::write(l.join(f), t).unwrap(); }

    let mut s = leds::Lights { root: d.clone() }; let v = s.find(); assert_eq!(v.len(), 1); assert_eq!((v[0].kind, v[0].name.as_str()), (Kind::LaptopKeyboard, "Laptop keyboard")); s.set(&v[0].id, Rgb(1, 2, 3), 50, true).unwrap();
    assert_eq!((fs::read_to_string(l.join("multi_intensity")).unwrap(), fs::read_to_string(l.join("brightness")).unwrap()), ("1 2 3".into(), "100".into())); for bad in ["", "..", "../x", "a/b", "nothing"] { assert!(s.set(bad, Rgb(0, 0, 0), 1, true).is_err()); } fs::remove_dir_all(d).unwrap();
}
#[test] fn light_kinds_and_rows() { assert_eq!((kind_of("Logitech G515 LIGHTSPEED TKL"), kind_of("Some Mouse"), kind_of("Motherboard")), (Kind::Keyboard, Kind::Mouse, Kind::Computer)); let r = keyboard_row(Rgb(1, 2, 3)); assert_eq!((r[0], r[1], r[2], r[22], r[23], r[43], r[44], r[64]), (0, 0, 3, 3, 2, 2, 1, 1)); }
#[test] fn service_replies() {
    let r = |s: &str| service::read_reply(&mut s.as_bytes()); let ok = r("{\"Supported\":true,\"Message\":\"\",\"CpuTemp\":51,\"Cpu\":null}\nrest").unwrap(); assert!(ok.supported && ok.cpu_temp == 51);
    for bad in ["", "{}", "{\"Supported\":true", "nonsense\n", &"x".repeat(20_000)] { assert!(r(bad).is_none(), "{}", &bad[..bad.len().min(20)]); }
    let t = serde_json::to_string(&FanRequest::mode(2, 90)).unwrap(); assert!(t.contains("\"Cmd\":\"mode\"") && t.contains("\"Watts\":90")); if !cfg!(windows) { assert!(!service::installed() && service::ask(&FanRequest::status()).is_none()); }
}
#[test] fn settings_places() {
    let (a, h) = if cfg!(windows) { ("C:\\base", "C:\\home") } else { ("/base", "/home/x") }; let (a, h) = (Some(PathBuf::from(a)), Some(PathBuf::from(h))); assert!(place::usual(a.clone(), h.clone(), false).unwrap().starts_with(a.clone().unwrap())); assert!(place::usual(a, h.clone(), true).unwrap().ends_with("Library/Application Support/GreenAnt")); assert!(place::usual(Some("relative".into()), h.clone(), false).unwrap().starts_with(h.unwrap())); assert_eq!(place::usual(None, None, false), None);
    let d = temp("place").join("a/b"); place::make(&d).unwrap(); place::make(&d).unwrap(); assert!(d.is_dir());
}
