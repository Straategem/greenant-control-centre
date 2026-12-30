//! The Linux and Mac readers, tried on made-up computers. They run on every system.
use greenant_core::pc::{Os, Part};
use greenant_hw::{linux::{self, Root}, mac};
use std::{fs, path::PathBuf};

struct Fake(PathBuf);
impl Fake {
    fn new(name: &str, files: &[(&str, &str)]) -> Self {
        let d = std::env::temp_dir().join(format!("greenant-{name}-{}", std::process::id())); _ = fs::remove_dir_all(&d);
        for (p, t) in files { let f = d.join(p); fs::create_dir_all(f.parent().unwrap()).unwrap(); fs::write(f, t).unwrap(); } Fake(d)
    }
    fn root(&self) -> Root { Root(self.0.clone()) }
}
impl Drop for Fake { fn drop(&mut self) { _ = fs::remove_dir_all(&self.0); } }
fn near(a: f64, b: f64) -> bool { (a - b).abs() < 0.01 }

#[test] fn linux_laptop_on_battery() {
    let f = Fake::new("laptop", &[
        ("sys/class/power_supply/BAT0/type", "Battery\n"), ("sys/class/power_supply/BAT0/status", "Discharging\n"), ("sys/class/power_supply/BAT0/capacity", "62\n"), ("sys/class/power_supply/BAT0/energy_now", "49600000\n"), ("sys/class/power_supply/BAT0/energy_full", "80000000\n"), ("sys/class/power_supply/BAT0/energy_full_design", "99000000\n"), ("sys/class/power_supply/BAT0/power_now", "21500000\n"), ("sys/class/power_supply/BAT0/cycle_count", "214\n"),
        ("sys/class/power_supply/mouse/type", "Battery\n"), ("sys/class/power_supply/mouse/scope", "Device\n"), ("sys/class/power_supply/mouse/capacity", "5\n"),
        ("sys/class/power_supply/AC/type", "Mains\n"), ("sys/class/power_supply/AC/online", "0\n"),
        ("sys/bus/pci/devices/a/class", "0x030000\n"), ("sys/bus/pci/devices/a/vendor", "0x8086\n"), ("sys/bus/pci/devices/a/device", "0xa788\n"), ("sys/bus/pci/devices/b/class", "0x030000\n"), ("sys/bus/pci/devices/b/vendor", "0x10de\n"), ("sys/bus/pci/devices/b/device", "0x2757\n"), ("sys/bus/pci/devices/b/power/runtime_status", "suspended\n"),
        ("usr/share/misc/pci.ids", "# list\n10de  NVIDIA Corporation\n\t2757  AD103M [GeForce RTX 4090 Laptop GPU]\n8086  Intel Corporation\n"),
        ("sys/class/backlight/intel/type", "raw\n"), ("sys/class/backlight/intel/brightness", "300\n"), ("sys/class/backlight/intel/max_brightness", "400\n"),
        ("sys/class/hwmon/h0/name", "coretemp\n"), ("sys/class/hwmon/h0/temp1_input", "67400\n"), ("sys/class/hwmon/h1/name", "amdgpu\n"), ("sys/class/hwmon/h1/temp1_input", "51000\n"), ("sys/class/hwmon/h1/power1_average", "18000000\n"), ("sys/class/drm/card0/device/gpu_busy_percent", "37\n"),
        ("proc/diskstats", "259 0 nvme0n1 1 2 3 4 5 6 7 8 9 1234 11\n7 0 loop0 1 2 3 4 5 6 7 8 9 99 11\n"), ("sys/block/nvme0n1/size", "1\n"), ("sys/block/loop0/size", "1\n"),
        ("proc/meminfo", "MemTotal:       65536000 kB\n"), ("proc/cpuinfo", "processor : 0\nmodel name\t: AMD Ryzen 9\n"), ("etc/os-release", "PRETTY_NAME=\"Fedora Linux 43\"\n"), ("proc/sys/kernel/osrelease", "6.17.1\n"),
        ("sys/bus/usb/devices/1/idVendor", "046d\n"), ("sys/bus/usb/devices/1/idProduct", "c547\n"), ("sys/bus/usb/devices/1/product", "USB Receiver\n")]);
    let r = f.root(); let b = r.battery(); assert!(!b.on_ac && b.percent == Some(62) && near(b.watts, 21.5) && near(b.remaining_wh, 49.6) && near(b.full_wh, 80.0));
    let h = r.health().unwrap(); assert!(near(h.design_wh, 99.0) && near(h.full_wh, 80.0) && h.cycles == 214);
    let g = r.graphics(); assert!(g.nvidia && g.nvidia_asleep && g.low == Some("Intel")); let (_, now, max) = r.backlight().unwrap(); assert_eq!((now, max), (300.0, 400.0));
    let o = r.own(); assert_eq!((o.cpu_temp, o.gpu_temp, o.gpu_watts, o.gpu), (Some(67), Some(51), Some(18.0), Some(37.0))); let d = r.disk_busy(); assert_eq!((d.len(), d["nvme0n1"]), (1, 1234.0));
    let p = r.scan(); assert!(p.os == Os::Linux && p.battery && p.system.contains("Fedora Linux 43") && p.processor.contains("Ryzen 9")); assert_eq!((p.memory_gb, p.usb.len(), p.usb[0].maker), (63.0, 1, 0x046d));
    assert!(p.devices.iter().any(|d| d.part == Part::Graphics && d.name.contains("4090")) && p.devices.iter().any(|d| d.name.contains("a788")));
}
#[test] fn linux_charge_only_battery_held_at_a_limit() {
    let b = "sys/class/power_supply/BAT1/"; let names = ["type", "status", "capacity", "charge_now", "charge_full", "charge_full_design", "current_now", "voltage_now", "voltage_min_design"].map(|n| format!("{b}{n}"));
    let values = ["Battery", "Discharging", "80", "4000000", "5000000", "6000000", "1000000", "15000000", "15000000"]; let mut files: Vec<_> = names.iter().map(String::as_str).zip(values).collect(); files.push(("sys/class/power_supply/AC/type", "Mains")); files.push(("sys/class/power_supply/AC/online", "1"));
    let f = Fake::new("limit", &files); let b = f.root().battery(); assert!(b.on_ac && b.watts == 0.0 && b.percent == Some(80) && near(b.remaining_wh, 60.0)); let h = f.root().health().unwrap(); assert!(near(h.design_wh, 90.0) && near(h.full_wh, 75.0));
}
#[test] fn an_empty_or_broken_linux_computer() {
    let f = Fake::new("empty", &[("sys/class/power_supply/BAT0/type", "Battery"), ("sys/class/power_supply/BAT0/capacity", "lots"), ("sys/bus/pci/devices/a/class", "0x"), ("proc/diskstats", "x\n"), ("proc/meminfo", "MemTotal: many kB")]);
    let r = f.root(); assert!(r.battery().percent.is_none() && r.health().is_none() && r.backlight().is_none() && r.disk_busy().is_empty()); assert_eq!(r.scan().memory_gb, 0.0); let none = Root(f.0.join("nothing")); assert!(none.battery().percent.is_none() && !none.scan().battery);
}
#[test] fn linux_screen_rates() {
    let t = "Screen 0: minimum 320 x 200\nHDMI-1 connected 1920x1080+0+0\n   1920x1080     144.00*+\neDP-1 connected primary 2560x1600+0+0 (normal) 344mm x 215mm\n   2560x1600    240.00*+  59.98    48.00\n   1920x1080    60.00\n";
    let (n, s, now, all) = linux::xrandr(t).unwrap(); assert_eq!((n.as_str(), s.as_str(), now, all.len()), ("eDP-1", "2560x1600", 240.0, 3)); assert_eq!(linux::range(&all), Some((60, 240))); assert!(linux::xrandr("").is_none() && linux::range(&[48.0]).is_none());
}
#[test] fn mac_laptop() {
    let t = "+-o AppleSmartBattery\n    {\n      \"BatteryInstalled\" = Yes\n      \"ExternalConnected\" = No\n      \"Voltage\" = 12000\n      \"InstantAmperage\" = 18446744073709550616\n      \"CurrentCapacity\" = 81\n      \"MaxCapacity\" = 100\n      \"AppleRawCurrentCapacity\" = 4000\n      \"AppleRawMaxCapacity\" = 5000\n      \"DesignCapacity\" = 6000\n      \"CycleCount\" = 120\n    }\n";
    let b = mac::battery_from(t); assert!(!b.on_ac && b.percent == Some(81) && near(b.watts, 12.0) && near(b.remaining_wh, 48.0) && near(b.full_wh, 60.0)); let h = mac::health_from(t).unwrap(); assert!(near(h.design_wh, 72.0) && near(h.full_wh, 60.0) && h.cycles == 120);
    assert!(mac::battery_from("").percent.is_none() && mac::health_from("").is_none()); assert_eq!(mac::gpu_from("{\"Device Utilization %\"=12,\"x\"=1} {\"Device Utilization %\"=34}"), Some(34.0)); assert!(mac::gpu_from("none").is_none());
    let j = r#"{"SPHardwareDataType":[{"machine_name":"MacBook Pro"}],"SPDisplaysDataType":[{"_name":"Apple M4","sppci_model":"Apple M4 Pro"}],"SPUSBDataType":[{"_name":"Bus","_items":[{"_name":"Keyboard","vendor_id":"0x046d  (Logitech Inc.)","product_id":"0xc547"}]}],"SPNVMeDataType":[{"_items":[{"_name":"APPLE SSD","smart_status":"Verified"},{"_name":"Old","smart_status":"Failing"}]}]}"#;
    let p = mac::scan_from(j, "Mac16,8", "Apple M4 Pro", 25769803776.0, "26.2", true); assert!(p.os == Os::Mac && p.model == "MacBook Pro (Mac16,8)" && p.devices[0].name == "Apple M4 Pro"); assert_eq!((p.memory_gb, p.usb.len(), p.usb[0].maker, p.usb[0].model), (24.0, 1, 0x046d, 0xc547));
    let d = mac::drives_from(j); assert_eq!((d.len(), d[0].failing, d[1].failing), (2, None, Some(true))); assert!(mac::drives_from("not json").is_empty() && mac::scan_from("", "x", "", 0.0, "", false).devices.is_empty());
}
