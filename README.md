# THROW FX

**A throw bus in one plugin: send-and-forget delay and space with a controlled random engine.**

![THROW FX](docs/images/screenshot.png)

THROW FX is for vocal throws and ear candy. Automate THROW on the last word of a phrase and the tail keeps going while the dry stays untouched. Seven macros drive everything, and ROLL gives you new random settings that stay inside musical ranges.

## Features

- **Seven macros:** THROW, SPACE, TIME, COLOR, CHAOS, DUCK and WASH, each with a LOCK.
- **ROLL:** new random values for every unlocked macro, kept inside safe ranges (TIME snaps to a note value).
- **Router:** PARALLEL, SERIES, DELAY or SPACE. **SCATTER** gives each new phrase a random path.
- **8 spaces** (PLATE, ROOM, HALL, CATHEDRAL, AMBIENCE, VAULT, LO-FI, SPRING) and shimmer (+12, -12, +7).
- **GLUE** compressor on the wet bus (VISE models) and **DUCK** keyed from the dry.
- The dry signal is untouched and has no latency.
- 28 factory presets.

## Install

Windows 64-bit, VST3. Built and tested in FL Studio.

1. Download `ThrowFX-v0.1.2-win64.zip` from [Releases](../../releases/latest).
2. Copy `Throw FX.vst3` into `C:\Program Files\Common Files\VST3\`.
3. Copy the files in `presets` into `Documents\Awknode\Presets\Throw FX\` (create the folder if it doesn't exist).
4. Rescan plugins in your DAW.

## Using it

Every awk studios plugin has the same top strip: preset browser, A/B, undo/redo, power (bypass) and a global MIX. Knobs drag up and down (hold Ctrl or Shift for fine control), scroll to nudge, and double-click to reset. **SAFE** in the footer is an output limiter that keeps the plugin from going over 0 dBFS; it's on by default.

The full control reference is in the **[manual](docs/MANUAL.md)**.

## Build from source

You'll need Docker. Clone this repo next to the [nice-plug-awk](https://github.com/awknode/nice-plug-awk) framework fork, then run the build script:

```sh
git clone https://github.com/awknode/throw-fx
git clone -b awk-studios https://github.com/awknode/nice-plug-awk
cd throw-fx && ./build.sh
```

The plugin lands in `target/bundled/Throw FX.vst3`.

## License

GPL-3.0. See [LICENSE](LICENSE). Built with [nice-plug](https://codeberg.org/RustAudio/nice-plug).

---

More awk studios plugins: [VISE](https://github.com/awknode/vise) · [SALVE](https://github.com/awknode/salve) · [HOIST](https://github.com/awknode/hoist) · [KILN](https://github.com/awknode/kiln) · [PATINA](https://github.com/awknode/patina) · [CHOPSHOP](https://github.com/awknode/chopshop) · [THROWBACK](https://github.com/awknode/throwback) · [KICKNULL](https://github.com/awknode/kicknull) · [ALLEYVERB](https://github.com/awknode/alleyverb) · [WAVETAG](https://github.com/awknode/wavetag) · [dBCOMP](https://github.com/awknode/dbcomp) · [dBVOX](https://github.com/awknode/dbvox)

### Dice (random patch)
The dice button next to the preset box rolls a random patch. **Shift+click** nudges every control a little instead. **Undo** takes either back. Levels, mix, oversampling, the safety limiter and bypass are never touched, so a roll can't blast you or go silent.
