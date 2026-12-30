/// How much charge a battery holds now compared with when it was new.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Health { pub design_wh: f64, pub full_wh: f64, pub cycles: u32 }
impl Health {
    pub fn percent(&self) -> i32 { (100.0 * self.full_wh / self.design_wh).round() as i32 }
    pub fn level(&self) -> Wear { Wear::of(self.percent()) }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Wear { Fine, Worn, Poor }
impl Wear { pub fn of(percent: i32) -> Wear { if percent < 60 { Wear::Poor } else if percent < 80 { Wear::Worn } else { Wear::Fine } } }

/// Hours and minutes left at this power draw. None when there's nothing sensible to say.
pub fn time_left(remaining_wh: f64, watts: f64) -> Option<(u32, u32)> {
    if !(remaining_wh.is_finite() && watts.is_finite()) || watts < 0.1 || remaining_wh < 0.0 { return None; }
    let minutes = (remaining_wh / watts * 60.0).round(); (minutes < 6000.0).then_some((minutes as u32 / 60, minutes as u32 % 60))
}
