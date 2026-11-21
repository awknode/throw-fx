//! Factory presets. `cargo test --test factory_presets` checks every preset names real
//! params with legal values and plays it (bounded, finite, SAFE holds 0 dB); with
//! PRESET_OUT=dir it writes the .awkp files. Anything a preset leaves out loads at its default.
use nih_plug::prelude::*;
use serde_json::{json, Map, Value};
use throw_fx::*;

type Preset = (&'static str, &'static [(&'static str, f64)]);

// THROW starts at 0 in most presets on purpose: you automate it (or a THROWS knob) on the word.
const PRESETS: &[Preset] = &[
    // VOCAL
    ("VOCAL - Classic Dub Throw", &[("throw", 0.0), ("space", 0.65), ("time", 0.5), ("color", 0.35), ("duck", 0.55), ("route", 1.0), ("vtype", 0.0), ("drive", 0.3)]),
    ("VOCAL - Last Word Quarter Echo", &[("time", 0.667), ("space", 0.55), ("color", 0.45), ("duck", 0.65), ("route", 2.0), ("hp", 250.0), ("lp", 7000.0)]),
    ("VOCAL - Dotted Eighth Pop", &[("time", 0.5), ("space", 0.45), ("color", 0.55), ("duck", 0.7), ("bal", 0.3)]),
    ("VOCAL - Ad-lib Scatter", &[("time", 0.333), ("space", 0.5), ("chaos", 0.35), ("scatter", 0.6), ("w2", 0.5), ("duck", 0.6)]),
    ("VOCAL - Reverse Swell In", &[("t_rev", 0.0), ("space", 0.6), ("duck", 0.3), ("vtype", 2.0)]),
    ("VOCAL - Shimmer Heaven", &[("space", 0.8), ("route", 3.0), ("vtype", 2.0), ("shim", 1.0), ("shamt", 0.55), ("color", 0.7), ("duck", 0.5)]),
    ("VOCAL - Telephone Throw", &[("hp", 700.0), ("lp", 3200.0), ("drive", 0.6), ("time", 0.5), ("space", 0.55), ("route", 2.0), ("color", 0.25)]),
    // CHOPS / RHYTHM
    ("CHOP - 16th Stutter Ready", &[("t_c16", 0.0), ("space", 0.4), ("duck", 0.4), ("glue", 0.3), ("gmodel", 1.0)]),
    ("CHOP - 8th Gate Tail", &[("t_c8", 0.0), ("space", 0.6), ("vtype", 0.0), ("duck", 0.4)]),
    ("CHOP - Triplet Bounce", &[("t_c8t", 0.0), ("t_d316", 0.0), ("space", 0.5), ("ping", 1.0)]),
    ("DELAY - Throw Bank (16th to Quarter)", &[("t_d16", 0.0), ("t_d8", 0.0), ("t_d316", 0.0), ("t_d4", 0.0), ("space", 0.5), ("color", 0.4)]),
    ("DELAY - 16th Slapback", &[("time", 0.0), ("space", 0.15), ("route", 2.0), ("ping", 0.0), ("color", 0.45), ("duck", 0.3)]),
    ("DELAY - Tape Drift Echo", &[("time", 0.667), ("space", 0.6), ("drift", 0.7), ("color", 0.25), ("drive", 0.45), ("route", 2.0)]),
    ("DELAY - Time Slew Bends", &[("time", 0.5), ("slew", 1.0), ("space", 0.6), ("chaos", 0.8), ("route", 2.0), ("crate", 0.2)]),
    // SPACE
    ("SPACE - Vault Wash", &[("space", 0.85), ("wash", 0.6), ("route", 3.0), ("vtype", 5.0), ("color", 0.3), ("duck", 0.4)]),
    ("SPACE - Spring Splash", &[("space", 0.5), ("route", 3.0), ("vtype", 7.0), ("drive", 0.4), ("color", 0.55)]),
    ("SPACE - Cathedral Freeze", &[("space", 0.9), ("wash", 0.95), ("route", 3.0), ("vtype", 3.0), ("lk6", 0.0)]),
    ("SPACE - Lo-Fi Plate Throw", &[("space", 0.55), ("vtype", 6.0), ("route", 1.0), ("color", 0.2), ("drive", 0.5), ("time", 0.5)]),
    // CHAOS
    ("CHAOS - Glitch Roulette", &[("chaos", 0.8), ("scatter", 1.0), ("crate", 0.6), ("csmooth", 0.15), ("w0", 0.5), ("w1", 0.4), ("w2", 0.7), ("w3", 0.3), ("w4", 0.4), ("time", 0.333)]),
    ("CHAOS - Drunk Tape", &[("chaos", 0.5), ("crate", 0.15), ("csmooth", 0.9), ("drift", 0.6), ("time", 0.667), ("color", 0.3), ("route", 2.0)]),
    ("CHAOS - Octave Lottery", &[("chaos", 0.6), ("scatter", 0.8), ("w2", 1.0), ("w0", 0.3), ("w1", 0.3), ("shim", 1.0), ("space", 0.6)]),
    ("CHAOS - Pan Wander", &[("chaos", 0.45), ("crate", 0.3), ("csmooth", 0.8), ("ping", 0.0), ("space", 0.55)]),
    // GLUE / BUS
    ("GLUE - 670 Warm Tails", &[("glue", 0.5), ("gmodel", 0.0), ("space", 0.6), ("color", 0.35)]),
    ("GLUE - DS Smashed Throw", &[("glue", 0.7), ("gmodel", 1.0), ("drive", 0.5), ("space", 0.55), ("duck", 0.7)]),
    ("GLUE - ALPHA Pumping Wet", &[("glue", 0.6), ("gmodel", 3.0), ("duck", 0.8), ("drel", 0.2), ("space", 0.6)]),
    // INSTRUMENT
    ("SYNTH - Lead Throw Wide", &[("time", 0.5), ("space", 0.6), ("ping", 1.0), ("color", 0.6), ("bal", 0.4), ("duck", 0.5)]),
    ("DRUMS - Snare Throw Plate", &[("hp", 300.0), ("time", 0.667), ("space", 0.45), ("vtype", 0.0), ("route", 1.0), ("duck", 0.2), ("glue", 0.3)]),
    ("808 - Kept Dry, Throw Tops", &[("hp", 600.0), ("time", 0.5), ("space", 0.5), ("route", 2.0)]),
];

fn build(params: &FxParams, over: &[(&str, f64)]) -> Value {
    let map = params.param_map();
    let mut out = Map::new();
    for (id, v) in over {
        let ptr = map.iter().find(|(i, _, _)| i == id).unwrap_or_else(|| panic!("no param {id}")).1;
        let val = unsafe {
            match ptr {
                ParamPtr::FloatParam(p) => {
                    let p = &*p;
                    let n = p.preview_normalized(*v as f32);
                    assert!((p.preview_plain(n) - *v as f32).abs() < 1e-3 * (1.0 + v.abs() as f32), "{id} out of range: {v}");
                    json!({ "f32": *v as f32 })
                }
                ParamPtr::IntParam(p) => {
                    let p = &*p;
                    assert_eq!(p.preview_plain(p.preview_normalized(*v as i32)), *v as i32, "{id} out of range: {v}");
                    json!({ "i32": *v as i32 })
                }
                ParamPtr::BoolParam(_) => json!({ "bool": *v != 0.0 }),
                _ => panic!("{id}: unexpected param kind"),
            }
        };
        out.insert(id.to_string(), val);
    }
    json!({ "version": env!("CARGO_PKG_VERSION"), "params": out, "fields": {} })
}

/// The preset as the engine sees it, with every throw opened up so it actually plays.
fn state(p: &Preset) -> State {
    let mut s = State::default();
    s.mac[0] = 0.8;
    for (id, x) in p.1 {
        let f = *x as f32;
        match *id {
            "throw" => {}
            "space" => s.mac[1] = f,
            "time" => s.mac[2] = f,
            "color" => s.mac[3] = f,
            "chaos" => s.mac[4] = f,
            "duck" => s.mac[5] = f,
            "wash" => s.mac[6] = f,
            "hp" => s.hp = f,
            "lp" => s.lp = f,
            "drive" => s.drive = f,
            "route" => s.route = f as usize,
            "bal" => s.bal = f,
            "ping" => s.ping = f != 0.0,
            "slew" => s.slew = f != 0.0,
            "drift" => s.drift = f,
            "vtype" => s.vtype = f as usize,
            "shim" => s.shim = f as usize,
            "shamt" => s.shim_amt = f,
            "crate" => s.c_rate = f,
            "csmooth" => s.c_smooth = f,
            "scatter" => s.scatter = f,
            "w0" => s.w[0] = f,
            "w1" => s.w[1] = f,
            "w2" => s.w[2] = f,
            "w3" => s.w[3] = f,
            "w4" => s.w[4] = f,
            "drel" => s.d_rel = f,
            "glue" => s.glue = f,
            "gmodel" => s.g_model = f as usize,
            id if id.starts_with("t_") => {
                let k = ["t_rev", "t_c16", "t_c8", "t_c8t", "t_d16", "t_d8", "t_d316", "t_d4"].iter().position(|n| *n == id).unwrap();
                s.thr[k] = 0.8;
            }
            id if id.starts_with("lk") => {}
            other => panic!("state(): unhandled {other}"),
        }
    }
    s
}

#[test]
fn factory_presets_are_valid() {
    let params = FxParams::default();
    let dir = std::env::var("PRESET_OUT").ok();
    for p in PRESETS {
        let v = build(&params, p.1);
        let _: nih_plug::wrapper::state::PluginState = serde_json::from_value(v.clone()).unwrap();
        let st = state(p);
        let mut e = Engine::new(48000.0, 1);
        let mut s = 7u32;
        let mut l: Vec<f32> = (0..96000)
            .map(|i| {
                s = s.wrapping_mul(1664525).wrapping_add(1013904223);
                0.5 * ((s >> 8) as f32 / 8388608.0 - 1.0) * if (i / 9000) % 2 == 0 { 1.0 } else { 0.0 }
            })
            .collect();
        let mut r = l.clone();
        for (a, b) in l.chunks_mut(512).zip(r.chunks_mut(512)) {
            e.process(a, b, &st, throw_fx::Transport { bpm: Some(92.0), beat: None });
        }
        let pk = l.iter().chain(r.iter()).fold(0.0f32, |a, v| a.max(v.abs()));
        assert!(pk.is_finite() && pk <= 1.0, "{}: peak {pk}", p.0);
        if let Some(d) = &dir {
            std::fs::create_dir_all(d).unwrap();
            std::fs::write(format!("{d}/{}.awkp", p.0), serde_json::to_string_pretty(&v).unwrap()).unwrap();
        }
    }
    assert!(PRESETS.len() >= 25);
}
