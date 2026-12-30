//! The built-in optimiser: what GreenAnt can control here, what it would change for a goal, and how to put it all back.
//! It runs on this computer from fixed rules. It isn't an online AI, and nothing is sent anywhere.
use crate::brain::View;
use greenant_core::{mode::Mode, settings::Settings};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Goal { Battery, #[default] Everyday, Speed }
impl Goal {
    pub const ALL: [Goal; 3] = [Goal::Battery, Goal::Everyday, Goal::Speed];
    pub fn name(self) -> &'static str { match self { Goal::Battery => "Longest battery", Goal::Everyday => "Everyday", Goal::Speed => "Most speed" } }
    pub fn mode(self) -> Mode { match self { Goal::Battery => Mode::Quiet, Goal::Everyday => Mode::Balanced, Goal::Speed => Mode::Performance } }
    pub fn parse(s: &str) -> Option<Goal> { match s { "battery" => Some(Goal::Battery), "everyday" => Some(Goal::Everyday), "speed" => Some(Goal::Speed), _ => None } }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Reach { Yes, Needs(&'static str), No(&'static str) }
/// Everything GreenAnt knows how to do, and whether it can do it on this computer.
pub fn abilities(v: &View) -> Vec<(&'static str, Reach)> {
    let yes = |on: bool, why| if on { Reach::Yes } else { Reach::No(why) }; let laptop = v.battery.percent.is_some();
    let fans = if v.fans.as_ref().is_some_and(|f| f.supported) { Reach::Yes } else if !cfg!(windows) { Reach::No("only on Windows so far") } else if v.service { Reach::No("this model hasn't been tested, so GreenAnt won't risk it") } else { Reach::Needs("the optional fan service, on a tested laptop") };
    let mut a = vec![("Performance modes", yes(v.can.modes, "this system doesn't offer them")), ("Screen refresh rate", yes(v.can.refresh, "the screen has one rate, or the system won't allow it"))];
    if laptop { a.extend([("Screen brightness", yes(v.can.brightness, "the system won't allow it")), ("Battery health", Reach::Yes)]); }
    a.extend([("Slowing background apps", yes(v.can.calm, "the system won't allow it")), ("RGB lights", if !v.lights.is_empty() { Reach::Yes } else if v.looked_for_lights { Reach::No("no lights it can change were found") } else { Reach::Needs("a moment to look") }), ("Fan curves", fans.clone()), ("Processor watt limits", fans.clone())]);
    if laptop { a.push(("Battery charge limit", fans)); }
    a.push(("Switching the graphics chip", Reach::No("each maker does this in its own app or the BIOS")));
    a.push(("Installing drivers", Reach::No("it finds old ones and opens the maker's page, and you install them")));
    a
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Step { Mode(Mode), AutoSaver, SlowScreen, CalmApps, SaverWatts, Dim, FullPower, Care, HeatAlerts, Reminder, Button }
impl Step {
    pub fn text(self) -> String {
        match self {
            Step::Mode(m) => format!("Use {} mode", m.name()), Step::AutoSaver => "Switch to Battery Saver when unplugged".into(), Step::SlowScreen => "Drop the screen to 60 Hz in Battery Saver".into(), Step::CalmApps => "Slow down background apps in Battery Saver".into(),
            Step::SaverWatts => "Limit the processor to 25 W in Battery Saver".into(), Step::Dim => "Keep the screen at 40% or less in Battery Saver".into(), Step::FullPower => "Remove the watt limit from Performance".into(), Step::Care => "Stop charging before 100%, so the battery wears less".into(),
            Step::HeatAlerts => "Warn you if the computer stays too hot".into(), Step::Reminder => "Remind you to charge at 20%".into(), Step::Button => "Link with the laptop's performance button".into(),
        }
    }
    /// The charge limit isn't a setting here: the laptop keeps it.
    pub fn apply(self, s: &mut Settings) {
        match self {
            Step::Care => {} Step::Mode(m) => s.selected = Some(m), Step::AutoSaver => s.auto_saver = true, Step::SlowScreen => s.lower_refresh = true, Step::CalmApps => s.calm_background_apps = true, Step::SaverWatts => s.watt_limits[0] = 25, Step::Dim => s.battery_brightness = 40,
            Step::FullPower => s.watt_limits[Mode::Performance as usize] = 0, Step::HeatAlerts => s.heat_alerts = true, Step::Reminder => s.charge_reminder = true, Step::Button => s.follow_button = true,
        }
    }
}
/// Only what would really change on this computer.
pub fn plan(goal: Goal, v: &View) -> Vec<Step> {
    let s = &v.settings; let laptop = v.battery.percent.is_some(); let fans = v.fans.as_ref().filter(|f| f.supported); let mut p = vec![]; let mut add = |on: bool, x: Step| if on { p.push(x) };
    add(v.can.modes && s.selected != Some(goal.mode()), Step::Mode(goal.mode())); add(v.can.modes && fans.is_some() && !s.follow_button, Step::Button);
    add(laptop && !s.auto_saver, Step::AutoSaver); add(laptop && v.can.refresh && !s.lower_refresh, Step::SlowScreen); add(laptop && v.can.calm && !s.calm_background_apps, Step::CalmApps);
    add(laptop && fans.is_some() && goal != Goal::Speed && (s.watt_limits[0] == 0 || s.watt_limits[0] > 25), Step::SaverWatts); add(laptop && v.can.brightness && goal == Goal::Battery && s.battery_brightness > 40, Step::Dim);
    add(fans.is_some() && goal == Goal::Speed && s.watt_limits[Mode::Performance as usize] != 0, Step::FullPower); add(laptop && fans.is_some_and(|f| f.charge_care == 0), Step::Care);
    add(!s.heat_alerts, Step::HeatAlerts); add(laptop && !s.charge_reminder, Step::Reminder); p
}
