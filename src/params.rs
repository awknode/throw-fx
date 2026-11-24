//! Throw FX parameters. Ids are short and fixed: presets and sessions depend on them.
//!
//! Seven macros on the faceplate (THROW, SPACE, TIME, COLOR, CHAOS, DUCK, WASH), each
//! with a LOCK that keeps it out of ROLL. Under them: the tone shaper, delay, space,
//! chaos (random engine) and glue settings.

use crate::awk_ui;
use nice_plug::prelude::*;
use nice_plug_egui::EguiEditorState;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

// ---- shared with verb.rs (copied from Patina's SPACE)
pub const MAX_K: usize = 7;
pub const V_PLATE: usize = 0;
pub const V_GOLD: usize = 1;
pub const V_ROOM: usize = 2;
pub const V_CHAMBER: usize = 3;
pub const V_HALL: usize = 4;
pub const V_CATHEDRAL: usize = 5;
pub const V_SPRING: usize = 6;
pub const V_AMBIENCE: usize = 7;
pub const V_VAULT: usize = 8;
pub const V_LOFI: usize = 9;
pub fn rt60(var: usize, v: f32) -> f32 {
    match var {
        V_PLATE => 0.3 * 30f32.powf(v),
        V_GOLD => 0.4 * 30f32.powf(v),
        V_ROOM => 0.15 * 20f32.powf(v),
        V_CHAMBER => 0.25 * 20f32.powf(v),
        V_HALL => 0.8 * 25f32.powf(v),
        V_CATHEDRAL => 1.2 * 25f32.powf(v),
        V_AMBIENCE => 0.1 * 12f32.powf(v),
        V_VAULT => 2.0 * 15f32.powf(v),
        V_LOFI => 0.4 * 20f32.powf(v),
        _ => 0.5 * 12f32.powf(v),
    }
}
pub fn pre_ms(v: f32) -> f32 {
    250.0 * v * v
}

pub const MACROS: [&str; 7] = ["THROW", "SPACE", "TIME", "COLOR", "CHAOS", "DUCK", "WASH"];
/// TIME snaps to these (name, quarter notes)
pub const DIVS: [(&str, f32); 7] = [("1/16", 0.25), ("1/8T", 1.0 / 3.0), ("1/8", 0.5), ("1/8D", 0.75), ("1/4", 1.0), ("1/4D", 1.5), ("1/2", 2.0)];
pub const ROUTES: [&str; 4] = ["PARALLEL", "SERIES", "DELAY", "SPACE"];
/// SEND: dry untouched, effects added on top. INSERT: the effects go on the sound itself.
pub const MODES: [&str; 2] = ["SEND", "INSERT"];
/// (name, Patina SPACE flavor)
pub const VERBS: [(&str, usize); 8] = [("PLATE", V_PLATE), ("ROOM", V_ROOM), ("HALL", V_HALL), ("CATHEDRAL", V_CATHEDRAL), ("AMBIENCE", V_AMBIENCE), ("VAULT", V_VAULT), ("LO-FI", V_LOFI), ("SPRING", V_SPRING)];
pub const SHIMS: [(&str, f32); 4] = [("OFF", 0.0), ("+12", 12.0), ("-12", -12.0), ("+7", 7.0)];
/// paths the random router can send a phrase down
pub const PATHS: [&str; 5] = ["DELAY", "SPACE", "PITCH", "BOTH", "REST"];
/// safe ROLL ranges per macro (lo, hi)
pub const ROLL: [(f32, f32); 7] = [(0.0, 1.0), (0.2, 0.85), (0.0, 1.0), (0.2, 0.9), (0.0, 0.6), (0.2, 0.8), (0.0, 0.3)];

pub fn div_of(v: f32) -> usize {
    ((v.clamp(0.0, 1.0) * (DIVS.len() - 1) as f32).round() as usize).min(DIVS.len() - 1)
}
/// SPACE -> delay feedback (before WASH)
pub fn feedback_of(space: f32) -> f32 {
    0.12 + 0.76 * space
}
pub fn hz_rate(v: f32) -> f32 {
    0.1 * 80f32.powf(v)
}

fn pct(name: &str, def: f32) -> FloatParam {
    FloatParam::new(name, def, FloatRange::Linear { min: 0.0, max: 1.0 })
        .with_unit("%")
        .with_value_to_string(formatters::v2s_f32_percentage(0))
        .with_string_to_value(formatters::s2v_f32_percentage())
}
fn freq(name: &str, def: f32, lo: f32, hi: f32) -> FloatParam {
    FloatParam::new(name, def, FloatRange::Skewed { min: lo, max: hi, factor: FloatRange::skew_factor(-2.0) })
        .with_unit(" Hz")
        .with_value_to_string(formatters::v2s_f32_hz_then_khz(0))
        .with_string_to_value(formatters::s2v_f32_hz_then_khz())
}
fn names(list: &'static [&'static str]) -> Arc<dyn Fn(i32) -> String + Send + Sync> {
    Arc::new(move |v| list.get(v.max(0) as usize).map(|s| s.to_string()).unwrap_or_default())
}

#[derive(Params)]
pub struct FxParams {
    /// window size (hosts keep track of it; not persisted)
    pub editor_state: Arc<EguiEditorState>,
    #[persist = "paper"]
    pub paper: Arc<AtomicBool>,

    #[id = "gmix"]
    pub mix: FloatParam,
    #[id = "bypass"]
    pub bypass: BoolParam,
    /// Window size (1.0 = 100%), saved with the project. 0 = not set: open at the default.
    #[persist = "ui-scale"]
    pub ui_scale: Arc<std::sync::RwLock<f32>>,
    #[id = "safe"]
    pub safe: BoolParam,
    #[id = "os"]
    pub os: IntParam,
    #[id = "out"]
    pub out: FloatParam,

    // ---- macros
    /// THROW: how much new audio goes into the wet bus (automate it on the last word)
    #[id = "throw"]
    pub throw: FloatParam,
    /// SPACE: delay feedback + reverb decay + diffusion together
    #[id = "space"]
    pub space: FloatParam,
    /// TIME: delay time, snapped to note values
    #[id = "time"]
    pub time: FloatParam,
    /// COLOR: dark tape (left) .. bright air (right), inside the loop
    #[id = "color"]
    pub color: FloatParam,
    /// CHAOS: the random engine's depth
    #[id = "chaos"]
    pub chaos: FloatParam,
    /// DUCK: the wet gets out of the way while the dry plays
    #[id = "duck"]
    pub duck: FloatParam,
    /// WASH / FREEZE: feedback to 100 %, filters open
    #[id = "wash"]
    pub wash: FloatParam,
    #[id = "lk0"]
    pub lk0: BoolParam,
    #[id = "lk1"]
    pub lk1: BoolParam,
    #[id = "lk2"]
    pub lk2: BoolParam,
    #[id = "lk3"]
    pub lk3: BoolParam,
    #[id = "lk4"]
    pub lk4: BoolParam,
    #[id = "lk5"]
    pub lk5: BoolParam,
    #[id = "lk6"]
    pub lk6: BoolParam,

    // ---- tone shaper (before the engines)
    #[id = "hp"]
    pub hp: FloatParam,
    #[id = "lp"]
    pub lp: FloatParam,
    #[id = "drive"]
    pub drive: FloatParam,

    // ---- delay / space
    /// SEND / INSERT (see MODES)
    #[id = "mode"]
    pub mode: IntParam,
    #[id = "route"]
    pub route: IntParam,
    /// delay <-> space level
    #[id = "bal"]
    pub bal: FloatParam,
    #[id = "ping"]
    pub ping: BoolParam,
    /// TIME changes slide (pitch bend) instead of crossfading taps
    #[id = "slew"]
    pub slew: BoolParam,
    #[id = "drift"]
    pub drift: FloatParam,
    #[id = "vtype"]
    pub vtype: IntParam,
    #[id = "shim"]
    pub shim: IntParam,
    #[id = "shamt"]
    pub shim_amt: FloatParam,

    // ---- chaos
    #[id = "crate"]
    pub c_rate: FloatParam,
    #[id = "csmooth"]
    pub c_smooth: FloatParam,
    /// SCATTER: chance each new phrase gets a random path
    #[id = "scatter"]
    pub scatter: FloatParam,
    #[id = "w0"]
    pub w0: FloatParam,
    #[id = "w1"]
    pub w1: FloatParam,
    #[id = "w2"]
    pub w2: FloatParam,
    #[id = "w3"]
    pub w3: FloatParam,
    #[id = "w4"]
    pub w4: FloatParam,

    // ---- THROWS: one knob per throw (REV, 3 chops, 4 delays)
    #[id = "t_rev"]
    pub t_rev: FloatParam,
    #[id = "t_c16"]
    pub t_c16: FloatParam,
    #[id = "t_c8"]
    pub t_c8: FloatParam,
    #[id = "t_c8t"]
    pub t_c8t: FloatParam,
    #[id = "t_d16"]
    pub t_d16: FloatParam,
    #[id = "t_d8"]
    pub t_d8: FloatParam,
    #[id = "t_d316"]
    pub t_d316: FloatParam,
    #[id = "t_d4"]
    pub t_d4: FloatParam,

    // ---- duck / glue
    #[id = "drel"]
    pub d_rel: FloatParam,
    #[id = "glue"]
    pub glue: FloatParam,
    #[id = "gmodel"]
    pub g_model: IntParam,
}

impl Default for FxParams {
    fn default() -> Self {
        let os = IntParam::new("Oversampling", 1, IntRange::Linear { min: 0, max: 3 }).with_value_to_string(Arc::new(|v| awk_ui::OS_NAMES[v.clamp(0, 3) as usize].to_string()));
        let mut mix = awk_ui::mix_param();
        mix = mix.with_value_to_string(formatters::v2s_f32_percentage(0));
        Self {
            editor_state: EguiEditorState::from_size(nice_plug::editor::dpi::LogicalSize::new((crate::editor::WIDTH) as f64, (crate::editor::HEIGHT) as f64), 1.0),
            paper: Arc::new(AtomicBool::new(false)),
            mix,
            bypass: awk_ui::bypass_param(),
            ui_scale: Arc::new(std::sync::RwLock::new(0.0)),
            safe: awk_ui::safe_param(),
            os,
            out: FloatParam::new("Output", 0.0, FloatRange::Linear { min: -12.0, max: 12.0 }).with_unit(" dB").with_value_to_string(formatters::v2s_f32_rounded(1)),
            throw: pct("Throw", 0.5).with_smoother(SmoothingStyle::Linear(10.0)),
            space: pct("Space", 0.5),
            time: FloatParam::new("Time", 0.667, FloatRange::Linear { min: 0.0, max: 1.0 }).with_value_to_string(Arc::new(|v| DIVS[div_of(v)].0.to_string())),
            color: pct("Color", 0.5),
            chaos: pct("Chaos", 0.0),
            duck: pct("Duck", 0.0),
            wash: pct("Wash", 0.0),
            lk0: BoolParam::new("Lock Throw", true).non_automatable(),
            lk1: BoolParam::new("Lock Space", false).non_automatable(),
            lk2: BoolParam::new("Lock Time", false).non_automatable(),
            lk3: BoolParam::new("Lock Color", false).non_automatable(),
            lk4: BoolParam::new("Lock Chaos", false).non_automatable(),
            lk5: BoolParam::new("Lock Duck", false).non_automatable(),
            lk6: BoolParam::new("Lock Wash", true).non_automatable(),
            hp: freq("Low Cut / Crossover", 60.0, 20.0, 1000.0),
            lp: freq("High Cut", 20000.0, 1500.0, 20000.0),
            drive: pct("Drive", 0.2),
            mode: IntParam::new("Mode", 1, IntRange::Linear { min: 0, max: 1 }).with_value_to_string(names(&MODES)),
            route: IntParam::new("Route", 0, IntRange::Linear { min: 0, max: 3 }).with_value_to_string(names(&ROUTES)),
            bal: pct("Delay / Space", 0.5),
            ping: BoolParam::new("Ping-Pong", true),
            slew: BoolParam::new("Time Slew", false),
            drift: pct("Drift", 0.2),
            vtype: IntParam::new("Space Type", 2, IntRange::Linear { min: 0, max: 7 }).with_value_to_string(Arc::new(|v| VERBS[v.clamp(0, 7) as usize].0.to_string())),
            shim: IntParam::new("Shimmer", 0, IntRange::Linear { min: 0, max: 3 }).with_value_to_string(Arc::new(|v| SHIMS[v.clamp(0, 3) as usize].0.to_string())),
            shim_amt: pct("Shimmer Amount", 0.4),
            c_rate: pct("Chaos Rate", 0.35),
            c_smooth: pct("Chaos Smooth", 0.5),
            scatter: pct("Scatter", 0.0),
            w0: pct("Path Delay", 0.6),
            w1: pct("Path Space", 0.6),
            w2: pct("Path Pitch", 0.3),
            w3: pct("Path Both", 0.4),
            w4: pct("Path Rest", 0.2),
            t_rev: pct("Rev Throw", 0.0).with_smoother(SmoothingStyle::Linear(10.0)),
            t_c16: pct("16th Chop", 0.0).with_smoother(SmoothingStyle::Linear(10.0)),
            t_c8: pct("8th Chop", 0.0).with_smoother(SmoothingStyle::Linear(10.0)),
            t_c8t: pct("8T Chop", 0.0).with_smoother(SmoothingStyle::Linear(10.0)),
            t_d16: pct("Delay 1/16", 0.0).with_smoother(SmoothingStyle::Linear(10.0)),
            t_d8: pct("Delay 1/8", 0.0).with_smoother(SmoothingStyle::Linear(10.0)),
            t_d316: pct("Delay 3/16", 0.0).with_smoother(SmoothingStyle::Linear(10.0)),
            t_d4: pct("Delay 1/4", 0.0).with_smoother(SmoothingStyle::Linear(10.0)),
            d_rel: pct("Duck Release", 0.4),
            glue: pct("Glue", 0.0),
            g_model: IntParam::new("Glue Model", 3, IntRange::Linear { min: 0, max: 5 }).with_value_to_string(Arc::new(|v| crate::comp::MODELS[v.clamp(0, 5) as usize].to_string())),
        }
    }
}

impl FxParams {
    pub fn macros(&self) -> [&FloatParam; 7] {
        [&self.throw, &self.space, &self.time, &self.color, &self.chaos, &self.duck, &self.wash]
    }
    pub fn locks(&self) -> [&BoolParam; 7] {
        [&self.lk0, &self.lk1, &self.lk2, &self.lk3, &self.lk4, &self.lk5, &self.lk6]
    }
    pub fn throws(&self) -> [&FloatParam; 8] {
        [&self.t_rev, &self.t_c16, &self.t_c8, &self.t_c8t, &self.t_d16, &self.t_d8, &self.t_d316, &self.t_d4]
    }
    pub fn weights(&self) -> [&FloatParam; 5] {
        [&self.w0, &self.w1, &self.w2, &self.w3, &self.w4]
    }
}
