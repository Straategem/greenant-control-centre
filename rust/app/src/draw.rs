//! Colours, small building blocks and the device pictures.
use eframe::egui::{Color32, CornerRadius, FontId, Frame, Margin, Painter, Pos2, Rect, Response, RichText, Sense, Shape, Stroke, StrokeKind, Ui, Vec2, Visuals, pos2, vec2};
use greenant_core::fans::{Curve, STEPS, TEMPS};
use greenant_hw::lights::Kind;

#[derive(Clone, Copy)]
pub struct Paint { pub bg: Color32, pub card: Color32, pub line: Color32, pub ink: Color32, pub dim: Color32, pub green: Color32, pub on_green: Color32, pub amber: Color32, pub sel: Color32, pub hover: Color32, pub well: Color32 }
const fn c(h: u32) -> Color32 { Color32::from_rgb((h >> 16) as u8, (h >> 8) as u8, h as u8) }
pub const DARK: Paint = Paint { bg: c(0x202226), card: c(0x2B2E33), line: c(0x41454C), ink: c(0xF5F6F7), dim: c(0xAEB3BB), green: c(0x34D17B), on_green: c(0x0B2616), amber: c(0xF2B95C), sel: c(0x3A3E45), hover: c(0x33363C), well: c(0x25282C) };
pub const LIGHT: Paint = Paint { bg: c(0xF3F4F6), card: c(0xFFFFFF), line: c(0xDDE0E4), ink: c(0x1A1C1F), dim: c(0x5F656E), green: c(0x34D17B), on_green: c(0x0B2616), amber: c(0x915A00), sel: c(0xE9EBEE), hover: c(0xF3F4F6), well: c(0xE9EBEE) };

pub fn visuals(dark: bool) -> Visuals {
    let p = if dark { DARK } else { LIGHT }; let mut v = if dark { Visuals::dark() } else { Visuals::light() }; let r = CornerRadius::same(8);
    v.panel_fill = p.bg; v.window_fill = p.card; v.window_stroke = Stroke::new(1.0, p.line); v.extreme_bg_color = p.well; v.faint_bg_color = p.well; v.override_text_color = Some(p.ink); v.selection.bg_fill = p.green; v.selection.stroke = Stroke::new(1.0, p.on_green); v.hyperlink_color = p.ink; v.slider_trailing_fill = true; v.weak_text_color = Some(p.dim);
    for (w, fill) in [(&mut v.widgets.noninteractive, p.card), (&mut v.widgets.inactive, p.sel), (&mut v.widgets.hovered, p.hover), (&mut v.widgets.active, p.sel), (&mut v.widgets.open, p.sel)] { w.bg_fill = fill; w.weak_bg_fill = fill; w.bg_stroke = Stroke::new(1.0, p.line); w.fg_stroke = Stroke::new(1.5, p.ink); w.corner_radius = r; w.expansion = 0.0; }
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, p.dim); v.widgets.active.bg_stroke = Stroke::new(1.0, p.ink); v
}
pub fn paint_of(ui: &Ui) -> Paint { if ui.visuals().dark_mode { DARK } else { LIGHT } }

pub fn card<R>(ui: &mut Ui, title: &str, inside: impl FnOnce(&mut Ui) -> R) -> R {
    let p = paint_of(ui); let r = Frame::new().fill(p.card).stroke(Stroke::new(1.0, p.line)).corner_radius(12).inner_margin(Margin::same(16)).show(ui, |ui| { ui.set_width(ui.available_width()); if !title.is_empty() { ui.label(RichText::new(title).size(16.0).strong()); ui.add_space(4.0); } ui.with_layout(eframe::egui::Layout::top_down(eframe::egui::Align::Min), inside).inner }).inner; ui.add_space(12.0); r
}
pub fn note(ui: &mut Ui, t: impl Into<String>) { let p = paint_of(ui); ui.label(RichText::new(t).color(p.dim).size(13.0)); }
pub fn warn(ui: &mut Ui, t: impl Into<String>) { let p = paint_of(ui); ui.label(RichText::new(t).color(p.amber)); }
pub fn big(ui: &mut Ui, t: impl Into<String>, size: f32) { ui.label(RichText::new(t).size(size).strong()); }
/// The one green button on a card.
pub fn main_button(ui: &mut Ui, on: bool, t: &str) -> bool { let p = paint_of(ui); ui.add_enabled(on, eframe::egui::Button::new(RichText::new(t).color(p.on_green).strong()).fill(p.green)).clicked() }

/// A line over time with the newest value on the right. `top` is the full height.
pub fn graph(ui: &mut Ui, height: f32, top: f64, kept: usize, lines: &[(Vec<Option<f64>>, Color32)]) -> Response {
    let p = paint_of(ui); let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover()); let d = ui.painter().with_clip_rect(r); d.rect_filled(r, 6.0, p.well);
    for i in 1..4 { let y = r.top() + r.height() * i as f32 / 4.0; d.hline(r.x_range(), y, Stroke::new(1.0, p.line.gamma_multiply(0.5))); }
    for (v, colour) in lines {
        let step = r.width() / (kept.max(2) - 1) as f32; let mut run: Vec<Pos2> = vec![]; let n = v.len();
        let flush = |run: &mut Vec<Pos2>| { if run.len() > 1 { for w in run.windows(2) { d.add(Shape::convex_polygon(vec![w[0], w[1], pos2(w[1].x, r.bottom()), pos2(w[0].x, r.bottom())], colour.gamma_multiply(0.12), Stroke::NONE)); } d.add(Shape::line(run.clone(), Stroke::new(2.0, *colour))); } run.clear(); };
        for (i, x) in v.iter().enumerate() { match x { Some(x) => run.push(pos2(r.right() - (n - 1 - i) as f32 * step, r.bottom() - 1.0 - ((x / top.max(1.0)).clamp(0.0, 1.0) as f32) * (r.height() - 3.0))), None => flush(&mut run) } } flush(&mut run);
    } resp
}

/// A square of shades with a strip of colours under it. Returns the new colour while you drag.
pub fn picker(ui: &mut Ui, now: Color32) -> Option<Color32> {
    use eframe::egui::{Mesh, ecolor::Hsva}; let id = ui.id().with("hue"); let mut h = Hsva::from(now); let w = ui.available_width().min(420.0);
    if h.s < 0.01 || h.v < 0.01 { h.h = ui.data(|d| d.get_temp(id)).unwrap_or(h.h); } let kept: f32 = ui.data(|d| d.get_temp(id)).unwrap_or(h.h); if (kept - h.h).abs() > 0.99 { h.h = kept; } let before = h; // greys have no hue, so remember the last one
    let shade = |n: usize, m: usize, r: Rect, f: &dyn Fn(f32, f32) -> Color32, d: &Painter| { let mut mesh = Mesh::default(); for y in 0..=m { for x in 0..=n { let (a, b) = (x as f32 / n as f32, y as f32 / m as f32); mesh.colored_vertex(pos2(r.left() + r.width() * a, r.top() + r.height() * b), f(a, b)); if x < n && y < m { let i = (y * (n + 1) + x) as u32; let k = n as u32 + 1; mesh.add_triangle(i, i + 1, i + k); mesh.add_triangle(i + 1, i + k, i + k + 1); } } } d.add(Shape::mesh(mesh)); };
    let (sq, a) = ui.allocate_exact_size(vec2(w, 140.0), Sense::click_and_drag()); if let Some(p) = a.interact_pointer_pos() { h.s = ((p.x - sq.left()) / sq.width()).clamp(0.0, 1.0); h.v = (1.0 - (p.y - sq.top()) / sq.height()).clamp(0.0, 1.0); }
    let (bar, b) = ui.allocate_exact_size(vec2(w, 18.0), Sense::click_and_drag()); if let Some(p) = b.interact_pointer_pos() { h.h = ((p.x - bar.left()) / bar.width()).clamp(0.0, 0.999); }
    ui.data_mut(|d| d.insert_temp(id, h.h)); let d = ui.painter(); shade(16, 16, sq, &|s, v| Hsva::new(h.h, s, 1.0 - v, 1.0).into(), d); shade(36, 1, bar, &|x, _| Hsva::new(x, 1.0, 1.0, 1.0).into(), d);
    d.circle(pos2(sq.left() + sq.width() * h.s, sq.bottom() - sq.height() * h.v), 7.0, Color32::from(h), Stroke::new(2.0, if h.v > 0.6 { Color32::BLACK } else { Color32::WHITE })); d.rect_stroke(Rect::from_center_size(pos2(bar.left() + bar.width() * h.h, bar.center().y), vec2(8.0, 22.0)), 3.0, Stroke::new(2.0, paint_of(ui).ink), StrokeKind::Middle);
    let new: Color32 = h.into(); (h != before && new != now).then_some(new)
}
/// Where a step of a fan curve sits.
pub fn curve_point(r: Rect, i: usize, v: i32) -> Pos2 { pos2(r.left() + r.width() * (i as f32 + 0.5) / STEPS as f32, r.bottom() - r.height() * v as f32 / 100.0) }
/// Draws a fan curve with its safety minimum. Returns a step you moved, and where to.
pub fn curve(ui: &mut Ui, now: &Curve, floor: &Curve, temp: i32) -> Option<(usize, i32)> {
    let p = paint_of(ui); let (whole, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 250.0), Sense::click_and_drag()); let r = Rect::from_min_max(whole.min + vec2(38.0, 8.0), whole.max - vec2(8.0, 26.0)); let d = ui.painter(); let f = FontId::proportional(12.0);
    d.rect_filled(r, 6.0, p.well); for v in [0, 25, 50, 75, 100] { let y = curve_point(r, 0, v).y; d.hline(r.x_range(), y, Stroke::new(1.0, p.line)); d.text(pos2(r.left() - 6.0, y), eframe::egui::Align2::RIGHT_CENTER, format!("{v}%"), f.clone(), p.dim); }
    for i in 0..STEPS { let a = curve_point(r, i, floor[i]); let w = r.width() / STEPS as f32 / 2.0; d.rect_filled(Rect::from_min_max(pos2(a.x - w, a.y), pos2(a.x + w, r.bottom())), 0.0, p.line.gamma_multiply(0.6)); d.text(pos2(a.x, r.bottom() + 6.0), eframe::egui::Align2::CENTER_TOP, if i == 0 { "<50".into() } else { format!("{}°", TEMPS[i]) }, f.clone(), p.dim); }
    if temp > 0 { let i = (0..STEPS).rev().find(|i| temp >= TEMPS[*i]).unwrap_or(0); let x = curve_point(r, i, 0).x; d.vline(x, r.y_range(), Stroke::new(2.0, p.amber)); }
    let pts: Vec<_> = (0..STEPS).map(|i| curve_point(r, i, now[i])).collect(); d.add(Shape::line(pts.clone(), Stroke::new(2.5, p.green))); for a in &pts { d.circle(*a, 6.0, p.card, Stroke::new(2.5, p.green)); }
    let at = resp.interact_pointer_pos()?; if !(resp.dragged() || resp.clicked()) { return None; }
    let i = (((at.x - r.left()) / r.width() * STEPS as f32) as i32).clamp(0, STEPS as i32 - 1) as usize; let v = ((r.bottom() - at.y) / r.height() * 100.0).round().clamp(0.0, 100.0) as i32; (v != now[i]).then_some((i, v))
}

/// A picture of the thing the light is on, glowing in its colour.
pub fn device(ui: &mut Ui, kind: Kind, size: Vec2, glow: Color32, level: i32) -> Response {
    let p = paint_of(ui); let (out, resp) = ui.allocate_exact_size(size, Sense::hover()); let s = (size.x / 120.0).min(size.y / 76.0); let o = out.center() - vec2(60.0 * s, 38.0 * s); let d: &Painter = ui.painter(); let body = p.well; let edge = Stroke::new(2.0 * s, p.dim); let faint = p.dim.gamma_multiply(0.35);
    let (lit, halo) = if level > 0 { let l = level.clamp(0, 100) as f32 / 100.0; (glow.gamma_multiply(0.45 + 0.55 * l), glow.gamma_multiply(0.05 + 0.2 * l)) } else { (faint, Color32::TRANSPARENT) };
    let at = |x: f32, y: f32| o + vec2(x * s, y * s); let sized = |x, y, w: f32, h: f32| Rect::from_min_size(at(x, y), vec2(w * s, h * s));
    let part = |x, y, w, h, r: f32| { d.rect(sized(x, y, w, h), r * s, body, edge, StrokeKind::Middle); }; let light = |x, y, w, h, r: f32| { d.rect_filled(sized(x, y, w, h), r * s, lit); }; let blur = |x, y, w, h, r: f32| { d.rect_filled(sized(x, y, w, h), r * s, halo); };
    let ring = |x, y, r: f32| { d.circle_stroke(at(x, y), r * s, Stroke::new(10.0 * s, halo)); d.circle_stroke(at(x, y), r * s, Stroke::new(3.6 * s, lit)); };
    let line = |pts: &[(f32, f32)], w: f32, c: Color32| { d.add(Shape::line(pts.iter().map(|(x, y)| at(*x, *y)).collect(), Stroke::new(w * s, c))); };
    match kind {
        Kind::LaptopKeyboard | Kind::LaptopBar => {
            let keys = kind == Kind::LaptopKeyboard; part(27.0, 3.0, 66.0, 34.0, 4.0); d.add(Shape::convex_polygon(vec![at(22.0, 40.0), at(98.0, 40.0), at(114.0, 68.0), at(6.0, 68.0)], body, edge));
            for r in 0..3 { let r = r as f32; let (y, left) = (43.5 + r * 5.6, 25.0 - r * 3.2); let wide = 120.0 - 2.0 * left; let step = wide / 11.0; if keys { blur(left - 2.0, y - 1.5, wide + 4.0, 7.0, 3.0); } for k in 0..11 { d.rect_filled(sized(left + k as f32 * step + 0.8, y, step - 1.6, 3.8), s, if keys { lit } else { faint }); } }
            if !keys { line(&[(8.0, 71.0), (112.0, 71.0)], 10.0, halo); line(&[(8.0, 71.0), (112.0, 71.0)], 3.4, lit); }
        }
        Kind::Keyboard => { blur(1.0, 13.0, 118.0, 50.0, 10.0); part(4.0, 16.0, 112.0, 44.0, 6.0); for r in 0..4 { for k in 0..13 { if r == 3 && k > 3 && k < 9 { continue; } light(9.5 + k as f32 * 7.85, 21.5 + r as f32 * 8.8, 6.0, 6.4, 1.4); } } light(40.9, 47.9, 37.4, 6.4, 1.4); }
        Kind::Mouse => { part(36.0, 3.0, 48.0, 70.0, 23.0); line(&[(60.0, 3.0), (60.0, 34.0)], 1.4, p.dim); line(&[(38.0, 34.0), (82.0, 34.0)], 1.4, p.dim); blur(54.0, 12.0, 12.0, 16.0, 6.0); light(57.5, 14.0, 5.0, 12.0, 2.5); ring(60.0, 52.0, 6.0); }
        Kind::Headset => { let arc: Vec<_> = (0..=20).map(|i| { let a = std::f32::consts::PI * (1.0 + i as f32 / 20.0); (60.0 + 29.0 * a.cos(), 40.0 + 34.0 * a.sin()) }).collect(); line(&arc, 5.0, p.dim); part(20.0, 36.0, 20.0, 34.0, 8.0); part(80.0, 36.0, 20.0, 34.0, 8.0); for x in [27.5, 87.5] { blur(x - 5.0, 40.0, 15.0, 26.0, 7.0); light(x, 44.0, 5.0, 18.0, 2.5); } }
        Kind::Controller => { part(14.0, 14.0, 92.0, 38.0, 18.0); part(12.0, 34.0, 22.0, 36.0, 11.0); part(86.0, 34.0, 22.0, 36.0, 11.0); d.rect_filled(sized(17.0, 17.0, 86.0, 32.0), 15.0 * s, body); line(&[(38.0, 25.0), (38.0, 37.0)], 3.4, p.dim); line(&[(32.0, 31.0), (44.0, 31.0)], 3.4, p.dim); for (x, y) in [(82.0, 24.5), (82.0, 37.5), (75.5, 31.0), (88.5, 31.0)] { d.circle_filled(at(x, y), 2.8 * s, p.dim); } blur(49.0, 21.0, 22.0, 10.0, 5.0); light(52.0, 23.5, 16.0, 5.0, 2.5); }
        Kind::Computer => { part(33.0, 3.0, 54.0, 69.0, 5.0); ring(60.0, 23.0, 12.0); ring(60.0, 52.0, 12.0); }
        Kind::Strip => { let pts = [(16.0, 52.0), (28.0, 39.0), (42.0, 35.0), (58.0, 42.0), (74.0, 47.0), (90.0, 41.0), (104.0, 24.0)]; line(&pts, 17.0, p.dim); line(&pts, 13.0, body); for (x, y) in [(18.0, 49.5), (34.0, 37.0), (50.0, 38.5), (66.0, 44.5), (82.0, 44.0), (99.0, 30.0)] { d.circle_filled(at(x, y), 9.0 * s, halo); d.circle_filled(at(x, y), 4.2 * s, lit); } }
    } resp
}
