use greenant_core::pc::*;
const TODAY: Date = Date::new(2026, 12, 30);
fn pc(os: Os, d: &[Device]) -> Pc { Pc { os, system: "Test".into(), maker: String::new(), model: String::new(), processor: String::new(), threads: 8, memory_gb: 16.0, battery: true, devices: d.to_vec(), usb: vec![] } }
fn dev(part: Part, name: &str, maker: &str, id: &str, date: Option<Date>) -> Device { Device { part, name: name.into(), maker: maker.into(), id: id.into(), driver: Some("1".into()), date, problem: None } }
fn nv() -> Device { dev(Part::Graphics, "NVIDIA GeForce RTX 4090", "NVIDIA", r"PCI\VEN_10DE&DEV_2757", Some(Date::new(2025, 3, 14))) }
fn bt() -> Device { dev(Part::Bluetooth, "Bluetooth radio", "Intel", r"USB\VID_8087&PID_0033", Some(Date::new(2026, 3, 28))) }
fn offer(id: &str, d: Date) -> Offer { Offer { id: id.into(), name: "x".into(), maker: "x".into(), date: d, kind: "Video".into() } }

#[test] fn old_graphics_drivers() {
    let t = advice(&pc(Os::Windows, &[nv()]), &[], TODAY); assert_eq!((t.len(), t[0].level, t[0].link), (1, Level::Look, Some("https://www.nvidia.com/drivers/"))); assert!(t[0].text.contains("21 months"));
    assert_eq!(advice(&pc(Os::Windows, &[Device { date: Some(Date::new(2026, 6, 1)), ..nv() }]), &[], TODAY)[0].level, Level::Good);
    assert_eq!(advice(&pc(Os::Windows, &[Device { name: "Mystery".into(), maker: "Someone".into(), ..nv() }]), &[], TODAY)[0].link, None);
}
#[test] fn only_newer_drivers_for_devices_you_have() {
    let id = r"usb\vid_8087&pid_0033"; let new = offer(id, Date::new(2026, 10, 28)); let p = pc(Os::Windows, &[bt()]); assert_eq!(newer(&p, std::slice::from_ref(&new)).len(), 1);
    for bad in [offer(id, Date::new(2024, 1, 1)), Offer { kind: "Extension".into(), ..new.clone() }, offer("", Date::new(2026, 11, 1)), offer(r"pci\other", Date::new(2026, 11, 1))] { assert!(newer(&p, &[bad]).is_empty()); }
    assert_eq!(newer(&p, &[new, offer(id, Date::new(2026, 11, 1))])[0].1.date.month, 11); assert_eq!(advice(&pc(Os::Windows, &[nv()]), &[offer(r"pci\ven_10de&dev_2757", Date::new(2026, 9, 1))], TODAY).len(), 1, "one tip per card");
}
#[test] fn faults_come_first() {
    let f = Device { problem: Some("No driver is installed".into()), ..dev(Part::Other, "Unknown device", "", "x", None) }; let t = advice(&pc(Os::Windows, &[nv(), f.clone()]), &[], TODAY); assert_eq!((t[0].level, t[0].link), (Level::Fix, Some(OPTIONAL_UPDATES)));
    assert_eq!(advice(&pc(Os::Linux, &[f]), &[], TODAY)[0].link, None); assert_eq!(advice(&pc(Os::Linux, &[Device { driver: Some("nouveau, part of Linux 6".into()), date: None, ..nv() }]), &[], TODAY)[0].level, Level::Look); assert_eq!(advice(&pc(Os::Mac, &[]), &[], TODAY)[0].title, "Nothing needs attention");
}
#[test] fn dates() { assert_eq!(Date::new(2025, 3, 14).months_until(TODAY), 21); assert_eq!(Date::new(2026, 1, 31).months_until(Date::new(2026, 2, 28)), 0); assert_eq!(Date::parse("20250314000000.0"), Some(Date::new(2025, 3, 14))); for bad in ["", "2025", "20251314", "nonsense", "2025é314"] { assert_eq!(Date::parse(bad), None); } }
#[test] fn lights() {
    let u = |v, p, n: &str| Usb { maker: v, model: p, name: n.into() }; let g = light_gear(&[u(0x046D, 0xC547, "G502 X PLUS"), u(0x046D, 0xC547, "USB Input Device"), u(0x046D, 0xC547, "LIGHTSPEED Receiver"), u(0x046D, 0x0825, "Webcam C270"), u(0x1532, 0x84, ""), u(0x8087, 0x33, "Radio")]);
    assert_eq!(g.iter().map(Gear::label).collect::<Vec<_>>(), ["Logitech G502 X PLUS", "Razer device"]); assert!(g[0].is(r"\\?\hid#vid_046d&pid_c547#x"));
}
#[test] fn tidy_names() { assert_eq!(tidy(" To Be Filled  By O.E.M. "), ""); assert_eq!(tidy("Intel(R) Core(TM)  i9®"), "Intel Core i9"); let p = pc(Os::Linux, &[nv(), nv()]); assert_eq!((p.title().as_str(), p.main_devices().len()), ("This computer", 1)); assert!(report(&p, &[]).contains("RTX 4090")); }

#[test] fn days_to_dates() { for (d, y, m, x) in [(0, 1970, 1, 1), (-1, 1969, 12, 31), (11_016, 2000, 2, 29), (19_782, 2024, 2, 29), (20_817, 2026, 12, 30), (-25_569, 1899, 12, 30)] { assert_eq!(Date::from_days(d), Date::new(y, m, x)); } }
