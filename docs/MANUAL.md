# THROW FX manual

## Signal flow

```
dry ────────────────────────────────────────────────────────────► + ─► OUT ─► SAFE
 └► THROW (send) ─► tone (low cut, high cut, drive) ─► router / SCATTER ─► DELAY / SPACE ─► DUCK ─► GLUE ─► wet × MIX ─┘
```

## Macros

| Macro | What it does |
|---|---|
| **THROW** | How much new audio goes into the throw. Automate it on the last word; the tails keep going when it drops. |
| **SPACE** | Delay feedback, reverb decay and size together. |
| **TIME** | Delay time, snapped to note values (1/16 to 1/2, with triplet and dotted). Follows the host tempo. |
| **COLOR** | Dark tape (left) to bright air (right), inside the loop. |
| **CHAOS** | Depth of the random engine. |
| **DUCK** | The wet gets out of the way while the dry plays. |
| **WASH** | Freeze: feedback goes to 100 % and the filters open. |

**LOCK** keeps a macro where it is when you press **ROLL**.

## Sections

- **TONE:** low cut (keeps the bass dry), high cut (less sibilance in the repeats) and drive into the throw.
- **DELAY:** ping-pong, TIME SLEW (on: time changes glide like a pitch bend; off: they crossfade), DRIFT (tape drift on the time), and the delay vs. space balance.
- **SPACE:** type, plus shimmer interval and amount (how much of the tail is pitched and fed back).
- **CHAOS:** four random generators (WOBBLE, PAN, FILTER, SNAP). RATE sets how often each picks a new value; SMOOTH runs from hard steps (0) to slow glides (100).
- **DUCK + GLUE:** duck release (how fast the wet comes back when the dry stops), GLUE amount and model, and oversampling for GLUE.

## Router and SCATTER

The route sets the path: PARALLEL, SERIES, DELAY only or SPACE only. **SCATTER** is the chance that a new phrase takes a random path instead (DELAY, SPACE, PITCH, BOTH or REST), weighted by the sliders beside it. The scope shows which path the current phrase took.

## Throw types

The throw buttons pick a style: REV THROW (a reversed hall swell that rises into the next beat), 16TH / 8TH / 8T CHOP, and DELAY 1/16, 1/8, 3/16 and 1/4.
