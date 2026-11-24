#!/usr/bin/env python3
"""Throw FX factory presets (v0.2): every one is audible the moment it loads.
Run: python3 tools-gen-presets.py  -> writes presets-v2/*.awkp"""
import json, pathlib
T = {"1/16": 0.0, "1/8T": 1/6, "1/8": 2/6, "1/8D": 3/6, "1/4": 4/6, "1/4D": 5/6, "1/2": 1.0}
V = {"PLATE": 0, "ROOM": 1, "HALL": 2, "CATHEDRAL": 3, "AMBIENCE": 4, "VAULT": 5, "LOFI": 6, "SPRING": 7}
G = {"670": 0, "DS": 1, "FAT": 2, "ALPHA": 3, "SHA": 4, "SHB": 5}
R = {"PARALLEL": 0, "SERIES": 1, "DELAY": 2, "SPACE": 3}
INTS = {"mode", "route", "vtype", "shim", "gmodel", "os"}
BOOLS = {"ping", "slew"}
P = {
 # ---- BASS: on the sound itself, sub kept clean under the crossover
 "BASS - Gated 16ths":        dict(t_c16=1.0, throw=0.15, space=0.3, hp=70),
 "BASS - Triplet Chop":       dict(t_c8t=1.0, throw=0.2, space=0.35, hp=70),
 "BASS - Chaos Stutter":      dict(chaos=1.0, crate=0.55, csmooth=0.15, throw=0.3, space=0.35, hp=25),
 "BASS - Dub Echo 1-8D":      dict(route=R["DELAY"], time=T["1/8D"], throw=1.0, space=0.65, color=0.35, drive=0.55, hp=90),
 "BASS - Reverse Swell":      dict(t_rev=0.85, throw=0.2, space=0.5, hp=80),
 "BASS - Washed Out":         dict(wash=0.7, space=0.8, throw=0.65, gmix=0.85, vtype=V["HALL"], hp=90),
 "BASS - Grit Throw":         dict(drive=0.9, throw=0.7, route=R["SERIES"], time=T["1/8"], space=0.45, color=0.3, hp=60),
 # ---- CHOPS
 "CHOP - 16th Stutter":       dict(t_c16=1.0, throw=0.3, space=0.4),
 "CHOP - 8th Gate":           dict(t_c8=1.0, throw=0.45, space=0.5),
 "CHOP - Triplet Bounce":     dict(t_c8t=1.0, t_d8=0.4, throw=0.3),
 # ---- CHAOS
 "CHAOS - Glitch Roulette":   dict(chaos=1.0, scatter=0.85, crate=0.7, csmooth=0.1, throw=0.6),
 "CHAOS - Drunk Tape":        dict(chaos=0.6, drift=0.85, csmooth=0.9, throw=0.6, color=0.3, drive=0.4),
 "CHAOS - Octave Lottery":    dict(chaos=0.7, shim=1, shamt=0.6, scatter=0.7, w2=1.0, throw=0.6),
 "CHAOS - Pan Wander":        dict(chaos=0.5, crate=0.3, csmooth=1.0, throw=0.65, ping=True),
 # ---- DELAY
 "DELAY - 16th Slapback":     dict(route=R["DELAY"], time=T["1/16"], space=0.35, throw=1.0, hp=90),
 "DELAY - Dotted Eighth":     dict(route=R["DELAY"], time=T["1/8D"], space=0.6, throw=1.0, ping=True, hp=90),
 "DELAY - Quarter Dub":       dict(route=R["SERIES"], time=T["1/4"], space=0.7, color=0.35, drive=0.4, throw=0.7),
 "DELAY - Throw Bank":        dict(t_d16=0.5, t_d8=0.6, t_d316=0.6, t_d4=0.5, throw=0.3),
 "DELAY - Time Slew Bends":   dict(slew=True, chaos=0.45, time=T["1/8D"], throw=0.7, space=0.55),
 # ---- SPACE
 "SPACE - Plate":             dict(route=R["SPACE"], vtype=V["PLATE"], space=0.5, throw=0.65),
 "SPACE - Cathedral Freeze":  dict(route=R["SPACE"], vtype=V["CATHEDRAL"], wash=0.9, space=0.85, throw=0.6),
 "SPACE - Spring Splash":     dict(route=R["SPACE"], vtype=V["SPRING"], space=0.45, throw=0.7, drive=0.3),
 "SPACE - Shimmer Heaven":    dict(shim=1, shamt=0.7, vtype=V["HALL"], space=0.8, throw=0.6),
 "SPACE - Lo-Fi Plate":       dict(route=R["SPACE"], vtype=V["LOFI"], space=0.55, throw=0.7, color=0.25),
 # ---- GLUE
 "GLUE - ALPHA Pumping":      dict(glue=0.7, gmodel=G["ALPHA"], throw=0.65, duck=0.4, space=0.6),
 "GLUE - 670 Warm Tails":     dict(glue=0.5, gmodel=G["670"], throw=0.6, space=0.6, color=0.35),
 # ---- SEND: the classic throw bus (dry untouched, effects on top). Automate THROW / the throws.
 "SEND - Vocal Dub Throw":    dict(mode=0, throw=0.6, duck=0.5, route=R["SERIES"], time=T["1/4"], space=0.65, color=0.35, hp=160),
 "SEND - Last Word Echo":     dict(mode=0, throw=0.6, duck=0.45, route=R["DELAY"], time=T["1/4"], space=0.6, hp=160),
 "SEND - 808 Kept Dry":       dict(mode=0, throw=0.6, duck=0.3, hp=250, space=0.5),
 "SEND - Telephone Throw":    dict(mode=0, throw=0.65, hp=500, lp=3500, drive=0.5, duck=0.4, time=T["1/8D"], space=0.55),
}
def enc(k, v):
    if k in BOOLS: return {"bool": bool(v)}
    if k in INTS: return {"i32": int(v)}
    return {"f32": float(v)}
out = pathlib.Path(__file__).parent / "presets-v2"
out.mkdir(exist_ok=True)
for name, d in P.items():
    d.setdefault("mode", 1)
    (out / f"{name}.awkp").write_text(json.dumps({"fields": {}, "params": {k: enc(k, v) for k, v in sorted(d.items())}, "version": "0.2.0"}, indent=2))
print(len(P), "presets ->", out)
