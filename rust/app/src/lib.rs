//! GreenAnt Control Centre. `brain` decides, `runner` does, and the window only shows and asks.
/// The version people see, such as "0.5 BETA". It follows the number in Cargo.toml.
pub const SHOWN: &str = concat!(env!("CARGO_PKG_VERSION_MAJOR"), ".", env!("CARGO_PKG_VERSION_MINOR"), " BETA");
pub const TITLE: &str = concat!("GreenAnt Control Centre ", env!("CARGO_PKG_VERSION_MAJOR"), ".", env!("CARGO_PKG_VERSION_MINOR"), " BETA");

pub mod agent;
pub mod brain;
pub mod demo;
pub mod draw;
pub mod optimise;
pub mod runner;
pub mod updates;
pub mod window;
