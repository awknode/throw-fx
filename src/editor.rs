//! Throw FX editor. Dark by default; LIGHT in the footer flips the body.
//!
//! Top: the SCOPE (input vs wet spectrum, the four random generators as trails,
//! the path the current phrase took) and the ROUTER (route, SCATTER, path weights).
//! Middle: the seven macros, each with a LOCK, and ROLL (new random values for every
//! unlocked macro, inside its safe range).
//! Bottom: TONE, DELAY, SPACE, CHAOS, DUCK + GLUE.

use crate::analyzer::Analyzer;
use crate::awk_ui::*;
use crate::params::*;
use crate::presets::PresetBar;
use crate::{get, Shared, N_GEN};
use nice_plug::prelude::*;
use nice_plug_egui::create_egui_editor;
use egui::{pos2, vec2, Align2, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Painter, Pos2, Rect, Response, Sense, Shape, Stroke, StrokeKind};
use std::sync::atomic::Ordering;
use std::sync::Arc;

pub const WIDTH: u32 = 1120;
pub const HEIGHT: u32 = 904;

const ACCENT: Color32 = rgb(0xff, 0x6a, 0x3d);
/// THROW, SPACE, TIME, COLOR, CHAOS, DUCK, WASH
const MCOL: [Color32; 7] = [rgb(0xff, 0x6a, 0x3d), rgb(0x5b, 0x8d, 0xff), rgb(0x3e, 0xc9, 0xa0), rgb(0xff, 0xb6, 0x48), rgb(0xb0, 0x7c, 0xff), rgb(0x7f, 0xcf, 0x86), rgb(0x9f, 0xe6, 0xf2)];
const MHINT: [&str; 7] = [
    "THROW: how much new audio goes into the throw. Automate it on the last word; the tails keep going when it drops",
    "SPACE: delay feedback, reverb decay and size together",
    "TIME: delay time, snapped to note values (follows the host tempo)",
    "COLOR: dark tape on the left, bright air on the right (filters inside the loop)",
    "CHAOS: how far the random engine moves things (wobble, pan, filter, interval, note value)",
    "DUCK: the wet gets out of the way while the dry is playing",
    "WASH / FREEZE: the tail swells and holds; at the top it freezes",
];
/// path colours (DELAY, SPACE, PITCH, BOTH, REST)
const PCOL: [Color32; 5] = [rgb(0x3e, 0xc9, 0xa0), rgb(0x5b, 0x8d, 0xff), rgb(0xb0, 0x7c, 0xff), rgb(0xff, 0x6a, 0x3d), rgb(0x8d, 0x93, 0x9e)];
const GEN_NAMES: [&str; N_GEN] = ["WOBBLE", "PAN", "FILTER", "SNAP"];
const ON_COL: Color32 = rgb(0x12, 0x13, 0x16);
const HIST: usize = 220;

#[derive(Clone, Copy)]
struct Th {
    bg: Color32,
    bg2: Color32,
    panel: Color32,
    raised: Color32,
    edge: Color32,
    text: Color32,
    dim: Color32,
    faint: Color32,
    knob: Color32,
    knob_hi: Color32,
    shadow: f32,
    light: bool,
}
const DARK: Th = Th {
    bg: rgb(0x0e, 0x0f, 0x12),
    bg2: rgb(0x15, 0x16, 0x1a),
    panel: rgb(0x1a, 0x1c, 0x21),
    raised: rgb(0x24, 0x27, 0x2e),
    edge: rgb(0x2e, 0x32, 0x3a),
    text: rgb(0xe9, 0xec, 0xf1),
    dim: rgb(0x8d, 0x93, 0x9e),
    faint: rgb(0x33, 0x37, 0x40),
    knob: rgb(0x23, 0x26, 0x2c),
    knob_hi: rgb(0x46, 0x4a, 0x54),
    shadow: 0.8,
    light: false,
};
const LIGHT: Th = Th {
    bg: rgb(0xd5, 0xd8, 0xdd),
    bg2: rgb(0xe2, 0xe4, 0xe8),
    panel: rgb(0xec, 0xee, 0xf1),
    raised: rgb(0xf8, 0xf9, 0xfa),
    edge: rgb(0xc0, 0xc5, 0xcc),
    text: rgb(0x1a, 0x1d, 0x23),
    dim: rgb(0x5a, 0x61, 0x6c),
    faint: rgb(0xcf, 0xd3, 0xd9),
    knob: rgb(0xe6, 0xe8, 0xeb),
    knob_hi: rgb(0xff, 0xff, 0xff),
    shadow: 0.35,
    light: true,
};

struct St {
    presets: PresetBar,
    skin: Skin,
    an_in: Analyzer,
    an_out: Analyzer,
    /// scrolling history of the generators and the wet level
    hist: Vec<[f32; N_GEN + 1]>,
    rng: u32,
    /// ROLL flash
    rolled: f32,
    last_rolls: u32,
    path_flash: f32,
}

fn new_state(name: &'static str) -> St {
    let mut skin = Skin::new(Look::Riso, ACCENT, "THROW FX", env!("CARGO_PKG_VERSION"), "");
    skin.name_font = Some(head(22.0));
    St { presets: PresetBar::new(name).with_dice(&["gmix", "safe", "os", "out"]), skin, an_in: Analyzer::default(), an_out: Analyzer::default(), hist: vec![[0.0; N_GEN + 1]; HIST], rng: 0x2f6b_1a93, rolled: 0.0, last_rolls: 0, path_flash: 0.0 }
}

pub(crate) fn create(params: Arc<FxParams>, shared: Arc<Shared>) -> Option<crate::nice_app::AwkEditor> {
    let state = params.editor_state.clone();
    let st = new_state("Throw FX");
    crate::presets::apply_scale(&state, &params.ui_scale);
    create_egui_editor(state, nice_plug_egui::RepaintNotifier::new(), nice_plug_egui::EguiNiceSettings::default(), crate::nice_app::AwkApp::new(fonts, {
        let mut __st = st;
        Box::new(move |ctx: &mut egui::Ui, setter: &ParamSetter| {
            let st = &mut __st;
            frame(ctx, setter, st, params.as_ref(), shared.as_ref())
        })
    }))
}

fn fonts(ctx: &egui::Context) {
    install_fonts(ctx);
    let mut f = FontDefinitions::default();
    let faces: [(&str, &'static [u8]); 6] = [
        ("awk-d", include_bytes!("../assets/Michroma-Regular.ttf")),
        ("awk-l", include_bytes!("../assets/BarlowCondensed-SemiBold.ttf")),
        ("awk-b", include_bytes!("../assets/BarlowCondensed-Bold.ttf")),
        ("awk-m", include_bytes!("../assets/ShareTechMono-Regular.ttf")),
        ("pat-h", include_bytes!("../assets/ArchivoBlack-Regular.ttf")),
        ("pat-m", include_bytes!("../assets/IBMPlexMono-Medium.ttf")),
    ];
    let fallbacks: Vec<String> = ["Ubuntu-Light", "NotoEmoji-Regular", "emoji-icon-font"].iter().filter(|n| f.font_data.contains_key(**n)).map(|s| s.to_string()).collect();
    for (name, bytes) in faces {
        f.font_data.insert(name.into(), Arc::new(FontData::from_static(bytes)));
        let mut fam = vec![name.to_string()];
        fam.extend(fallbacks.iter().cloned());
        f.families.insert(FontFamily::Name(name.into()), fam);
    }
    for old in ["block", "marker"] {
        let mut fam = vec!["awk-b".to_string()];
        fam.extend(fallbacks.iter().cloned());
        f.families.insert(FontFamily::Name(old.into()), fam);
    }
    if let Some(p) = f.families.get_mut(&FontFamily::Proportional) {
        p.insert(0, "awk-l".into());
    }
    if let Some(m) = f.families.get_mut(&FontFamily::Monospace) {
        m.insert(0, "awk-m".into());
    }
    ctx.set_fonts(f);
}
fn head(s: f32) -> FontId {
    FontId::new(s, FontFamily::Name("pat-h".into()))
}
fn pm(s: f32) -> FontId {
    FontId::new(s, FontFamily::Name("pat-m".into()))
}

// ------------------------------------------------------------------ helpers

fn set_int(setter: &ParamSetter, p: &IntParam, v: i32) {
    setter.begin_set_parameter(p);
    setter.set_parameter(p, v);
    setter.end_set_parameter(p);
}
fn set_bool(setter: &ParamSetter, p: &BoolParam, v: bool) {
    setter.begin_set_parameter(p);
    setter.set_parameter(p, v);
    setter.end_set_parameter(p);
}
fn set_norm(setter: &ParamSetter, p: &FloatParam, v: f32) {
    setter.begin_set_parameter(p);
    setter.set_parameter_normalized(p, v);
    setter.end_set_parameter(p);
}
fn rr(r: f32) -> CornerRadius {
    CornerRadius::same(r as u8)
}
fn hzs(f: f32) -> String {
    if f >= 1000.0 {
        let k = f / 1000.0;
        if k >= 10.0 { format!("{:.0}k", k) } else { format!("{:.1}k", k) }
    } else {
        format!("{:.0}", f)
    }
}
fn pc(v: f32) -> String {
    format!("{:.0}%", v * 100.0)
}
fn next_u(s: &mut u32) -> f32 {
    *s ^= *s << 13;
    *s ^= *s >> 17;
    *s ^= *s << 5;
    (*s >> 8) as f32 / 16_777_216.0
}

fn panel(pa: &Painter, th: &Th, r: Rect, title: &str, col: Color32) {
    pa.rect_filled(r.translate(vec2(0.0, 2.0)), rr(8.0), Color32::from_black_alpha(if th.light { 30 } else { 90 }));
    pa.rect_filled(r, rr(8.0), th.panel);
    pa.rect_stroke(r, rr(8.0), Stroke::new(1.0, th.edge), StrokeKind::Inside);
    if !title.is_empty() {
        pa.rect_filled(Rect::from_min_size(r.min + vec2(14.0, 10.0), vec2(3.0, 10.0)), 1.0, col);
        txt(pa, r.min + vec2(22.0, 15.0), Align2::LEFT_CENTER, title, labb(11.5), th.dim, 2.0);
    }
}

/// The knob: soft-shadowed cap, coloured value arc (from the centre when bipolar), pointer, label, value.
#[allow(clippy::too_many_arguments)]
fn knob(ui: &mut egui::Ui, setter: &ParamSetter, th: &Th, c: Pos2, r: f32, param: &FloatParam, col: Color32, label: &str, value: &str, id: impl std::hash::Hash + std::fmt::Debug, dim: bool) -> Response {
    let rect = Rect::from_center_size(c, vec2(r * 2.0 + 14.0, r * 2.0 + 14.0));
    let uid = ui.scope_id().with(("kn", id));
    let resp = ui.interact(rect, uid, Sense::click_and_drag());
    knob_input(ui, setter, &resp, uid.with("d"), param);
    let pa = ui.painter();
    let v = param.unmodulated_normalized_value();
    let hot = resp.hovered() || resp.dragged();
    let col = if dim { al(col, 0.35) } else { col };
    let tw = if r > 24.0 { 5.0 } else if r > 16.0 { 4.0 } else { 3.0 };
    let ar = r + tw + 2.0;
    pa.add(Shape::line(arc_pts(c, ar, ang(0.0), ang(1.0), 48), Stroke::new(tw, th.faint)));
    if v > 0.003 {
        if !th.light && !dim {
            pa.add(Shape::line(arc_pts(c, ar, ang(0.0), ang(v), 48), Stroke::new(tw + 5.0, al(col, 0.15))));
        }
        pa.add(Shape::line(arc_pts(c, ar, ang(0.0), ang(v), 48), Stroke::new(tw, col)));
    }
    disc_shadow(pa, c, r, vec2(0.0, 2.5), th.shadow);
    disc_radial(pa, c, r, th.knob_hi, th.knob, vec2(-r * 0.3, -r * 0.4));
    pa.circle_stroke(c, r, Stroke::new(1.0, if th.light { th.edge } else { Color32::from_black_alpha(160) }));
    pa.circle_stroke(c, r - 1.5, Stroke::new(1.0, Color32::from_white_alpha(if th.light { 120 } else { 14 })));
    let a = ang(v);
    pa.line_segment([polar(c, a, r * 0.28), polar(c, a, r * 0.84)], Stroke::new(if r > 20.0 { 3.0 } else { 2.2 }, if dim { th.dim } else { th.text }));
    let big = r > 20.0;
    if !label.is_empty() {
        txt(pa, c + vec2(0.0, r + tw + 13.0), Align2::CENTER_CENTER, label, labb(if big { 12.5 } else { 10.0 }), if dim { th.faint } else { th.dim }, if big { 1.5 } else { 0.4 });
    }
    txt(pa, c + vec2(0.0, r + tw + if big { 28.0 } else { 25.0 }), Align2::CENTER_CENTER, value, mono(if big { 12.0 } else { 9.5 }), if hot { col } else if dim { th.faint } else { th.text }, 0.0);
    resp
}

fn chip(ui: &mut egui::Ui, pa: &Painter, th: &Th, r: Rect, label: &str, on: bool, col: Color32, id: impl std::hash::Hash + std::fmt::Debug) -> Response {
    let resp = ui.interact(r, ui.scope_id().with(("chip", id)), Sense::click());
    let hot = resp.hovered();
    pa.rect_filled(r, rr(4.0), if on { col } else if hot { th.faint } else { th.raised });
    pa.rect_stroke(r, rr(4.0), Stroke::new(1.0, if on { col } else { th.edge }), StrokeKind::Inside);
    txt(pa, r.center(), Align2::CENTER_CENTER, label, labb(if r.width() < 48.0 { 9.5 } else { 10.5 }), if on { ON_COL } else { th.dim }, 0.5);
    resp
}

/// A horizontal slider for a 0..1 param (drag or click; double-click = default).
fn hbar(ui: &mut egui::Ui, setter: &ParamSetter, pa: &Painter, th: &Th, r: Rect, prm: &FloatParam, col: Color32, id: impl std::hash::Hash + std::fmt::Debug) -> Response {
    let resp = ui.interact(r.expand2(vec2(0.0, 4.0)), ui.scope_id().with(("hb", id)), Sense::click_and_drag());
    if resp.double_clicked() {
        set_norm(setter, prm, prm.default_normalized_value());
    } else {
        if resp.drag_started() || resp.clicked() {
            setter.begin_set_parameter(prm);
        }
        if resp.dragged() || resp.clicked() {
            if let Some(q) = ui.ctx().pointer_interact_pos() {
                setter.set_parameter_normalized(prm, ((q.x - r.left()) / r.width()).clamp(0.0, 1.0));
            }
        }
        if resp.drag_stopped() || resp.clicked() {
            setter.end_set_parameter(prm);
        }
    }
    let v = prm.unmodulated_normalized_value();
    pa.rect_filled(r, rr(3.0), th.faint);
    pa.rect_filled(Rect::from_min_size(r.min, vec2(r.width() * v, r.height())), rr(3.0), col);
    let x = r.left() + r.width() * v;
    pa.rect_filled(Rect::from_center_size(pos2(x, r.center().y), vec2(4.0, r.height() + 6.0)), rr(2.0), th.text);
    resp
}

// ------------------------------------------------------------------ frame

fn frame(root: &mut egui::Ui, setter: &ParamSetter, st: &mut St, p: &FxParams, sh: &Shared) {
    let ctx_owned = root.ctx().clone();
    let ctx = &ctx_owned;
    ctx.request_repaint_after(std::time::Duration::from_millis(33));
    st.skin.begin(ctx);
    st.an_in.update(&sh.spec_in);
    st.an_out.update(&sh.spec_out);
    // history
    let mut row = [0.0f32; N_GEN + 1];
    for i in 0..N_GEN {
        row[i] = get(&sh.gen[i]);
    }
    row[N_GEN] = get(&sh.wet);
    st.hist.remove(0);
    st.hist.push(row);
    let rolls = sh.rolls.load(Ordering::Relaxed);
    if rolls != st.last_rolls {
        st.last_rolls = rolls;
        st.path_flash = 1.0;
    }
    st.path_flash *= 0.9;
    st.rolled *= 0.88;
    let th = if p.paper.load(Ordering::Relaxed) { LIGHT } else { DARK };
    egui::CentralPanel::default().frame(egui::Frame::NONE.fill(th.bg)).show(root, |ui| {
        let whole = ui.max_rect();
        let o = whole.min.to_vec2();
        let at = |x: f32, y: f32| pos2(x, y) + o;
        let pa = ui.painter().clone();
        vgrad(&pa, whole, th.bg2, th.bg);
        scope(ui, st, p, sh, &th, Rect::from_min_size(at(16.0, 54.0), vec2(700.0, 196.0)));
        router(ui, setter, st, p, sh, &th, Rect::from_min_size(at(728.0, 54.0), vec2(376.0, 196.0)));
        macros(ui, setter, st, p, sh, &th, Rect::from_min_size(at(16.0, 262.0), vec2(1088.0, 214.0)));
        throws_bank(ui, setter, p, sh, &th, Rect::from_min_size(at(16.0, 488.0), vec2(1088.0, 124.0)));
        sections(ui, setter, p, sh, &th, at(16.0, 624.0));
        footer(ui, setter, st, p, sh, whole);
        let _ = st.presets.strip(ui, setter, p, whole, &st.skin, &p.mix, &p.bypass, &p.ui_scale);
    });
}

// ------------------------------------------------------------------ scope

fn scope(ui: &mut egui::Ui, st: &St, p: &FxParams, sh: &Shared, th: &Th, r: Rect) {
    let pa = ui.painter().clone();
    let scr = rgb(0x09, 0x0a, 0x0d);
    pa.rect_filled(r.translate(vec2(0.0, 2.0)), rr(8.0), Color32::from_black_alpha(if th.light { 40 } else { 120 }));
    pa.rect_filled(r, rr(8.0), scr);
    pa.rect_stroke(r, rr(8.0), Stroke::new(1.0, if th.light { rgb(0x2a, 0x2d, 0x33) } else { th.edge }), StrokeKind::Inside);
    let inner = r.shrink2(vec2(14.0, 10.0));
    let grid = rgb(0x1b, 0x1e, 0x24);
    let soft_t = rgb(0x8d, 0x93, 0x9e);
    // header line
    let bpm = get(&sh.bpm);
    let div = DIVS[div_of(p.time.value())];
    let ms = div.1 * 60_000.0 / bpm.max(1.0);
    txt(&pa, pos2(inner.left(), inner.top() + 4.0), Align2::LEFT_CENTER, format!("{} · {:.0} ms · {:.0} BPM · {}", div.0, ms, bpm, ROUTES[p.route.value().clamp(0, 3) as usize]), mono(9.5), soft_t, 1.0);
    txt(&pa, pos2(inner.right(), inner.top() + 4.0), Align2::RIGHT_CENTER, "WET", mono(9.5), ACCENT, 1.0);
    txt(&pa, pos2(inner.right() - 30.0, inner.top() + 4.0), Align2::RIGHT_CENTER, "IN", mono(9.5), Color32::from_white_alpha(110), 1.0);

    // left: spectrum, in vs wet
    let sp = Rect::from_min_max(pos2(inner.left() + 20.0, inner.top() + 18.0), pos2(inner.left() + 360.0, inner.bottom() - 12.0));
    let mapx = |u: f32| sp.left() + u * sp.width();
    let mapy = |db: f32| sp.bottom() - ((db + 78.0) / 78.0).clamp(0.0, 1.0) * sp.height();
    for f in [100.0, 1000.0, 10000.0] {
        let x = mapx(fu(f));
        line(&pa, pos2(x, sp.top()), pos2(x, sp.bottom()), grid, 1.0);
        txt(&pa, pos2(x, sp.bottom() + 7.0), Align2::CENTER_CENTER, hzs(f), mono(8.0), rgb(0x5b, 0x61, 0x6b), 0.0);
    }
    for d in [-24.0, -48.0] {
        line(&pa, pos2(sp.left(), mapy(d)), pos2(sp.right(), mapy(d)), grid, 1.0);
    }
    // tone shaper window
    let (a, b) = (mapx(fu(p.hp.value())), mapx(fu(p.lp.value())));
    pa.rect_filled(Rect::from_min_max(pos2(sp.left(), sp.top()), pos2(a, sp.bottom())), 0.0, Color32::from_black_alpha(120));
    pa.rect_filled(Rect::from_min_max(pos2(b, sp.top()), pos2(sp.right(), sp.bottom())), 0.0, Color32::from_black_alpha(120));
    let n = 120;
    let pts = |an: &Analyzer| -> Vec<Pos2> { (0..=n).map(|i| i as f32 / n as f32).map(|u| pos2(mapx(u), mapy(an.at(u)))).collect() };
    let pin = pts(&st.an_in);
    fill_under(&pa, &pin, sp.bottom(), Color32::from_white_alpha(12));
    polyline(&pa, pin, Color32::from_white_alpha(55), 1.0, false);
    let pout = pts(&st.an_out);
    fill_under(&pa, &pout, sp.bottom(), al(ACCENT, 0.12));
    polyline(&pa, pout, ACCENT, 1.6, true);

    // right: the random engine, four trails + wet envelope
    let gr = Rect::from_min_max(pos2(sp.right() + 18.0, inner.top() + 18.0), pos2(inner.right(), inner.bottom() - 12.0));
    let chaos = p.chaos.value();
    let lane_h = gr.height() / N_GEN as f32;
    for g in 0..N_GEN {
        let y0 = gr.top() + g as f32 * lane_h;
        let cy = y0 + lane_h * 0.5;
        line(&pa, pos2(gr.left(), cy), pos2(gr.right(), cy), grid, 1.0);
        let col = [MCOL[2], MCOL[1], MCOL[3], MCOL[4]][g];
        let pts: Vec<Pos2> = st.hist.iter().enumerate().map(|(i, h)| pos2(gr.left() + i as f32 / (HIST - 1) as f32 * gr.width(), cy - h[g].clamp(-1.0, 1.0) * lane_h * 0.42)).collect();
        let c = if chaos > 0.001 { col } else { al(col, 0.3) };
        polyline(&pa, pts, c, 1.4, chaos > 0.001 && !th.light);
        let last = st.hist[HIST - 1][g];
        pa.circle_filled(pos2(gr.right(), cy - last.clamp(-1.0, 1.0) * lane_h * 0.42), 2.6, c);
        txt(&pa, pos2(gr.left() + 2.0, y0 + 7.0), Align2::LEFT_CENTER, GEN_NAMES[g], mono(8.0), al(col, 0.8), 1.0);
    }
    // wet envelope underneath
    let wpts: Vec<Pos2> = st.hist.iter().enumerate().map(|(i, h)| pos2(gr.left() + i as f32 / (HIST - 1) as f32 * gr.width(), gr.bottom() - (h[N_GEN].sqrt()).clamp(0.0, 1.0) * gr.height())).collect();
    fill_under(&pa, &wpts, gr.bottom(), al(ACCENT, 0.035));
    txt(&pa, pos2(gr.left(), gr.bottom() + 7.0), Align2::LEFT_CENTER, if chaos > 0.001 { format!("CHAOS {:.0}%", chaos * 100.0) } else { "CHAOS OFF".to_string() }, mono(8.0), soft_t, 1.0);
}

// ------------------------------------------------------------------ router

#[allow(clippy::too_many_arguments)]
fn router(ui: &mut egui::Ui, setter: &ParamSetter, st: &St, p: &FxParams, sh: &Shared, th: &Th, r: Rect) {
    let pa = ui.painter().clone();
    panel(&pa, th, r, "ROUTER", ACCENT);
    let at = |x: f32, y: f32| r.min + vec2(x, y);
    let route = p.route.value().clamp(0, 3) as usize;
    for (i, s) in ROUTES.iter().enumerate() {
        let cr = Rect::from_min_size(at(14.0 + i as f32 * 88.0, 30.0), vec2(84.0, 22.0));
        let hint = ["Delay and space side by side", "Delay into space", "Delay only", "Space only"][i];
        if chip(ui, &pa, th, cr, s, route == i, ACCENT, ("route", i)).on_hover_text(hint).clicked() {
            set_int(setter, &p.route, i as i32);
        }
    }
    // SCATTER knob + live path
    let scat = p.scatter.value();
    knob(ui, setter, th, at(44.0, 94.0), 18.0, &p.scatter, ACCENT, "SCATTER", &pc(scat), "scat", false).on_hover_text("SCATTER: chance that each new phrase takes a random path (weights on the right)");
    let path = sh.path.load(Ordering::Relaxed) as usize;
    let lamp = Rect::from_min_size(at(14.0, 156.0), vec2(62.0, 30.0));
    let lc = PCOL[path.min(4)];
    let flash = st.path_flash;
    pa.rect_filled(lamp, rr(5.0), if scat > 0.0 { mix_col(th.raised, lc, 0.25 + 0.6 * flash) } else { th.raised });
    pa.rect_stroke(lamp, rr(5.0), Stroke::new(1.0, if scat > 0.0 { lc } else { th.edge }), StrokeKind::Inside);
    txt(&pa, lamp.center() - vec2(0.0, 6.0), Align2::CENTER_CENTER, "NOW", mono(7.5), th.dim, 1.0);
    txt(&pa, lamp.center() + vec2(0.0, 6.0), Align2::CENTER_CENTER, if scat > 0.0 { PATHS[path.min(4)] } else { "FIXED" }, labb(10.5), if scat > 0.0 { th.text } else { th.dim }, 0.5);
    // path weights
    let ws = p.weights();
    for (i, w) in ws.iter().enumerate() {
        let y = 70.0 + i as f32 * 24.0;
        let on = scat > 0.0 && path == i;
        txt(&pa, at(98.0, y), Align2::LEFT_CENTER, PATHS[i], labb(10.5), if on { PCOL[i] } else { th.dim }, 1.0);
        let br = Rect::from_min_size(at(146.0, y - 4.0), vec2(176.0, 8.0));
        let col = if scat > 0.0 { PCOL[i] } else { al(PCOL[i], 0.4) };
        hbar(ui, setter, &pa, th, br, w, col, ("w", i)).on_hover_text(["Repeats only", "Reverb only", "Pitched (octave / fifth) into the delay", "Delay and reverb", "Nothing: this phrase stays dry"][i]);
        txt(&pa, at(362.0, y), Align2::RIGHT_CENTER, pc(w.value()), mono(9.0), th.text, 0.0);
    }
}

// ------------------------------------------------------------------ macros

#[allow(clippy::too_many_arguments)]
fn macros(ui: &mut egui::Ui, setter: &ParamSetter, st: &mut St, p: &FxParams, sh: &Shared, th: &Th, r: Rect) {
    let pa = ui.painter().clone();
    let tw = 136.0;
    let gap = 8.0;
    let ms = p.macros();
    let ls = p.locks();
    for i in 0..7 {
        let tr = Rect::from_min_size(r.min + vec2(i as f32 * (tw + gap), 0.0), vec2(tw, r.height()));
        let col = MCOL[i];
        let locked = ls[i].value();
        pa.rect_filled(tr.translate(vec2(0.0, 2.0)), rr(8.0), Color32::from_black_alpha(if th.light { 30 } else { 90 }));
        pa.rect_filled(tr, rr(8.0), th.panel);
        if i == 0 {
            // THROW gets a hot frame: it's the one you ride
            pa.rect_stroke(tr, rr(8.0), Stroke::new(1.5, al(col, 0.75)), StrokeKind::Inside);
        } else {
            pa.rect_stroke(tr, rr(8.0), Stroke::new(1.0, th.edge), StrokeKind::Inside);
        }
        pa.rect_filled(Rect::from_min_size(tr.min + vec2(0.0, 0.0), vec2(tw, 4.0)), CornerRadius { nw: 8, ne: 8, sw: 0, se: 0 }, col);
        let flash = if locked { 0.0 } else { st.rolled };
        if flash > 0.02 {
            pa.rect_filled(tr, rr(8.0), al(col, 0.12 * flash));
        }
        let v = ms[i].value();
        let val = match i {
            2 => DIVS[div_of(v)].0.to_string(),
            3 => {
                if v < 0.4 {
                    format!("DARK {:.0}", (0.5 - v) * 200.0)
                } else if v > 0.6 {
                    format!("AIR {:.0}", (v - 0.5) * 200.0)
                } else {
                    "NEUTRAL".to_string()
                }
            }
            6 => {
                if v > 0.9 {
                    "FREEZE".to_string()
                } else {
                    pc(v)
                }
            }
            _ => pc(v),
        };
        let c = tr.min + vec2(tw * 0.5, 74.0);
        knob(ui, setter, th, c, 34.0, ms[i], col, MACROS[i], &val, ("mac", i), false).on_hover_text(MHINT[i]);
        // live readouts under some macros
        let sub = match i {
            0 => format!("SEND {:.0}%", get(&sh.send) * 100.0),
            1 => format!("FB {:.0}%", feedback_of(v) * 100.0),
            5 => format!("-{:.1} dB", get(&sh.duck_gr)),
            _ => String::new(),
        };
        if !sub.is_empty() {
            txt(&pa, tr.min + vec2(tw * 0.5, 152.0), Align2::CENTER_CENTER, sub, mono(9.0), th.dim, 0.5);
        }
        if i == 2 {
            // note-value ticks
            for (k, (s, _)) in DIVS.iter().enumerate() {
                let x = tr.left() + 12.0 + k as f32 * (tw - 24.0) / 6.0;
                let on = div_of(v) == k;
                pa.circle_filled(pos2(x, tr.top() + 152.0), if on { 3.0 } else { 1.8 }, if on { col } else { th.faint });
                let _ = s;
            }
        }
        // LOCK
        let lr = Rect::from_min_size(tr.min + vec2(tw * 0.5 - 34.0, r.height() - 36.0), vec2(68.0, 22.0));
        if chip(ui, &pa, th, lr, if locked { "LOCKED" } else { "LOCK" }, locked, RISO_YELLOW, ("lk", i)).on_hover_text("LOCK keeps this macro where it is when you ROLL").clicked() {
            set_bool(setter, ls[i], !locked);
        }
        if locked {
            lock_icon(&pa, lr.left_center() + vec2(9.0, 0.0), ON_COL);
        }
    }
    // ROLL
    let rx = r.left() + 7.0 * (tw + gap);
    let rb = Rect::from_min_max(pos2(rx, r.top()), pos2(r.right(), r.bottom()));
    let resp = ui.interact(rb, ui.scope_id().with("roll"), Sense::click()).on_hover_text("ROLL: new random values for every unlocked macro, kept inside safe ranges (TIME snaps to a note value)");
    let hot = resp.hovered();
    pa.rect_filled(rb.translate(vec2(0.0, 2.0)), rr(8.0), Color32::from_black_alpha(if th.light { 30 } else { 90 }));
    pa.rect_filled(rb, rr(8.0), mix_col(if hot { th.raised } else { th.panel }, ACCENT, 0.15 + 0.6 * st.rolled));
    pa.rect_stroke(rb, rr(8.0), Stroke::new(1.5, ACCENT), StrokeKind::Inside);
    dice(&pa, rb.center() - vec2(0.0, 26.0), 22.0, if hot { ACCENT } else { th.text }, st.rolled);
    txt(&pa, rb.center() + vec2(0.0, 20.0), Align2::CENTER_CENTER, "ROLL", head(18.0), th.text, 2.0);
    let free = ls.iter().filter(|l| !l.value()).count();
    txt(&pa, rb.center() + vec2(0.0, 42.0), Align2::CENTER_CENTER, format!("{free} FREE"), mono(9.0), th.dim, 1.0);
    if resp.clicked() {
        roll(setter, st, p);
    }
}

/// New values for every unlocked macro, inside ROLL ranges; TIME lands on a note value.
fn roll(setter: &ParamSetter, st: &mut St, p: &FxParams) {
    let ms = p.macros();
    let ls = p.locks();
    for i in 0..7 {
        if ls[i].value() {
            continue;
        }
        let (lo, hi) = ROLL[i];
        let mut v = lo + (hi - lo) * next_u(&mut st.rng);
        if i == 2 {
            v = div_of(v) as f32 / (DIVS.len() - 1) as f32;
        }
        set_norm(setter, ms[i], ms[i].preview_normalized(v));
    }
    st.rolled = 1.0;
}

fn lock_icon(pa: &Painter, c: Pos2, col: Color32) {
    pa.rect_filled(Rect::from_center_size(c + vec2(0.0, 2.0), vec2(8.0, 6.0)), rr(1.0), col);
    pa.add(Shape::line(arc_pts(c + vec2(0.0, -1.0), 2.6, std::f32::consts::PI, std::f32::consts::TAU, 10), Stroke::new(1.4, col)));
}

fn dice(pa: &Painter, c: Pos2, s: f32, col: Color32, spin: f32) {
    let rot = spin * 1.2;
    let (sn, cs) = rot.sin_cos();
    let rotp = |v: egui::Vec2| c + vec2(v.x * cs - v.y * sn, v.x * sn + v.y * cs);
    let h = s * 0.5;
    let pts = vec![rotp(vec2(-h, -h)), rotp(vec2(h, -h)), rotp(vec2(h, h)), rotp(vec2(-h, h))];
    pa.add(Shape::closed_line(pts, Stroke::new(2.0, col)));
    for d in [vec2(-0.25, -0.25), vec2(0.25, 0.25), vec2(0.0, 0.0), vec2(0.25, -0.25), vec2(-0.25, 0.25)] {
        pa.circle_filled(rotp(d * s), 2.0, col);
    }
}

// ------------------------------------------------------------------ THROWS

/// colours: REV violet, chops pink, delays teal
const TCOL: [Color32; 8] = [rgb(0xb0, 0x7c, 0xff), rgb(0xf0, 0x62, 0x9a), rgb(0xf0, 0x62, 0x9a), rgb(0xf0, 0x62, 0x9a), rgb(0x3e, 0xc9, 0xa0), rgb(0x3e, 0xc9, 0xa0), rgb(0x3e, 0xc9, 0xa0), rgb(0x3e, 0xc9, 0xa0)];
const THINT: [&str; 8] = [
    "REV THROW: the word into a long hall, played back reversed: the swell rises into the next beat",
    "16TH CHOP: repeats of the word, chopped on 1/16 notes",
    "8TH CHOP: repeats of the word, chopped on 1/8 notes",
    "8T CHOP: repeats of the word, chopped on 1/8 triplets",
    "DELAY 1/16: its own 1/16-note delay (feedback from SPACE, tone from COLOR)",
    "DELAY 1/8: its own 1/8-note delay",
    "DELAY 3/16: its own dotted-1/8 (3/16) delay",
    "DELAY 1/4: its own 1/4-note delay",
];

fn throws_bank(ui: &mut egui::Ui, setter: &ParamSetter, p: &FxParams, sh: &Shared, th: &Th, r: Rect) {
    let pa = ui.painter().clone();
    panel(&pa, th, r, "THROWS", TCOL[1]);
    // SEND / INSERT: is the effect added on top, or on the sound itself?
    let mode = p.mode.value().clamp(0, 1) as usize;
    for (i, s) in crate::params::MODES.iter().enumerate() {
        let cr = Rect::from_min_size(r.min + vec2(18.0 + i as f32 * 58.0, 34.0), vec2(54.0, 24.0));
        let hint = ["SEND: your sound passes untouched, the throws and effects are added on top", "INSERT: the effects go on the sound itself. Chops cut it, CHAOS stutters it, MIX 100% = fully processed. Below the CROSSOVER (TONE panel) stays clean."][i];
        if chip(ui, &pa, th, cr, s, mode == i, TCOL[1], ("mode", i)).on_hover_text(hint).clicked() {
            set_int(setter, &p.mode, i as i32);
        }
    }
    let sub = if mode == 1 { ["ON THE SOUND", "ITSELF"] } else { ["ADDED ON TOP", "OF THE DRY"] };
    txt(&pa, r.min + vec2(22.0, 72.0), Align2::LEFT_CENTER, sub[0], mono(8.5), th.dim, 1.0);
    txt(&pa, r.min + vec2(22.0, 85.0), Align2::LEFT_CENTER, sub[1], mono(8.5), th.dim, 1.0);
    let ts = p.throws();
    let x0 = r.left() + 150.0;
    let step = (r.width() - 180.0) / 8.0;
    // group brackets
    for (a, b, name) in [(0usize, 0usize, "REVERSE"), (1, 3, "CHOPS"), (4, 7, "DELAYS")] {
        let (xa, xb) = (x0 + a as f32 * step + 8.0, x0 + (b as f32 + 1.0) * step - 8.0);
        // label sits ON the line (bottom-aligned), the line underlines the group
        txt(&pa, pos2((xa + xb) * 0.5, r.top() + 17.0), Align2::CENTER_BOTTOM, name, mono(8.5), TCOL[a], 1.5);
        line(&pa, pos2(xa, r.top() + 22.0), pos2(xb, r.top() + 22.0), al(TCOL[a], 0.5), 1.0);
    }
    for i in 0..8 {
        let c = pos2(x0 + (i as f32 + 0.5) * step, r.top() + 56.0);
        let v = ts[i].value();
        let names = crate::throws::THROWS;
        knob(ui, setter, th, c, 17.0, ts[i], TCOL[i], names[i], &pc(v), ("thr", i), false).on_hover_text(THINT[i]);
        let live = get(&sh.thr[i]);
        let lc = pos2(c.x + 26.0, c.y - 20.0);
        pa.circle_filled(lc, 3.5, if live > 0.01 { TCOL[i] } else { th.faint });
        if live > 0.01 && !th.light {
            pa.circle_filled(lc, 7.0, al(TCOL[i], 0.18 * live.min(1.0)));
        }
    }
}

// ------------------------------------------------------------------ sections

fn sections(ui: &mut egui::Ui, setter: &ParamSetter, p: &FxParams, sh: &Shared, th: &Th, o: Pos2) {
    let pa = ui.painter().clone();
    let h = 208.0;
    // TONE
    let r = Rect::from_min_size(o, vec2(196.0, h));
    panel(&pa, th, r, "TONE", MCOL[3]);
    let at = |x: f32, y: f32| r.min + vec2(x, y);
    let ins = p.mode.value() == 1;
    knob(ui, setter, th, at(52.0, 72.0), 18.0, &p.hp, MCOL[3], if ins { "CROSSOVER" } else { "LOW CUT" }, &format!("{} Hz", hzs(p.hp.value())), "hp", false).on_hover_text(if ins { "CROSSOVER: below this the sound stays clean and untouched; above it gets chopped, stuttered and thrown. 20 Hz = the whole sound." } else { "Cut the lows before they reach the throw (keeps the bass dry)" });
    knob(ui, setter, th, at(144.0, 72.0), 18.0, &p.lp, MCOL[3], "HIGH CUT", &format!("{} Hz", hzs(p.lp.value())), "lp", false).on_hover_text("Cut the highs before the throw (less sibilance in the repeats)");
    knob(ui, setter, th, at(98.0, 150.0), 18.0, &p.drive, MCOL[3], "DRIVE", &pc(p.drive.value()), "drv", false).on_hover_text("Saturate what goes into the throw");

    // DELAY
    let r = Rect::from_min_size(o + vec2(208.0, 0.0), vec2(212.0, h));
    panel(&pa, th, r, "DELAY", MCOL[2]);
    let at = |x: f32, y: f32| r.min + vec2(x, y);
    let route = p.route.value();
    knob(ui, setter, th, at(52.0, 72.0), 18.0, &p.bal, MCOL[2], "DLY / SPC", &format!("{:.0}/{:.0}", (1.0 - p.bal.value()) * 100.0, p.bal.value() * 100.0), "bal", route >= 2).on_hover_text("Level of the delay against the reverb");
    knob(ui, setter, th, at(158.0, 72.0), 18.0, &p.drift, MCOL[2], "DRIFT", &pc(p.drift.value()), "drift", route == 3).on_hover_text("Tape drift on the delay time");
    let cr = Rect::from_min_size(at(18.0, 134.0), vec2(84.0, 24.0));
    if chip(ui, &pa, th, cr, "PING-PONG", p.ping.value(), MCOL[2], "ping").clicked() {
        set_bool(setter, &p.ping, !p.ping.value());
    }
    let cr = Rect::from_min_size(at(110.0, 134.0), vec2(84.0, 24.0));
    if chip(ui, &pa, th, cr, "TIME SLEW", p.slew.value(), MCOL[2], "slew").on_hover_text("Off: TIME changes crossfade. On: they glide (pitch bend)").clicked() {
        set_bool(setter, &p.slew, !p.slew.value());
    }
    txt(&pa, at(106.0, 180.0), Align2::CENTER_CENTER, format!("FEEDBACK {:.0}%", feedback_of(p.space.value()) * 100.0), mono(9.0), th.dim, 1.0);

    // SPACE
    let r = Rect::from_min_size(o + vec2(432.0, 0.0), vec2(244.0, h));
    panel(&pa, th, r, "SPACE", MCOL[1]);
    let at = |x: f32, y: f32| r.min + vec2(x, y);
    let vt = p.vtype.value().clamp(0, 7) as usize;
    for (i, (s, _)) in VERBS.iter().enumerate() {
        let cr = Rect::from_min_size(at(14.0 + (i % 4) as f32 * 55.0, 30.0 + (i / 4) as f32 * 26.0), vec2(51.0, 22.0));
        let lbl = if *s == "CATHEDRAL" { "CATHED." } else if *s == "AMBIENCE" { "AMBIENT" } else { s };
        if chip(ui, &pa, th, cr, lbl, vt == i, MCOL[1], ("vt", i)).clicked() {
            set_int(setter, &p.vtype, i as i32);
        }
    }
    txt(&pa, at(16.0, 98.0), Align2::LEFT_CENTER, "SHIMMER", labb(10.5), th.dim, 1.0);
    let shim = p.shim.value().clamp(0, 3) as usize;
    for (i, (s, _)) in SHIMS.iter().enumerate() {
        let cr = Rect::from_min_size(at(14.0 + i as f32 * 42.0, 108.0), vec2(38.0, 22.0));
        if chip(ui, &pa, th, cr, s, shim == i, MCOL[4], ("sh", i)).clicked() {
            set_int(setter, &p.shim, i as i32);
        }
    }
    knob(ui, setter, th, at(206.0, 126.0), 16.0, &p.shim_amt, MCOL[4], "AMOUNT", &pc(p.shim_amt.value()), "sha", shim == 0).on_hover_text("How much of the tail gets pitched and fed back");
    txt(&pa, at(16.0, 180.0), Align2::LEFT_CENTER, format!("DECAY {:.0}%  ·  SIZE {:.0}%", (0.25 + 0.7 * p.space.value() + 0.3 * p.wash.value()).min(1.0) * 100.0, (0.3 + 0.6 * p.space.value()) * 100.0), mono(9.0), th.dim, 0.5);

    // CHAOS
    let r = Rect::from_min_size(o + vec2(688.0, 0.0), vec2(184.0, h));
    panel(&pa, th, r, "CHAOS", MCOL[4]);
    let at = |x: f32, y: f32| r.min + vec2(x, y);
    let dim = p.chaos.value() < 0.001;
    knob(ui, setter, th, at(48.0, 72.0), 18.0, &p.c_rate, MCOL[4], "RATE", &format!("{:.2} Hz", hz_rate(p.c_rate.value())), "cr", dim).on_hover_text("How often each random generator picks a new value (each runs at its own speed, jittered)");
    knob(ui, setter, th, at(136.0, 72.0), 18.0, &p.c_smooth, MCOL[4], "SMOOTH", &pc(p.c_smooth.value()), "cs", dim).on_hover_text("0 = hard steps, 100 = slow glides between values");
    let lines = ["WOBBLE  delay time", "PAN     wander", "FILTER  loop cutoff", "SNAP    interval / note"];
    for (i, s) in lines.iter().enumerate() {
        let col = [MCOL[2], MCOL[1], MCOL[3], MCOL[4]][i];
        pa.circle_filled(at(20.0, 140.0 + i as f32 * 14.0), 2.5, if dim { th.faint } else { col });
        txt(&pa, at(30.0, 140.0 + i as f32 * 14.0), Align2::LEFT_CENTER, s, mono(8.5), th.dim, 0.0);
    }

    // DUCK + GLUE
    let r = Rect::from_min_size(o + vec2(884.0, 0.0), vec2(204.0, h));
    panel(&pa, th, r, "DUCK + GLUE", MCOL[5]);
    let at = |x: f32, y: f32| r.min + vec2(x, y);
    knob(ui, setter, th, at(48.0, 72.0), 18.0, &p.d_rel, MCOL[5], "RELEASE", &format!("{:.0} ms", 50.0 + p.d_rel.value() * 600.0), "drel", false).on_hover_text("How fast the wet comes back up when the dry stops");
    let glue = p.glue.value();
    knob(ui, setter, th, at(152.0, 72.0), 18.0, &p.glue, MCOL[0], "GLUE", &pc(glue), "glue", false).on_hover_text("Compressor on the wet bus (VISE models)");
    let gm = p.g_model.value().clamp(0, 5) as usize;
    for (i, s) in crate::comp::MODELS.iter().enumerate() {
        let cr = Rect::from_min_size(at(14.0 + (i % 3) as f32 * 60.0, 130.0 + (i / 3) as f32 * 26.0), vec2(56.0, 22.0));
        if chip(ui, &pa, th, cr, s, gm == i, MCOL[0], ("gm", i)).clicked() {
            set_int(setter, &p.g_model, i as i32);
        }
    }
    let ggr = get(&sh.glue_gr);
    txt(&pa, at(102.0, 192.0), Align2::CENTER_CENTER, if glue > 0.001 { format!("GR -{:.1} dB", ggr) } else { "GLUE OFF".to_string() }, mono(9.0), th.dim, 1.0);
}

// ------------------------------------------------------------------ footer

fn footer(ui: &mut egui::Ui, setter: &ParamSetter, st: &mut St, p: &FxParams, sh: &Shared, whole: Rect) {
    let r = Rect::from_min_max(pos2(whole.left(), whole.bottom() - 46.0), whole.right_bottom());
    let pa = ui.painter().clone();
    pa.rect_filled(r, 0.0, INK);
    line(&pa, r.left_top(), r.right_top(), Color32::from_black_alpha(160), 1.0);
    let cy = r.center().y;
    let soft_t = rgb(0xbd, 0xb3, 0xa3);
    txt(&pa, pos2(r.left() + 16.0, cy), Align2::LEFT_CENTER, "OVERSAMPLING", pm(9.5), soft_t, 1.5);
    for (i, s) in OS_NAMES.iter().enumerate() {
        let cr = Rect::from_min_size(pos2(r.left() + 120.0 + i as f32 * 40.0, cy - 10.0), vec2(36.0, 20.0));
        if st.skin.chip(ui, cr, s, p.os.value() == i as i32, ("os", i)).on_hover_text("Oversampling for GLUE").clicked() {
            set_int(setter, &p.os, i as i32);
        }
    }
    let gr = -sh.meters.db(4);
    let safe = p.safe.value();
    let sr = Rect::from_min_size(pos2(r.left() + 300.0, cy - 10.0), vec2(108.0, 20.0));
    let lbl = if safe { if gr > 0.1 { format!("SAFE  -{:.1}", gr) } else { "SAFE 0 dB".to_string() } } else { "SAFE OFF".to_string() };
    if st.skin.chip(ui, sr, &lbl, safe, "safe").clicked() {
        set_bool(setter, &p.safe, !safe);
    }
    // OUTPUT trim
    txt(&pa, pos2(r.left() + 430.0, cy), Align2::LEFT_CENTER, "OUT", pm(9.5), soft_t, 1.5);
    let orr = Rect::from_min_size(pos2(r.left() + 462.0, cy - 3.0), vec2(90.0, 6.0));
    let th = DARK;
    hbar(ui, setter, &pa, &th, orr, &p.out, soft_t, "out");
    txt(&pa, pos2(r.left() + 560.0, cy), Align2::LEFT_CENTER, format!("{:+.1} dB", p.out.value()), pm(9.5), soft_t, 0.5);
    let light = p.paper.load(Ordering::Relaxed);
    for (i, s) in ["DARK", "LIGHT"].iter().enumerate() {
        let cr = Rect::from_min_size(pos2(r.left() + 660.0 + i as f32 * 58.0, cy - 10.0), vec2(54.0, 20.0));
        if st.skin.chip(ui, cr, s, light == (i == 1), ("theme", i)).clicked() {
            p.paper.store(i == 1, Ordering::Relaxed);
        }
    }
    txt(&pa, pos2(r.right() - 16.0, cy), Align2::RIGHT_CENTER, format!("AWK STUDIOS · THROW FX v{}", env!("CARGO_PKG_VERSION")), pm(9.5), rgb(0x8c, 0x84, 0x78), 1.0);
}

#[cfg(test)]
mod tests {
    use super::*;
    use nice_plug::context::gui::GuiContextInner;
    use nice_plug::plugin::PluginState;
    use egui::{epaint, Event, ImageData, Modifiers, PointerButton, RawInput, TextureId, TextureWrapMode, Vec2};
    use std::collections::HashMap;

    struct Mock;
    impl GuiContextInner for Mock {
        fn plugin_api(&self) -> PluginApi {
            PluginApi::Vst3
        }
        fn request_restart(&self) {}
        unsafe fn raw_begin_set_parameter(&self, _p: ParamPtr) {}
        unsafe fn raw_set_parameter_normalized(&self, _p: ParamPtr, _n: f32) {}
        unsafe fn raw_end_set_parameter(&self, _p: ParamPtr) {}
        fn get_state(&self) -> PluginState {
            PluginState { version: String::new(), params: Default::default(), fields: Default::default() }
        }
        fn set_state(&self, _s: PluginState) {}
    }

    struct Tex {
        w: usize,
        h: usize,
        px: Vec<[f32; 4]>,
        repeat: bool,
    }
    fn apply_delta(texs: &mut HashMap<TextureId, Tex>, out: &egui::FullOutput) {
        for (id, d) in out.textures_delta.set.iter().flat_map(|(id, ds)| ds.iter().map(move |d| (id, d))) {
            let (w, h, px): (usize, usize, Vec<[f32; 4]>) = match &d.image {
                ImageData::Color(c) => (c.size[0], c.size[1], c.pixels.iter().map(|p| [p.r() as f32 / 255.0, p.g() as f32 / 255.0, p.b() as f32 / 255.0, p.a() as f32 / 255.0]).collect()),
            };
            let repeat = d.options.wrap_mode == TextureWrapMode::Repeat;
            if let Some(pos) = d.pos {
                let t = texs.get_mut(id).unwrap();
                for y in 0..h {
                    for x in 0..w {
                        t.px[(pos[1] + y) * t.w + pos[0] + x] = px[y * w + x];
                    }
                }
            } else {
                texs.insert(*id, Tex { w, h, px, repeat });
            }
        }
    }
    fn render(ctx: &egui::Context, out: egui::FullOutput, texs: &mut HashMap<TextureId, Tex>, path: &str) {
        apply_delta(texs, &out);
        let (w, h) = (WIDTH as usize, HEIGHT as usize);
        let mut img = vec![[0.0f32; 3]; w * h];
        let prims = ctx.tessellate(out.shapes, 1.0);
        for cp in prims {
            let epaint::Primitive::Mesh(mesh) = cp.primitive else { continue };
            let clip = cp.clip_rect;
            let tex = texs.get(&mesh.texture_id);
            for tri in mesh.indices.chunks(3) {
                let v = [mesh.vertices[tri[0] as usize], mesh.vertices[tri[1] as usize], mesh.vertices[tri[2] as usize]];
                let (x0, x1) = (v.iter().map(|q| q.pos.x).fold(f32::MAX, f32::min).max(clip.left()).max(0.0), v.iter().map(|q| q.pos.x).fold(f32::MIN, f32::max).min(clip.right()).min(w as f32));
                let (y0, y1) = (v.iter().map(|q| q.pos.y).fold(f32::MAX, f32::min).max(clip.top()).max(0.0), v.iter().map(|q| q.pos.y).fold(f32::MIN, f32::max).min(clip.bottom()).min(h as f32));
                let area = (v[1].pos.x - v[0].pos.x) * (v[2].pos.y - v[0].pos.y) - (v[2].pos.x - v[0].pos.x) * (v[1].pos.y - v[0].pos.y);
                if area.abs() < 1e-6 {
                    continue;
                }
                for py in (y0.floor() as usize)..(y1.ceil() as usize).min(h) {
                    for px in (x0.floor() as usize)..(x1.ceil() as usize).min(w) {
                        let (fx, fy) = (px as f32 + 0.5, py as f32 + 0.5);
                        let e = |a: &epaint::Vertex, b: &epaint::Vertex| (b.pos.x - a.pos.x) * (fy - a.pos.y) - (fx - a.pos.x) * (b.pos.y - a.pos.y);
                        let (w0, w1, w2) = (e(&v[1], &v[2]) / area, e(&v[2], &v[0]) / area, e(&v[0], &v[1]) / area);
                        if w0 < -1e-4 || w1 < -1e-4 || w2 < -1e-4 {
                            continue;
                        }
                        let mut c = [0.0f32; 4];
                        for i in 0..4 {
                            c[i] = (w0 * v[0].color.to_array()[i] as f32 + w1 * v[1].color.to_array()[i] as f32 + w2 * v[2].color.to_array()[i] as f32) / 255.0;
                        }
                        if let Some(t) = tex {
                            let mut u = w0 * v[0].uv.x + w1 * v[1].uv.x + w2 * v[2].uv.x;
                            let mut vv = w0 * v[0].uv.y + w1 * v[1].uv.y + w2 * v[2].uv.y;
                            if t.repeat {
                                u = u.rem_euclid(1.0);
                                vv = vv.rem_euclid(1.0);
                            }
                            let tx = ((u * t.w as f32) as usize).min(t.w - 1);
                            let ty = ((vv * t.h as f32) as usize).min(t.h - 1);
                            let s = t.px[ty * t.w + tx];
                            for i in 0..4 {
                                c[i] *= s[i];
                            }
                        }
                        let d = &mut img[py * w + px];
                        for i in 0..3 {
                            d[i] = c[i] + d[i] * (1.0 - c[3]);
                        }
                    }
                }
            }
        }
        let bytes: Vec<u8> = img.iter().flat_map(|p| p.iter().map(|v| (v.clamp(0.0, 1.0) * 255.0) as u8).collect::<Vec<_>>()).collect();
        std::fs::write(path, bytes).unwrap();
    }

    fn raw(i: usize, ev: Vec<Event>) -> RawInput {
        RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(WIDTH as f32, HEIGHT as f32))), time: Some(i as f64 * 0.04), events: ev, ..Default::default() }
    }

    #[test]
    fn draws_and_clicks() {
        let ctx = egui::Context::default();
        fonts(&ctx);
        let p = FxParams::default();
        let sh = Shared::default();
        let mock = Mock;
        let setter = ParamSetter::new(&mock);
        let mut st = new_state("ThrowFxTest");
        let mut i = 0;
        for light in [false, true] {
            p.paper.store(light, Ordering::Relaxed);
            for y in (50..900).step_by(23) {
                for x in (10..1110).step_by(41) {
                    let q = Pos2::new(x as f32, y as f32);
                    let _ = ctx.run_ui(raw(i, vec![Event::PointerMoved(q), Event::PointerButton { pos: q, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE }]), |c| frame(c, &setter, &mut st, &p, &sh));
                    let _ = ctx.run_ui(raw(i + 1, vec![Event::PointerButton { pos: q, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE }]), |c| frame(c, &setter, &mut st, &p, &sh));
                    i += 2;
                }
            }
        }
    }

    /// Raw RGB renders when SHOT_DIR is set: 0 dark default, 1 light, 2 a busy throw.
    #[test]
    fn screenshots() {
        let Ok(dir) = std::env::var("SHOT_DIR") else { return };
        let ctx = egui::Context::default();
        fonts(&ctx);
        let p = FxParams::default();
        let f = |n: &str, v: f32| FloatParam::new(n, v, FloatRange::Linear { min: 0.0, max: 1.0 });
        let mut q = FxParams::default();
        q.throw = f("t", 0.85);
        q.space = f("s", 0.7);
        q.time = f("t", 0.5);
        q.color = f("c", 0.3);
        q.chaos = f("c", 0.55);
        q.duck = f("d", 0.6);
        q.wash = f("w", 0.15);
        q.scatter = f("s", 0.5);
        q.glue = f("g", 0.35);
        q.lk2 = BoolParam::new("l", true);
        q.shim = IntParam::new("sh", 1, IntRange::Linear { min: 0, max: 3 });
        q.vtype = IntParam::new("v", 0, IntRange::Linear { min: 0, max: 7 });
        q.route = IntParam::new("r", 1, IntRange::Linear { min: 0, max: 3 });
        q.t_c16 = f("c16", 0.7);
        q.t_d316 = f("d316", 0.45);
        q.t_rev = f("rev", 0.3);
        let sh = Shared::default();
        let mock = Mock;
        let setter = ParamSetter::new(&mock);
        let mut st = new_state("ThrowFxShot");
        let mut texs = HashMap::new();
        for (n, (light, busy)) in [(false, false), (true, false), (false, true)].iter().enumerate() {
            let pp = if *busy { &q } else { &p };
            pp.paper.store(*light, Ordering::Relaxed);
            if *busy {
                // fake some motion in the scope
                let mut s = 0x1234u32;
                let mut v = [0.0f32; N_GEN];
                let mut hold = [0.0f32; N_GEN];
                for k in 0..HIST {
                    for g in 0..N_GEN {
                        if k % [17, 23, 13, 41][g] == 0 {
                            hold[g] = next_u(&mut s) * 2.0 - 1.0;
                        }
                        v[g] += 0.2 * (hold[g] - v[g]);
                        st.hist[k][g] = v[g] * 0.55;
                    }
                    st.hist[k][N_GEN] = (0.3 + 0.25 * ((k as f32) * 0.09).sin()).max(0.0) * if (k / 30) % 2 == 0 { 1.0 } else { 0.4 };
                }
                for g in 0..N_GEN {
                    sh.gen[g].store((v[g] * 0.55).to_bits(), Ordering::Relaxed);
                }
                sh.path.store(0, Ordering::Relaxed);
                sh.duck_gr.store(6.4f32.to_bits(), Ordering::Relaxed);
                sh.glue_gr.store(2.1f32.to_bits(), Ordering::Relaxed);
                sh.send.store(0.85f32.to_bits(), Ordering::Relaxed);
                for (k, v) in [(0usize, 0.3f32), (1, 0.7), (6, 0.45)] {
                    sh.thr[k].store(v.to_bits(), Ordering::Relaxed);
                }
            }
            let mut last = None;
            for fr in 0..3 {
                last = Some(ctx.run_ui(raw(n * 10 + fr, vec![]), |c| frame(c, &setter, &mut st, pp, &sh)));
                if fr < 2 {
                    apply_delta(&mut texs, last.as_ref().unwrap());
                }
            }
            render(&ctx, last.unwrap(), &mut texs, &format!("{}/shot{}.rgb", dir, n));
        }
    }
}
