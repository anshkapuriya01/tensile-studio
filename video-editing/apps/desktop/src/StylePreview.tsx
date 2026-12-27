import { Icon } from "./Icon"
import { PaintbrushIcon } from "@hugeicons/core-free-icons"
import { useState, useSyncExternalStore, type CSSProperties } from "react"
import { samples, type Style } from "./prompt"
import type { PreviewAgent } from "./library"

const listeners = new Set<() => void>()
const progress = new Map<string, string>()
function subscribe(listener: () => void) {
  listeners.add(listener)
  return () => {
    listeners.delete(listener)
  }
}
function notify() {
  listeners.forEach((fn) => fn())
}

// This task survives dismissing the editor and navigating back to the prompt.
export async function illustrate(style: Style, agent: PreviewAgent) {
  const { id, version } = style
  if (!id || !version) return
  progress.set(version, "Creating preview…")
  notify()
  try {
    const svg = await window.chop.illustrate(id, version, agent)
    // Decode as an isolated image. Never insert the agent's markup into the DOM.
    const image = new Image()
    image.src = "data:image/svg+xml;charset=utf-8," + encodeURIComponent(svg)
    await image.decode()
    const canvas = document.createElement("canvas")
    canvas.width = 640
    canvas.height = 360
    canvas.getContext("2d")!.drawImage(image, 0, 0, 640, 360)
    const cover = await window.chop.saveArtwork(
      id,
      version,
      canvas.toDataURL("image/png")
    )
    const index = samples.findIndex((s) => s.version === version)
    if (index >= 0) samples[index] = { ...style, cover }
    progress.delete(version)
  } catch {
    progress.set(version, "Preview unavailable · Edit to retry")
  }
  notify()
}

export function StylePreview({
  style,
  compact = false,
  animate = false,
}: {
  style: Style
  compact?: boolean
  animate?: boolean
}) {
  const [failed, fail] = useState("")
  const status = useSyncExternalStore(subscribe, () =>
    progress.get(style.version || "")
  )
  const current =
    style.version && !style.proposal
      ? samples.find((s) => s.version === style.version) || style
      : style
  const { cover, id } = current
  const asset = current.assets?.find((a) =>
    cover ? a.media === cover : /^(image|video)\//.test(a.mime || "")
  )
  const movie =
    animate &&
    current.assets?.find(
      (a) => a.mime?.startsWith("video/") && (a.media || a.src)
    )
  const motionSrc =
    movie &&
    (movie.src ||
      (id && movie.media ? "chop://styles/" + id + "/" + movie.media : ""))
  const media = cover || asset?.media
  if (status && !compact)
    return (
      <span className="preview-status" role="status">
        {status}
      </span>
    )
  const src =
    asset?.src ||
    (id && media && media !== "none" ? "chop://styles/" + id + "/" + media : "")
  const overlay =
    motionSrc && motionSrc !== failed ? (
      <video
        key={motionSrc}
        muted
        autoPlay
        loop
        playsInline
        className="motion-demo"
        src={motionSrc}
        onError={() => fail(motionSrc)}
      />
    ) : null
  if (!src || failed === src) {
    return (
      <span
        className={compact ? "pick-symbol style-symbol" : "style-symbol"}
        aria-hidden
      >
        <Icon icon={PaintbrushIcon} size={compact ? 17 : 22} />
        {overlay}
      </span>
    )
  }
  return (
    <span
      className={compact ? "pick-art" : "style-cover"}
      aria-hidden
      style={
        !compact &&
        asset?.mime?.startsWith("image/") &&
        src.startsWith("chop://")
          ? ({ "--still": "url(" + JSON.stringify(src) + ")" } as CSSProperties)
          : undefined
      }
    >
      {asset?.mime?.startsWith("video/") ? (
        <video
          muted
          preload="metadata"
          playsInline
          src={src + "#t=0.05"}
          onError={() => fail(src)}
        />
      ) : (
        <img alt="" loading="lazy" src={src} onError={() => fail(src)} />
      )}
      {overlay}
    </span>
  )
}

export function CaptionPreview({
  sample,
  look,
}: {
  sample: string
  look?: Record<string, string>
}) {
  return (
    <span
      className="look-preview"
      style={{ ...look, fontSize: 18, lineHeight: 1.3 }}
    >
      {sample}
    </span>
  )
}
