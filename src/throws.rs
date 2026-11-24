//! THROWS: eight one-knob throws, each its own send, synced to the host tempo.
//!   REV THROW   the send into a long hall, played back reversed (the swell into the word)
//!   CHOPS       1/16, 1/8, 1/8T: repeats of the send, gated in time
//!   DELAYS      1/16, 1/8, 3/16, 1/4: their own lines, sharing SPACE feedback and the COLOR loop filters

use crate::dsp::*;
use crate::params::*;
use crate::verb::Reverb;

pub const N_THR: usize = 8;
pub const THROWS: [&str; N_THR] = ["REV THROW", "16TH CHOP", "8TH CHOP", "8T CHOP", "DELAY 1/16", "DELAY 1/8", "DELAY 3/16", "DELAY 1/4"];
/// chop lengths and delay times, in quarter notes
const CHOP_Q: [f32; 3] = [0.25, 0.5, 1.0 / 3.0];
const DLY_Q: [f32; 4] = [0.25, 0.5, 0.75, 1.0];

struct Chop {
    line: [Line; 2],
    g: f32,
}

struct Dly {
    line: [Line; 2],
    lp: [Lp1; 2],
    hp: [Lp1; 2],
}

pub struct Throws {
    sr: f32,
    verb: Reverb,
    rline: [Line; 2],
    rph: f32,
    chops: [Chop; 3],
    dl: [Dly; 4],
    /// samples left before everything is silent again (skip the work)
    awake: f32,
    pub act: [f32; N_THR],
    /// INSERT mode: how open the main sound is right now (the CHOPS cut it in time)
    pub gate: f32,
}

impl Throws {
    pub fn new(sr: f32) -> Self {
        let cap = (3.2 * sr) as usize;
        let mut verb = Reverb::new(sr);
        verb.control(&[0.75, 0.85, 0.0, 0.2, 0.4, 0.0, 0.0], V_HALL);
        Self {
            sr,
            verb,
            rline: [Line::new(cap), Line::new(cap)],
            rph: 0.0,
            chops: std::array::from_fn(|_| Chop { line: [Line::new(cap), Line::new(cap)], g: 0.0 }),
            dl: std::array::from_fn(|_| Dly { line: [Line::new(cap), Line::new(cap)], lp: [Lp1::default(); 2], hp: [Lp1::default(); 2] }),
            awake: 0.0,
            act: [0.0; N_THR],
            gate: 1.0,
        }
    }
    pub fn reset(&mut self) {
        self.verb.reset();
        self.rline.iter_mut().for_each(|l| l.clear());
        for c in self.chops.iter_mut() {
            c.line.iter_mut().for_each(|l| l.clear());
            c.g = 0.0;
        }
        for d in self.dl.iter_mut() {
            d.line.iter_mut().for_each(|l| l.clear());
            d.lp = [Lp1::default(); 2];
            d.hp = [Lp1::default(); 2];
        }
        self.awake = 0.0;
    }

    /// `x`: the tone-shaped input (full level). `amt`: the eight knobs (smoothed).
    /// `beat`: host position in quarter notes. `fb`, `lp_a`, `hp_a`: shared with the main delay.
    #[allow(clippy::too_many_arguments)]
    #[inline]
    pub fn tick(&mut self, x: [f32; 2], amt: &[f32; N_THR], beat: f64, spb: f32, fb: f32, lp_a: f32, hp_a: f32, ping: bool) -> [f32; 2] {
        let any = amt.iter().any(|a| *a > 1e-4);
        self.gate = 1.0;
        if any {
            self.awake = 12.0 * self.sr;
        } else if self.awake <= 0.0 {
            return [0.0; 2];
        } else {
            self.awake -= 1.0;
        }
        let cap = self.rline[0].cap() as f32 - 4.0;
        let mut out = [0.0f32; 2];
        // ---- REV THROW: hall, reversed in one-beat windows (two readers, sin² crossfade)
        {
            let a = amt[0];
            let v = self.verb.tick(x[0] * a, x[1] * a);
            let len = spb.clamp(0.05 * self.sr, cap * 0.5 - 2.0);
            self.rph = (self.rph + 1.0 / len).fract();
            let p2 = (self.rph + 0.5).fract();
            let w1 = (std::f32::consts::PI * self.rph).sin().powi(2);
            let w2 = 1.0 - w1;
            for (ch, s) in [v.0, v.1].into_iter().enumerate() {
                self.rline[ch].push(s);
                let y = self.rline[ch].frac(2.0 * len * self.rph + 1.0) * w1 + self.rline[ch].frac(2.0 * len * p2 + 1.0) * w2;
                out[ch] += y * 1.6;
            }
        }
        // ---- CHOPS: repeat every division, open for the first half of each one
        for (k, c) in self.chops.iter_mut().enumerate() {
            let a = amt[1 + k];
            let q = CHOP_Q[k];
            let d = (q * spb).clamp(16.0, cap);
            let ph = (beat / q as f64).fract() as f32;
            let tgt = if ph < 0.5 { 1.0 } else { 0.0 };
            c.g += (tgt - c.g) * (1.0 / (0.0015 * self.sr)).min(1.0);
            self.gate *= 1.0 - a * (1.0 - c.g);
            for ch in 0..2 {
                let y = c.line[ch].frac(d);
                c.line[ch].push(soft(x[ch] * a + 0.72 * y, 1.25));
                out[ch] += (x[ch] * a * 0.6 + y) * c.g;
            }
        }
        // ---- DELAYS
        let fb = fb.min(0.97);
        for (k, dl) in self.dl.iter_mut().enumerate() {
            let a = amt[4 + k];
            let d = (DLY_Q[k] * spb).clamp(16.0, cap);
            let mut y = [0.0f32; 2];
            for ch in 0..2 {
                let mut v = dl.line[ch].frac(d + if ping { 0.0 } else { ch as f32 * 0.009 * d });
                v = dl.lp[ch].tick(v, lp_a);
                v -= dl.hp[ch].tick(v, hp_a);
                y[ch] = v;
            }
            if ping {
                dl.line[0].push(soft(0.7071 * (x[0] + x[1]) * a + fb * y[1], 1.25));
                dl.line[1].push(soft(fb * y[0], 1.25));
            } else {
                dl.line[0].push(soft(x[0] * a + fb * y[0], 1.25));
                dl.line[1].push(soft(x[1] * a + fb * y[1], 1.25));
            }
            // 0.3.0: +1.3 dB, same as the main delay (repeat 1 at 0 dB at full knob)
            out[0] += y[0] * 1.16;
            out[1] += y[1] * 1.16;
        }
        for (i, a) in amt.iter().enumerate() {
            self.act[i] = *a;
        }
        out
    }
}
