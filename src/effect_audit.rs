//! How much each factory preset changes a bass (test only).
//! `cargo test --release --lib effect_audit -- --nocapture`
//! CHANGE = level of (output - input) relative to the input, dB: 0 dB = completely different,
//! -6 = obvious, -20 = subtle, below -40 = you won't hear it.
use super::*;
use nice_plug::plugin::{ParamValue, PluginState};

const SR: f32 = 48000.0;

fn bass() -> Vec<f32> {
    // saw bass: 1 bar of 8th notes at 120 BPM, then a bar of quarter notes, then a bar of silence
    let mut x = Vec::new();
    let mut ph = 0.0f32;
    let notes = [55.0f32, 55.0, 65.4, 55.0, 73.4, 55.0, 49.0, 55.0];
    for (i, f) in notes.iter().enumerate() {
        for n in 0..(SR * 0.25) as usize {
            let env = (n as f32 / (0.002 * SR)).min(1.0) * if n as f32 > SR * 0.2 { 0.0 } else { 1.0 };
            ph = (ph + f / SR).fract();
            x.push((2.0 * ph - 1.0) * 0.5 * env);
        }
        let _ = i;
    }
    for f in [55.0f32, 65.4, 49.0, 55.0] {
        for n in 0..(SR * 0.5) as usize {
            let env = (n as f32 / (0.002 * SR)).min(1.0) * if n as f32 > SR * 0.45 { 0.0 } else { 1.0 };
            ph = (ph + f / SR).fract();
            x.push((2.0 * ph - 1.0) * 0.5 * env);
        }
    }
    x.extend(std::iter::repeat(0.0).take((SR * 2.0) as usize));
    x
}
fn rms(x: &[f32]) -> f32 {
    (x.iter().map(|v| v * v).sum::<f32>() / x.len().max(1) as f32).sqrt()
}
fn db(v: f32) -> f32 {
    20.0 * v.max(1e-9).log10()
}

fn run(p: &FxParams) -> (f32, f32, f32) {
    for (_, ptr, _) in p.param_map() {
        unsafe { ptr._internal_update_smoother(SR, true) };
    }
    let x = bass();
    let mut e = Engine::new(SR, 0);
    let (mut l, mut r) = (x.clone(), x.clone());
    let mut beat = 0.0f64;
    for (cl, cr) in l.chunks_mut(64).zip(r.chunks_mut(64)) {
        let st = State::from_params(p);
        e.process(cl, cr, &st, Transport { bpm: Some(120.0), beat: Some(beat) });
        beat += cl.len() as f64 / (SR as f64 * 0.5);
    }
    let d: Vec<f32> = x.iter().zip(&l).map(|(a, b)| b - a).collect();
    let tail = (SR * 4.0) as usize;
    (db(rms(&d)) - db(rms(&x)), db(rms(&l)) - db(rms(&x)), db(rms(&l[tail..])) )
}

#[test]
fn effect_audit() {
    let p = FxParams::default();
    let (c, lv, t) = run(&p);
    println!("{:<34} CHANGE {c:>6.1} dB  LEVEL {lv:>+5.1} dB  TAIL {t:>6.1} dBFS", "INIT (new instance)");
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("presets-v2");
    let mut names: Vec<_> = std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().path()).collect();
    names.sort();
    for path in names {
        let st: PluginState = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        let p = FxParams::default();
        for (id, ptr, _) in p.param_map() {
            let plain = match st.params.get(&id) {
                Some(ParamValue::F32(v)) => Some(*v),
                Some(ParamValue::I32(v)) => Some(*v as f32),
                Some(ParamValue::Bool(b)) => Some(if *b { 1.0 } else { 0.0 }),
                _ => None,
            };
            if let Some(v) = plain {
                unsafe { ptr._internal_set_normalized_value(ptr.preview_normalized(v)) };
            }
        }
        let (c, lv, t) = run(&p);
        println!("{:<34} CHANGE {c:>6.1} dB  LEVEL {lv:>+5.1} dB  TAIL {t:>6.1} dBFS", path.file_stem().unwrap().to_string_lossy());
    }
}

/// VERB_REPORT=1: reverb tail level / centroid per COLOR (noise burst), to set the damping against Serum (~11 kHz).
#[cfg(test)]
mod verb_report {
    use crate::*;
    #[test]
    fn verb_report() {
        if std::env::var("VERB_REPORT").is_err() { return; }
        let sr = 48000.0f32;
        for (name, vt) in [("HALL", 2usize), ("PLATE", 0), ("ROOM", 1), ("CATHEDRAL", 3)] {
            for color in [0.0f32, 0.25, 0.5, 0.75, 1.0] {
                let mut st = State::default();
                st.mode = 0; st.route = 3; st.mac[0] = 1.0; st.mac[3] = color; st.vtype = vt; st.safe = false; st.mac[5] = 0.0;
                let mut e = Engine::new(sr, 1);
                let n = 96000usize;
                let mut s = 12345u32;
                let mut x = vec![0.0f32; n];
                for i in 24000..24480 { s = s.wrapping_mul(1664525).wrapping_add(1013904223); x[i] = 0.25 * ((s >> 8) as f32 / 8388608.0 - 1.0); }
                let (mut l, mut r) = (x.clone(), x.clone());
                for (a, b) in l.chunks_mut(256).zip(r.chunks_mut(256)) { e.process(a, b, &st, Transport::default()); }
                let t: Vec<f32> = (0..n).map(|i| l[i] - x[i]).collect();
                let seg = &t[24480 + 4800..24480 + 48000];
                // centroid by DFT on 2048-pt frames
                let (mut num, mut den) = (0.0f64, 0.0f64);
                for f in seg.chunks(2048).filter(|c| c.len() == 2048) {
                    for k in 1..1024 {
                        let w = std::f64::consts::TAU * k as f64 / 2048.0;
                        let (mut re, mut im) = (0.0f64, 0.0f64);
                        for (j, v) in f.iter().enumerate() { let h = 0.5 - 0.5 * (std::f64::consts::TAU * j as f64 / 2047.0).cos(); re += *v as f64 * h * (w * j as f64).cos(); im -= *v as f64 * h * (w * j as f64).sin(); }
                        let m = (re * re + im * im).sqrt();
                        num += m * k as f64 * sr as f64 / 2048.0; den += m;
                    }
                }
                let e_in: f32 = x[24000..24480].iter().map(|v| v * v).sum();
                let e_out: f32 = t[24480..24480 + 48000].iter().map(|v| v * v).sum();
                println!("{name:9} COLOR {:3.0}%: tail {:+5.1} dB, centroid {:5.0} Hz", color * 100.0, 10.0 * (e_out / (2.0 * e_in)).log10(), num / den.max(1e-12));
            }
        }
    }
}
