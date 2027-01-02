//! When GreenAnt goes online, what it says, and what each button does.
use greenant::updates::{Ask, News, Stage, Updates, Work, pretend}; use greenant_core::settings::{Settings, read_backup}; use greenant_update::{install::Outcome, this, Version};
const T: u64 = 1_800_000_000;
fn checked(u: &mut Updates, s: &mut Settings, v: &str) -> Option<Work> { u.hear(News::Checked(Ok(pretend(v).found.unwrap())), s) }

#[test] fn stays_offline_until_the_person_chooses() {
    let (mut u, mut s) = (Updates { can: true, ..Default::default() }, Settings::default()); assert_eq!(s.update_hours, -1); for t in 0..5000 { assert!(u.tick(T + t * 600, &mut s).0.is_none()); } u.ask(Ask::Every(0), &mut s); for t in 0..5000 { assert!(u.tick(T + t * 600, &mut s).0.is_none()); }
    assert_eq!(u.ask(Ask::Check, &mut s), Some(Work::Check(None))); assert_eq!(u.ask(Ask::Check, &mut s), None, "already checking");
}
#[test] fn a_backup_from_elsewhere_cannot_put_it_online() {
    let other = Settings { update_hours: 24, update_download: true, ..Default::default() }; let mut here = Settings::default(); here.restore(read_backup(&other.backup()).unwrap()); assert!(here.update_hours == -1 && !here.update_download); let mut odd = Settings { update_hours: 1, ..Default::default() }; odd.clean(); assert_eq!(odd.update_hours, -1);
}
#[test] fn checks_daily_and_not_more() {
    let (mut u, mut s) = (Updates { can: true, ..Default::default() }, Settings::default()); u.ask(Ask::Every(24), &mut s); let mut n = 0; for t in 0..(3 * 86_400 / 60) { if let (Some(Work::Check(_)), ..) = u.tick(T + t * 60, &mut s) { n += 1; checked(&mut u, &mut s, "0.0.1"); } } assert_eq!(n, 3); assert_eq!(u.stage, Stage::Idle);
    let mut again = Updates { can: true, ..Default::default() }; assert!(again.tick(s.update_checked + 60, &mut s).0.is_none(), "opening it twice doesn't ask twice"); assert!(again.tick(s.update_checked + 3700, &mut s).0.is_some(), "but a later start does");
    let mut u = Updates { can: true, ..Default::default() }; let mut s = Settings { update_hours: 24, ..Default::default() }; let mut n = 0; for t in 0..600 { if u.tick(T + t * 60, &mut s).0.is_some() { n += 1; u.hear(News::Checked(Err("GreenAnt couldn't reach the update server.".into())), &mut s); assert!(u.note.is_empty(), "being offline isn't worth a fuss"); } } assert_eq!(n, 10, "tries hourly while offline");
}
#[test] fn tells_once_and_waits_when_asked() {
    let (mut u, mut s) = (Updates { can: true, ..Default::default() }, Settings { update_hours: 24, ..Default::default() }); u.tick(T, &mut s); assert!(checked(&mut u, &mut s, "99.0.0").is_none()); let said = u.tick(T + 1, &mut s).1.unwrap(); assert!(said.contains("99.0.0") && u.waiting(&s)); assert!(u.tick(T + 2, &mut s).1.is_none());
    u.ask(Ask::Later, &mut s); u.tick(T + 3, &mut s); assert!(!u.waiting(&s)); assert!(u.tick(T + 80_000, &mut s).1.is_none()); assert!(u.tick(T + 86_500, &mut s).1.is_some() || u.tick(T + 86_501, &mut s).1.is_some() || { checked(&mut u, &mut s, "99.0.0"); u.tick(T + 86_502, &mut s).1.is_some() }); s.update_later = T * 2; u.tick(T + 90_000, &mut s); assert_eq!(s.update_later, 0, "a clock change can't hide updates for years");
}
#[test] fn installs_only_when_asked() {
    let (mut u, mut s) = (Updates { can: true, ..Default::default() }, Settings { update_hours: 24, update_download: true, ..Default::default() }); u.tick(T, &mut s); assert!(matches!(checked(&mut u, &mut s, "99.0.0"), Some(Work::Download(_)))); assert_eq!(u.ask(Ask::Install, &mut s), None, "not before it has arrived"); u.hear(News::Arriving { have: 5, size: 10, left: None }, &mut s); assert_eq!(u.ask(Ask::Pause, &mut s), Some(Work::Pause));
    assert!(u.hear(News::Downloaded(Ok(())), &mut s).is_none()); assert_eq!(u.stage, Stage::Ready); for t in 0..2000 { assert!(u.tick(T + t * 600, &mut s).0.is_none(), "never installs by itself"); } assert!(matches!(u.ask(Ask::Install, &mut s), Some(Work::Install(_)))); u.hear(News::Prepared(Err("No room.".into())), &mut s); assert!(u.stage == Stage::Idle && u.note == "No room.");
    let mut u = Updates { can: false, ..pretend("99.0.0") }; assert_eq!(u.ask(Ask::Download, &mut s), None); let mut u = pretend("0.0.1"); assert_eq!(u.ask(Ask::Download, &mut s), None, "never goes backwards");
    let o = |p: Option<&str>| News::Last(Outcome { version: this(), from: Version::new(0, 4, 0), problem: p.map(String::from) }); u.hear(o(None), &mut s); assert!(u.note.starts_with("Updated from 0.4.0")); u.hear(o(Some("Put back.")), &mut s); assert_eq!(u.note, "Put back.");
}
