use serde::{Deserialize, Deserializer, Serialize, Serializer};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Mode { Saver, Quiet, Balanced, Performance }

impl Mode {
    pub const ALL: [Mode; 4] = [Mode::Saver, Mode::Quiet, Mode::Balanced, Mode::Performance];
    pub fn from_index(i: i64) -> Option<Mode> { usize::try_from(i).ok().and_then(|i| Self::ALL.get(i).copied()) }
    pub fn name(self) -> &'static str { match self { Mode::Saver => "Battery Saver", Mode::Quiet => "Quiet", Mode::Balanced => "Balanced", Mode::Performance => "Performance" } }
    /// The word used in the battery history file.
    pub fn key(self) -> &'static str { match self { Mode::Saver => "Saver", other => other.name() } }
    /// The tested laptop's own mode: Office, Balance, Turbo, Custom.
    pub fn laptop(self) -> usize { match self { Mode::Quiet => 0, Mode::Balanced => 1, Mode::Performance => 2, Mode::Saver => 3 } }
    pub fn from_laptop(i: i64) -> Option<Mode> { [Mode::Quiet, Mode::Balanced, Mode::Performance, Mode::Saver].get(usize::try_from(i).ok()?).copied() }
}
// Settings files hold modes as numbers.
impl Serialize for Mode { fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> { s.serialize_u8(*self as u8) } }
impl<'de> Deserialize<'de> for Mode {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> { let n = i64::deserialize(d)?; Mode::from_index(n).ok_or_else(|| serde::de::Error::custom("not a mode")) }
}

/// Battery Saver comes first when unplugged, then a running game, then your own choice.
pub fn decide(on_ac: bool, auto_saver: bool, saver_off: bool, game: Option<Mode>, selected: Mode) -> Mode {
    if !on_ac && auto_saver && !saver_off { Mode::Saver } else if on_ac { game.unwrap_or(selected) } else { selected }
}
