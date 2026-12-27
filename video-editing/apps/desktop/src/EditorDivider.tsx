import { useEffect, useRef, useState } from "react"

export function useEditorLayout() {
  const [size, setSize] = useState(() => ({
    width: window.innerWidth,
    height: window.innerHeight,
  }))
  const [width, setWidth] = useState(() => Number(localStorage.inspectorWidth))
  const [height, setHeight] = useState(() =>
    Number(localStorage.timelineHeight)
  )
  useEffect(() => {
    const resize = () =>
      setSize({ width: window.innerWidth, height: window.innerHeight })
    window.addEventListener("resize", resize)
    const off = window.chop.onPreference((key) => {
      if (key === "layout") {
        setWidth(0)
        setHeight(0)
      }
    })
    return () => {
      window.removeEventListener("resize", resize)
      off()
    }
  }, [])
  function pane(
    key: string,
    saved: number,
    update: (n: number) => void,
    initial: number,
    min: number,
    max: number
  ) {
    const limit = (n: number) => Math.round(Math.max(min, Math.min(max, n)))
    return {
      min,
      max,
      value: limit(saved || initial),
      change: (n?: number) => {
        if (n == null) localStorage.removeItem(key)
        else localStorage.setItem(key, String(limit(n)))
        update(n == null ? 0 : limit(n))
      },
    }
  }
  return {
    inspector: pane(
      "inspectorWidth",
      width,
      setWidth,
      Math.min(288, Math.max(222, size.width * 0.21)),
      210,
      Math.min(520, size.width - 380)
    ),
    timeline: pane(
      "timelineHeight",
      height,
      setHeight,
      Math.min(350, size.height * 0.24 + 76),
      155,
      size.height - 260
    ),
  }
}

export function EditorDivider({
  axis,
  pane,
}: {
  axis: "vertical" | "horizontal"
  pane: ReturnType<typeof useEditorLayout>["timeline"]
}) {
  const vertical = axis === "vertical"
  const { min, max, value, change } = pane
  const drag = useRef<{ start: number; size: number } | null>(null)
  const label = vertical ? "Resize inspector" : "Resize timeline"
  function cancel() {
    if (drag.current) change(drag.current.size)
    drag.current = null
  }
  return (
    <div
      role="separator"
      aria-label={label}
      title={label + " · Double-click to reset"}
      aria-orientation={axis}
      aria-valuenow={value}
      aria-valuemin={min}
      aria-valuemax={max}
      tabIndex={0}
      onPointerDown={(e) => {
        if (e.button !== 0) return
        e.currentTarget.setPointerCapture(e.pointerId)
        drag.current = { start: vertical ? e.clientX : e.clientY, size: value }
      }}
      onPointerMove={(e) => {
        const d = drag.current
        if (d && e.currentTarget.hasPointerCapture(e.pointerId))
          change(d.size + d.start - (vertical ? e.clientX : e.clientY))
      }}
      onPointerUp={() => {
        drag.current = null
      }}
      onPointerCancel={cancel}
      onLostPointerCapture={cancel}
      onDoubleClick={() => change()}
      onKeyDown={(e) => {
        const step = e.shiftKey ? 40 : 10
        if (e.key === (vertical ? "ArrowLeft" : "ArrowUp")) change(value + step)
        else if (e.key === (vertical ? "ArrowRight" : "ArrowDown"))
          change(value - step)
        else if (e.key === "Home") change(min)
        else if (e.key === "End") change(max)
        else if (e.key === "Enter") change()
        else if (e.key === "Escape" && drag.current) cancel()
        else return
        e.preventDefault()
      }}
    />
  )
}
