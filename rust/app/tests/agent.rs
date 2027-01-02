//! The AI agent connection: the protocol and the hand-over between the two programs.
use greenant::agent::{self, Request}; use serde_json::{Value, json}; use std::{fs, path::PathBuf, thread, time::{Duration, Instant}};
struct Dir(PathBuf); impl Drop for Dir { fn drop(&mut self) { _ = fs::remove_dir_all(&self.0); } }
fn dir(n: &str) -> Dir { let d = std::env::temp_dir().join(format!("greenant-agent-{n}-{}", std::process::id())); fs::create_dir_all(&d).unwrap(); Dir(d) }
fn say(m: Value, f: &mut dyn FnMut(Request) -> agent::Answer) -> Option<Value> { agent::handle(&m.to_string(), f).map(|t| serde_json::from_str(&t).unwrap()) }
fn never(_: Request) -> agent::Answer { panic!("nothing should be asked") }

#[test] fn it_speaks_the_protocol() {
    let r = say(json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": { "protocolVersion": "2024-11-05" } }), &mut never).unwrap(); assert_eq!((r["result"]["protocolVersion"].as_str(), r["id"].as_i64()), (Some("2024-11-05"), Some(1))); let r = say(json!({ "jsonrpc": "2.0", "id": "a", "method": "initialize", "params": { "protocolVersion": "1999" } }), &mut never).unwrap(); assert_eq!(r["result"]["protocolVersion"], "2025-06-18");
    assert!(say(json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }), &mut never).is_none()); let r = say(json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" }), &mut never).unwrap(); let t = r["result"]["tools"].as_array().unwrap(); assert_eq!(t.len(), 8); assert!(t.iter().all(|t| t["inputSchema"]["additionalProperties"] == false));
    let r = say(json!({ "jsonrpc": "2.0", "id": 3, "method": "tools/call", "params": { "name": "greenant_set_mode", "arguments": { "mode": "quiet" } } }), &mut |q| { assert_eq!((q.tool.as_str(), q.args["mode"].as_str()), ("greenant_set_mode", Some("quiet"))); Err("no".into()) }).unwrap(); assert_eq!((r["result"]["isError"].as_bool(), r["result"]["content"][0]["text"].as_str()), (Some(true), Some("no")));
    for (m, code) in [(json!({ "id": 4, "method": "tools/call", "params": { "name": "rm" } }), -32602), (json!({ "id": 5, "method": "resources/list" }), -32601), (json!({ "id": 6 }), -32601)] { assert_eq!(say(m, &mut never).unwrap()["error"]["code"], code); } let bad: Value = serde_json::from_str(&agent::handle("{oops", &mut never).unwrap()).unwrap(); assert_eq!(bad["error"]["code"], -32700);
}
#[test] fn requests_cross_over_once_and_leave_nothing_behind() {
    let d = dir("cross"); let p = d.0.clone(); let t = thread::spawn(move || (agent::ask(&p, &Request { tool: "a".into(), args: json!({ "n": 1 }) }, Duration::from_secs(10)), agent::ask(&p, &Request { tool: "b".into(), args: json!({}) }, Duration::from_secs(10)))); let (mut seen, start) = (vec![], Instant::now());
    while !t.is_finished() && start.elapsed() < Duration::from_secs(20) { agent::serve(&d.0, |r| { seen.push(r.tool.clone()); if r.tool == "a" { Ok(r.args["n"].clone()) } else { Err("refused".into()) } }); thread::sleep(Duration::from_millis(20)); }
    assert_eq!(t.join().unwrap(), (Ok(json!(1)), Err("refused".into()))); assert_eq!(seen, ["a", "b"]); assert_eq!(fs::read_dir(d.0.join("agent")).unwrap().count(), 0);
}
#[test] fn silence_old_requests_and_junk_are_harmless() {
    let d = dir("junk"); assert!(agent::ask(&d.0, &Request { tool: "a".into(), args: json!({}) }, Duration::from_millis(250)).unwrap_err().contains("didn't answer")); let a = d.0.join("agent"); assert_eq!(fs::read_dir(&a).unwrap().count(), 0, "an unanswered request must not happen later");
    fs::write(a.join("old.ask"), r#"{"tool":"a","args":{}}"#).unwrap(); fs::write(a.join("keep.txt"), "mine").unwrap(); agent::forget(&d.0); assert_eq!(fs::read_dir(&a).unwrap().count(), 1);
    fs::write(a.join("junk.ask"), "{").unwrap(); fs::write(a.join("huge.ask"), format!(r#"{{"tool":"{}","args":{{}}}}"#, "a".repeat(agent::MAX as usize))).unwrap(); fs::create_dir(a.join("folder.ask")).unwrap(); agent::serve(&d.0, never); assert!(!a.join("junk.ask").exists() && !a.join("huge.ask").exists());
}
#[test] fn the_setup_text_is_valid() { let v: Value = serde_json::from_str(&agent::setup().unwrap()).unwrap(); assert_eq!(v["mcpServers"]["greenant"]["args"][0], "--agent"); }
/// A good example of every tool. A new tool without one fails the test.
fn examples() -> Vec<(&'static str, Value)> { vec![("greenant_status", json!({})), ("greenant_optimise", json!({ "goal": "battery" })), ("greenant_set_mode", json!({ "mode": "quiet" })), ("greenant_set_watts", json!({ "mode": "quiet", "watts": 30 })), ("greenant_battery", json!({ "lower_refresh": true, "brightness": 40, "charge_limit": "full" })), ("greenant_fans", json!({ "curve": "cool" })), ("greenant_lights", json!({ "colour": "#33D17A", "brightness": 50 })), ("greenant_undo", json!({}))] }
#[test] fn every_tool_enforces_the_rules_it_publishes() {
    let fits = |t: &str, a: Value| agent::fits(&Request { tool: t.into(), args: a }); let tools = agent::tools(); let tools = tools.as_array().unwrap(); assert_eq!(tools.len(), examples().len());
    for (t, good) in examples() {
        assert_eq!(fits(t, good.clone()), Ok(()), "{t}"); let schema = &tools.iter().find(|x| x["name"] == t).unwrap()["inputSchema"];
        let mut extra = good.clone(); extra["run"] = json!("format c:"); assert!(fits(t, extra).unwrap_err().contains("no option called run"), "{t}"); for a in [json!([]), json!("x"), json!(1)] { assert!(fits(t, a).is_err(), "{t}"); }
        for k in schema["required"].as_array().unwrap() { let mut a = good.clone(); a.as_object_mut().unwrap().remove(k.as_str().unwrap()); assert!(fits(t, a).unwrap_err().contains("missing"), "{t} {k}"); }
        for (k, rule) in schema["properties"].as_object().unwrap() { let mut wrong = vec![json!(null), json!({}), json!([1])]; if let Some(m) = rule["maximum"].as_i64() { wrong.extend([json!(m + 1), json!(rule["minimum"].as_i64().unwrap() - 1), json!(20.5), json!("20")]); } if rule["enum"].is_array() { wrong.push(json!("everything")); } for w in wrong { let mut a = good.clone(); a[k] = w.clone(); assert!(fits(t, a).is_err(), "{t} {k} {w}"); } }
    }
    assert!(fits("rm", json!({})).is_err()); assert_eq!(fits("greenant_undo", Value::Null), Ok(()));
}
