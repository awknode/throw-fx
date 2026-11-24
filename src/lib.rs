//! Throw FX — awk studios. A throw bus in one plugin.
//!
//! dry ───────────────────────────────────────────────────────────► + ─► OUT ─► SAFE
//!  └► THROW (smoothed send) ─► tone shaper (low cut, high cut, drive)          ▲
//!        ─► router (route, or SCATTER: a random path per phrase) ─► DELAY / SPACE
//!        ─► DUCK (keyed from the dry) ─► GLUE (compressor) ─► wet × MIX ───────┘
//!
//! The dry is untouched and has no latency. THROW at 0 lets nothing new in while
//! the tails keep going. The random engine (CHAOS) is a pool of separate sample &
//! hold + slew generators with jittered clocks, each mapped into a safe musical
//! range (delay wobble, pan, loop filter, shimmer interval); SCATTER rolls a
//! weighted path every time a new phrase starts.

use nice_plug::prelude::*;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;

mod analyzer;
mod awk_ui;
pub mod comp;
pub mod dsp;

mod editor;
mod nice_app;
mod oversample;
pub mod params;
mod presets;
#[cfg(test)]
mod effect_audit;
pub mod throws;
pub mod verb;

use dsp::*;
pub use params::*;

pub const N_GEN: usize = 4;

/// What the editor reads.
pub struct Shared {
    pub meters: awk_ui::Meters,
    pub spec_in: awk_ui::SpecRing,
    pub spec_out: awk_ui::SpecRing,
    pub bpm: AtomicU32,
    /// random generators now (-1..1): delay wobble, pan, loop filter, shimmer
    pub gen: [AtomicU32; N_GEN],
    /// current path (PATHS index), and a counter that ticks on every new phrase
    pub path: AtomicU32,
    pub rolls: AtomicU32,
    /// duck gain reduction (dB), glue gain reduction (dB), wet level (peak)
    pub duck_gr: AtomicU32,
    pub glue_gr: AtomicU32,
    pub wet: AtomicU32,
    pub send: AtomicU32,
    /// the eight THROWS knobs as the engine sees them (for the lamps)
    pub thr: [AtomicU32; throws::N_THR],
}
impl Default for Shared {
    fn default() -> Self {
        Self {
            meters: awk_ui::Meters::default(),
            spec_in: awk_ui::SpecRing::new(analyzer::FFT),
            spec_out: awk_ui::SpecRing::new(analyzer::FFT),
            bpm: AtomicU32::new(120f32.to_bits()),
            gen: std::array::from_fn(|_| AtomicU32::new(0)),
            path: AtomicU32::new(3),
            rolls: AtomicU32::new(0),
            duck_gr: AtomicU32::new(0),
            glue_gr: AtomicU32::new(0),
            wet: AtomicU32::new(0),
            send: AtomicU32::new(0),
            thr: std::array::from_fn(|_| AtomicU32::new(0)),
        }
    }
}
pub fn get(a: &AtomicU32) -> f32 {
    f32::from_bits(a.load(Ordering::Relaxed))
}
fn put(a: &AtomicU32, v: f32) {
    a.store(v.to_bits(), Ordering::Relaxed);
}

/// One block's settings.
#[derive(Clone, Copy, Debug)]
pub struct State {
    /// THROW, SPACE, TIME, COLOR, CHAOS, DUCK, WASH
    pub mac: [f32; 7],
    pub hp: f32,
    pub lp: f32,
    pub drive: f32,
    pub mode: usize,
    pub route: usize,
    pub bal: f32,
    pub ping: bool,
    pub slew: bool,
    pub drift: f32,
    pub vtype: usize,
    pub shim: usize,
    pub shim_amt: f32,
    pub c_rate: f32,
    pub c_smooth: f32,
    pub scatter: f32,
    pub w: [f32; 5],
    pub d_rel: f32,
    pub glue: f32,
    pub g_model: usize,
    pub thr: [f32; throws::N_THR],
    pub mix: f32,
    pub out_db: f32,
    pub safe: bool,
    pub bypass: bool,
    pub os: i32,
}
impl Default for State {
    fn default() -> Self {
        Self { mac: [0.5, 0.5, 0.667, 0.5, 0.0, 0.0, 0.0], hp: 60.0, lp: 20000.0, drive: 0.2, mode: 1, route: 0, bal: 0.5, ping: true, slew: false, drift: 0.2, vtype: 2, shim: 0, shim_amt: 0.4, c_rate: 0.35, c_smooth: 0.5, scatter: 0.0, w: [0.6, 0.6, 0.3, 0.4, 0.2], d_rel: 0.4, glue: 0.0, g_model: 3, thr: [0.0; throws::N_THR], mix: 1.0, out_db: 0.0, safe: true, bypass: false, os: 1 }
    }
}
impl State {
    pub fn from_params(p: &FxParams) -> Self {
        let m = p.macros();
        let w = p.weights();
        Self {
            mac: std::array::from_fn(|i| if i == 0 { m[0].smoothed.next() } else { m[i].value() }),
            hp: p.hp.value(),
            lp: p.lp.value(),
            drive: p.drive.value(),
            mode: p.mode.value().clamp(0, 1) as usize,
            route: p.route.value().clamp(0, 3) as usize,
            bal: p.bal.value(),
            ping: p.ping.value(),
            slew: p.slew.value(),
            drift: p.drift.value(),
            vtype: p.vtype.value().clamp(0, 7) as usize,
            shim: p.shim.value().clamp(0, 3) as usize,
            shim_amt: p.shim_amt.value(),
            c_rate: p.c_rate.value(),
            c_smooth: p.c_smooth.value(),
            scatter: p.scatter.value(),
            w: std::array::from_fn(|i| w[i].value()),
            d_rel: p.d_rel.value(),
            glue: p.glue.value(),
            g_model: p.g_model.value().clamp(0, 5) as usize,
            thr: { let t = p.throws(); std::array::from_fn(|i| t[i].smoothed.next()) },
            mix: p.mix.value(),
            out_db: p.out.value(),
            safe: p.safe.value(),
            bypass: p.bypass.value(),
            os: p.os.value(),
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Transport {
    pub bpm: Option<f64>,
    /// host position in quarter notes, while playing
    pub beat: Option<f64>,
}

// ------------------------------------------------------------------ random engine

/// One sample & hold + slew generator. Its clock is jittered so the steps never
/// line up into a pattern, and it never shares its clock with another generator.
#[derive(Clone)]
pub struct Gen {
    rng: Rng,
    held: f32,
    pub v: f32,
    left: f32,
    speed: f32,
}
impl Gen {
    pub fn new(seed: u32, speed: f32) -> Self {
        Self { rng: Rng(seed), held: 0.0, v: 0.0, left: 0.0, speed }
    }
    /// `rate` Hz, `smooth` 0 (steps) .. 1 (glides over the whole step), `dt` samples elapsed
    #[inline]
    pub fn tick(&mut self, rate: f32, smooth: f32, sr: f32, dt: f32) -> f32 {
        self.left -= dt;
        let period = sr / (rate * self.speed).max(0.01);
        if self.left <= 0.0 {
            self.held = self.rng.b();
            self.left += period * (1.0 + 0.2 * self.rng.b());
            if self.left <= 0.0 {
                self.left = period;
            }
        }
        let a = if smooth < 0.01 { 1.0 } else { (dt / (period * smooth * 0.5)).min(1.0) };
        self.v += a * (self.held - self.v);
        self.v
    }
}

// ------------------------------------------------------------------ delay

/// Two crossfading taps: a cheap pitch shifter.
#[derive(Clone)]
struct PShift {
    line: Line,
    ph: f32,
}
impl PShift {
    fn new() -> Self {
        Self { line: Line::new(8192), ph: 0.0 }
    }
    #[inline]
    fn tick(&mut self, x: f32, ratio: f32, win: f32) -> f32 {
        self.line.push(x);
        if (ratio - 1.0).abs() < 1e-4 {
            return self.line.at(0);
        }
        self.ph = (self.ph + (1.0 - ratio) / win).rem_euclid(1.0);
        let p2 = (self.ph + 0.5).fract();
        let w1 = 0.5 - 0.5 * (std::f32::consts::TAU * self.ph).cos();
        let w2 = 0.5 - 0.5 * (std::f32::consts::TAU * p2).cos();
        self.line.cubic(self.ph * win + 2.0) * w1 + self.line.cubic(p2 * win + 2.0) * w2
    }
    fn clear(&mut self) {
        self.line.clear();
        self.ph = 0.0;
    }
}

struct Delay {
    sr: f32,
    line: [Line; 2],
    d: f32,
    d_t: f32,
    d_old: f32,
    xf: f32,
    lp: [[Lp1; 2]; 2],
    hp: [[Lp1; 2]; 2],
    ps: [PShift; 2],
    ph: f32,
}
impl Delay {
    fn new(sr: f32) -> Self {
        Self { sr, line: [Line::new((4.5 * sr) as usize), Line::new((4.5 * sr) as usize)], d: -1.0, d_t: 1.0, d_old: 1.0, xf: 1.0, lp: [[Lp1::default(); 2]; 2], hp: [[Lp1::default(); 2]; 2], ps: [PShift::new(), PShift::new()], ph: 0.0 }
    }
    fn clear(&mut self) {
        self.line.iter_mut().for_each(|l| l.clear());
        self.lp = [[Lp1::default(); 2]; 2];
        self.hp = [[Lp1::default(); 2]; 2];
        self.ps.iter_mut().for_each(|p| p.clear());
        self.d = -1.0;
        self.xf = 1.0;
    }
    fn set_time(&mut self, t: f32, slew: bool) {
        let t = t.clamp(16.0, self.line[0].cap() as f32 * 0.95);
        if self.d < 0.0 {
            self.d = t;
            self.d_old = t;
        } else if !slew && (t - self.d_t).abs() > 1.0 && self.xf >= 1.0 {
            // crossfaded tap switch: no pitch, no click
            self.d_old = self.d;
            self.d = t;
            self.xf = 0.0;
        }
        self.d_t = t;
    }
    /// `x`: what goes in. `fb`: feedback. `lp_a` / `hp_a`: filters inside the loop.
    /// `wob`: delay-time modulation (samples). `ratio`: pitch per trip (shimmer).
    #[allow(clippy::too_many_arguments)]
    #[inline]
    fn tick(&mut self, x: [f32; 2], fb: f32, lp_a: f32, hp_a: f32, wob: f32, ratio: f32, shim: f32, ping: bool, slew: bool) -> [f32; 2] {
        if slew {
            self.d += 0.0003 * (self.d_t - self.d);
        }
        if self.xf < 1.0 {
            self.xf = (self.xf + 1.0 / (0.03 * self.sr)).min(1.0);
        }
        let mut y = [0.0f32; 2];
        for ch in 0..2 {
            let spread = if ping { 0.0 } else { ch as f32 * 0.011 * self.d };
            let mut v = self.line[ch].frac(self.d + spread + wob);
            if self.xf < 1.0 {
                let o = self.line[ch].frac(self.d_old + spread + wob);
                let a = (self.xf * std::f32::consts::FRAC_PI_2).sin();
                v = v * a + o * (1.0 - a * a).sqrt();
            }
            // two poles each way inside the loop: every repeat darker / thinner
            v = self.lp[ch][0].tick(v, lp_a);
            v = self.lp[ch][1].tick(v, lp_a);
            let h = v - self.hp[ch][0].tick(v, hp_a);
            v = h - self.hp[ch][1].tick(h, hp_a);
            y[ch] = v;
        }
        // what goes round again, optionally pitched each trip
        let win = 0.05 * self.sr;
        let f = if shim > 0.001 {
            [y[0] + (self.ps[0].tick(y[0], ratio, win) - y[0]) * shim, y[1] + (self.ps[1].tick(y[1], ratio, win) - y[1]) * shim]
        } else {
            y
        };
        if ping {
            // equal power: the bounce carries the whole send (0.5 lost 3 dB against stereo)
            self.line[0].push(soft(0.7071 * (x[0] + x[1]) + fb * f[1], 1.25));
            self.line[1].push(soft(fb * f[0], 1.25));
        } else {
            self.line[0].push(soft(x[0] + fb * f[0], 1.25));
            self.line[1].push(soft(x[1] + fb * f[1], 1.25));
        }
        y
    }
}

// ------------------------------------------------------------------ engine

pub struct Engine {
    pub sr: f32,
    n: u64,
    delay: Delay,
    verb: verb::Reverb,
    v_ps: [PShift; 2],
    v_last: [f32; 2],
    glue: comp::Comp,
    thr: throws::Throws,
    thr_g: [f32; throws::N_THR],
    beat: f64,
    pub gens: [Gen; N_GEN],
    send_g: f32,
    tone_hp: [Biq; 2],
    tone_lp: [Biq; 2],
    tone_key: (f32, f32),
    // INSERT: crossover (LR4 low part = dry - high part, sums back perfectly) + CHAOS stutter
    xo: [[Biq; 2]; 2],
    xo_f: f32,
    cg: f32,
    last_bar: f64,
    // phrase detector + router
    env_f: f32,
    env_s: f32,
    hold: f32,
    rng: Rng,
    path: usize,
    pg: [f32; 4],
    pitch_ps: [PShift; 2],
    pitch_ratio: f32,
    // duck
    denv: f32,
    // output
    out_sm: f32,
    glue_mix: f32,
    wet_pk: f32,
    byp: awk_ui::BypassRamp,
    ceil: awk_ui::Ceiling,
    meter: awk_ui::PeakFollower,
    pub shared: Arc<Shared>,
}

const DLY_MAKEUP: f32 = 1.16;
/// Path -> gains (delay, space, pitch-into-delay, send on)
const PATH_G: [[f32; 4]; 5] = [[1.0, 0.0, 0.0, 1.0], [0.0, 1.0, 0.0, 1.0], [0.0, 0.3, 1.0, 1.0], [1.0, 1.0, 0.0, 1.0], [0.0, 0.0, 0.0, 0.0]];

impl Engine {
    pub fn new(sr: f32, os: i32) -> Self {
        let f = oversample::factor_for(os);
        let mut e = Self {
            sr,
            n: 0,
            delay: Delay::new(sr),
            verb: verb::Reverb::new(sr),
            v_ps: [PShift::new(), PShift::new()],
            v_last: [0.0; 2],
            glue: comp::Comp::new(sr, f),
            thr: throws::Throws::new(sr),
            thr_g: [0.0; throws::N_THR],
            beat: 0.0,
            gens: [Gen::new(0x1234_5678, 1.0), Gen::new(0x9e37_79b9, 0.73), Gen::new(0x2545_f491, 1.31), Gen::new(0x5bd1_e995, 0.37)],
            send_g: 0.0,
            tone_hp: [Biq::default(); 2],
            tone_lp: [Biq::default(); 2],
            xo: [[Biq::default(); 2]; 2],
            xo_f: -1.0,
            cg: 1.0,
            last_bar: -1.0,
            tone_key: (-1.0, -1.0),
            env_f: 0.0,
            env_s: 0.0,
            hold: 0.0,
            rng: Rng(0x7f4a_7c15),
            path: 3,
            pg: PATH_G[3],
            pitch_ps: [PShift::new(), PShift::new()],
            pitch_ratio: 2.0,
            denv: 0.0,
            out_sm: 1.0,
            glue_mix: 0.0,
            wet_pk: 0.0,
            byp: awk_ui::BypassRamp::default(),
            ceil: awk_ui::Ceiling::default(),
            meter: awk_ui::PeakFollower::default(),
            shared: Arc::new(Shared::default()),
        };
        e.byp.set_sr(sr);
        e.ceil.set_sr(sr);
        e.meter.set_sr(sr);
        e.shared.spec_in.sr.store(sr.to_bits(), Ordering::Relaxed);
        e.shared.spec_out.sr.store(sr.to_bits(), Ordering::Relaxed);
        e
    }
    pub fn with_shared(mut self, s: Arc<Shared>) -> Self {
        s.spec_in.sr.store(self.sr.to_bits(), Ordering::Relaxed);
        s.spec_out.sr.store(self.sr.to_bits(), Ordering::Relaxed);
        self.shared = s;
        self
    }
    pub fn os_factor(&self) -> usize {
        self.glue.os_factor()
    }
    pub fn reset(&mut self) {
        self.delay.clear();
        self.verb.reset();
        self.v_ps.iter_mut().chain(self.pitch_ps.iter_mut()).for_each(|p| p.clear());
        self.v_last = [0.0; 2];
        self.glue.reset();
        self.thr.reset();
        self.thr_g = [0.0; throws::N_THR];
        self.tone_hp.iter_mut().chain(self.tone_lp.iter_mut()).for_each(|b| b.clear());
    }

    /// Picks a path for the phrase that just started (SCATTER).
    fn roll(&mut self, st: &State) {
        let tot: f32 = st.w.iter().sum();
        if tot <= 1e-4 {
            return;
        }
        let mut u = self.rng.u() * tot;
        let mut p = 4;
        for (i, w) in st.w.iter().enumerate() {
            if u < *w {
                p = i;
                break;
            }
            u -= w;
        }
        self.path = p;
        // PITCH path: an octave up or down, sometimes a fifth (snapped, never random cents)
        self.pitch_ratio = [2.0, 0.5, 1.4983][(self.rng.u() * 2.99) as usize];
        self.shared.rolls.fetch_add(1, Ordering::Relaxed);
    }

    pub fn process(&mut self, l: &mut [f32], r: &mut [f32], st: &State, tr: Transport) {
        let sr = self.sr;
        let bpm = tr.bpm.unwrap_or(120.0).clamp(20.0, 400.0) as f32;
        put(&self.shared.bpm, bpm);
        let spb = sr * 60.0 / bpm;
        if let Some(b) = tr.beat {
            self.beat = b;
        }
        let dbeat = 1.0 / spb as f64;
        let [_, space, time, color, chaos, duck, wash] = st.mac;
        let len = l.len();
        // ---- per block
        if self.tone_key != (st.hp, st.lp) {
            self.tone_key = (st.hp, st.lp);
            for ch in 0..2 {
                self.tone_hp[ch].highpass(st.hp, 0.707, sr);
                self.tone_lp[ch].lowpass(st.lp, 0.707, sr);
            }
        }
        let drive = 1.0 + st.drive * 5.0;
        // random engine (runs per block; the slews keep it smooth)
        let rate = hz_rate(st.c_rate);
        let mut g = [0.0f32; N_GEN];
        for (i, gen) in self.gens.iter_mut().enumerate() {
            g[i] = gen.tick(rate, st.c_smooth, sr, len as f32);
        }
        for i in 0..N_GEN {
            put(&self.shared.gen[i], g[i] * chaos);
        }
        // TIME, with CHAOS above 75 % snapping to a neighbouring note value now and then
        let mut div = div_of(time);
        if chaos > 0.3 && g[3].abs() > 1.0 - chaos * 0.6 {
            let step = if g[3] > 0.0 { 1 } else { -1 };
            div = (div as i32 + step).clamp(0, DIVS.len() as i32 - 1) as usize;
        }
        self.delay.set_time(DIVS[div].1 * spb, st.slew);
        // SPACE + WASH -> feedback; COLOR (+ CHAOS on the cutoff) -> loop filters
        let fb0 = feedback_of(space);
        let fb = if wash > 0.9 { 1.0 } else { fb0 + (0.985 - fb0) * (wash / 0.9) };
        // 0.3.0: COLOR 50 % = ~13 kHz in the loop, like Serum's delay (repeats stay bright, darken slowly);
        // COLOR 0 is still dark (3 kHz). Was 1.5 kHz * 12^COLOR (5 kHz at 50 %: dull after two repeats).
        let lp_f = (3000.0 * 6.333f32.powf(color.powf(0.35)) * 2f32.powf(chaos * 2.0 * g[2]) * (1.0 + wash * 3.0)).clamp(600.0, 19000.0);
        let hp_f = 60.0 + 340.0 * color * color * (1.0 - wash);
        let (lp_a, hp_a) = (op_a(lp_f, sr), op_a(hp_f, sr));
        let wob_amt = (st.drift * 0.0015 + chaos * 0.012) * sr;
        let pan = chaos * g[1];
        let insert = st.mode == 1;
        if insert && self.xo_f != st.hp {
            for ch in 0..2 {
                for k in 0..2 {
                    self.xo[ch][k].lowpass(st.hp, 0.707, sr);
                }
            }
            self.xo_f = st.hp;
        }
        // CHAOS stutter (INSERT): the main sound gated in time, how hard and how fast both random
        let stut = if insert { (chaos * (0.55 + 0.45 * g[3].abs())).clamp(0.0, 1.0) * (chaos / 0.2).min(1.0) } else { 0.0 };
        let stut_q: f64 = if g[0] > 0.35 { 0.125 } else if g[0] < -0.35 { 0.5 } else { 0.25 };
        let a_cg = (1.0 / (0.0015 * sr)).min(1.0);
        // shimmer, CHAOS snaps the interval now and then
        let mut shim_st = SHIMS[st.shim].1;
        if st.shim > 0 && chaos > 0.5 && g[3] < -0.5 {
            shim_st = [12.0, -12.0, 7.0][((g[0] * 0.5 + 0.5) * 2.99) as usize];
        }
        let ratio = 2f32.powf(shim_st / 12.0);
        let shim = if st.shim > 0 { st.shim_amt * (0.5 + 0.5 * space) } else { 0.0 };
        // reverb: SPACE = decay + size + diffusion; WASH = (nearly) endless
        let decay = (0.25 + 0.7 * space + wash * 0.3).min(1.0);
        // 0.3.0: damping (1-COLOR)^2 * 0.8: COLOR 50 % ~ Serum's bright tail (~10 kHz), COLOR 0 still dark
        // COLOR -> high-frequency decay ratio ~0.03 (dark) .. ~0.7 at 50 % (Serum-bright) .. 1.0
        let vk = [decay, 0.3 + 0.6 * space, 0.08, 1.22 * (1.0 - color).powf(3.3), 0.3 + chaos * 0.5, 0.0, 0.0];
        self.verb.control(&vk, VERBS[st.vtype].1);
        self.glue.control(&[st.glue * 0.8, 0.45, 0.45, 0.45, 0.25, 1.0, 0.3], st.g_model);
        let glue_t = (st.glue * 4.0).min(1.0);
        let (dl_g, vb_g) = match st.route {
            2 => (1.0, 0.0),
            3 => (0.0, 1.0),
            _ => ((2.0 * (1.0 - st.bal)).min(1.0), (2.0 * st.bal).min(1.0)),
        };
        let out_t = db(st.out_db);
        let a_s = tc(0.01, sr);
        let a_path = 1.0 / (0.008 * sr);
        let (a_fast, a_slow) = (tc(0.002, sr), tc(0.08, sr));
        let (d_att, d_rel) = (tc(0.005, sr), tc(0.05 + st.d_rel * 0.6, sr));
        let a_mix = tc(0.02, sr);
        for i in 0..len {
            let (il, ir) = (l[i], r[i]);
            // ---- THROW send (already smoothed by the host param; a little more here)
            // 0.3.0: THROW on a square-root law (50 % = -3 dB, was -6) so throws sit as loud as Serum's
            self.send_g += a_s * (st.mac[0].max(0.0).sqrt() - self.send_g);
            // ---- tone shaper (full level: THROW and the THROWS knobs scale it after)
            let mut t = [il, ir];
            for ch in 0..2 {
                let v = self.tone_lp[ch].tick(self.tone_hp[ch].tick(t[ch]));
                t[ch] = if st.drive > 0.005 { soft(v * drive, 1.6) / drive.sqrt() } else { v };
            }
            let s = [t[0] * self.send_g, t[1] * self.send_g];
            for k in 0..throws::N_THR {
                self.thr_g[k] += a_s * (st.thr[k].max(0.0).sqrt() - self.thr_g[k]);
            }
            let ty = self.thr.tick(t, &self.thr_g, self.beat, spb, fb, lp_a, hp_a, st.ping);
            let cph = (self.beat / stut_q).fract();
            self.cg += a_cg * ((if cph < 0.5 { 1.0 } else { 0.0 }) - self.cg);
            // SCATTER also re-rolls on every new bar, so held sounds get new paths too
            let bar = (self.beat / 4.0).floor();
            if bar != self.last_bar {
                self.last_bar = bar;
                if st.scatter > 0.0 && self.rng.u() < st.scatter {
                    self.roll(st);
                }
            }
            self.beat += dbeat;
            // ---- phrase detector on the dry: a new phrase = maybe a new path
            let e = il.abs().max(ir.abs());
            self.env_f += a_fast * (e - self.env_f);
            self.env_s += a_slow * (e - self.env_s);
            self.hold -= 1.0;
            if self.env_f > 0.02 && self.env_f > self.env_s * 2.2 && self.hold <= 0.0 {
                self.hold = 0.12 * sr;
                if st.scatter > 0.0 && self.rng.u() < st.scatter {
                    self.roll(st);
                } else {
                    self.path = 3;
                }
            }
            if st.scatter <= 0.0 {
                self.path = 3;
            }
            let tgt = PATH_G[self.path];
            for k in 0..4 {
                if self.pg[k] < tgt[k] {
                    self.pg[k] = (self.pg[k] + a_path).min(tgt[k]);
                } else if self.pg[k] > tgt[k] {
                    self.pg[k] = (self.pg[k] - a_path).max(tgt[k]);
                }
            }
            let sg = self.pg[3];
            // PITCH path: the send itself pitched into the delay
            let pitched = if self.pg[2] > 0.001 {
                let win = 0.04 * sr;
                [self.pitch_ps[0].tick(s[0], self.pitch_ratio, win) * self.pg[2], self.pitch_ps[1].tick(s[1], self.pitch_ratio, win) * self.pg[2]]
            } else {
                [0.0; 2]
            };
            // ---- delay
            self.delay.ph = (self.delay.ph + (0.6 + 0.4 * g[0].abs()) / sr).fract();
            let wob = wob_amt * (0.5 + 0.5 * (std::f32::consts::TAU * self.delay.ph).sin()) + chaos * 0.01 * sr * g[0].max(-0.9) * 0.3;
            let din = [(s[0] * self.pg[0] + pitched[0]) * sg * dl_g, (s[1] * self.pg[0] + pitched[1]) * sg * dl_g];
            let dy = if st.route == 3 { [0.0; 2] } else { self.delay.tick(din, fb, lp_a, hp_a, wob.max(0.0), ratio, shim, st.ping, st.slew) };
            // ---- space (series: the delay feeds it too)
            let mut vin = [s[0] * self.pg[1] * sg * vb_g, s[1] * self.pg[1] * sg * vb_g];
            if st.route == 1 {
                vin[0] += dy[0] * 0.7 * vb_g.max(0.5);
                vin[1] += dy[1] * 0.7 * vb_g.max(0.5);
            }
            if shim > 0.001 {
                // shimmer: the tail, pitched, fed back in
                let win = 0.06 * sr;
                vin[0] += self.v_ps[0].tick(self.v_last[0], ratio, win) * shim * 0.45;
                vin[1] += self.v_ps[1].tick(self.v_last[1], ratio, win) * shim * 0.45;
            }
            let vy = if st.route == 2 { (0.0, 0.0) } else { self.verb.tick(vin[0], vin[1]) };
            // 0.3.0: -3 dB so the (now bright) tail sits at Serum's reverb level
            let vy = (vy.0 * 0.708, vy.1 * 0.708);
            self.v_last = [soft(vy.0, 1.5), soft(vy.1, 1.5)];
            // 0.3.0: +1.3 dB on the delay so THROW 100 % at COLOR 50 repeats at 0 dB like Serum (loop clip + filters ate it)
            let dy = [dy[0] * DLY_MAKEUP, dy[1] * DLY_MAKEUP];
            let mut w = if st.route == 1 { [dy[0] * dl_g * 0.6 + vy.0, dy[1] * dl_g * 0.6 + vy.1] } else { [dy[0] * dl_g + vy.0 * vb_g, dy[1] * dl_g + vy.1 * vb_g] };
            w = [w[0] + ty[0], w[1] + ty[1]];
            // CHAOS: pan wander
            if pan.abs() > 0.001 {
                let (a, b) = (1.0 - pan.max(0.0), 1.0 + pan.min(0.0));
                w = [w[0] * a, w[1] * b];
            }
            // ---- DUCK, keyed from the dry
            self.denv += if e > self.denv { d_att } else { d_rel } * (e - self.denv);
            let nrm = ((20.0 * self.denv.max(1e-6).log10() + 48.0) / 36.0).clamp(0.0, 1.0);
            let duck_db = duck * 18.0 * nrm * (1.0 - wash * 0.5);
            let dg = db(-duck_db);
            w = [w[0] * dg, w[1] * dg];
            // ---- GLUE
            self.glue_mix += a_mix * (glue_t - self.glue_mix);
            if self.glue_mix > 1e-4 {
                let (a, b) = self.glue.tick(w[0], w[1]);
                w = [w[0] + (a - w[0]) * self.glue_mix, w[1] + (b - w[1]) * self.glue_mix];
            }
            let w = [if w[0].is_finite() { w[0] } else { 0.0 }, if w[1].is_finite() { w[1] } else { 0.0 }];
            let pk = w[0].abs().max(w[1].abs());
            self.wet_pk = if pk > self.wet_pk { pk } else { self.wet_pk * 0.9998 };
            // ---- out: dry at unity + wet
            self.out_sm += a_mix * (out_t - self.out_sm);
            let (ol, or) = if insert {
                // INSERT: below the crossover passes clean; above it is cut by the CHOPS and the
                // CHAOS stutter; the effects sit on top. MIX 100% = only the processed sound.
                let gate = self.thr.gate * (1.0 - stut * (1.0 - self.cg));
                let mut th = [0.0f32; 2];
                for (ch, x) in [il, ir].into_iter().enumerate() {
                    let lo0 = self.xo[ch][0].tick(x);
                    let lo = self.xo[ch][1].tick(lo0);
                    th[ch] = lo + (x - lo) * gate;
                }
                // (+3 dB on the effects: on the sound itself they have to sit up front)
                ((il + (th[0] + w[0] * 1.41 - il) * st.mix) * self.out_sm, (ir + (th[1] + w[1] * 1.41 - ir) * st.mix) * self.out_sm)
            } else {
                ((il + w[0] * st.mix) * self.out_sm, (ir + w[1] * st.mix) * self.out_sm)
            };
            let wet = self.byp.next(st.bypass);
            let (ol, or) = (il + (ol - il) * wet, ir + (or - ir) * wet);
            let (ol, or) = self.ceil.tick(ol, or, st.safe);
            let (ol, or) = if ol.is_finite() && or.is_finite() { (ol, or) } else { (0.0, 0.0) };
            self.meter.feed(il, ir, ol, or);
            self.shared.spec_in.push(0.5 * (il + ir));
            self.shared.spec_out.push(0.5 * (w[0] + w[1]));
            l[i] = ol;
            r[i] = or;
            if i == len - 1 {
                put(&self.shared.duck_gr, duck_db);
            }
            self.n += 1;
        }
        put(&self.shared.glue_gr, if self.glue_mix > 1e-3 { self.glue.gr_db * self.glue_mix } else { 0.0 });
        put(&self.shared.wet, self.wet_pk);
        put(&self.shared.send, self.send_g);
        for k in 0..throws::N_THR {
            put(&self.shared.thr[k], self.thr_g[k]);
        }
        self.shared.path.store(self.path as u32, Ordering::Relaxed);
        self.meter.store(&self.shared.meters);
        self.ceil.store(&self.shared.meters);
    }
}

pub struct ThrowFx {
    params: Arc<FxParams>,
    shared: Arc<Shared>,
    eng: Engine,
}

impl Default for ThrowFx {
    fn default() -> Self {
        let shared = Arc::new(Shared::default());
        Self { params: Arc::new(FxParams::default()), shared: shared.clone(), eng: Engine::new(48000.0, 1).with_shared(shared) }
    }
}

impl Plugin for ThrowFx {
    const NAME: &'static str = "Throw FX";
    const VENDOR: &'static str = "awk studios";
    const URL: &'static str = "";
    const EMAIL: &'static str = "";
    const VERSION: &'static str = env!("CARGO_PKG_VERSION");

    const AUDIO_IO_LAYOUTS: &'static [AudioIOLayout] = &[AudioIOLayout { main_input_channels: NonZeroU32::new(2), main_output_channels: NonZeroU32::new(2), ..AudioIOLayout::const_default() }];
    const MIDI_INPUT: MidiConfig = MidiConfig::None;
    const SAMPLE_ACCURATE_AUTOMATION: bool = false;
    type Editor = crate::nice_app::AwkEditor;
    type SysExMessage = ();
    type BackgroundTask = ();

    fn params(&self) -> Arc<dyn Params> {
        self.params.clone()
    }
    fn editor(&mut self, _async_executor: AsyncExecutor<Self>) -> Option<Self::Editor> {
        editor::create(self.params.clone(), self.shared.clone())
    }
    fn activate(&mut self, _layout: &AudioIOLayout, cfg: &BufferConfig, _ctx: &mut impl ActivateContext<Self>) -> bool {
        self.eng = Engine::new(cfg.sample_rate, self.params.os.value()).with_shared(self.shared.clone());
        true
    }
    fn reset(&mut self) {
        self.eng.reset();
    }
    fn process(&mut self, buffer: &mut Buffer, _aux: &mut AuxiliaryBuffers, context: &mut impl ProcessContext<Self>) -> ProcessStatus {
        let st = State::from_params(&self.params);
        if oversample::factor_for(st.os) != self.eng.os_factor() {
            let sr = self.eng.sr;
            self.eng = Engine::new(sr, st.os).with_shared(self.shared.clone());
        }
        let t = context.transport();
        let tr = Transport { bpm: t.tempo, beat: if t.playing { t.pos_beats() } else { None } };
        let sl = buffer.as_slice();
        if sl.len() < 2 {
            return ProcessStatus::Normal;
        }
        let (a, b) = sl.split_at_mut(1);
        self.eng.process(&mut *a[0], &mut *b[0], &st, tr);
        // THROW is smoothed per block; keep the smoother moving for the rest of the block
        let n = a[0].len().saturating_sub(1) as u32;
        if n > 0 {
            self.params.throw.smoothed.next_step(n);
            for p in self.params.throws() {
                p.smoothed.next_step(n);
            }
        }
        ProcessStatus::Normal
    }
}

impl ClapPlugin for ThrowFx {
    const CLAP_ID: &'static str = "com.awknode.throwfx";
    const CLAP_DESCRIPTION: Option<&'static str> = Some("Throw bus: delay + space with a constrained random engine");
    const CLAP_MANUAL_URL: Option<&'static str> = None;
    const CLAP_SUPPORT_URL: Option<&'static str> = None;
    const CLAP_FEATURES: &'static [ClapFeature] = &[ClapFeature::AudioEffect, ClapFeature::Delay, ClapFeature::Reverb, ClapFeature::Stereo];
}

impl Vst3Plugin for ThrowFx {
    const VST3_CLASS_ID: [u8; 16] = *b"AwknodeThrowFx01";
    const VST3_SUBCATEGORIES: &'static [Vst3SubCategory] = &[Vst3SubCategory::Fx, Vst3SubCategory::Delay, Vst3SubCategory::Reverb];
}

nice_export_clap!(ThrowFx);
nice_export_vst3!(ThrowFx);
