# Motion Graphs — reading curves and picking the right one

## 1. Reading a graph

```
VALUE GRAPH (where is it?)            SPEED GRAPH (how fast is it?)
1 |            ______                 v |\
  |        _.-'                          | \
  |      /'          ease-out            |  \        ease-out = spike at start,
  |    /                                 |   `.      smooth decay to 0
  |  /                                   |     `-._
0 |/________________ t                 0 |_________`--- t

1 |              ___                   v |      __
  |           .-'                         |    /  \     ease-in-out = bell;
  |         /         ease-in-out         |   /    \    peak speed in middle
  |       /                               |  /      \
0 |___.-'___________ t                  0 |_/________\_ t

1 |          /\__                      Overshoot (back / spring): value passes 1,
  |        /     `--                   returns. Speed graph crosses zero (reverses).
  |      /                             Use for: things that "land" (toggles, pills,
0 |___ /____________ t                 badges, playful UI). Keep overshoot 2–10%.
```

- Slope of the value graph = speed. The steeper the first segment, the snappier the response.
- The *tail length* (how long it spends in the last 5%) is what reads as "expensive". Expo/quint-out curves spend ~40% of the duration in the last 5% of travel.
- A kink (sudden slope change) anywhere in the value graph is a visible jerk. Speed graphs must be continuous for smooth motion; sequenced keyframes need matched tangents ("smooth" / auto-bezier keys).
- **Influence** (AE): bezier handle length as % of the segment. Premium default: start key out-influence 0–33% (leaves fast), end key in-influence 75–100% (long settle). AE "Easy Ease" = 33.33% both sides = weak, generic.
- cubic-bezier(x1, y1, x2, y2): P1 controls departure, P2 controls arrival. y1 high (≈1) = instant departure; x2 small with y2=1 = long settle. y values >1 or <0 = overshoot / anticipation.

## 2. Curve library (exact values)

Ease-out family (entrances, responses) — weakest → strongest:
| Name | cubic-bezier | GSAP |
| --- | --- | --- |
| quad-out | `0.5, 1, 0.89, 1` | `power1.out` |
| cubic-out | `0.33, 1, 0.68, 1` | `power2.out` |
| quart-out | `0.25, 1, 0.5, 1` | `power3.out` |
| quint-out | `0.22, 1, 0.36, 1` | `power4.out` |
| expo-out ★ | `0.16, 1, 0.3, 1` | `expo.out` |
| circ-out | `0, 0.55, 0.45, 1` | `circ.out` |
| Emil UI out | `0.23, 1, 0.32, 1` | — |
| Material emphasized-decelerate | `0.05, 0.7, 0.1, 1` | — |
| back-out (≈10% overshoot) | `0.34, 1.56, 0.64, 1` | `back.out(1.7)` |

Ease-in-out family (moving between two on-screen positions, morphs, page wipes):
| Name | cubic-bezier | GSAP |
| --- | --- | --- |
| cubic-in-out | `0.65, 0, 0.35, 1` | `power2.inOut` |
| quart-in-out | `0.76, 0, 0.24, 1` | `power3.inOut` |
| quint-in-out | `0.83, 0, 0.17, 1` | `power4.inOut` |
| expo-in-out ★ | `0.87, 0, 0.13, 1` | `expo.inOut` |
| circ-in-out | `0.85, 0, 0.15, 1` | `circ.inOut` |
| Emil in-out | `0.77, 0, 0.175, 1` | — |
| back-in-out | `0.68, -0.6, 0.32, 1.6` | `back.inOut(1.7)` |

Ease-in family (ONLY for things leaving the screen / exits):
| Name | cubic-bezier | GSAP |
| --- | --- | --- |
| cubic-in | `0.32, 0, 0.67, 0` | `power2.in` |
| quart-in | `0.5, 0, 0.75, 0` | `power3.in` |
| expo-in | `0.7, 0, 0.84, 0` | `expo.in` |
| Material emphasized-accelerate | `0.3, 0, 0.8, 0.15` | — |
| back-in (anticipation) | `0.36, 0, 0.66, -0.56` | `back.in(1.7)` |

Special:
- iOS sheet / drawer: `0.32, 0.72, 0, 1`
- Material standard: `0.2, 0, 0, 1`
- "Apple-ish" smooth UI: `0.25, 0.1, 0.25, 1` is just `ease` — too weak; use quart-out.

Token block to paste:
```css
:root{
  --ease-out-quart: cubic-bezier(.25,1,.5,1);
  --ease-out-expo:  cubic-bezier(.16,1,.3,1);
  --ease-in-out-quart: cubic-bezier(.76,0,.24,1);
  --ease-in-out-expo:  cubic-bezier(.87,0,.13,1);
  --ease-in-quart:  cubic-bezier(.5,0,.75,0);
  --ease-back-out:  cubic-bezier(.34,1.56,.64,1);
  --ease-drawer:    cubic-bezier(.32,.72,0,1);
}
```

Which curve when:
- Element appears / responds to the user → expo-out or quart-out.
- Element travels A→B on screen, shared-element morph, overlay wipe → expo-in-out / quart-in-out.
- Element leaves the viewport → quart-in / expo-in, shorter duration.
- Thing should feel alive / physical / was dragged → spring.
- Constant (marquee, spinner, scrubbed scroll) → linear.

## 3. Springs

Springs have no fixed curve shape — they're defined by physics, carry velocity through interruptions, and always settle naturally. Two parametrizations:

- **Perceptual (preferred):** `duration`/`visualDuration` + `bounce` (Motion), `response` + `dampingFraction` (SwiftUI), `damping` ratio (UIKit).
  - bounce 0 = critically damped (no overshoot, like a perfect expo-out)
  - 0.1–0.2 = premium UI default (barely perceptible life)
  - 0.3–0.4 = playful (toggles, likes, toasts)
  - >0.5 = cartoon; avoid in product UI
- **Physical:** stiffness (speed), damping (friction), mass (weight). Rule of thumb: raise stiffness for snappier, raise damping to kill wobble, raise mass for heavy/slow. Damping ratio ζ = damping / (2·√(stiffness·mass)); ζ≥1 no overshoot, ζ 0.7–0.85 premium, ζ≈0.5 bouncy.

Presets:
```js
// Motion
{ type: "spring", visualDuration: 0.35, bounce: 0.1 }   // UI default
{ type: "spring", visualDuration: 0.45, bounce: 0.15 }  // shared-element / layoutId
{ type: "spring", visualDuration: 0.3,  bounce: 0.35 }  // playful pop
{ type: "spring", stiffness: 400, damping: 30 }          // snappy tab pill / indicator
{ type: "spring", stiffness: 260, damping: 20 }          // classic Framer feel
// SwiftUI: .spring(response: 0.35, dampingFraction: 0.85) / .snappy / .bouncy
```

### Springs in pure CSS via `linear()` (generated from a real damped-spring solver, settle = full duration)

```css
/* ζ=0.8 — gentle, ~1.5% overshoot. Use ~500ms */
--spring-gentle: linear(0, 0.021, 0.074, 0.148, 0.234, 0.324, 0.415, 0.503, 0.584, 0.658, 0.723, 0.781, 0.83, 0.872, 0.906, 0.934, 0.957, 0.974, 0.988, 0.998, 1.005, 1.01, 1.013, 1.015, 1.015, 1.015, 1.014, 1.013, 1.012, 1.011, 1.009, 1.008, 1.007, 1.005, 1.004, 1.004, 1.003, 1.002, 1.002, 1.001, 1);
/* ζ=0.6 — snappy, ~9% overshoot. Use ~600ms */
--spring-snappy: linear(0, 0.037, 0.13, 0.256, 0.397, 0.539, 0.672, 0.789, 0.886, 0.963, 1.02, 1.059, 1.082, 1.093, 1.094, 1.089, 1.078, 1.066, 1.052, 1.039, 1.027, 1.017, 1.008, 1.001, 0.997, 0.993, 0.992, 0.991, 0.991, 0.992, 0.993, 0.994, 0.996, 0.997, 0.998, 0.999, 0.999, 1, 1, 1.001, 1);
/* ζ=0.4 — bouncy, ~25% overshoot. Playful only. Use ~800ms */
--spring-bouncy: linear(0, 0.082, 0.283, 0.536, 0.787, 0.998, 1.148, 1.231, 1.254, 1.231, 1.178, 1.114, 1.05, 0.998, 0.961, 0.941, 0.936, 0.942, 0.956, 0.972, 0.988, 1.001, 1.01, 1.015, 1.016, 1.015, 1.011, 1.007, 1.003, 1, 0.997, 0.996, 0.996, 0.996, 0.997, 0.998, 0.999, 1, 1.001, 1.001, 1);
```
Regenerate custom ones: https://linear-easing-generator.netlify.app/ or the solver below.
`linear()` support: Chrome 113+, Safari 17.2+, Firefox 112+. Fallback: declare a cubic-bezier first, `linear()` second.

```python
import math
def spring(zeta, n=40):           # settle (envelope < 0.1%) at t=1
    w = math.log(1000)/zeta; wd = w*math.sqrt(1-zeta**2)
    xs=[1-math.exp(-zeta*w*t)*(math.cos(wd*t)+zeta*w/wd*math.sin(wd*t)) for t in (i/n for i in range(n+1))]
    xs[-1]=1; return "linear("+", ".join(f"{x:.3f}".rstrip('0').rstrip('.') or '0' for x in xs)+")"
```

## 4. Classic animation principles that matter in UI

- **Anticipation:** tiny wind-up before a big move (button squishes to 0.97 before launching; card dips 4px before flying). `back.in` on the first segment or a 2-key sequence.
- **Follow-through & overlap:** parts stop at different times — child content settles 40–80ms after its container. Achieved with stagger or a slightly softer spring on children.
- **Squash & stretch:** scaleX/scaleY inversely during fast moves (blob cursors, gooey toggles). Keep volume ≈ constant: scaleX 1.15 ↔ scaleY 0.87.
- **Arcs:** natural motion travels on curves, not straight lines. Motion `transition.layout.path: arc()`, GSAP MotionPath, or animate x and y with different eases (x: power2.out, y: power2.in → arc).
- **Slow in / slow out:** the easing tables above.
- **Secondary action:** a supporting motion (icon spins as the button morphs) — always smaller and subordinate.
- **Timing = weight:** bigger/heavier elements move slower and overshoot less (Motion `mass: "auto"`).

## 5. Sequencing math

- Stagger: `delay = i * step`, step 30–80ms; for grids stagger from the click point: `delay = distance(i, origin) * k` (GSAP `stagger: { from: index | "center" | "edges", grid: "auto", amount: 0.4 }`).
- Overlap sequences instead of chaining: next tween starts at 60–70% of the previous (`"-=0.3"` / `"<0.2"` in GSAP).
- Two-phase page transition: phase A cover (expo-in, 45%) → swap content at full cover → phase B reveal (expo-out, 55%). Swap must happen while 100% covered.
- Total perceived wait: users tolerate ~1s for an editorial transition only if motion starts in <100ms after the click.
