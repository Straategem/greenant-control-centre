//! File and message formats that other programs, or earlier versions, rely on. If one of these fails, don't just update the fixture:
//! people already have files in this shape, and the optional service is installed separately from the app.
use greenant_core::{fans::{FanRequest, FanStatus}, settings::{Settings, read_backup}};
use serde_json::{Value, json};

fn same(ours: &Value, file: &Value, what: &str) { for (k, v) in file.as_object().unwrap() { assert_eq!(ours.get(k), Some(v), "{what}: {k}"); } }

#[test] fn settings_saved_by_0_4_1_still_load_in_full() {
    let text = include_str!("fixtures/settings-0.4.1.json"); let file: Value = serde_json::from_str(text).unwrap(); let s = Settings::parse(text).unwrap();
    same(&serde_json::to_value(&s).unwrap(), &file, "settings");
    let b = read_backup(&json!({ "GreenAnt": 1, "Settings": file }).to_string()).unwrap(); assert_eq!(b, s);
}
#[test] fn the_app_and_the_service_speak_the_same_language() {
    let f: Value = serde_json::from_str(include_str!("fixtures/service.json")).unwrap();
    for r in f["requests"].as_array().unwrap() { let q: FanRequest = serde_json::from_value(r.clone()).unwrap(); assert_eq!(serde_json::to_value(&q).unwrap(), *r); }
    let s: FanStatus = serde_json::from_value(f["status"].clone()).unwrap(); assert_eq!(serde_json::to_value(&s).unwrap(), f["status"]);
}
