//! Throw FX engine checks.
use throw_fx::*;

const SR: f32 = 48000.0;

fn run(e: &mut Engine, st: &State, x: &[f32]) -> (Vec<f32>, Vec<f32>) {
    let mut l = x.to_vec();
    let mut r = x.to_vec();
    for (a, b) in l.chunks_mut(256).zip(r.chunks_mut(256)) {
        e.process(a, b, st, Transport { bpm: Some(120.0), beat: None });
    }
    (l, r)
}
fn noise(n: usize, a: f32) -> Vec<f32> {
    let mut s = 22222u32;
    (0..n).map(|_| { s = s.wrapping_mul(1664525).wrapping_add(1013904223); a * ((s >> 8) as f32 / 8388608.0 - 1.0) }).collect()
}
fn rms(x: &[f32]) -> f32 {
    (x.iter().map(|v| v * v).sum::<f32>() / x.len().max(1) as f32).sqrt()
}
fn with(f: impl Fn(&mut State)) -> State {
    let mut st = State::default();
    st.safe = false;
    f(&mut st);
    st
}

#[test]
fn throw_zero_is_the_dry_untouched() {
    let st = with(|s| s.mac[0] = 0.0);
    let mut e = Engine::new(SR, 1);
    let x = noise(48000, 0.3);
    let (l, r) = run(&mut e, &st, &x);
    for i in 0..x.len() {
        assert!((l[i] - x[i]).abs() < 1e-6 && (r[i] - x[i]).abs() < 1e-6, "sample {i}");
    }
}

#[test]
fn tails_keep_going_after_the_throw_drops() {
    let mut e = Engine::new(SR, 1);
    let thrown = with(|s| { s.mac[0] = 1.0; s.mac[5] = 0.0; });
    let closed = with(|s| { s.mac[0] = 0.0; s.mac[5] = 0.0; });
    run(&mut e, &thrown, &noise(24000, 0.3));
    let (l, _) = run(&mut e, &closed, &vec![0.0; 48000]);
    assert!(rms(&l[12000..24000]) > 1e-3, "no tail");
}

#[test]
fn every_route_and_path_is_bounded_and_dies_away() {
    for route in 0..4 {
        for shim in 0..4 {
            let st = with(|s| { s.mac = [1.0, 0.85, 0.3, 0.8, 1.0, 0.0, 0.0]; s.route = route; s.shim = shim; s.shim_amt = 1.0; s.scatter = 1.0; s.glue = 0.6; s.drive = 1.0; });
            let mut e = Engine::new(SR, 1);
            let mut x = noise(48000, 0.5);
            x.extend(vec![0.0; 48000 * 12]);
            let (l, r) = run(&mut e, &st, &x);
            let pk = l.iter().chain(r.iter()).fold(0.0f32, |a, v| a.max(v.abs()));
            assert!(pk.is_finite() && pk < 6.0, "route {route} shim {shim}: peak {pk}");
            let late = rms(&l[48000 * 11..]);
            assert!(late < 0.02, "route {route} shim {shim}: still {late} after 11 s");
        }
    }
}

#[test]
fn freeze_holds_and_stays_bounded() {
    let st = with(|s| { s.mac = [1.0, 0.6, 0.5, 0.5, 0.3, 0.0, 1.0]; s.route = 2; });
    let mut e = Engine::new(SR, 1);
    run(&mut e, &st, &noise(24000, 0.3));
    let held = with(|s| { s.mac = [0.0, 0.6, 0.5, 0.5, 0.3, 0.0, 1.0]; s.route = 2; });
    let (l, _) = run(&mut e, &held, &vec![0.0; 48000 * 10]);
    let pk = l.iter().fold(0.0f32, |a, v| a.max(v.abs()));
    assert!(pk.is_finite() && pk < 4.0, "peak {pk}");
    assert!(rms(&l[48000 * 9..]) > 1e-3, "freeze let go");
}

#[test]
fn duck_pulls_the_wet_down_while_the_dry_plays() {
    let x = noise(96000, 0.4);
    let mut lv = [0.0; 2];
    for (k, d) in [0.0, 1.0].iter().enumerate() {
        let st = with(|s| { s.mac[0] = 1.0; s.mac[5] = *d; s.route = 2; });
        let mut e = Engine::new(SR, 1);
        let (l, _) = run(&mut e, &st, &x);
        let wet: Vec<f32> = l.iter().zip(x.iter()).map(|(a, b)| a - b).collect();
        lv[k] = rms(&wet[48000..]);
    }
    assert!(lv[1] < lv[0] * 0.4, "duck {:?}", lv);
}

#[test]
fn scatter_rolls_new_paths_on_new_phrases() {
    let st = with(|s| { s.mac[0] = 1.0; s.scatter = 1.0; });
    let mut e = Engine::new(SR, 1);
    // bursts: one phrase every 250 ms
    let x: Vec<f32> = noise(48000 * 4, 0.4).iter().enumerate().map(|(i, v)| if i % 12000 < 3000 { *v } else { 0.0 }).collect();
    run(&mut e, &st, &x);
    let n = e.shared.rolls.load(std::sync::atomic::Ordering::Relaxed);
    assert!(n >= 10, "only {n} rolls");
}

#[test]
fn random_generators_stay_in_range_and_never_lock_together() {
    let mut g = [Gen::new(1, 1.0), Gen::new(2, 0.73)];
    let mut same = 0;
    for _ in 0..20000 {
        let a = g[0].tick(5.0, 0.3, SR, 64.0);
        let b = g[1].tick(5.0, 0.3, SR, 64.0);
        assert!(a.abs() <= 1.0 && b.abs() <= 1.0);
        if (a - b).abs() < 0.01 {
            same += 1;
        }
    }
    assert!(same < 2000, "{same}");
}

#[test]
fn cpu() {
    let st = with(|s| { s.mac = [1.0, 0.7, 0.5, 0.5, 0.8, 0.5, 0.2]; s.shim = 1; s.scatter = 0.5; s.glue = 0.5; s.route = 1; });
    let mut e = Engine::new(SR, 2);
    let x = noise(48000 * 5, 0.3);
    let t = std::time::Instant::now();
    run(&mut e, &st, &x);
    let pct = t.elapsed().as_secs_f32() / 5.0 * 100.0;
    println!("throw fx busy: {pct:.2}% of one core");
    assert!(pct < 15.0);
}

#[test]
fn every_throw_knob_throws_and_dies_away() {
    for k in 0..throw_fx::throws::N_THR {
        let st = with(|s| { s.mac[0] = 0.0; s.mac[5] = 0.0; s.thr[k] = 1.0; });
        let mut e = Engine::new(SR, 1);
        let x = noise(48000, 0.4);
        let (l, r) = run(&mut e, &st, &x);
        let wet: Vec<f32> = l.iter().zip(x.iter()).map(|(a, b)| a - b).collect();
        assert!(rms(&wet) > 0.01, "{}: no wet", throw_fx::throws::THROWS[k]);
        assert!(l.iter().chain(r.iter()).all(|v| v.is_finite() && v.abs() < 6.0));
        // let go of the knob: the tail rings out and stops
        let off = with(|s| { s.mac[0] = 0.0; s.mac[5] = 0.0; });
        let (l, _) = run(&mut e, &off, &vec![0.0; 48000 * 14]);
        assert!(rms(&l[..24000]) > 1e-4, "{}: no tail", throw_fx::throws::THROWS[k]);
        assert!(rms(&l[48000 * 13..]) < 0.01, "{}: tail never ends", throw_fx::throws::THROWS[k]);
    }
}

#[test]
fn chops_are_in_time() {
    // 16TH CHOP at 120 BPM: 1/16 = 6000 samples, open for the first 3000 of each.
    // SEND mode: in INSERT (the default since 0.2.0) the chop also cuts the dry, which this wet measure would count.
    let st = with(|s| { s.mode = 0; s.mac[0] = 0.0; s.mac[5] = 0.0; s.thr[1] = 1.0; });
    let mut e = Engine::new(SR, 1);
    let x = noise(96000, 0.4);
    let (l, _) = run(&mut e, &st, &x);
    let (mut on, mut off) = (0.0f32, 0.0f32);
    for i in 24000..96000 {
        let w = (l[i] - x[i]).powi(2);
        if (i % 6000) > 300 && (i % 6000) < 2700 { on += w } else if (i % 6000) > 3300 && (i % 6000) < 5700 { off += w }
    }
    assert!(on > off * 20.0, "on {on} off {off}");
}
