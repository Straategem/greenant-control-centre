//! Prints what GreenAnt can read on this computer. It changes nothing.
use greenant_core::{engine::Machine, pc};
use greenant_hw as hw;
fn main() {
    println!("{:?}\n{:?}\n{:?}\n{:?}", hw::battery(), hw::battery_health(), hw::graphics(), hw::can());
    let m = hw::ThisPc; println!("mode {:?}, plan {:?}, screen {:?} of {:?}, brightness {:?}", m.current_mode(), m.plan(), m.refresh(), m.refresh_range(), m.brightness());
    let (mut s, mut p) = (hw::sensors::Sensors::default(), hw::programs::Programs::default()); s.read(true); p.busy(); std::thread::sleep(std::time::Duration::from_millis(1200)); println!("{:#?}\nbusiest {:?}", s.read(true), p.busy().map(|v| v.into_iter().take(3).collect::<Vec<_>>()));
    println!("{:?}", hw::drives()); let a = hw::startup_apps(); println!("{} startup programs, {} on, {} yours", a.len(), a.iter().filter(|x| x.on).count(), a.iter().filter(|x| x.mine).count());
    let c = hw::scan(); let offers = hw::driver_offers(false); println!("offers: {:?}", offers.as_ref().map(Vec::len));
    println!("button {:?}, service {}, {:?}", hw::button::Button::find().and_then(|b| b.name()), hw::service::installed(), hw::service::ask(&greenant_core::fans::FanRequest::status()).map(|s| (s.supported, s.message, s.cpu_temp, s.fan1_rpm, s.laptop_mode)));
    for l in hw::lights::Lights::default().find() { println!("light: {} {:?}", l.name, l.kind); }
    println!("{}", pc::report(&c, &pc::advice(&c, &offers.unwrap_or_default(), pc::Date::today())));
}
