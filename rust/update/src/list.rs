//! The signed list of what's new. Nothing in it is used until its signature has been checked.
use crate::{Source, Version};
use aws_lc_rs::signature::{ED25519, UnparsedPublicKey};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Signed along with the list, so a signature made for anything else can never count here.
pub const PURPOSE: &[u8] = b"GreenAnt update list 1\n";
pub const SYSTEM: &str = if cfg!(windows) { "windows" } else if cfg!(target_os = "macos") { "mac" } else { "linux" };
const BIGGEST: u64 = 300_000_000;

#[derive(Serialize, Deserialize)] pub struct Envelope { pub signed: String, pub signature: String }
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind { #[default] Feature, Maintenance, Security }
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct File { pub name: String, pub size: u64, pub sha256: String }
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Past { pub version: Version, pub released: String, pub notes: Vec<String> }
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct List {
    pub version: Version, pub released: String, pub kind: Kind, pub summary: String, pub notes: Vec<String>,
    /// Anything older than this is no longer supported.
    #[serde(default)] pub oldest_supported: Option<Version>,
    pub files: BTreeMap<String, File>, #[serde(default)] pub history: Vec<Past>,
}

pub fn hex(s: &str) -> Option<Vec<u8>> { if s.len() % 2 != 0 || !s.bytes().all(|b| b.is_ascii_hexdigit()) { return None; } (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).ok()).collect() }
pub fn to_hex(b: &[u8]) -> String { b.iter().map(|b| format!("{b:02x}")).collect() }

/// Checks the signature first, then that everything in the list makes sense.
pub fn read(text: &str, keys: &[[u8; 32]]) -> Result<List, String> {
    let bad = |w: &str| format!("The update list {w}, so it was ignored.");
    let e: Envelope = serde_json::from_str(text).map_err(|_| bad("couldn't be read"))?; let sig = hex(&e.signature).ok_or_else(|| bad("isn't signed properly"))?;
    let said = [PURPOSE, e.signed.as_bytes()].concat(); if !keys.iter().any(|k| UnparsedPublicKey::new(&ED25519, k).verify(&said, &sig).is_ok()) { return Err(bad("isn't signed by GreenAnt")); }
    let l: List = serde_json::from_str(&e.signed).map_err(|_| bad("is in a form this version doesn't know"))?;
    let plain = |s: &str| !s.chars().any(|c| c.is_control()) && s.len() <= 600; let name = |n: &str| (1..=80).contains(&n.len()) && !n.starts_with('.') && n.bytes().all(|b| b.is_ascii_alphanumeric() || b"-._".contains(&b));
    let file = |f: &File| name(&f.name) && (1..=BIGGEST).contains(&f.size) && hex(&f.sha256).is_some_and(|h| h.len() == 32);
    if !l.files.values().all(file) || !plain(&l.summary) || !plain(&l.released) || !l.notes.iter().chain(l.history.iter().flat_map(|p| &p.notes)).all(|n| plain(n)) { return Err(bad("holds something unexpected")); }
    Ok(l)
}
#[derive(Clone, Debug, PartialEq)]
pub struct Found { pub list: List, pub newer: bool, pub supported: bool }
/// What the list means for version `now`. `seen` is the newest version ever listed here, so an old list can't hide a newer update.
pub fn judge(list: List, now: &Version, seen: Option<&Version>) -> Result<Found, String> {
    if seen.is_some_and(|s| list.version < *s) { return Err(format!("The update list went backwards, from {} to {}, so it was ignored.", seen.unwrap(), list.version)); }
    let supported = list.oldest_supported.as_ref().is_none_or(|o| now >= o); Ok(Found { newer: list.version > *now && list.files.contains_key(SYSTEM), supported, list })
}
impl List {
    pub fn file(&self) -> Option<&File> { self.files.get(SYSTEM) }
    /// Built here from fixed parts, so a list can never point anywhere else.
    pub fn address(&self, s: &Source) -> Option<String> { Some(format!("{}v{}/{}", s.files, self.version, self.file()?.name)) }
}
