import { useEffectEvent, useLayoutEffect, useRef } from "react"

// HyperFrames throttles timeupdate to roughly 100 ms. Animate just the cursor
// between samples. Seeks, edits and split points still use the player's clock.
export function usePlayhead(
  time: number,
  playing: boolean,
  speed: number,
  duration: number,
  paint: (seconds: number) => void
) {
  const draw = useEffectEvent(paint)
  const clock = useRef({ sample: time, received: 0, shown: time, last: 0 })
  useLayoutEffect(() => {
    const now = performance.now()
    const state = clock.current
    if (!playing || !state.last || Math.abs(time - state.shown) > 0.3) {
      state.shown = time
      state.last = playing ? now : 0
    }
    state.received = now
    state.sample = time
  }, [time, playing, speed, duration])

  // Repaint immediately on resize or zoom, including while paused.
  useLayoutEffect(() => draw(clock.current.shown))
  useLayoutEffect(() => {
    if (!playing) return
    let frame: number
    function tick(now: number) {
      const state = clock.current
      const elapsed = Math.max(0, now - state.last) / 1000
      const age = Math.max(0, now - state.received) / 1000
      // Absorb small timing corrections over several frames and stop leading
      // the player if it stalls instead of drifting through the rest of the cut.
      const target = state.sample + Math.min(age, 0.22) * speed
      const prediction = state.shown + elapsed * speed
      const correction = (target - prediction) * Math.min(1, elapsed * 8)
      state.shown = Math.min(
        duration,
        Math.max(
          state.shown,
          Math.min(state.sample + 0.22 * speed, prediction + correction)
        )
      )
      state.last = now
      draw(state.shown)
      frame = requestAnimationFrame(tick)
    }
    frame = requestAnimationFrame(tick)
    return () => cancelAnimationFrame(frame)
  }, [playing, speed, duration])
}
