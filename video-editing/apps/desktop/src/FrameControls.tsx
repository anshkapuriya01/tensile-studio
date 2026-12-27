import { useEffect, useRef, useState, type RefObject } from "react"
import type { Clip } from "./Review"

type Position = NonNullable<Clip["position"]>
type Rect = { x: number; y: number; width: number; height: number }
type Drag = {
  x: number
  y: number
  units: number
  hx: number
  hy: number
  next?: Position
}
// Keep each grab target inside the viewer, including on full-bleed footage.
function handlePoint(
  start: number,
  size: number,
  side: number,
  extent: number
) {
  const corner = side < 0 ? start : start + size
  return "clamp(10px," + (corner / extent) * 100 + "%,100% - 10px)"
}

function align(start: number, size: number, extent: number, tolerance: number) {
  for (const anchor of [0.5, 0, 1]) {
    const delta = (extent - size) * anchor - start
    if (Math.abs(delta) <= tolerance)
      return { delta, guide: anchor * 100 + "%" }
  }
  return { delta: 0 }
}

export function FrameControls({
  frame,
  name,
  position,
  width,
  height,
  snap,
  preview,
  commit,
  exit,
}: {
  frame: RefObject<HTMLIFrameElement | null>
  name: string
  position: Position
  width: number
  height: number
  snap: boolean
  preview: (next?: Position) => void
  commit: (next: Position) => Promise<string | undefined>
  exit: () => void
}) {
  const [rect, measure] = useState<Rect | null>()
  const [move, show] = useState<{
    rect: Rect
    vertical?: string
    horizontal?: string
  }>()
  const drag = useRef<Drag | null>(null)
  // The composition is sandboxed. Ask it for the actual rendered rectangle
  // after seeking, in the same pixel coordinates used by the inspector.
  useEffect(() => {
    const player = frame.current?.contentWindow
    const request = crypto.randomUUID()
    function bounds(e: MessageEvent) {
      if (
        e.source !== player ||
        e.data?.type !== "bounds" ||
        e.data.request !== request
      )
        return
      const box = e.data.rect
      measure(
        box &&
          [box.x, box.y, box.width, box.height].every(Number.isFinite) &&
          box.width > 0 &&
          box.height > 0
          ? box
          : null
      )
    }
    function escape(e: KeyboardEvent) {
      if (e.key === "Escape" && drag.current) {
        e.preventDefault()
        cancel()
      }
    }
    function cancel() {
      if (!drag.current) return
      player?.postMessage({ type: "transform", name, ...position }, "*")
      drag.current = null
      show(undefined)
      preview()
    }
    window.addEventListener("message", bounds)
    window.addEventListener("keydown", escape, true)
    player?.postMessage({ type: "measure", name, request }, "*")
    return () => {
      window.removeEventListener("message", bounds)
      window.removeEventListener("keydown", escape, true)
      cancel()
    }
  }, [frame, name, position, preview])

  function paint(p: Position) {
    frame.current?.contentWindow?.postMessage(
      { type: "transform", name, ...p },
      "*"
    )
  }
  function finish(cancelled = false) {
    if (!drag.current) return
    const { next } = drag.current
    drag.current = null
    show(undefined)
    preview()
    if (!next) return
    if (cancelled) paint(position)
    else if (
      next.x !== position.x ||
      next.y !== position.y ||
      next.scale !== position.scale
    ) {
      void commit(next).then((saved) => {
        if (!saved) paint(position)
      })
    }
  }
  const box = move?.rect ?? rect
  return (
    <div
      className="frame-plane"
      style={{
        aspectRatio: width + "/" + height,
        width: "min(100cqw, calc(100cqh * " + width + " / " + height + "))",
      }}
      onPointerDown={(e) => {
        if (e.button !== 0) return
        if (!rect || e.target === e.currentTarget) return exit()
        e.currentTarget.setPointerCapture(e.pointerId)
        const handle = (e.target as HTMLElement).dataset
        drag.current = {
          x: e.clientX,
          y: e.clientY,
          units: width / e.currentTarget.getBoundingClientRect().width,
          hx: Number(handle.x) || 0,
          hy: Number(handle.y) || 0,
        }
      }}
      onPointerMove={(e) => {
        const g = drag.current
        if (!g || !rect || !e.currentTarget.hasPointerCapture(e.pointerId))
          return
        let x = (e.clientX - g.x) * g.units,
          y = (e.clientY - g.y) * g.units
        let scale = position.scale
        let vertical, horizontal
        const w = rect.width,
          h = rect.height
        if (g.hx) {
          // Project onto the diagonal to preserve aspect ratio and pin the opposite corner.
          const factor = 1 + (g.hx * x * w + g.hy * y * h) / (w * w + h * h)
          scale = Math.max(
            0.01,
            Math.min(100, Math.round(scale * factor * 1000) / 1000)
          )
          x = (g.hx * w * (scale / position.scale - 1)) / 2
          y = (g.hy * h * (scale / position.scale - 1)) / 2
        } else if (snap && !e.altKey) {
          const a = align(rect.x + x, w, width, 5 * g.units)
          const b = align(rect.y + y, h, height, 5 * g.units)
          x += a.delta
          y += b.delta
          vertical = a.guide
          horizontal = b.guide
        }
        const next = {
          x: Math.round(position.x + x),
          y: Math.round(position.y + y),
          scale,
        }
        const ratio = scale / position.scale
        g.next = next
        show({
          vertical,
          horizontal,
          rect: {
            x: rect.x + next.x - position.x + (w * (1 - ratio)) / 2,
            y: rect.y + next.y - position.y + (h * (1 - ratio)) / 2,
            width: w * ratio,
            height: h * ratio,
          },
        })
        paint(next)
        preview(next)
      }}
      onPointerUp={() => finish()}
      onPointerCancel={() => finish(true)}
      onLostPointerCapture={() => finish(true)}
    >
      {box && rect && (
        <>
          <div
            className="frame-box"
            style={{
              left: (box.x / width) * 100 + "%",
              top: (box.y / height) * 100 + "%",
              width: (box.width / width) * 100 + "%",
              height: (box.height / height) * 100 + "%",
            }}
          />
          {[-1, 1].flatMap((x) =>
            [-1, 1].map((y) => (
              <i
                key={x + "," + y}
                data-x={x}
                data-y={y}
                style={{
                  left: handlePoint(box.x, box.width, x, width),
                  top: handlePoint(box.y, box.height, y, height),
                  cursor: x === y ? "nwse-resize" : "nesw-resize",
                }}
              />
            ))
          )}
        </>
      )}
      {rect === null && (
        <span>
          This layer has no visible bounds. Use the inspector to adjust it.
        </span>
      )}
      {move?.vertical && (
        <div className="align-x" style={{ left: move.vertical }} />
      )}
      {move?.horizontal && (
        <div className="align-y" style={{ top: move.horizontal }} />
      )}
    </div>
  )
}
