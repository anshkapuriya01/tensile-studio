import { actionFor, useBindings } from "./keybindings"
import {
  useLayoutEffect,
  useEffectEvent,
  useEffect,
  useState,
  useContext,
  useRef,
  type PointerEvent,
} from "react"
import { Icon } from "./Icon"
import {
  Add01Icon,
  Cancel01Icon,
  CursorRectangleSelectionIcon,
  FullScreenIcon,
  FitToScreenIcon,
  PlayIcon,
  Film01Icon,
  PauseIcon,
  VolumeHighIcon,
  VolumeOffIcon,
} from "@hugeicons/core-free-icons"
import type { Progress, Video } from "./library"
import type { Asset } from "./prompt"
import "./review.css"
import { TimelineEditor } from "./TimelineEditor"
import { WorkspacePage } from "./WorkspacePage"
import { ManageStyles } from "./Styles"
import { usePlayhead } from "./usePlayhead"
import { usePlaybackShortcut } from "./usePlaybackShortcut"
const positions = new Map<string, number>()
const selections = new Map<string, number[]>()
const handled = new WeakSet<PlaybackRequest>()
export type PlaybackRequest = {
  start: number
  end: number
  revision?: string
}

export type Effects = {
  speed: number
  gain: number
  muted: boolean
  fadeIn: number
  fadeOut: number
  brightness: number
  contrast: number
  saturation: number
  enter: number
  exit: number
  zoom: number
  zoomEnd: number
  transition: string
  keyframes: { at: number; zoom: number }[]
}
export type Clip = {
  effects?: Effects
  typography?: { size: number; font: string; color: string; weight: string }
  hasAudio?: boolean
  sourceLength?: number
  sourceIn: number
  kind: "video" | "audio" | "text" | "image" | "layer"
  media?: string
  position: { x: number; y: number; scale: number } | null
  canSplit: boolean
  rate: number
  domId?: string
  all?: boolean
  id: string
  name: string
  text: string | null
  track: number
  start: number
  duration: number
  offset: number
  limit: number
}
export type Timeline = {
  revision: string
  clips: Clip[]
  canUndo: boolean
  canRedo: boolean
}
export type Operation =
  | {
      transcript: {
        media: string
        mode: "insert" | "remove"
        start: number
        end: number
      }
    }
  | { action: "moveGroup"; ids: string[]; delta: number }
  | { action: "selection"; ids: string[]; ripple: boolean }
  | { action: "effects"; id: string; values: Effects }
  | {
      action: "type"
      id: string
      values: { font: string; size: number; color: string; weight: number }
      track: boolean
    }
  | { remove: { start: number; end: number } }
  | { action: "undo" | "redo" }
  | { action: "split"; id: string; at: number }
  | { action: "delete"; id: string }
  | { action: "reorder"; id: string; otherId: string }
  | { add: { assetId?: string; start: number } }
  | Clip
export type Change = Operation & { revision: string }
const clock = (n: number) => {
  const tenths = Math.round(n * 10)
  return (
    [Math.floor(tenths / 600), Math.floor(tenths / 10) % 60]
      .map((v) => String(v).padStart(2, "0"))
      .join(":") +
    "." +
    (tenths % 10)
  )
}
const zooms = [1, 1.5, 2, 3, 4]
const percent = (zoom: number) =>
  zoom === 1 ? "Fit" : Math.round(zoom * 100) + "%"
const readable = (e: unknown) =>
  String(e).split("Error: ").at(-1) ?? "Please try again."
export function Review({
  openEditor,
  closeEditor,
  onReady,
  video,
  request,
  job,
  disabled,
  attach,
  update,
}: {
  video: Video
  openEditor: () => void
  closeEditor?: () => void
  onReady: (key: string) => void
  request?: PlaybackRequest
  job?: Progress
  disabled: boolean
  attach: (a: Asset) => void
  update: (v: Partial<Video>) => void
}) {
  const { id, width = 1920, height = 1080, duration = 0 } = video
  const bindings = useBindings()
  const frame = useRef<HTMLIFrameElement>(null)
  const revision = video.revision ?? video.generated
  const key = id + revision
  const [time, show] = useState(() => positions.get(key) || 0)
  const [playing, setPlaying] = useState(false)
  const [mute, setMute] = useState(false)
  const [speed, setSpeed] = useState(1)
  const [receipt, setReceipt] = useState<{
    current: boolean
    name: string
  } | null>(null)
  const [look, setLook] = useState<Record<string, string>>({})
  const manage = useContext(ManageStyles)
  const ready = useRef(false)
  const [loaded, setLoaded] = useState<string>()
  // A quick undo can revisit this revision before the intervening iframe
  // loads. Its replacement must report ready before we request layer bounds.
  if (loaded !== undefined && loaded !== key) setLoaded(undefined)
  const stopAt = useRef(Infinity)
  useLayoutEffect(() => {
    ready.current = false
    stopAt.current = Infinity
    keyAnchor.current = null
    anchor.current = 0
    drag.current = null
  }, [key])
  const editing = useRef<HTMLInputElement>(null)
  const [selection, setSelection] = useState(() => ({
    key,
    span: selections.get(key) || [],
    choosing: false,
  }))
  const range =
    selection.key === key ? selection.span : selections.get(key) || []
  const choosing = selection.key === key && selection.choosing
  function mark(span: number[], choosing = false) {
    setSelection({ key, span, choosing })
    selections.set(key, span)
  }
  const [panel, open] = useState("")
  const [data, setData] = useState<Timeline>()
  const [clip, pick] = useState<Clip>()
  const [missing, failed] = useState<{ revision?: string; name: string }>()
  const [error, warn] = useState("")
  const [dismissed, dismiss] = useState<Progress>()
  const [busy, setBusy] = useState(false)
  const anchor = useRef(0)
  const keyAnchor = useRef<number | null>(null)
  const at = useRef(time)
  const inEditor = !!closeEditor
  // Zoom is relative to the fitted size, so the cut keeps resizing with the
  // pane at any level. Hold the point under the pointer still while it changes.
  const [zoom, setZoom] = useState(1)
  const screenRef = useRef<HTMLDivElement>(null)
  const focus = useRef<{ x: number; y: number; left: number; top: number }>(
    null
  )
  function zoomTo(value: number, point?: { x: number; y: number }) {
    const next = Math.max(1, Math.min(4, value))
    const pane = screenRef.current
    const film = frame.current
    if (!pane || !film || next === zoom) return
    const box = film.getBoundingClientRect()
    const view = pane.getBoundingClientRect()
    const x = point
      ? point.x
      : (view.left + view.width / 2 - box.left) / box.width
    const y = point
      ? point.y
      : (view.top + view.height / 2 - box.top) / box.height
    focus.current = {
      x,
      y,
      left: box.left + x * box.width - view.left,
      top: box.top + y * box.height - view.top,
    }
    setZoom(next)
  }
  useLayoutEffect(() => {
    const pane = screenRef.current
    const film = frame.current
    const held = focus.current
    focus.current = null
    if (!pane || !film || !held) return
    const box = film.getBoundingClientRect()
    const view = pane.getBoundingClientRect()
    pane.scrollLeft += box.left + held.x * box.width - view.left - held.left
    pane.scrollTop += box.top + held.y * box.height - view.top - held.top
  }, [zoom])
  const stepZoom = (step: number) =>
    zoomTo(
      (step > 0
        ? zooms.find((z) => z > zoom + 0.01)
        : zooms.findLast((z) => z < zoom - 0.01)) ?? zoom
    )
  const pinch = useEffectEvent(
    (delta: number, point?: { x: number; y: number }) =>
      zoomTo(zoom * Math.exp(-Math.max(-50, Math.min(50, delta)) / 100), point)
  )
  const zoomKey = useEffectEvent((action: string) => {
    if (action === "zoomFit") zoomTo(1)
    else stepZoom(action === "zoomIn" ? 1 : -1)
  })
  useEffect(() => {
    const pane = screenRef.current
    if (!pane || inEditor) return
    function wheel(e: WheelEvent) {
      if (!e.ctrlKey) return
      e.preventDefault()
      pinch(e.deltaY)
    }
    pane.addEventListener("wheel", wheel, { passive: false })
    return () => pane.removeEventListener("wheel", wheel)
  }, [inEditor])
  const cursor = useRef<HTMLElement>(null)
  usePlayhead(time, playing && !inEditor, speed, duration, (seconds) => {
    if (cursor.current && duration)
      cursor.current.style.left =
        Math.min(100, (seconds / duration) * 100) + "%"
  })
  useEffect(() => {
    if (inEditor) return
    let stale = false
    window.chop
      .lastExport(id)
      .then((r) => {
        if (!stale) setReceipt(r)
      })
      .catch(() => {})
    return () => {
      stale = true
    }
  }, [id, revision, job?.exported, inEditor])
  const openCaption = useEffectEvent(
    (name: string, style: Record<string, string>, position: number) => {
      const found = data?.clips.find((c) => c.domId === name && c.text != null)
      if (!found || disabled) return
      pick(found)
      setLook({ ...style, top: position + "%" })
      open("caption")
      requestAnimationFrame(() => editing.current?.select())
    }
  )
  // Ignore playback reports queued before the latest seek.
  const sequence = useRef(0)
  const drag = useRef<{
    id: number
    from: number
    offset: number
    x: number
    edge: boolean
    selecting: boolean
  } | null>(null)
  const send = (type: string, props = {}) => {
    if (type === "seek" || type === "replay") sequence.current++
    frame.current?.contentWindow?.postMessage(
      { type, sequence: sequence.current, ...props },
      "*"
    )
  }
  function toggle() {
    if (closeEditor || playing || !hasRange) return send("toggle")
    stopAt.current = end
    send("replay", {
      time: at.current >= start && at.current < end - 0.03 ? at.current : start,
    })
  }
  usePlaybackShortcut(() => frame.current, toggle)
  const togglePlayback = useEffectEvent(toggle)
  useEffect(() => {
    function listen(event: MessageEvent) {
      if (!frame.current || event.source !== frame.current.contentWindow) return
      const { time, type } = event.data ?? {}
      // Relay only workspace shortcuts from the focused player.
      // A quick Control release can arrive before focus moves to the dialog.
      if (type === "releaseControl")
        window.dispatchEvent(new KeyboardEvent("keyup", { key: "Control" }))
      if (type === "playerKey" && document.activeElement === frame.current) {
        const { code, ctrlKey, metaKey, altKey, shiftKey, repeat } = event.data
        if (typeof code !== "string") return
        const keydown = new KeyboardEvent("keydown", {
          key: code === "Tab" ? "Tab" : "",
          code,
          ctrlKey,
          metaKey,
          altKey,
          shiftKey,
          repeat,
          bubbles: true,
          cancelable: true,
        })
        const action = actionFor(keydown, bindings)
        // The cut is sandboxed. Only forward shortcuts available on this surface.
        if (
          (ctrlKey && !metaKey && !altKey && code === "Tab") ||
          (action &&
            [
              "sidebar",
              "preview",
              "palette",
              "play",
              "rewind",
              "advance",
              "rewindFive",
              "advanceFive",
              "markIn",
              "markOut",
              "comment",
              "zoomIn",
              "zoomOut",
              "zoomFit",
            ].includes(action))
        )
          frame.current.dispatchEvent(keydown)
      }
      if (type === "pinch" && !inEditor) {
        const { delta, x, y } = event.data
        if ([delta, x, y].every(Number.isFinite)) pinch(delta, { x, y })
      }
      if (type === "caption")
        openCaption(event.data.name, event.data.look, event.data.position)
      if (type === "ready") {
        sequence.current = 0
        ready.current = true
        setLoaded(key)
        onReady(key)
        send("speed", { value: speed })
        send("mute", { value: mute })
      }
      if (type === "surface" && frame.current.getClientRects().length)
        togglePlayback()
      if (
        type === "time" &&
        (drag.current || event.data.sequence !== sequence.current)
      )
        return
      if (type === "time") setPlaying(!event.data.paused)
      if (type === "missing" && typeof event.data.name === "string")
        failed({ revision, name: event.data.name })
      if (type === "ready" && at.current > 0) {
        at.current = Math.min(duration, at.current)
        show(at.current)
        send("seek", { time: at.current })
      }
      if (type === "time" && Number.isFinite(time)) {
        if (!ready.current) return
        if (time >= stopAt.current) {
          jump(stopAt.current)
          return
        }
        show(time)
        at.current = time
        positions.set(key, time)
      }
    }
    window.addEventListener("message", listen)
    return () => window.removeEventListener("message", listen)
  }, [duration, revision, key, mute, speed, onReady, bindings, inEditor])
  useEffect(() => {
    let stale = false
    window.chop
      .timeline(id)
      .then((result) => {
        if (!stale) {
          setData(result)
          pick(result.clips[0])
        }
      })
      .catch((e) => {
        if (!stale) warn(readable(e))
      })
    return () => {
      stale = true
    }
  }, [id, revision, key])
  const playRequest = useEffectEvent((r: PlaybackRequest) => {
    if (!data || data.revision !== revision || handled.has(r)) return
    handled.add(r)
    mark([])
    // Notes retain their timestamps. Always play the current cut.
    const from = Math.max(0, Math.min(r.start, duration) - 0.6)
    at.current = from
    show(from)
    stopAt.current = r.end > r.start ? r.end + 0.65 : Infinity
    send("replay", { time: from })
  })
  useEffect(() => {
    if (closeEditor || !request || loaded !== key) return
    const timer = requestAnimationFrame(() => void playRequest(request))
    return () => cancelAnimationFrame(timer)
  }, [data, request, key, loaded, closeEditor])
  function seek(t: number) {
    stopAt.current = Infinity
    setPlaying(false)
    send("seek", { time: t })
    at.current = t
    positions.set(key, t)
    show(t)
  }
  const jump = useEffectEvent(seek)
  const markKeys = useEffectEvent(mark)
  const undoEdit = useEffectEvent((e: KeyboardEvent) => {
    if (!locked && data?.canUndo && data.revision === revision) {
      e.preventDefault()
      void commit({ revision: data.revision, action: "undo" })
    }
  })
  useEffect(() => {
    function shortcuts(e: KeyboardEvent) {
      if (
        e.defaultPrevented ||
        e.isComposing ||
        !frame.current?.getClientRects().length ||
        document.querySelector(
          ".task-page,:popover-open,.remove-confirmation"
        ) ||
        (e.target as HTMLElement).closest(
          "textarea,input,select,[contenteditable],[role=separator]"
        ) ||
        ((e.target as HTMLElement).closest("button") &&
          !(e.target as HTMLElement).closest(".review-panel"))
      )
        return
      if (e.metaKey && !e.ctrlKey && !e.altKey && e.code === "KeyZ") {
        if (!e.shiftKey && !e.repeat) undoEdit(e)
        return
      }
      const action = actionFor(e, bindings)
      const skip = { rewind: -1, advance: 1, rewindFive: -5, advanceFive: 5 }
      if (action && action in skip) {
        e.preventDefault()
        markKeys([])
        jump(
          Math.max(
            0,
            Math.min(duration, at.current + skip[action as keyof typeof skip])
          )
        )
      }
      if (!inEditor && action?.startsWith("zoom")) {
        e.preventDefault()
        zoomKey(action)
      }
      if (e.code === "Escape") {
        drag.current = null
        markKeys([])
        keyAnchor.current = null
        stopAt.current = Infinity
      }
      if (action === "markIn") {
        anchor.current = at.current
        keyAnchor.current = at.current
        markKeys([])
      }
      if (action === "markOut")
        markKeys([
          Math.min(anchor.current, at.current),
          Math.max(anchor.current, at.current),
        ])
      if (action === "comment" && !e.repeat) {
        e.preventDefault()
        frame.current
          .closest(".preview")
          ?.querySelector<HTMLButtonElement>(".comment")
          ?.click()
      }
    }
    window.addEventListener("keydown", shortcuts)
    return () => window.removeEventListener("keydown", shortcuts)
  }, [duration, bindings, inEditor])
  function position(e: PointerEvent<HTMLDivElement>) {
    const r = e.currentTarget.getBoundingClientRect()
    return ((e.clientX - r.left) / r.width) * duration
  }
  function select(e: PointerEvent<HTMLDivElement>, finish = false) {
    const grip = drag.current
    if (!grip || grip.id !== e.pointerId) return
    const now = Math.max(0, Math.min(duration, position(e) + grip.offset))
    const span =
      grip.edge || (grip.selecting && Math.abs(e.clientX - grip.x) >= 3)
    if (span && Math.abs(grip.from - now) >= 0.05)
      mark(
        [Math.min(now, grip.from), Math.max(now, grip.from)],
        !finish && grip.selecting
      )
    else if (hasRange) mark([])
    if (finish || at.current !== now) seek(now)
    if (finish) {
      keyAnchor.current = span ? grip.from : null
      drag.current = null
    }
  }
  const hasRange = range.length === 2 && range[1] - range[0] >= 0.05
  const [start = time, end = time] = hasRange ? range : []
  const stamp = clock(start) + (hasRange ? " – " + clock(end) : "")
  async function commit(change: Change, focusTime?: number) {
    if (locked || data?.revision !== change.revision) return
    setBusy(true)
    warn("")
    try {
      const { preview, selectedId } = await window.chop.timeline(id, change)
      if (closeEditor) {
        const t = Math.min(focusTime ?? at.current, preview.duration ?? 0)
        at.current = t
        show(t)
        setPlaying(false)
        positions.set(id + (preview.revision ?? video.generated), t)
      }
      update(preview)
      mark([])
      open("")
      return selectedId ?? ("id" in change ? change.id : undefined)
    } catch (e) {
      warn(readable(e))
    } finally {
      setBusy(false)
    }
  }
  const locked =
    disabled || busy || (!!closeEditor && data?.revision !== revision)
  const screen = (
    <div className="screen" ref={screenRef} data-zoomed={zoom > 1 || undefined}>
      <iframe
        ref={frame}
        style={{
          aspectRatio: width + "/" + height,
          width:
            "calc(" +
            zoom +
            " * min(100cqw, 100cqh * " +
            width +
            " / " +
            height +
            "))",
        }}
        title="Composition preview"
        sandbox="allow-scripts allow-same-origin"
        className="composition"
        key={revision}
        src={"chop://" + id + "/player.html"}
      />
    </div>
  )
  if (closeEditor) {
    const close = () => {
      if (!busy || job?.processing) closeEditor()
    }
    return (
      <WorkspacePage close={close} localEscape>
        <TimelineEditor
          video={video}
          data={data}
          locked={locked}
          processing={job?.processing}
          busy={busy}
          close={close}
          playing={playing}
          time={time}
          seek={seek}
          toggle={toggle}
          mute={mute}
          toggleMute={() => {
            setMute(!mute)
            send("mute", { value: !mute })
          }}
          commit={(change, t) => commit({ ...change, revision: revision! }, t)}
          error={
            error ||
            (missing?.revision === revision && missing
              ? "Couldn’t play " + missing.name
              : "")
          }
          dismiss={() => {
            warn("")
            failed(undefined)
          }}
          frame={frame}
          ready={loaded === key}
          speed={speed}
        >
          {duration > 0 ? screen : null}
        </TimelineEditor>
      </WorkspacePage>
    )
  }
  const liveText = data?.clips.find(
    (c) => c.text && c.start <= time && c.start + c.duration > time
  )
  return (
    <>
      <div className="cut-tools">
        <small title={width + " × " + height + " · " + clock(duration)}>
          {width + " × " + height}
        </small>
        {liveText && panel === "" && (
          <button
            title={liveText.text ?? ""}
            className="edit-caption"
            data-command="Edit caption text"
            disabled={locked}
            onClick={() => {
              send("pause")
              if (liveText.domId) send("inspect", { name: liveText.domId })
              pick(liveText)
              setLook({})
              open("caption")
              requestAnimationFrame(() => editing.current?.select())
            }}
          >
            Edit text · {liveText.text}
          </button>
        )}
        <button
          className="open-timeline"
          title={"Open Timeline Editor (" + bindings.timeline + ")"}
          aria-label="Edit timeline"
          disabled={locked}
          onClick={async () => {
            if (document.fullscreenElement) await document.exitFullscreen()
            openEditor()
          }}
        >
          <Icon icon={Film01Icon} size={15} strokeWidth={1.8} />
          <span>Edit timeline</span>
        </button>
        {job?.exporting ? (
          <button onClick={() => window.chop.stop(id)}>
            Cancel ·{" "}
            {job.waiting
              ? "Queued"
              : job.preparing
                ? "Preparing renderer…"
                : job.percent + "%"}
          </button>
        ) : (
          <button
            className="export"
            data-command="Export video"
            title="Export an MP4. Tensile Studio may download a private renderer on first use."
            disabled={locked || !!(missing && missing.revision === revision)}
            onClick={() => {
              warn("")
              window.chop.exportVideo(id).catch((e) => warn(readable(e)))
            }}
          >
            Export
          </button>
        )}
      </div>
      {screen}
      <div className="review-panel">
        <div
          className={choosing ? "scrub choosing" : "scrub"}
          role="slider"
          aria-label={choosing ? "Select feedback range" : "Video timeline"}
          aria-valuenow={Math.min(time, duration)}
          aria-valuemax={duration}
          aria-valuemin={0}
          tabIndex={0}
          aria-valuetext={stamp}
          title={
            choosing
              ? "Drag to select a range (Esc to cancel)"
              : "Drag to scrub · Shift-drag to select a range"
          }
          onContextMenu={async (e) => {
            e.preventDefault()
            if (!hasRange || !data || locked) return
            const action = await window.chop.menu([
              { label: "Remove selected time from video", id: "trim" },
            ])
            if (action === "trim")
              void commit({ revision: data.revision, remove: { start, end } })
          }}
          onKeyDown={(e) => {
            if (e.key === "Home" || e.key === "End") {
              e.preventDefault()
              keyAnchor.current = null
              mark([])
              seek(e.key === "Home" ? 0 : duration)
              return
            }
            if (!["ArrowLeft", "ArrowRight"].includes(e.key)) return
            e.preventDefault()
            const t = Math.min(
              duration,
              Math.max(0, time + (e.key === "ArrowLeft" ? -0.1 : 0.1))
            )
            if (e.shiftKey) {
              const from = keyAnchor.current ?? time
              keyAnchor.current = from
              mark([Math.min(from, t), Math.max(from, t)])
            } else {
              keyAnchor.current = null
              mark([])
            }
            seek(t)
          }}
          onPointerDown={(e) => {
            if (e.button !== 0 || drag.current || !duration) return
            e.currentTarget.setPointerCapture(e.pointerId)
            keyAnchor.current = null
            send("pause")
            const edge = (e.target as HTMLElement).dataset.edge
            const t = position(e)
            const from =
              edge === "in"
                ? end
                : edge === "out"
                  ? start
                  : Math.max(0, Math.min(duration, t))
            const selecting = choosing || e.shiftKey
            if (edge || selecting) anchor.current = from
            drag.current = {
              id: e.pointerId,
              selecting,
              x: e.clientX,
              edge: !!edge,
              from,
              offset: edge ? (edge === "in" ? start : end) - t : 0,
            }
            select(e)
          }}
          onPointerMove={(e) => select(e)}
          onPointerCancel={() => {
            drag.current = null
            seek(at.current)
          }}
          onPointerUp={(e) => select(e, true)}
          onLostPointerCapture={(e) => {
            if (drag.current?.id === e.pointerId) drag.current = null
          }}
        >
          <span
            style={{
              left: (start / duration) * 100 + "%",
              width: ((end - start) / duration) * 100 + "%",
            }}
          />
          {hasRange && (
            <>
              <div
                data-edge="in"
                style={{ left: (100 * start) / duration + "%" }}
              />
              <div
                data-edge="out"
                style={{ left: (100 * end) / duration + "%" }}
              />
            </>
          )}
          {(!hasRange ||
            (Math.abs(time - start) > 0.01 && Math.abs(time - end) > 0.01)) && (
            <b ref={cursor} />
          )}
        </div>
        <div className="review-actions">
          <button
            aria-label={playing ? "Pause" : "Play"}
            data-command={playing ? "Pause video" : "Play video"}
            data-shortcut={bindings.play}
            title={
              hasRange
                ? "Play selection"
                : "Play or pause (" + bindings.play + ")"
            }
            onClick={toggle}
          >
            <Icon
              icon={playing ? PauseIcon : PlayIcon}
              size={16}
              strokeWidth={2}
            />
          </button>
          <span>
            {hasRange ? stamp : clock(time) + " / " + clock(duration)}
          </span>
          {hasRange && (
            <button
              aria-label="Clear selection"
              data-command="Clear selection"
              onClick={() => {
                mark([])
                stopAt.current = Infinity
                keyAnchor.current = null
              }}
            >
              <Icon icon={Cancel01Icon} size={14} />
            </button>
          )}
          <div className="player-tools">
            {zoom > 1 && (
              <button
                aria-label="Fit preview"
                data-command="Fit preview"
                data-shortcut={bindings.zoomFit}
                title={"Fit preview (" + bindings.zoomFit + ")"}
                onClick={() => zoomTo(1)}
              >
                <Icon icon={FitToScreenIcon} size={16} strokeWidth={1.8} />
              </button>
            )}
            <button
              className="zoom-level"
              aria-label={"Preview zoom · " + percent(zoom)}
              aria-haspopup="menu"
              data-command="Zoom preview"
              title={
                "Zoom preview (pinch, or " +
                bindings.zoomIn +
                " and " +
                bindings.zoomOut +
                ")"
              }
              onClick={async (e) => {
                e.currentTarget.focus()
                const id = await window.chop.menu(
                  zooms.map((level) => ({
                    id: String(level),
                    label: percent(level),
                    checked: Math.abs(level - zoom) < 0.01,
                  }))
                )
                if (id) zoomTo(Number(id))
              }}
            >
              {percent(zoom)}
            </button>
            <button
              title="Playback speed"
              data-command="Change playback speed"
              onClick={async (e) => {
                e.currentTarget.focus()
                const id = await window.chop.menu(
                  [0.5, 0.75, 1, 1.25, 1.5, 2].map((rate) => ({
                    id: String(rate),
                    label: rate + "×",
                    checked: speed === rate,
                  }))
                )
                if (!id) return
                const next = Number(id)
                setSpeed(next)
                send("speed", { value: next })
              }}
            >
              {speed}×
            </button>
            <button
              aria-label={mute ? "Unmute" : "Mute"}
              data-command={mute ? "Unmute audio" : "Mute audio"}
              onClick={() => {
                setMute(!mute)
                send("mute", { value: !mute })
              }}
            >
              <Icon
                icon={mute ? VolumeOffIcon : VolumeHighIcon}
                size={16}
                strokeWidth={1.8}
              />
            </button>
            <button
              title="Full screen"
              data-command="Full screen"
              onClick={() =>
                document.fullscreenElement
                  ? document.exitFullscreen()
                  : frame.current?.closest(".preview")?.requestFullscreen()
              }
            >
              <Icon icon={FullScreenIcon} size={15} strokeWidth={2} />
            </button>
          </div>
        </div>
        <div className="feedback-actions">
          {hasRange ? (
            <small>{(end - start).toFixed(1)}s selected</small>
          ) : (
            <button
              className="select-range"
              aria-pressed={choosing}
              aria-label="Select range"
              data-command="Select range"
              title={
                choosing
                  ? "Cancel selection (Esc)"
                  : "Select a range to comment on (Shift-drag)"
              }
              onClick={() => {
                keyAnchor.current = null
                mark([], !choosing)
              }}
            >
              <Icon icon={CursorRectangleSelectionIcon} size={15} />
              {choosing ? "Drag to select" : "Select range"}
            </button>
          )}
          <button
            className="comment"
            data-command="Comment on cut"
            data-shortcut={bindings.comment}
            title={"Add timing to prompt (" + bindings.comment + ")"}
            onClick={() => {
              seek(start)
              mark([])
              keyAnchor.current = null
              if (document.fullscreenElement) void document.exitFullscreen()
              attach({
                id: crypto.randomUUID(),
                name: stamp,
                note: "",
                reference: false,
                range: { start, end, revision },
              })
            }}
          >
            <Icon icon={Add01Icon} strokeWidth={2.3} size={14} />{" "}
            {hasRange ? "Comment on range" : "Comment here"}
          </button>
        </div>
        {panel === "caption" && clip && data && (
          <form
            className="caption-form"
            onSubmit={(e) => {
              e.preventDefault()
              commit({
                ...clip,
                all: new FormData(e.currentTarget).has("all"),
                text: editing.current!.value,
                revision: data.revision,
              })
            }}
          >
            <input
              ref={editing}
              aria-label="Caption"
              defaultValue={clip.text || ""}
              key={clip.id}
              onKeyDown={(e) => {
                if (e.key === "Escape") open("")
              }}
            />
            {clip.text &&
              data.clips.filter((c) => c.text === clip.text).length > 1 && (
                <label>
                  <input type="checkbox" name="all" /> All exact matches
                </label>
              )}
            <button disabled={locked}>Apply</button>
            {Object.keys(look).length > 0 && (
              <button
                type="button"
                onClick={() =>
                  manage({
                    detail:
                      "Match the captions at " +
                      clock(clip.start) +
                      ". " +
                      Object.entries(look)
                        .map(([k, v]) => k + " " + v)
                        .join(", "),
                    look,
                    sample: clip.text || "",
                  })
                }
              >
                Save look
              </button>
            )}
            <button
              type="button"
              aria-label="Close caption editor"
              onClick={() => open("")}
            >
              <Icon icon={Cancel01Icon} size={15} />
            </button>
          </form>
        )}
        {missing && missing.revision === revision && (
          <small className="notice" role="status">
            Couldn’t play {missing.name}. Check the source file and format.
          </small>
        )}
        {receipt && !job?.exporting && (
          <div className="receipt">
            <small className="notice" title={receipt.name}>
              {receipt.current
                ? "Exported · " + receipt.name
                : "Changed since export"}
            </small>
            <button onClick={() => window.chop.lastExport(id, "play")}>
              Play file
            </button>
            <button onClick={() => window.chop.lastExport(id, "reveal")}>
              Show in Finder
            </button>
          </div>
        )}
        {(error || (job !== dismissed && job?.exportError)) && (
          <small className="notice" title={job?.exported}>
            {error || (job !== dismissed && job?.exportError)}
            <button
              onClick={() => {
                warn("")
                dismiss(job)
              }}
            >
              Dismiss
            </button>
          </small>
        )}
      </div>
    </>
  )
}
