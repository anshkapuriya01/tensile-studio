#!/usr/bin/env python3
"""easing: CSS timing functions for curves cubic-bezier() can't draw (spring, bounce, elastic), as linear().

  python3 easing.py spring [--stiffness 170] [--damping 26] [--mass 1]   -> linear(...) + the duration it needs
  python3 easing.py bounce                                               -> ease-out-bounce as linear(...)
  python3 easing.py elastic [--amplitude 1] [--period 0.3]               -> ease-out-elastic as linear(...)
  python3 easing.py all                                                  -> CSS custom properties for all of them

Points are reduced to the fewest that stay within 0.002 of the true curve.
"""
import argparse
import math


def spring(stiffness=170.0, damping=26.0, mass=1.0, velocity=0.0):
    """Damped spring from 0 to 1. Returns (function of t in 0..1, settle duration in seconds)."""
    w0 = math.sqrt(stiffness / mass)
    zeta = damping / (2 * math.sqrt(stiffness * mass))

    def x(t):
        if zeta < 1:
            wd = w0 * math.sqrt(1 - zeta * zeta)
            return 1 - math.exp(-zeta * w0 * t) * (math.cos(wd * t) + (zeta * w0 - velocity) / wd * math.sin(wd * t))
        return 1 - math.exp(-w0 * t) * (1 + (w0 - velocity) * t)

    t, dt, still = 0.0, 1 / 600, 0.0
    while t < 10:                                            # settle: within 0.1% for 0.1 s
        t += dt
        still = still + dt if abs(x(t) - 1) < 0.001 else 0.0
        if still >= 0.1:
            break
    duration = max(0.1, t - 0.1)
    return (lambda p: x(p * duration)), duration


def bounce(p):
    n, d = 7.5625, 2.75
    if p < 1 / d:
        return n * p * p
    if p < 2 / d:
        p -= 1.5 / d
        return n * p * p + 0.75
    if p < 2.5 / d:
        p -= 2.25 / d
        return n * p * p + 0.9375
    p -= 2.625 / d
    return n * p * p + 0.984375


def elastic(amplitude=1.0, period=0.3):
    s = period / (2 * math.pi) * math.asin(1 / max(amplitude, 1))
    a = max(amplitude, 1)

    def f(p):
        if p in (0, 1):
            return float(p)
        return a * 2 ** (-10 * p) * math.sin((p - s) * (2 * math.pi) / period) + 1
    return f


def to_linear(f, samples=400, tolerance=0.002):
    pts = [(i / samples, f(i / samples)) for i in range(samples + 1)]
    pts[0], pts[-1] = (0.0, 0.0), (1.0, 1.0)                  # start at rest, land exactly on the target

    def simplify(a, b):                                       # Ramer-Douglas-Peucker on y error
        (x0, y0), (x1, y1) = pts[a], pts[b]
        worst, idx = 0.0, None
        for i in range(a + 1, b):
            x, y = pts[i]
            yl = y0 + (y1 - y0) * (x - x0) / (x1 - x0)
            if abs(y - yl) > worst:
                worst, idx = abs(y - yl), i
        if idx is None or worst <= tolerance:
            return [a, b]
        left = simplify(a, idx)
        return left[:-1] + simplify(idx, b)

    keep = simplify(0, samples)
    parts = []
    for i in keep:
        x, y = pts[i]
        y = round(y, 4)
        parts.append(f"{y:g}" if i in (0, samples) else f"{y:g} {round(x * 100, 2):g}%")
    return "linear(" + ", ".join(parts) + ")"


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("kind", choices=["spring", "bounce", "elastic", "all"])
    ap.add_argument("--stiffness", type=float, default=170)
    ap.add_argument("--damping", type=float, default=26)
    ap.add_argument("--mass", type=float, default=1)
    ap.add_argument("--amplitude", type=float, default=1)
    ap.add_argument("--period", type=float, default=0.3)
    a = ap.parse_args()
    if a.kind == "spring":
        f, d = spring(a.stiffness, a.damping, a.mass)
        print(f"/* duration: {round(d * 1000)}ms */\n{to_linear(f)}")
    elif a.kind == "bounce":
        print(to_linear(bounce))
    elif a.kind == "elastic":
        print(to_linear(elastic(a.amplitude, a.period)))
    else:
        out = [":root {"]
        for name, (k, c) in {"spring-smooth": (170, 26), "spring-snappy": (300, 30), "spring-bouncy": (220, 14)}.items():
            f, d = spring(k, c)
            out.append(f"  --{name}: {to_linear(f)}; /* stiffness {k}, damping {c}: {round(d * 1000)}ms */")
            out.append(f"  --{name}-duration: {round(d * 1000)}ms;")
        out.append(f"  --ease-out-bounce: {to_linear(bounce)};")
        out.append(f"  --ease-out-elastic: {to_linear(elastic())};")
        out.append("}")
        print("\n".join(out))


if __name__ == "__main__":
    main()
