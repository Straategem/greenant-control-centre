//! Lets your own AI agent use GreenAnt, only if you allow it. The agent's app starts `greenant --agent` and talks to it in the
//! Model Context Protocol, over that program's own input and output. There's no network and no open port. Each request is passed to
//! the running GreenAnt as a small file in its settings folder, and the running GreenAnt decides whether to allow it.
use serde_json::{Value, json};
use std::{fs, io::{BufRead, Write}, path::{Path, PathBuf}, sync::atomic::{AtomicU32, Ordering}, thread, time::{Duration, Instant}};

pub const MAX: u64 = 64 * 1024;
#[derive(Clone, Debug, PartialEq)] pub struct Request { pub tool: String, pub args: Value }
pub type Answer = Result<Value, String>;

fn tool(name: &str, text: &str, props: Value, need: &[&str], reads: bool) -> Value { json!({ "name": name, "description": text, "inputSchema": { "type": "object", "properties": props, "required": need, "additionalProperties": false }, "annotations": { "readOnlyHint": reads, "destructiveHint": false, "openWorldHint": false } }) }
pub fn tools() -> Value {
    let modes = json!({ "type": "string", "enum": ["saver", "quiet", "balanced", "performance"] }); let yes = |t: &str| json!({ "type": "boolean", "description": t });
    json!([
        tool("greenant_status", "Read this computer's models, live temperatures and load, battery, what GreenAnt can control here, its settings, and what the built-in optimiser suggests for each goal. Call this first.", json!({}), &[], true),
        tool("greenant_optimise", "Apply GreenAnt's own tested set of changes for a goal.", json!({ "goal": { "type": "string", "enum": ["battery", "everyday", "speed"] } }), &["goal"], false),
        tool("greenant_set_mode", "Change the performance mode.", json!({ "mode": modes }), &["mode"], false),
        tool("greenant_set_watts", "Set a processor watt limit for one mode. 0 means the laptop's own limit, which can never be raised. Tested laptops only.", json!({ "mode": modes, "watts": { "type": "integer", "minimum": 0, "maximum": 160 } }), &["mode", "watts"], false),
        tool("greenant_battery", "Change battery options. Leave out anything that should stay as it is.", json!({ "saver_when_unplugged": yes("Switch to Battery Saver when unplugged"), "lower_refresh": yes("Drop the screen to 60 Hz in Battery Saver"), "slow_background_apps": yes("Slow down background apps in Battery Saver"), "brightness": { "type": "integer", "minimum": 10, "maximum": 100, "description": "Highest brightness in Battery Saver" }, "charge_limit": { "type": "string", "enum": ["full", "balanced", "longest_life"] } }), &[], false),
        tool("greenant_fans", "Choose one of GreenAnt's safe fan curves, or give the fans back to the laptop. Tested laptops only.", json!({ "curve": { "type": "string", "enum": ["quiet", "balanced", "cool", "laptop"] } }), &["curve"], false),
        tool("greenant_lights", "Set the colour of every light GreenAnt can change.", json!({ "colour": { "type": "string", "pattern": "^#[0-9A-Fa-f]{6}$" }, "brightness": { "type": "integer", "minimum": 0, "maximum": 100 } }), &["colour", "brightness"], false),
        tool("greenant_undo", "Put every setting back to how it was before the first optimisation or agent change.", json!({}), &[], false)
    ])
}

/// One message in, at most one out.
pub fn handle(line: &str, call: &mut dyn FnMut(Request) -> Answer) -> Option<String> {
    let bad = |id: Value, code: i32, m: &str| Some(json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": m } }).to_string());
    let Ok(v) = serde_json::from_str::<Value>(line) else { return bad(Value::Null, -32700, "That isn't JSON.") }; let Some(id) = v.get("id").filter(|i| i.is_string() || i.is_number()).cloned() else { return None }; // a notification needs no answer
    let p = &v["params"];
    let r = match v["method"].as_str().unwrap_or("") {
        "initialize" => { let theirs = p["protocolVersion"].as_str().unwrap_or(""); let use_it = if ["2024-11-05", "2025-03-26", "2025-06-18"].contains(&theirs) { theirs } else { "2025-06-18" };
            json!({ "protocolVersion": use_it, "capabilities": { "tools": {} }, "serverInfo": { "name": "greenant", "version": env!("CARGO_PKG_VERSION") }, "instructions": "GreenAnt controls this computer's power, battery, fans and lights. Read greenant_status first, ask the person what matters to them (battery, quiet or speed), explain each change in plain words, and check the status again afterwards. greenant_undo puts everything back." }) }
        "ping" => json!({}), "tools/list" => json!({ "tools": tools() }),
        "tools/call" => { let name = p["name"].as_str().unwrap_or(""); if !tools().as_array().is_some_and(|t| t.iter().any(|t| t["name"] == name)) { return bad(id, -32602, "GreenAnt has no tool with that name."); }
            let (text, failed) = match call(Request { tool: name.into(), args: p.get("arguments").cloned().unwrap_or(json!({})) }) { Ok(v) => (v.as_str().map_or_else(|| v.to_string(), String::from), false), Err(e) => (e, true) }; json!({ "content": [{ "type": "text", "text": text }], "isError": failed }) }
        _ => return bad(id, -32601, "GreenAnt doesn't know that request."),
    };
    Some(json!({ "jsonrpc": "2.0", "id": id, "result": r }).to_string())
}

fn folder(dir: &Path) -> PathBuf { dir.join("agent") }
fn read(p: &Path) -> Option<String> { let m = fs::symlink_metadata(p).ok()?; if !m.is_file() || m.len() > MAX { return None; } fs::read_to_string(p).ok() }
fn write(p: &Path, v: &Value) -> bool { greenant_core::settings::write_safely(p, v.to_string().as_bytes()).is_ok() }
/// Passes a request to the running GreenAnt and waits for its answer.
pub fn ask(dir: &Path, r: &Request, wait: Duration) -> Answer {
    static N: AtomicU32 = AtomicU32::new(0); let d = folder(dir); _ = fs::create_dir(&d); let key = format!("{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)); let (q, a) = (d.join(format!("{key}.ask")), d.join(format!("{key}.answer")));
    if !write(&q, &json!({ "tool": r.tool, "args": r.args })) { return Err("GreenAnt's settings folder can't be written to.".into()); }
    let start = Instant::now(); let found = loop { if let Some(t) = read(&a) { break Some(t); } if start.elapsed() > wait { break None; } thread::sleep(Duration::from_millis(100)); }; for f in [&q, &a] { _ = fs::remove_file(f); }
    let v: Value = found.and_then(|t| serde_json::from_str(&t).ok()).ok_or("GreenAnt didn't answer. Ask the person to open GreenAnt and accept its first notice.")?;
    if let Some(e) = v["error"].as_str() { Err(e.into()) } else { Ok(v["ok"].clone()) }
}
/// Old requests are dropped when GreenAnt starts, so nothing asked earlier can happen later.
pub fn forget(dir: &Path) { for e in fs::read_dir(folder(dir)).into_iter().flatten().flatten() { let p = e.path(); if p.extension().is_some_and(|x| x == "ask" || x == "answer" || x == "tmp") { _ = fs::remove_file(p); } } }
/// Answers whatever is waiting, a few at a time.
pub fn serve(dir: &Path, mut answer: impl FnMut(Request) -> Answer) {
    for e in fs::read_dir(folder(dir)).into_iter().flatten().flatten().filter(|e| e.path().extension().is_some_and(|x| x == "ask")).take(8) {
        let q = e.path(); let text = read(&q); if fs::remove_file(&q).is_err() { continue; } // taken first, so it can only ever run once
        let r = text.and_then(|t| serde_json::from_str::<Value>(&t).ok()).and_then(|v| Some(Request { tool: v["tool"].as_str()?.into(), args: v["args"].clone() }));
        let a = r.map_or(Err("That request couldn't be read.".into()), &mut answer); write(&q.with_extension("answer"), &match a { Ok(v) => json!({ "ok": v }), Err(e) => json!({ "error": e }) });
    }
}
/// The whole program when an AI app starts it: read a line, answer a line, until the app goes away.
pub fn run(dir: &Path) {
    let (mut i, mut o) = (std::io::stdin().lock(), std::io::stdout());
    loop {
        let mut line = vec![]; match std::io::Read::take(&mut i, MAX * 4).read_until(b'\n', &mut line) { Ok(0) | Err(_) => return, Ok(_) => {} } if line.last() != Some(&b'\n') && line.len() as u64 >= MAX * 4 { return; }
        let Ok(t) = std::str::from_utf8(&line) else { continue }; if t.trim().is_empty() { continue; }
        if let Some(a) = handle(t.trim(), &mut |r| ask(dir, &r, Duration::from_secs(15))) && (writeln!(o, "{a}").is_err() || o.flush().is_err()) { return; }
    }
}
/// What to paste into an AI app's settings.
pub fn setup() -> Option<String> { let exe = std::env::current_exe().ok()?; Some(serde_json::to_string_pretty(&json!({ "mcpServers": { "greenant": { "command": exe.to_str()?, "args": ["--agent"] } } })).ok()?) }
