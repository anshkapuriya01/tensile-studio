#!/usr/bin/env python3
"""Generate a CSS linear() easing from a damped-spring solver.

Usage: python3 spring_linear.py <zeta> [stops]
  zeta  damping ratio, 0 < zeta < 1  (0.8 gentle ~1.5% overshoot, 0.6 snappy ~9%, 0.4 bouncy ~25%)
  stops number of samples (default 40; 30-60 is smooth enough)
The spring settles (envelope < 0.1%) exactly at the end of the animation, so set the
CSS duration to the time you want it fully at rest (500-800ms typical).
"""
import math, sys

def spring(zeta: float, n: int = 40) -> str:
    if not 0 < zeta < 1:
        raise SystemExit("zeta must be between 0 and 1 (use a cubic-bezier expo-out for no overshoot)")
    w = math.log(1000) / zeta
    wd = w * math.sqrt(1 - zeta ** 2)
    xs = []
    for i in range(n + 1):
        t = i / n
        xs.append(1 - math.exp(-zeta * w * t) * (math.cos(wd * t) + zeta * w / wd * math.sin(wd * t)))
    xs[-1] = 1.0
    fmt = lambda x: (f"{x:.3f}".rstrip("0").rstrip(".")) or "0"
    return f"/* zeta={zeta}, max={max(xs):.3f} */ linear(" + ", ".join(fmt(x) for x in xs) + ")"

if __name__ == "__main__":
    z = float(sys.argv[1]) if len(sys.argv) > 1 else 0.6
    n = int(sys.argv[2]) if len(sys.argv) > 2 else 40
    print(spring(z, n))
