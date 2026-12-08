# Easing curves: the full catalogue

An easing curve maps time (x, 0..1) to progress (y, 0..1).
- **Ease-in:** starts slow, ends fast (accelerates). Feels like leaving, falling, being pulled away.
- **Ease-out:** starts fast, ends slow (decelerates). Feels like arriving, responding, settling. The most
  used curve in UI because the response is immediate.
- **Ease-in-out:** slow, fast, slow. Feels like a deliberate move from A to B on screen.
- The power of the curve sets how strong that feeling is: sine (gentle) < quad < cubic < quart < quint
  < expo (dramatic). Circ is abrupt at one end. Back overshoots. Elastic wobbles. Bounce hits and rebounds.

## CSS keywords (built in, avoid for UI motion except where noted)
| Keyword | cubic-bezier | Note |
| --- | --- | --- |
| linear | (0, 0, 1, 1) | constant speed: spinners, progress, marquees, scroll-linked timelines only |
| ease | (0.25, 0.1, 0.25, 1) | the default; generic, mild |
| ease-in | (0.42, 0, 1, 1) | weak; prefer quint/cubic in |
| ease-out | (0, 0, 0.58, 1) | weak; prefer quint/expo out |
| ease-in-out | (0.42, 0, 0.58, 1) | weak; prefer cubic/quint in-out |
| steps(n, jump-start / jump-end / jump-none / jump-both) | | discrete frames: typewriter, sprites, clocks |

## Named curves (easings.net values)
| Curve | In | Out | In-out | Feel |
| --- | --- | --- | --- | --- |
| Sine | (0.12, 0, 0.39, 0) | (0.61, 1, 0.88, 1) | (0.37, 0, 0.63, 1) | gentle, breathing, ambient loops |
| Quad | (0.11, 0, 0.5, 0) | (0.5, 1, 0.89, 1) | (0.45, 0, 0.55, 1) | soft, everyday |
| Cubic | (0.32, 0, 0.67, 0) | (0.33, 1, 0.68, 1) | (0.65, 0, 0.35, 1) | clear, the safe in-out for moves |
| Quart | (0.5, 0, 0.75, 0) | (0.25, 1, 0.5, 1) | (0.76, 0, 0.24, 1) | confident, crisp |
| Quint | (0.64, 0, 0.78, 0) | (0.22, 1, 0.36, 1) | (0.83, 0, 0.17, 1) | premium, snappy start and long settle |
| Expo | (0.7, 0, 0.84, 0) | (0.16, 1, 0.3, 1) | (0.87, 0, 0.13, 1) | dramatic: hero reveals, big panels |
| Circ | (0.55, 0, 1, 0.45) | (0, 0.55, 0.45, 1) | (0.85, 0, 0.15, 1) | abrupt edge: swipes, mechanical stops |
| Back | (0.36, 0, 0.66, -0.56) | (0.34, 1.56, 0.64, 1) | (0.68, -0.6, 0.32, 1.6) | anticipation (in) or overshoot (out): playful pops |
| Elastic | - | `--ease-out-elastic` (linear()) | - | wobble: rare, for toys and celebrations |
| Bounce | - | `--ease-out-bounce` (linear()) | - | dropping onto a floor: rare, playful |
Write them as `cubic-bezier(x1, y1, x2, y2)` with the numbers above. Back and elastic go outside 0..1:
fine for transforms, but clamp for opacity and colours (they can't overshoot).

## System curves worth knowing
| Source | Name | Value |
| --- | --- | --- |
| Material 3 | emphasized | cubic-bezier(0.2, 0, 0, 1) |
| Material 3 | emphasized decelerate (enter) | cubic-bezier(0.05, 0.7, 0.1, 1) |
| Material 3 | emphasized accelerate (exit) | cubic-bezier(0.3, 0, 0.8, 0.15) |
| Material 3 | standard | cubic-bezier(0.2, 0, 0, 1) |
| Apple (SwiftUI) | .smooth / .snappy / .bouncy | springs: no bounce / small / noticeable |
| iOS sheet feel | spring | stiffness ~300, damping ~30 (`--spring-snappy`) |

## Springs
A spring is defined by physics, not a duration: stiffness (how strong the pull), damping (how fast it
stops wobbling), mass. Damping ratio = damping / (2 * sqrt(stiffness * mass)): 1 = no overshoot
(critically damped), 0.7-0.9 = a little overshoot, below 0.5 = bouncy.
| Feel | Stiffness / damping | Use |
| --- | --- | --- |
| smooth | 170 / 26 | panels, layout changes, morphs |
| snappy | 300 / 30 | sheets, drags released, toggles |
| bouncy | 220 / 14 | playful confirmation, a single hero object |
| gentle | 120 / 20 | slow ambient settle |
Springs keep the velocity of a gesture: after a drag, start the spring from the finger's speed (JS libraries
take `velocity`). In CSS use the `linear()` tokens with their paired duration.

## The same curve in each tool
| Curve | CSS | GSAP | Motion (motion.dev / Framer Motion) | SwiftUI |
| --- | --- | --- | --- | --- |
| quint out | cubic-bezier(0.22, 1, 0.36, 1) | "power4.out" | ease: [0.22, 1, 0.36, 1] | .timingCurve(0.22, 1, 0.36, 1, duration: 0.3) |
| cubic in-out | cubic-bezier(0.65, 0, 0.35, 1) | "power2.inOut" | ease: [0.65, 0, 0.35, 1] | .timingCurve(0.65, 0, 0.35, 1, duration: 0.3) |
| expo out | cubic-bezier(0.16, 1, 0.3, 1) | "expo.out" | ease: [0.16, 1, 0.3, 1] | .timingCurve(0.16, 1, 0.3, 1, duration: 0.45) |
| back out | cubic-bezier(0.34, 1.56, 0.64, 1) | "back.out(1.7)" | ease: [0.34, 1.56, 0.64, 1] | .timingCurve(0.34, 1.56, 0.64, 1, duration: 0.25) |
| spring snappy | var(--spring-snappy) 507ms | (use a spring lib) | { type: "spring", stiffness: 300, damping: 30 } | .spring(response: 0.36, dampingFraction: 0.86) |
| spring bouncy | var(--spring-bouncy) | "elastic.out(1, 0.5)" approx. | { type: "spring", stiffness: 220, damping: 14 } | .bouncy |
| linear | linear | "none" | ease: "linear" | .linear(duration:) |
| steps | steps(8, jump-end) | "steps(8)" | - | keyframes |
GSAP power names map to: power1 = quad, power2 = cubic, power3 = quart, power4 = quint. Check the project's
own rules before adding an animation library; CSS and the Web Animations API cover most UI motion.

## Web Animations API
```js
el.animate(
  [{ transform: "translateY(12px)", opacity: 0 }, { transform: "none", opacity: 1 }],
  { duration: 300, easing: "cubic-bezier(0.22, 1, 0.36, 1)", fill: "both" }
);
// Springs: pass the linear() string from tokens.css as easing, with its paired duration.
```

## Keyframes with per-segment easing
`animation-timing-function` inside a keyframe applies to the segment that starts there:
```css
@keyframes nudge {
  0%   { transform: translateX(0);   animation-timing-function: cubic-bezier(0.33, 1, 0.68, 1); }
  30%  { transform: translateX(-6px); animation-timing-function: cubic-bezier(0.65, 0, 0.35, 1); }
  65%  { transform: translateX(4px);  animation-timing-function: cubic-bezier(0.65, 0, 0.35, 1); }
  100% { transform: translateX(0); }
}
```
