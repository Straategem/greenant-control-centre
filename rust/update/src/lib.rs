//! Finds, downloads, checks and installs GreenAnt updates. This is the only part of GreenAnt that goes online.
//! It asks one fixed address for a signed list, and sends nothing about you or your computer.
pub mod fetch;
pub mod install;
pub mod list;

pub use semver::Version;
pub const THIS: &str = env!("CARGO_PKG_VERSION");
pub fn this() -> Version { Version::parse(THIS).expect("our own version is valid") }

/// Where updates come from and whose signature counts.
#[derive(Clone, Debug)]
pub struct Source { pub list: String, pub files: String, pub keys: Vec<[u8; 32]>, pub https_only: bool, /// The only places a download may be passed on to.
    pub hosts: &'static [&'static str] }
impl Source {
    /// The real one. There can be more than one key, so a new one can take over from an old one.
    pub fn real() -> Source {
        Source { list: "https://greenant.app/updates/latest.json".into(), files: "https://github.com/Straategem/greenant-control-centre/releases/download/".into(), keys: KEYS.to_vec(), https_only: true, hosts: &["github.com", "release-assets.githubusercontent.com", "objects.githubusercontent.com"] }
    }
    #[cfg(not(feature = "rehearsal"))] pub fn here() -> Source { Self::real() }
    /// A practice server on this computer only.
    #[cfg(feature = "rehearsal")] pub fn here() -> Source {
        let v = |k: &str| std::env::var(k).unwrap_or_default(); let at = v("GREENANT_REHEARSAL"); assert!(at.starts_with("http://127.0.0.1:"), "a rehearsal needs GREENANT_REHEARSAL=http://127.0.0.1:port/");
        Source { list: format!("{at}latest.json"), files: at, keys: list::hex(&v("GREENANT_REHEARSAL_KEY")).and_then(|k| k.try_into().ok()).into_iter().collect(), https_only: false, hosts: &[] }
    }
}
include!("keys.rs");
