use crate::mode::Mode;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// What the light colours follow. Your own colours are kept, and come back when this is off.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Follow { #[default] Off, Mode, Battery, Temperature }
impl Follow { pub const ALL: [Follow; 4] = [Follow::Off, Follow::Mode, Follow::Battery, Follow::Temperature]; }
impl Serialize for Follow { fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> { s.serialize_u8(*self as u8) } }
impl<'de> Deserialize<'de> for Follow {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> { let n = Option::<i64>::deserialize(d)?.unwrap_or(0); Ok(usize::try_from(n).ok().and_then(|i| Self::ALL.get(i).copied()).unwrap_or_default()) }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rgb(pub u8, pub u8, pub u8);
impl Rgb {
    pub fn parse(s: &str) -> Option<Rgb> {
        let h = s.strip_prefix('#').filter(|h| h.len() == 6 && h.bytes().all(|b| b.is_ascii_hexdigit()))?;
        let n = u32::from_str_radix(h, 16).ok()?; Some(Rgb((n >> 16) as u8, (n >> 8) as u8, n as u8))
    }
    pub fn hex(self) -> String { format!("#{:02X}{:02X}{:02X}", self.0, self.1, self.2) }
}

/// None means there's nothing to show, so your own colour is used.
pub fn colour(follow: Follow, mode: Mode, battery: Option<i32>, temperature: i32) -> Option<Rgb> {
    match follow {
        Follow::Off => None,
        // The performance button's colours
        Follow::Mode => Some(match mode { Mode::Saver => Rgb(255, 255, 255), Mode::Quiet => Rgb(0, 0x50, 255), Mode::Balanced => Rgb(0, 255, 0x40), Mode::Performance => Rgb(0xA0, 0, 255) }),
        // Red when empty to green when full
        Follow::Battery => battery.filter(|b| (0..=100).contains(b)).map(|b| hue(120 * (b / 10) / 10)),
        // Blue at 45 °C to red at 95 °C
        Follow::Temperature => (temperature > 0 && temperature < 130).then(|| hue(200 - 200 * (temperature.clamp(45, 95) - 45) / 5 / 10)),
    }
}
fn hue(h: i32) -> Rgb {
    let up = (255 * (h % 60) / 60) as u8; let down = 255 - up;
    match h / 60 { 0 => Rgb(255, up, 0), 1 => Rgb(down, 255, 0), 2 => Rgb(0, 255, up), _ => Rgb(0, down, 255) }
}
