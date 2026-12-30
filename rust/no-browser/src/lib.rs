//! Never opens anything.
pub fn open(_: &str) -> Result<(), &'static str> { Err("GreenAnt doesn't open links this way") }
