//! Small drawing helpers shared by the chrome, panel, strip and overlays.

use std::collections::BTreeMap;
use std::sync::Mutex;

use egui::{Color32, Pos2, Rect, Response, Sense, Stroke, Ui, Vec2, pos2, vec2};

use crate::settings::Section;
use crate::theme::{self, ACCENT, HAIRLINE, TEXT, TEXT_2, TEXT_3};

/// The Lissajous mark, stroked, centred at `c` with radius `r`.
pub fn mark(painter: &egui::Painter, c: Pos2, r: f32, color: Color32, glow: bool) {
    let n = 160;
    let pts: Vec<Pos2> = (0..=n)
        .map(|i| {
            let t = i as f32 / n as f32 * std::f32::consts::TAU;
            pos2(c.x + r * 1.05 * (3.0 * t + std::f32::consts::FRAC_PI_2).sin(), c.y + r * (2.0 * t).sin())
        })
        .collect();
    let w = (r / 9.0).max(1.0);
    if glow {
        painter.add(egui::Shape::line(pts.clone(), Stroke::new(w * 3.0, theme::with_alpha(color, 70))));
    }
    painter.add(egui::Shape::line(pts, Stroke::new(w, color)));
}

/// Label left, editable monospace value right (drag for fine steps, click
/// to type), full-width slider underneath.
pub fn slider_row<Num: egui::emath::Numeric>(ui: &mut Ui, label: &str, value: &mut Num, range: std::ops::RangeInclusive<Num>, fmt: impl Fn(f64) -> String, log: bool) -> Response {
    slider_def(ui, label, value, None, range, fmt, log)
}

/// `slider_row` that knows the control's default: a tick marks it on the rail,
/// the label is dimmed while the value sits at it, and a double-click on the
/// slider puts it back. One line: label · slider · editable value.
pub fn slider_def<Num: egui::emath::Numeric>(ui: &mut Ui, label: &str, value: &mut Num, default: Option<Num>, range: std::ops::RangeInclusive<Num>, fmt: impl Fn(f64) -> String, log: bool) -> Response {
    slider_line(ui, label, value, default, range, fmt, log, None, None)
}

/// A slider row with a small button before its value that links the
/// parameter to the music (ADR-0006 step 5): the rail gives up the room, so
/// the row is as wide as any other. Lit when linked. `follows` is the
/// link's range (its values at nothing and at full), marked on the rail
/// while linked; `value` is then the live value the link sets.
#[allow(clippy::too_many_arguments)]
pub fn slider_link<Num: egui::emath::Numeric>(ui: &mut Ui, label: &str, value: &mut Num, default: Option<Num>, range: std::ops::RangeInclusive<Num>, linked: &mut bool, follows: Option<(f64, f64)>, fmt: impl Fn(f64) -> String, log: bool) -> Response {
    slider_line(ui, label, value, default, range, fmt, log, Some(linked), follows)
}

#[allow(clippy::too_many_arguments)]
fn slider_line<Num: egui::emath::Numeric>(ui: &mut Ui, label: &str, value: &mut Num, default: Option<Num>, range: std::ops::RangeInclusive<Num>, fmt: impl Fn(f64) -> String, log: bool, mut linked: Option<&mut bool>, follows: Option<(f64, f64)>) -> Response {
    let at_default = default.is_some_and(|d| (value.to_f64() - d.to_f64()).abs() <= 1e-6 * (1.0 + d.to_f64().abs()));
    let (lo, hi) = (range.start().to_f64(), range.end().to_f64());
    let span = (hi - lo).abs().max(1e-9);
    let id = ui.scope_id().with(("slider", label));
    let hovered_last = ui.data(|d| d.get_temp::<bool>(id)).unwrap_or(false);
    let mut out: Option<Response> = None;
    let frame = egui::Frame::new().fill(if hovered_last { theme::with_alpha(theme::RAISED, 160) } else { Color32::TRANSPARENT }).corner_radius(4.0).inner_margin(egui::Margin::symmetric(4, 1)).outer_margin(egui::Margin::symmetric(-4, 0));
    let fr = frame.show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            let label_w = 108.0;
            let value_w = 48.0;
            let lc = if hovered_last { TEXT } else if at_default { TEXT_2 } else { TEXT };
            let r = ui.allocate_ui_with_layout(vec2(label_w, 20.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.set_min_width(label_w);
                ui.add(egui::Label::new(egui::RichText::new(label).size(12.5).color(lc)).truncate())
            }).inner;
            if r.hovered() && ui.painter().layout_no_wrap(label.to_string(), theme::sans(12.5), TEXT).size().x > label_w {
                r.on_hover_text(label);
            }
            let link_w = if linked.is_some() { 22.0 } else { 0.0 };
            let sw = (ui.available_width() - value_w - 8.0 - link_w).max(40.0);
            ui.spacing_mut().slider_width = sw;
            ui.spacing_mut().interact_size.y = 16.0;
            // The rail: visible on the panel, the travelled part in the accent.
            let v = ui.visuals_mut();
            v.widgets.inactive.bg_fill = theme::with_alpha(TEXT_3, 110);
            v.widgets.hovered.bg_fill = theme::with_alpha(TEXT_3, 150);
            v.widgets.active.bg_fill = theme::with_alpha(TEXT_3, 150);
            let mut sl = egui::Slider::new(value, range.clone()).show_value(false);
            if log {
                sl = sl.logarithmic(true);
            }
            let r = ui.add(sl);
            // Where a value sits along the rail, 0..1 (below 0 when it cannot be placed).
            let along = |x: f64| if log && lo > 0.0 && hi > 0.0 { (x.max(1e-12).ln() - lo.ln()) / (hi.ln() - lo.ln()) } else if log { -1.0 } else { (x - lo) / span };
            // A link's range: the stretch of the rail the music moves the value over.
            if let Some((a, b)) = follows {
                let (ta, tb) = (along(a).clamp(0.0, 1.0) as f32, along(b).clamp(0.0, 1.0) as f32);
                let rail = r.rect;
                let x = |t: f32| rail.min.x + 8.0 + (rail.width() - 16.0) * t;
                let y = rail.center().y;
                ui.painter().line_segment([egui::pos2(x(ta.min(tb)), y), egui::pos2(x(ta.max(tb)), y)], Stroke::new(4.0, theme::with_alpha(theme::ACCENT, 90)));
            }
            // Default tick on the rail.
            if let Some(d) = default {
                let d = d.to_f64();
                let t = along(d);
                if (0.0..=1.0).contains(&t) {
                    let rail = r.rect;
                    let x = rail.min.x + 8.0 + (rail.width() - 16.0) * t as f32;
                    ui.painter().vline(x, (rail.center().y - 5.0)..=(rail.center().y + 5.0), Stroke::new(1.0, TEXT_3));
                }
                if r.double_clicked() {
                    *value = d_as(d, default);
                }
            }
            if let Some(on) = linked.as_deref_mut() {
                link_button(ui, on);
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let v = ui.visuals_mut();
                v.widgets.inactive.bg_fill = Color32::TRANSPARENT;
                v.widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
                v.widgets.inactive.bg_stroke = Stroke::NONE;
                v.widgets.hovered.bg_fill = theme::RAISED;
                v.widgets.hovered.weak_bg_fill = theme::RAISED;
                v.widgets.hovered.bg_stroke = Stroke::new(1.0, HAIRLINE);
                v.widgets.active.bg_fill = theme::RAISED;
                v.widgets.inactive.fg_stroke = Stroke::new(1.0, TEXT_2);
                ui.style_mut().drag_value_text_style = egui::TextStyle::Small;
                ui.style_mut().text_styles.insert(egui::TextStyle::Small, theme::mono(11.5));
                ui.spacing_mut().button_padding = vec2(3.0, 1.0);
                let speed = if log { value.to_f64().abs().max(span * 1e-3) * 0.01 } else { span / 400.0 };
                let dv = egui::DragValue::new(value).range(range.clone()).speed(speed).custom_formatter(|n, _| fmt(n)).update_while_editing(false);
                ui.add_sized(vec2(value_w, 18.0), dv).on_hover_text("drag for fine steps, click to type");
            });
            out = Some(r);
        });
    });
    let hovered = fr.response.hovered() || fr.response.contains_pointer();
    ui.data_mut(|d| d.insert_temp(id, hovered));
    out.expect("slider row")
}

/// One knob of a `dial_pair`.
pub struct Dial<'a> {
    pub name: &'a str,
    pub value: &'a mut f32,
    pub default: f32,
    pub range: std::ops::RangeInclusive<f32>,
    pub help: &'a str,
    /// The link button (lit while it follows the music), when it can.
    pub linked: Option<&'a mut bool>,
}

/// Two dials on one line (ADR-0008), for values that go together (a
/// threshold and its softness): the label, then two knobs, each with its
/// name and value beside it. Drag a knob up or down (Shift for fine steps),
/// double-click it to reset, click the value to type one. True when changed.
pub fn dial_pair(ui: &mut Ui, label: &str, a: Dial, b: Dial) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        let label_w = 72.0;
        ui.allocate_ui_with_layout(vec2(label_w, 32.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.set_min_width(label_w);
            ui.add(egui::Label::new(egui::RichText::new(label).size(12.5).color(TEXT)).truncate());
        });
        let cell = ((ui.available_width() - 8.0) / 2.0).max(60.0);
        for d in [a, b] {
            ui.allocate_ui_with_layout(vec2(cell, 32.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.set_width(cell);
                changed |= dial(ui, d);
            });
        }
    });
    changed
}

fn dial(ui: &mut Ui, mut d: Dial) -> bool {
    let (lo, hi) = (*d.range.start(), *d.range.end());
    let span = (hi - lo).max(1e-6);
    let before = *d.value;
    let (rect, resp) = ui.allocate_exact_size(vec2(26.0, 26.0), Sense::click_and_drag());
    if resp.dragged() {
        let fine = ui.input(|i| i.modifiers.shift);
        let delta = resp.drag_delta();
        let step = span / if fine { 800.0 } else { 160.0 };
        *d.value = (*d.value + (delta.x - delta.y) * step).clamp(lo, hi);
    }
    if resp.double_clicked() {
        *d.value = d.default;
    }
    // The arc runs from bottom left round the top to bottom right, 270 degrees.
    let angle = |v: f32| (135.0f32 + 270.0 * ((v - lo) / span).clamp(0.0, 1.0)).to_radians();
    let c = rect.center();
    let r = 10.0;
    let at = |a: f32, rr: f32| pos2(c.x + rr * a.cos(), c.y + rr * a.sin());
    let arc = |a0: f32, a1: f32| -> Vec<Pos2> {
        let n = (((a1 - a0).abs() / 0.12).ceil() as usize).max(1);
        (0..=n).map(|k| at(a0 + (a1 - a0) * k as f32 / n as f32, r)).collect()
    };
    let p = ui.painter();
    let hot = resp.hovered() || resp.dragged();
    p.circle_filled(c, r - 3.0, if hot { theme::RAISED } else { theme::with_alpha(theme::RAISED, 160) });
    p.add(egui::Shape::line(arc(angle(lo), angle(hi)), Stroke::new(2.5, theme::with_alpha(TEXT_3, 130))));
    let a = angle(*d.value);
    let at_default = (*d.value - d.default).abs() <= 1e-4 * (1.0 + d.default.abs());
    if (*d.value - lo).abs() > 1e-6 {
        p.add(egui::Shape::line(arc(angle(lo), a), Stroke::new(2.5, if at_default { TEXT_2 } else { ACCENT })));
    }
    p.line_segment([at(a, 3.0), at(a, r - 1.0)], Stroke::new(2.0, if hot { TEXT } else { TEXT_2 }));
    let ad = angle(d.default);
    p.line_segment([at(ad, r + 1.5), at(ad, r + 3.5)], Stroke::new(1.0, TEXT_3));
    let resp = resp.on_hover_cursor(egui::CursorIcon::ResizeVertical);
    resp.on_hover_text(format!("{} Drag up or down (Shift for fine steps); double-click to reset.", d.help));
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        ui.add(egui::Label::new(egui::RichText::new(d.name).size(10.5).color(TEXT_2)).extend());
        let v = ui.visuals_mut();
        v.widgets.inactive.bg_fill = Color32::TRANSPARENT;
        v.widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
        v.widgets.inactive.bg_stroke = Stroke::NONE;
        v.widgets.hovered.bg_fill = theme::RAISED;
        v.widgets.hovered.weak_bg_fill = theme::RAISED;
        v.widgets.hovered.bg_stroke = Stroke::new(1.0, HAIRLINE);
        v.widgets.inactive.fg_stroke = Stroke::new(1.0, if at_default { TEXT_2 } else { TEXT });
        ui.style_mut().drag_value_text_style = egui::TextStyle::Small;
        ui.style_mut().text_styles.insert(egui::TextStyle::Small, theme::mono(11.5));
        ui.spacing_mut().button_padding = vec2(2.0, 0.0);
        ui.spacing_mut().interact_size.y = 14.0;
        let dv = egui::DragValue::new(&mut *d.value).range(d.range.clone()).speed(span / 400.0).fixed_decimals(2).update_while_editing(false);
        ui.add(dv).on_hover_text("drag for fine steps, click to type");
    });
    if let Some(on) = d.linked.as_deref_mut() {
        link_button(ui, on);
    }
    *d.value != before
}

/// A fader that fills a mixer row (ADR-0008): filled to the value in the
/// layer's hue, the value printed in it. Press or drag puts it where the
/// pointer is (Shift drags in fine steps); double-click resets it.
pub fn fader(ui: &mut Ui, value: &mut f32, default: f32, size: Vec2, color: Color32, dim: bool) -> Response {
    let (rect, mut resp) = ui.allocate_exact_size(size, Sense::click_and_drag());
    let before = *value;
    let w = rect.width().max(1.0);
    if let Some(pos) = resp.interact_pointer_pos() {
        let fine = ui.input(|i| i.modifiers.shift);
        if fine && resp.dragged() {
            *value += resp.drag_delta().x / w * 0.2;
        } else if resp.drag_started() || resp.clicked() || (resp.dragged() && !fine) {
            *value = (pos.x - rect.min.x) / w;
        }
    }
    if resp.double_clicked() {
        *value = default;
    }
    *value = value.clamp(0.0, 1.0);
    if *value != before {
        resp.mark_changed();
    }
    let p = ui.painter();
    let hot = resp.hovered() || resp.dragged();
    p.rect_filled(rect, 3.0, theme::RAISED);
    let fill = Rect::from_min_size(rect.min, vec2(w * *value, rect.height()));
    p.rect_filled(fill, 3.0, theme::with_alpha(color, if dim { 35 } else if hot { 120 } else { 90 }));
    if *value > 0.0 {
        p.vline(fill.max.x - 1.0, rect.y_range(), Stroke::new(2.0, theme::with_alpha(color, if dim { 90 } else { 230 })));
    }
    if hot {
        p.rect_stroke(rect, 3.0, Stroke::new(1.0, HAIRLINE), egui::StrokeKind::Inside);
    }
    p.text(pos2(rect.max.x - 5.0, rect.center().y), egui::Align2::RIGHT_CENTER, format!("{:.2}", *value), theme::mono(10.5), if dim { TEXT_3 } else { TEXT });
    resp.on_hover_cursor(egui::CursorIcon::ResizeHorizontal)
}

/// The link button: three bars of a level meter, lit while linked.
pub fn link_button(ui: &mut Ui, on: &mut bool) {
    let (b, resp) = ui.allocate_exact_size(vec2(14.0, 16.0), Sense::click());
    let c = if *on { theme::ACCENT } else if resp.hovered() { TEXT } else { TEXT_3 };
    for (k, h) in [5.0f32, 10.0, 7.0].iter().enumerate() {
        let x = b.left() + 3.0 + k as f32 * 4.0;
        ui.painter().line_segment([egui::pos2(x, b.center().y + 5.0), egui::pos2(x, b.center().y + 5.0 - h)], Stroke::new(2.0, c));
    }
    let resp = resp.on_hover_text(if *on { "Following the music: click to unlink" } else { "Link to the music" });
    if resp.clicked() {
        *on = !*on;
    }
}

fn d_as<Num: egui::emath::Numeric>(_d: f64, default: Option<Num>) -> Num {
    default.expect("default")
}

/// A segmented control: one cell per label, the selected one filled. Returns
/// the newly chosen index when it changes.
pub fn segmented(ui: &mut Ui, labels: &[&str], selected: usize) -> Option<usize> {
    let n = labels.len().max(1) as f32;
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 24.0), Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, 5.0, theme::RAISED);
    p.rect_stroke(rect, 5.0, Stroke::new(1.0, HAIRLINE), egui::StrokeKind::Inside);
    let cw = rect.width() / n;
    let mut picked = None;
    for (i, label) in labels.iter().enumerate() {
        let cell = Rect::from_min_size(pos2(rect.min.x + cw * i as f32, rect.min.y), vec2(cw, rect.height()));
        let resp = ui.interact(cell, ui.scope_id().with(("seg", label, i)), Sense::click());
        let on = i == selected;
        let t = ui.ctx().animate_bool_with_time(resp.id, on, theme::ANIM_S);
        if t > 0.01 {
            ui.painter().rect_filled(cell.shrink(2.0), 4.0, theme::with_alpha(ACCENT, (40.0 * t) as u8));
        }
        let color = if on { ACCENT } else if resp.hovered() { TEXT } else { TEXT_2 };
        ui.painter().text(cell.center(), egui::Align2::CENTER_CENTER, *label, theme::sans(12.0), color);
        if i > 0 && !on && i != selected + 1 {
            ui.painter().vline(cell.min.x, (cell.min.y + 6.0)..=(cell.max.y - 6.0), Stroke::new(1.0, HAIRLINE));
        }
        if resp.clicked() && !on {
            picked = Some(i);
        }
    }
    ui.add_space(2.0);
    picked
}

/// A labelled dropdown filling the row: "Visual   [ Sigil ▾ ]". Returns the
/// newly chosen index when it changes.
pub fn dropdown(ui: &mut Ui, label: &str, items: &[&str], selected: Option<usize>) -> Option<usize> {
    dropdown_help(ui, label, items, selected, |_| None::<String>)
}

/// Height of one row in an open dropdown list.
const MENU_ROW: f32 = 26.0;

/// A dropdown whose items carry a one-line summary on hover; the summary of
/// the selected item also sits behind a "?" beside the label.
pub fn dropdown_help<S: AsRef<str>>(ui: &mut Ui, label: &str, items: &[&str], selected: Option<usize>, help: impl Fn(usize) -> Option<S>) -> Option<usize> {
    dropdown_marked(ui, label, items, selected, help, |_| None)
}

/// `dropdown_help` where some items carry a quiet mark after their name in
/// the open list ("Polygon  Loaded").
pub fn dropdown_marked<S: AsRef<str>>(ui: &mut Ui, label: &str, items: &[&str], selected: Option<usize>, help: impl Fn(usize) -> Option<S>, mark: impl Fn(usize) -> Option<&'static str>) -> Option<usize> {
    let mut picked = None;
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(104.0, 22.0), Sense::hover());
        let g = ui.painter().layout_no_wrap(label.to_string(), theme::sans(13.0), TEXT_2);
        let gw = g.size().x;
        ui.painter().galley(pos2(rect.min.x, rect.center().y - g.size().y * 0.5), g, TEXT_2);
        if let Some(h) = selected.and_then(&help) {
            help_at(ui, pos2(rect.min.x + gw + 10.0, rect.center().y), h.as_ref());
        }
        let text = selected.and_then(|i| items.get(i)).copied().unwrap_or("—");
        let w = ui.available_width();
        // Tall enough to show the whole list (up to most of the window), with
        // rows a finger can hit.
        let tall = (items.len() as f32 * (MENU_ROW + 2.0) + 12.0).min(ui.ctx().content_rect().height() * 0.8);
        let shown = egui::ComboBox::from_id_salt(ui.scope_id().with(("dropdown", label))).selected_text(egui::RichText::new(text).color(TEXT)).width(w).height(tall).show_ui(ui, |ui| {
            ui.set_min_width(w - 16.0);
            ui.spacing_mut().item_spacing.y = 2.0;
            for (i, item) in items.iter().enumerate() {
                let on = Some(i) == selected;
                let colour = if on { ACCENT } else { TEXT };
                let text: egui::WidgetText = match mark(i) {
                    Some(m) => {
                        let mut job = egui::text::LayoutJob::default();
                        job.append(item, 0.0, egui::TextFormat { font_id: theme::sans(13.5), color: colour, ..Default::default() });
                        job.append(m, 8.0, egui::TextFormat { font_id: theme::sans(11.0), color: TEXT_3, ..Default::default() });
                        job.into()
                    }
                    None => egui::RichText::new(*item).size(13.5).color(colour).into(),
                };
                let b = egui::Button::selectable(on, text).min_size(vec2(ui.available_width(), MENU_ROW));
                let mut r = ui.add(b);
                if let Some(h) = help(i) {
                    r = r.on_hover_text(h.as_ref());
                }
                if r.clicked() && !on {
                    picked = Some(i);
                }
            }
        });
        // Dev: AUDIOVIZ_OPEN_MENU=<label> holds that dropdown open for screenshots.
        if std::env::var("AUDIOVIZ_OPEN_MENU").is_ok_and(|v| v.eq_ignore_ascii_case(label)) {
            egui::Popup::open_id(ui.ctx(), shown.response.id.with("popup"));
        }
    });
    picked
}

/// A small "?" in a ring at `centre` (drawn over the layout, taking no
/// space); hovering shows `text`.
pub fn help_at(ui: &mut Ui, centre: egui::Pos2, text: &str) -> Response {
    let rect = Rect::from_center_size(centre, vec2(16.0, 16.0));
    let id = ui.make_persistent_id(("help", text.len(), (centre.x as i32, centre.y as i32)));
    let resp = ui.interact(rect, id, Sense::hover());
    let c = if resp.hovered() { TEXT } else { TEXT_3 };
    ui.painter().circle_stroke(centre, 6.5, Stroke::new(1.0, c));
    ui.painter().text(centre + vec2(0.0, 0.5), egui::Align2::CENTER_CENTER, "?", theme::bold(10.0), c);
    resp.on_hover_ui(|ui| {
        ui.set_max_width(280.0);
        ui.label(egui::RichText::new(text).color(TEXT));
    })
}

/// Collapsible control group with a remembered open state (see
/// `groups_load` / `groups_store`). The header shows the control count while
/// the group is closed.
pub fn group(ui: &mut Ui, key: &str, title: &str, default_open: bool, count: usize, body: impl FnOnce(&mut Ui)) {
    group_help(ui, key, title, None, default_open, count, body)
}

/// `group` with a "?" beside the title that shows `help` on hover.
pub fn group_help(ui: &mut Ui, key: &str, title: &str, help: Option<&str>, default_open: bool, count: usize, body: impl FnOnce(&mut Ui)) {
    let open = groups().get(key).copied().unwrap_or(default_open);
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 24.0), Sense::click());
    let p = ui.painter();
    let c = if resp.hovered() { TEXT } else { TEXT_2 };
    let cx = rect.min.x + 6.0;
    let cy = rect.center().y;
    let tri = if open { vec![pos2(cx - 4.0, cy - 2.0), pos2(cx + 4.0, cy - 2.0), pos2(cx, cy + 3.0)] } else { vec![pos2(cx - 2.0, cy - 4.0), pos2(cx - 2.0, cy + 4.0), pos2(cx + 3.0, cy)] };
    p.add(egui::Shape::convex_polygon(tri, c, Stroke::NONE));
    let tr = p.text(pos2(rect.min.x + 18.0, cy), egui::Align2::LEFT_CENTER, title.to_uppercase(), theme::bold(10.5), c);
    if let Some(h) = help {
        help_at(ui, pos2(tr.max.x + 12.0, cy), h);
    }
    let p = ui.painter();
    if !open && count > 0 {
        p.text(pos2(rect.max.x - 2.0, cy), egui::Align2::RIGHT_CENTER, count.to_string(), theme::mono(10.5), TEXT_3);
    }
    if resp.clicked() {
        groups().insert(key.to_string(), !open);
    }
    if open {
        ui.add_space(2.0);
        ui.indent(("group", key), body);
        ui.add_space(4.0);
    }
}

static GROUPS: Mutex<BTreeMap<String, bool>> = Mutex::new(BTreeMap::new());

fn groups() -> std::sync::MutexGuard<'static, BTreeMap<String, bool>> {
    GROUPS.lock().unwrap_or_else(|e| e.into_inner())
}

/// Seed the group states from the saved settings (once, at startup).
pub fn groups_load(saved: &BTreeMap<String, bool>) {
    let mut g = groups();
    if g.is_empty() {
        *g = saved.clone();
    }
}

/// Copy the group states back into the settings; true when they changed.
pub fn groups_store(saved: &mut BTreeMap<String, bool>) -> bool {
    let g = groups();
    if *g != *saved {
        *saved = g.clone();
        true
    } else {
        false
    }
}

/// First letter up, for keys that double as display names ("neon" → "Neon").
pub fn title(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

/// The width `chip` will take for `text`.
pub fn chip_width(ui: &Ui, text: &str) -> f32 {
    ui.painter().layout_no_wrap(text.to_string(), theme::mono(10.5), Color32::WHITE).size().x + 10.0
}

/// A small rounded tag in a colour; returns the response (clickable).
pub fn chip(ui: &mut Ui, text: &str, color: Color32, clickable: bool) -> Response {
    let galley = ui.painter().layout_no_wrap(text.to_string(), theme::mono(10.5), color);
    let size = vec2(galley.size().x + 10.0, 16.0);
    let (rect, resp) = ui.allocate_exact_size(size, if clickable { Sense::click() } else { Sense::hover() });
    let fill = if clickable && resp.hovered() { theme::with_alpha(color, 50) } else { theme::with_alpha(color, 22) };
    ui.painter().rect_filled(rect, 8.0, fill);
    ui.painter().galley(pos2(rect.min.x + 5.0, rect.center().y - galley.size().y * 0.5), galley, color);
    if clickable {
        resp.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        resp
    }
}

/// The inspector header: a hue bar, a breadcrumb ("LAYER 1 · SIGIL › LUMINESCENCE"),
/// an optional "?" after it and an optional right-aligned action. Returns true when the action is clicked.
pub fn inspector_header(ui: &mut Ui, hue: Color32, crumbs: &[&str], help: Option<&str>, action: Option<&str>) -> bool {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), Sense::hover());
    let p = ui.painter();
    p.rect_filled(Rect::from_min_size(rect.min, vec2(3.0, rect.height())), 1.5, hue);
    let mut x = rect.min.x + 12.0;
    for (i, c) in crumbs.iter().enumerate() {
        if i > 0 {
            let g = p.layout_no_wrap("›".into(), theme::sans(13.0), TEXT_3);
            p.galley(pos2(x, rect.center().y - g.size().y * 0.5), g.clone(), TEXT_3);
            x += g.size().x + 6.0;
        }
        let last = i + 1 == crumbs.len();
        let g = p.layout_no_wrap(c.to_uppercase(), theme::bold(11.0), if last { TEXT } else { TEXT_2 });
        p.galley(pos2(x, rect.center().y - g.size().y * 0.5), g.clone(), if last { TEXT } else { TEXT_2 });
        x += g.size().x + 6.0;
    }
    if let Some(h) = help {
        help_at(ui, pos2(x + 6.0, rect.center().y), h);
    }
    let mut clicked = false;
    if let Some(a) = action {
        let g = ui.painter().layout_no_wrap(a.to_string(), theme::sans(12.0), TEXT_2);
        let r = Rect::from_min_size(pos2(rect.max.x - g.size().x - 8.0, rect.min.y), vec2(g.size().x + 8.0, rect.height()));
        let resp = ui.interact(r, ui.scope_id().with(("inspector-action", a)), Sense::click());
        ui.painter().galley(pos2(r.min.x + 4.0, rect.center().y - g.size().y * 0.5), g, if resp.hovered() { TEXT } else { TEXT_2 });
        clicked = resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked();
    }
    ui.painter().hline(rect.x_range(), rect.max.y + 0.5, Stroke::new(1.0, HAIRLINE));
    ui.add_space(6.0);
    clicked
}

/// A switch with a label, mockup style.
pub fn toggle_row(ui: &mut Ui, label: &str, on: &mut bool) -> Response {
    let (rect, mut resp) = ui.allocate_exact_size(vec2(ui.available_width(), 22.0), Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(rect.expand2(vec2(4.0, 0.0)), 4.0, theme::with_alpha(theme::RAISED, 160));
    }
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let t = ui.ctx().animate_bool_with_time(resp.id, *on, theme::ANIM_S);
    let painter = ui.painter();
    let sw = Rect::from_min_size(pos2(rect.min.x, rect.center().y - 8.0), vec2(28.0, 16.0));
    let bg = lerp_color(HAIRLINE, ACCENT, t);
    painter.rect_filled(sw, 8.0, bg);
    let kx = sw.min.x + 8.0 + 12.0 * t;
    painter.circle_filled(pos2(kx, sw.center().y), 6.0, lerp_color(TEXT_2, theme::BG, t));
    painter.text(pos2(sw.max.x + 10.0, rect.center().y), egui::Align2::LEFT_CENTER, label, theme::sans(13.0), TEXT);
    resp
}

pub fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgba_unmultiplied(l(a.r(), b.r()), l(a.g(), b.g()), l(a.b(), b.b()), l(a.a(), b.a()))
}

/// Section header with an optional right-aligned action ("Reset").
pub fn section_header(ui: &mut Ui, title: &str, subtitle: Option<&str>, action: Option<&str>) -> bool {
    let mut clicked = false;
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(title).font(theme::bold(15.0)).color(TEXT));
        if let Some(s) = subtitle {
            ui.label(egui::RichText::new(s).color(TEXT_2));
        }
        if let Some(a) = action {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.add(egui::Button::new(egui::RichText::new(a).size(12.0).color(TEXT_2)).frame(false)).clicked() {
                    clicked = true;
                }
            });
        }
    });
    hairline(ui);
    ui.add_space(8.0);
    clicked
}

pub fn hairline(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().rect_filled(rect, 0.0, HAIRLINE);
}

pub fn small_caps(ui: &mut Ui, text: &str) {
    ui.add_space(6.0);
    ui.label(egui::RichText::new(text.to_uppercase()).size(10.5).color(TEXT_2).strong());
}

/// `small_caps` with a "?" after it that shows `help` on hover: the place
/// for an explanation that would otherwise be a paragraph under the controls.
pub fn small_caps_help(ui: &mut Ui, text: &str, help: &str) {
    ui.add_space(6.0);
    let r = ui.label(egui::RichText::new(text.to_uppercase()).size(10.5).color(TEXT_2).strong());
    help_at(ui, pos2(r.rect.max.x + 10.0, r.rect.center().y), help);
}

pub fn hint(ui: &mut Ui, text: &str) {
    ui.label(egui::RichText::new(text).size(11.5).color(TEXT_3));
}

pub fn ghost_button(ui: &mut Ui, label: &str, accent: bool) -> Response {
    let color = if accent { ACCENT } else { TEXT };
    ui.add(egui::Button::new(egui::RichText::new(label).color(color)).fill(Color32::TRANSPARENT).stroke(Stroke::new(1.0, if accent { ACCENT } else { HAIRLINE })))
}

/// Rail icon for a section, drawn with the painter so it matches the mockup.
pub fn rail_icon(painter: &egui::Painter, c: Pos2, section: Section, color: Color32) {
    let sw = 1.5;
    let st = Stroke::new(sw, color);
    match section {
        Section::Scenes => {
            painter.circle_stroke(c, 6.5, st);
            painter.circle_filled(c, 2.0, color);
        }
        Section::Picture => {
            painter.circle_stroke(c, 7.0, st);
            painter.circle_stroke(c, 3.5, st);
        }
        Section::Sync => {
            painter.circle_stroke(c, 7.0, st);
            painter.line_segment([pos2(c.x, c.y - 4.5), c], st);
            painter.line_segment([c, pos2(c.x + 3.5, c.y)], st);
        }
        Section::Display => {
            painter.rect_stroke(Rect::from_min_size(pos2(c.x - 7.5, c.y - 6.5), vec2(15.0, 10.0)), 1.5, st, egui::StrokeKind::Middle);
            painter.line_segment([pos2(c.x - 4.0, c.y + 7.0), pos2(c.x + 4.0, c.y + 7.0)], st);
        }
        Section::Layers => {
            // three stacked tiles
            painter.rect_stroke(Rect::from_min_size(pos2(c.x - 7.0, c.y - 7.0), vec2(10.0, 10.0)), 1.5, st, egui::StrokeKind::Middle);
            painter.rect_stroke(Rect::from_min_size(pos2(c.x - 4.0, c.y - 4.0), vec2(10.0, 10.0)), 1.5, st, egui::StrokeKind::Middle);
            painter.rect_filled(Rect::from_min_size(pos2(c.x - 1.0, c.y - 1.0), vec2(9.0, 9.0)), 1.5, color);
        }
        Section::Performance => {
            // a gauge: an arc and a needle
            let pts: Vec<Pos2> = (0..=12).map(|k| {
                let a = std::f32::consts::PI * (1.0 + k as f32 / 12.0);
                pos2(c.x + 7.0 * a.cos(), c.y + 3.0 + 7.0 * a.sin())
            }).collect();
            painter.add(egui::Shape::line(pts, st));
            painter.line_segment([pos2(c.x, c.y + 3.0), pos2(c.x + 4.0, c.y - 2.5)], st);
            painter.circle_filled(pos2(c.x, c.y + 3.0), 1.5, color);
        }
        Section::Meters => {
            painter.rect_filled(Rect::from_min_size(pos2(c.x - 7.5, c.y + 1.0), vec2(3.0, 6.0)), 0.0, color);
            painter.rect_filled(Rect::from_min_size(pos2(c.x - 1.5, c.y - 6.0), vec2(3.0, 13.0)), 0.0, color);
            painter.rect_filled(Rect::from_min_size(pos2(c.x + 4.5, c.y - 2.0), vec2(3.0, 9.0)), 0.0, color);
        }
        Section::About => {
            painter.circle_stroke(c, 7.0, st);
            painter.line_segment([pos2(c.x, c.y - 1.0), pos2(c.x, c.y + 3.5)], st);
            painter.circle_filled(pos2(c.x, c.y - 4.0), 1.0, color);
        }
    }
}

/// Window-control glyphs.
pub enum Glyph {
    Minimize,
    Maximize,
    Restore,
    Close,
}

pub fn glyph(painter: &egui::Painter, c: Pos2, g: Glyph, color: Color32) {
    let st = Stroke::new(1.0, color);
    match g {
        Glyph::Minimize => {
            painter.line_segment([pos2(c.x - 5.0, c.y), pos2(c.x + 5.0, c.y)], st);
        }
        Glyph::Maximize => {
            painter.rect_stroke(Rect::from_center_size(c, Vec2::splat(10.0)), 0.0, st, egui::StrokeKind::Middle);
        }
        Glyph::Restore => {
            painter.rect_stroke(Rect::from_center_size(pos2(c.x - 1.0, c.y + 1.0), Vec2::splat(8.0)), 0.0, st, egui::StrokeKind::Middle);
            painter.line_segment([pos2(c.x - 3.0, c.y - 3.0), pos2(c.x - 3.0, c.y - 3.0)], st);
            painter.line_segment([pos2(c.x - 3.0, c.y - 3.0), pos2(c.x + 5.0, c.y - 3.0)], st);
            painter.line_segment([pos2(c.x + 5.0, c.y - 3.0), pos2(c.x + 5.0, c.y + 5.0)], st);
        }
        Glyph::Close => {
            painter.line_segment([pos2(c.x - 5.0, c.y - 5.0), pos2(c.x + 5.0, c.y + 5.0)], st);
            painter.line_segment([pos2(c.x + 5.0, c.y - 5.0), pos2(c.x - 5.0, c.y + 5.0)], st);
        }
    }
}


/// A row of icon toggles under a label, like `segmented` but drawn as icons:
/// "Blend   [⊕][▣][◐][◑]". `draw(painter, centre, i, colour)` paints icon i;
/// `tips[i]` is its tooltip. `mark` puts a small dot under one cell (Motion's
/// "suits it"); `disabled` greys the row out and says why on hover. Returns
/// the newly chosen index when it changes.
pub fn icon_choice(ui: &mut Ui, label: &str, tips: &[&str], selected: usize, mark: Option<usize>, disabled: Option<&str>, draw: impl Fn(&egui::Painter, Pos2, usize, Color32)) -> Option<usize> {
    let mut picked = None;
    ui.horizontal(|ui| {
        let (lr, lresp) = ui.allocate_exact_size(vec2(104.0, 26.0), Sense::hover());
        let lc = if disabled.is_some() { TEXT_3 } else { TEXT_2 };
        ui.painter().text(pos2(lr.min.x, lr.center().y), egui::Align2::LEFT_CENTER, label, theme::sans(13.0), lc);
        if let Some(why) = disabled {
            lresp.on_hover_text(why);
        }
        let n = tips.len().max(1);
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::hover());
        let p = ui.painter();
        p.rect_filled(rect, 5.0, theme::RAISED);
        p.rect_stroke(rect, 5.0, Stroke::new(1.0, HAIRLINE), egui::StrokeKind::Inside);
        let cw = rect.width() / n as f32;
        for (i, tip) in tips.iter().enumerate() {
            let cell = Rect::from_min_size(pos2(rect.min.x + cw * i as f32, rect.min.y), vec2(cw, rect.height()));
            let sense = if disabled.is_some() { Sense::hover() } else { Sense::click() };
            let resp = ui.interact(cell, ui.scope_id().with(("icon choice", label, i)), sense);
            let on = i == selected;
            let t = ui.ctx().animate_bool_with_time(resp.id, on, theme::ANIM_S);
            if t > 0.01 && disabled.is_none() {
                ui.painter().rect_filled(cell.shrink(2.0), 4.0, theme::with_alpha(ACCENT, (40.0 * t) as u8));
            }
            let color = if disabled.is_some() { TEXT_3 } else if on { ACCENT } else if resp.hovered() { TEXT } else { TEXT_2 };
            draw(ui.painter(), cell.center() - vec2(0.0, if mark.is_some() { 1.0 } else { 0.0 }), i, color);
            if mark == Some(i) {
                ui.painter().circle_filled(pos2(cell.center().x, cell.max.y - 3.5), 1.5, if on { ACCENT } else { TEXT_3 });
            }
            if i > 0 && !on && i != selected + 1 {
                ui.painter().vline(cell.min.x, (cell.min.y + 6.0)..=(cell.max.y - 6.0), Stroke::new(1.0, HAIRLINE));
            }
            let resp = resp.on_hover_text(disabled.unwrap_or(tip));
            if resp.clicked() && !on && disabled.is_none() {
                picked = Some(i);
            }
        }
    });
    ui.add_space(2.0);
    picked
}

/// Icons for the layer blends: add (two lights overlapping), over (one
/// square in front of another), screen (a sun: lightens), multiply (two
/// squares, only their overlap left: a mask).
pub fn blend_icon(p: &egui::Painter, c: Pos2, i: usize, color: Color32) {
    let st = Stroke::new(1.3, color);
    match i {
        0 => {
            p.circle_stroke(c - vec2(3.0, 0.0), 5.0, st);
            p.circle_stroke(c + vec2(3.0, 0.0), 5.0, st);
        }
        1 => {
            p.rect_stroke(Rect::from_center_size(c - vec2(2.5, 2.5), Vec2::splat(8.0)), 1.0, st, egui::StrokeKind::Middle);
            p.rect_filled(Rect::from_center_size(c + vec2(2.5, 2.5), Vec2::splat(8.0)), 1.0, color);
        }
        2 => {
            p.circle_filled(c, 3.0, color);
            for k in 0..8 {
                let a = k as f32 * std::f32::consts::TAU / 8.0;
                let d = vec2(a.cos(), a.sin());
                p.line_segment([c + d * 5.0, c + d * 7.0], st);
            }
        }
        _ => {
            let a = Rect::from_center_size(c - vec2(2.5, 2.5), Vec2::splat(9.0));
            let b = Rect::from_center_size(c + vec2(2.5, 2.5), Vec2::splat(9.0));
            p.rect_stroke(a, 1.0, Stroke::new(1.0, theme::with_alpha(color, 120)), egui::StrokeKind::Middle);
            p.rect_stroke(b, 1.0, Stroke::new(1.0, theme::with_alpha(color, 120)), egui::StrokeKind::Middle);
            p.rect_filled(a.intersect(b), 0.0, color);
        }
    }
}

/// Icons for Motion: still (a level line), gentle (a low wave), groove (a
/// wave), wild (a zigzag).
pub fn motion_icon(p: &egui::Painter, c: Pos2, i: usize, color: Color32) {
    let st = Stroke::new(1.4, color);
    let w = 16.0;
    let pts: Vec<Pos2> = match i {
        0 => vec![c - vec2(w * 0.5, 0.0), c + vec2(w * 0.5, 0.0)],
        3 => (0..=6).map(|k| pos2(c.x - w * 0.5 + w * k as f32 / 6.0, c.y + if k % 2 == 0 { 5.0 } else { -5.0 })).collect(),
        _ => {
            let amp = if i == 1 { 2.0 } else { 4.5 };
            (0..=24).map(|k| {
                let t = k as f32 / 24.0;
                pos2(c.x - w * 0.5 + w * t, c.y - amp * (t * std::f32::consts::TAU * 1.5).sin())
            }).collect()
        }
    };
    p.add(egui::Shape::line(pts, st));
}
