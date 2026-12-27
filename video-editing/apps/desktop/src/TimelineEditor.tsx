import { actionFor, useBindings } from "./keybindings"
import {
  useEffect,
  useEffectEvent,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  type PointerEvent,
  type ReactNode,
  type RefObject,
} from "react"
import {
  Add01Icon,
  ArrowLeft01Icon,
  ArrowRight01Icon,
  BoundingBoxIcon,
  Cancel01Icon,
  Delete02Icon,
  Film01Icon,
  Image01Icon,
  Layers01Icon,
  Magnet01Icon,
  MusicNote01Icon,
  PauseIcon,
  PlayIcon,
  PreviousIcon,
  NextIcon,
  RedoIcon,
  ScissorIcon,
  TextIcon,
  UndoIcon,
  VolumeHighIcon,
  VolumeOffIcon,
  ZoomInIcon,
  ZoomOutIcon,
} from "@hugeicons/core-free-icons"
import { createPortal } from "react-dom"
import { EditorDivider, useEditorLayout } from "./EditorDivider"
import { FrameControls } from "./FrameControls"
import { usePlayhead } from "./usePlayhead"
import { Icon } from "./Icon"
import { allMessages, type Video } from "./library"
import type { Clip, Operation, Timeline } from "./Review"
import { EffectsTools, CaptionTools, Waveform } from "./ClipTools"
import "./timeline.css"

const symbols = {
  video: Film01Icon,
  image: Image01Icon,
  audio: MusicNote01Icon,
  text: TextIcon,
  layer: Layers01Icon,
}
const clamp = (n: number, min: number, max: number) =>
  Math.max(min, Math.min(max, n))
const round = (n: number) => Number(n.toFixed(6))
const end = (clip: Clip) => round(clip.start + clip.duration)
// Clip times persist to six decimals. Compare the player on the same grid
// so frame 35 (35/30 seconds) is inside a clip starting at 1.166667.
const containsTime = (clip: Clip, t: number) =>
  round(t) >= clip.start && round(t) < end(clip)
// The preview displays frames at 30 fps. Seek to the first frame inside a
// fractional in-point, keeping the authored timing precise.
const firstFrame = (t: number) => Math.ceil(t * 30 - 0.00001) / 30
const stamp = (time: number) => {
  const ms = Math.round(time * 1000)
  return (
    String(Math.floor(ms / 60000)).padStart(2, "0") +
    ":" +
    ((ms % 60000) / 1000).toFixed(3).padStart(6, "0")
  )
}
type Save = (op: Operation, focusTime?: number) => Promise<string | undefined>

// Allow overlaps in an authored composition without making either clip unreachable.
function lanes(clips: Clip[]) {
  const rows: { track: number; clips: Clip[] }[] = []
  for (const clip of clips.toSorted(
    (a, b) => b.track - a.track || a.start - b.start
  )) {
    let row = rows.find(
      (r) =>
        r.track === clip.track && end(r.clips.at(-1)!) <= clip.start + 0.000001
    )
    if (!row) {
      row = { track: clip.track, clips: [] }
      rows.push(row)
    }
    row.clips.push(clip)
  }
  return rows
}

function Field({
  name,
  value,
  step,
  change,
}: {
  name: string
  value: string | number
  step?: number
  change: (value: string) => void
}) {
  return (
    <label>
      {name}
      <input
        key={value}
        type={step ? "number" : "text"}
        step={step}
        defaultValue={value}
        onFocus={(e) => e.currentTarget.select()}
        onKeyDown={(e) => {
          if (e.nativeEvent.isComposing) return
          if (e.key === "Escape" || e.key === "Enter") {
            e.preventDefault()
            if (e.key === "Escape") e.currentTarget.value = String(value)
            e.currentTarget.blur()
          }
        }}
        onBlur={(e) => {
          const next = e.currentTarget.value
          if (step && !next) e.currentTarget.value = String(value)
          else if (next !== String(value)) {
            change(next)
            e.currentTarget.value = String(value)
          }
        }}
      />
    </label>
  )
}

function Inspector({
  videoId,
  clip,
  time,
  locked,
  save,
  transforming,
  transform,
}: {
  videoId: string
  transforming: boolean
  transform: () => void
  clip: Clip
  time: number
  locked: boolean
  save: Save
}) {
  const pos = clip.position
  const adjust = (patch: Partial<Clip>) => {
    const next = { ...clip, ...patch }
    void save(
      next,
      patch.start != null || !containsTime(next, time)
        ? firstFrame(next.start)
        : time
    )
  }
  return (
    <fieldset disabled={locked} className="clip-fields">
      <h3 data-kind={clip.kind}>
        <Icon icon={symbols[clip.kind]} size={16} />
        <span title={clip.name}>{clip.name}</span>
      </h3>
      {clip.text != null && (
        <Field
          name="Text"
          value={clip.text}
          change={(text) => adjust({ text })}
        />
      )}
      <div className="field-pair">
        <Field
          name="Start (s)"
          step={0.01}
          value={clip.start}
          change={(v) => adjust({ start: +v })}
        />
        <Field
          name="Duration (s)"
          step={0.01}
          value={clip.duration}
          change={(v) => adjust({ duration: +v })}
        />
      </div>
      <div className="field-pair">
        <Field
          name="Track"
          step={1}
          value={clip.track}
          change={(v) => adjust({ track: +v })}
        />
        {["video", "audio"].includes(clip.kind) && (
          <Field
            name="Source in (s)"
            step={0.01}
            value={clip.offset}
            change={(v) => adjust({ offset: +v })}
          />
        )}
      </div>
      {pos && (
        <>
          {clip.domId && (
            <button
              className="transform-tool"
              aria-pressed={transforming}
              onClick={transform}
              title="Move and resize the selected clip in the viewer"
            >
              <Icon icon={BoundingBoxIcon} size={16} /> Transform
            </button>
          )}
          <div className="field-pair">
            <Field
              name="X (px)"
              step={1}
              value={pos.x}
              change={(v) => adjust({ position: { ...pos, x: +v } })}
            />
            <Field
              name="Y (px)"
              step={1}
              value={pos.y}
              change={(v) => adjust({ position: { ...pos, y: +v } })}
            />
          </div>
          <div className="field-pair">
            <Field
              name="Scale (%)"
              step={1}
              value={round(pos.scale * 100)}
              change={(v) => adjust({ position: { ...pos, scale: +v / 100 } })}
            />
            <button
              disabled={!pos.x && !pos.y && pos.scale === 1}
              onClick={() => adjust({ position: { x: 0, y: 0, scale: 1 } })}
            >
              Reset frame
            </button>
          </div>
        </>
      )}
      {clip.effects && (
        <EffectsTools
          time={time}
          key={JSON.stringify(clip.effects)}
          videoId={videoId}
          clip={clip}
          save={save}
        />
      )}
      {clip.typography && (
        <CaptionTools
          key={JSON.stringify(clip.typography)}
          videoId={videoId}
          clip={clip}
          save={save}
        />
      )}
      <button
        className="transform-tool"
        onClick={() =>
          void save({ action: "selection", ids: [clip.id], ripple: true })
        }
      >
        Ripple delete
      </button>
    </fieldset>
  )
}

type Grip = {
  pointer: number
  x: number
  y: number
  original: Clip
  edge?: string
  next?: Clip
}

export function TimelineEditor({
  video,
  data,
  locked,
  busy,
  processing,
  close,
  playing,
  time,
  seek,
  toggle,
  mute,
  toggleMute,
  commit,
  error,
  dismiss,
  frame,
  ready,
  speed,
  children,
}: {
  video: Video
  data?: Timeline
  locked: boolean
  busy: boolean
  processing?: boolean
  close: () => void
  playing: boolean
  time: number
  seek: (t: number) => void
  toggle: () => void
  mute: boolean
  toggleMute: () => void
  commit: Save
  error: string
  dismiss: () => void
  frame: RefObject<HTMLIFrameElement | null>
  ready: boolean
  speed: number
  children: ReactNode
}) {
  const duration = video.duration || 0
  const bindings = useBindings()
  const { inspector, timeline } = useEditorLayout()
  const [transformId, transform] = useState<string>()
  const [position, preview] = useState<Clip["position"]>()
  const clickStart = useRef<{ x: number; y: number } | null>(null)
  const cap = useRef<HTMLElement>(null)
  const line = useRef<HTMLDivElement>(null)
  // An edit can change the cut length. Only Fit should change the time scale.
  const [span, setSpan] = useState(duration)
  if (!span && duration) setSpan(duration)
  const clips = data?.clips
  const rows = useMemo(() => lanes(clips ?? []), [clips])
  const [picked, pick] = useState<string>()
  const [zoom, setZoom] = useState(1)
  const [snap, setSnap] = useState(true)
  const [draft, setDraft] = useState<Clip>()
  const drag = useRef<Grip | null>(null)
  const viewport = useRef<HTMLDivElement>(null)
  const ruler = useRef<HTMLDivElement>(null)
  const [width, resize] = useState(800)
  const selected = clips?.find((c) => c.id === picked) ?? clips?.[0]
  const [extras, multi] = useState<string[]>([])
  const group =
    clips?.filter((c) => c === selected || extras.includes(c.id)) ?? []
  function extend(c: Clip) {
    if (selected === c) return
    multi((old) =>
      old.includes(c.id) ? old.filter((id) => id !== c.id) : [...old, c.id]
    )
    transform(undefined)
  }
  const playhead = clamp(time, 0, duration)
  const transforming =
    !!selected &&
    transformId === selected.id &&
    !playing &&
    containsTime(selected, playhead)
  if (transformId && !transforming) transform(undefined)
  const onStage =
    transforming && ready && selected.domId && selected.position && !locked
  const sequence = useMemo(
    () =>
      clips
        ?.filter((c) => c.track === selected?.track)
        .sort((a, b) => a.start - b.start) ?? [],
    [clips, selected?.track]
  )
  const index = selected ? sequence.indexOf(selected) : -1
  const earlier = sequence[index - 1],
    later = sequence[index + 1]
  function swap(other: Clip) {
    if (!selected || !other) return
    void save(
      { action: "reorder", id: selected.id, otherId: other.id },
      firstFrame(
        other === earlier ? other.start : end(other) - selected.duration
      )
    )
  }
  const canSplit =
    group.length === 1 &&
    selected?.canSplit &&
    playhead >= selected.start + 0.01 &&
    playhead <= end(selected) - 0.01
  const total = span || duration || 5
  const px = (width * zoom) / total
  const trackWidth = Math.max(total, duration, draft ? end(draft) : 0) * px
  usePlayhead(playhead, playing, speed, duration, (seconds) => {
    const offset = "translate3d(" + seconds * px + "px,0,0)"
    if (cap.current) cap.current.style.transform = offset
    if (line.current) line.current.style.transform = offset
  })
  const interval =
    [
      0.01, 0.02, 0.05, 0.1, 0.2, 0.5, 1, 2, 5, 10, 15, 30, 60, 120, 300, 600,
      1200, 3600,
    ].find((n) => n * px >= 68) ?? Math.ceil(total / 10)
  const marks = Math.min(2000, Math.ceil((trackWidth - 36) / (interval * px)))
  const ticks = useMemo(
    () =>
      Array.from({ length: marks }, (_, i) => (
        <span key={i} style={{ left: i * interval * px }}>
          {stamp(i * interval).replace(/\.000$/, "")}
        </span>
      )),
    [marks, interval, px]
  )
  useLayoutEffect(() => {
    const el = viewport.current!
    const observer = new ResizeObserver(() =>
      resize(Math.max(1, el.clientWidth - 76))
    )
    observer.observe(el)
    return () => observer.disconnect()
  }, [])
  const reveal = useEffectEvent((center: boolean) => {
    const el = viewport.current!
    if (drag.current) return
    const x = playhead * px - el.scrollLeft
    if (center || x < 0 || x > width)
      el.scrollLeft = playhead * px - width * (center ? 0.5 : 0.12)
  })
  useLayoutEffect(() => reveal(true), [zoom, width])
  useLayoutEffect(() => reveal(false), [playhead, px])
  const save: Save = async (op, t) => {
    if (locked) return
    if (playing) seek(time)
    const id = await commit(op, t)
    if (id) {
      pick(id)
      multi([])
    }
    return id
  }
  function choose(c: Clip, t: number) {
    multi([])
    pick(c.id)
    seek(clamp(t, c.start, end(c)))
  }
  function add() {
    const assets = new Map(
      allMessages(video)
        .flatMap((m) => m.assets)
        .filter(
          (a) =>
            a.media &&
            !a.reference &&
            (a.mime?.startsWith("image/") ||
              (a.duration && /^(video|audio)\//.test(a.mime ?? "")))
        )
        .map((a) => [a.media, a])
    )
    void window.chop
      .menu([
        { id: "title", label: "Text" },
        ...(assets.size ? [{ label: "-" }] : []),
        ...Array.from(assets.values(), (a) => ({ id: a.id, label: a.name })),
      ])
      .then((id) => {
        if (id)
          void save({
            add: {
              assetId: id === "title" ? undefined : id,
              start: round(playhead),
            },
          })
      })
  }
  function split() {
    if (selected && canSplit)
      void save({ action: "split", id: selected.id, at: round(playhead) })
  }
  function remove(ripple = false) {
    if (selected)
      void save({ action: "selection", ids: group.map((c) => c.id), ripple })
  }
  function step(delta: number) {
    seek(clamp((Math.round(playhead * 30) + delta * 30) / 30, 0, duration))
  }
  function cancelDrag() {
    drag.current = null
    setDraft(undefined)
  }
  const shortcut = useEffectEvent((e: KeyboardEvent) => {
    if (
      e.defaultPrevented ||
      e.isComposing ||
      (e.target as Element).closest("input,textarea,[contenteditable]")
    )
      return
    const direction =
      e.code === "ArrowLeft" ? -1 : e.code === "ArrowRight" ? 1 : 0
    if (e.key === "Escape") {
      if (drag.current) cancelDrag()
      else if (group.length > 1) multi([])
      else if (transforming) transform(undefined)
      else close()
    } else if (drag.current) return
    else if (e.metaKey && e.code === "KeyA")
      multi(clips?.filter((c) => c !== selected).map((c) => c.id) ?? [])
    else if (e.metaKey && e.code === "KeyZ") {
      if (e.shiftKey ? data?.canRedo : data?.canUndo)
        void save({ action: e.shiftKey ? "redo" : "undo" })
    } else if (actionFor(e, bindings) === "split") split()
    else if (e.metaKey || e.ctrlKey) return
    else if (direction) {
      const delta = direction * (e.shiftKey ? 1 : 1 / 30)
      if (e.altKey && group.length > 1) {
        void save({
          action: "moveGroup",
          ids: group.map((c) => c.id),
          delta: round(delta),
        })
      } else if (e.altKey && selected) {
        const start = Math.max(0, round(selected.start + delta))
        if (start !== selected.start)
          void save({ ...selected, start }, firstFrame(start))
      } else step(delta)
    } else if (e.key === "Home" || e.key === "End")
      seek(e.key === "Home" ? 0 : duration)
    else if ((e.key === "Backspace" || e.key === "Delete") && !e.repeat)
      remove(e.shiftKey)
    else return
    e.preventDefault()
  })
  useEffect(() => {
    window.addEventListener("keydown", shortcut)
    return () => window.removeEventListener("keydown", shortcut)
  }, [])
  function at(x: number) {
    return clamp(
      round((x - ruler.current!.getBoundingClientRect().left) / px),
      0,
      duration
    )
  }
  function move(e: PointerEvent) {
    const g = drag.current
    if (
      !g ||
      e.pointerId !== g.pointer ||
      (!g.next &&
        Math.abs(e.clientX - g.x) < 3 &&
        Math.abs(e.clientY - g.y) < 3)
    )
      return
    const c = g.original
    const left = g.edge === "left",
      right = g.edge === "right"
    let delta = (e.clientX - g.x) / px
    if (snap && !e.altKey) {
      const ends = left ? [c.start] : right ? [end(c)] : [c.start, end(c)]
      let correction = 7 / px
      for (const point of [
        0,
        duration,
        playhead,
        ...(clips ?? []).flatMap((other) =>
          other.id === c.id ? [] : [other.start, end(other)]
        ),
      ]) {
        for (const from of ends) {
          const diff = point - from - delta
          if (Math.abs(diff) < Math.abs(correction)) correction = diff
        }
      }
      if (Math.abs(correction) < 7 / px) delta += correction
    }
    const timed = c.kind === "video" || c.kind === "audio"
    const next = { ...c }
    if (left) {
      delta = clamp(
        delta,
        Math.max(-c.start, timed ? -c.offset / c.rate : -Infinity),
        c.duration - 0.01
      )
      next.start = round(c.start + delta)
      next.duration = round(c.duration - delta)
      if (timed) next.offset = Math.max(0, round(c.offset + delta * c.rate))
    } else if (right) {
      const max = c.limit ? (c.limit - c.offset) / c.rate : Infinity
      next.duration = round(clamp(c.duration + delta, 0.01, max))
    } else {
      const lane = document
        .elementFromPoint(e.clientX, e.clientY)
        ?.closest<HTMLElement>("[data-track]")
      if (lane) next.track = Number(lane.dataset.track)
      next.start = Math.max(0, round(c.start + delta))
    }
    g.next = next
    setDraft(next)
  }
  function finish(e: PointerEvent) {
    const g = drag.current
    if (!g || e.pointerId !== g.pointer) return
    const c = g.original,
      next = g.next
    cancelDrag()
    if (
      next &&
      (next.start !== c.start ||
        next.duration !== c.duration ||
        next.track !== c.track)
    )
      void save(
        next,
        g.edge === "right"
          ? Math.max(next.start, end(next) - 1 / 30)
          : firstFrame(next.start)
      )
    else choose(c, at(e.clientX))
  }
  const focus =
    draft ?? (position && selected ? { ...selected, position } : selected)
  return (
    <div
      className="timeline-editor"
      aria-label="Timeline editor"
      role="region"
      style={{
        gridTemplateRows:
          "minmax(0, 1fr) var(--pane-gap) " + timeline.value + "px",
      }}
    >
      {createPortal(
        <div className="timeline-heading">
          <h2>Timeline</h2>
          <span>{video.title}</span>
          <button
            title="Undo (⌘Z)"
            aria-label="Undo edit"
            disabled={locked || !data?.canUndo}
            onClick={() => void save({ action: "undo" })}
          >
            <Icon icon={UndoIcon} size={17} />
          </button>
          <button
            title="Redo (⇧⌘Z)"
            aria-label="Redo edit"
            disabled={locked || !data?.canRedo}
            onClick={() => void save({ action: "redo" })}
          >
            <Icon icon={RedoIcon} size={17} />
          </button>
          {processing && (
            <button onClick={() => window.chop.stop(video.id)}>
              Stop processing
            </button>
          )}
          <button
            className="finish-edit"
            disabled={busy && !processing}
            onClick={close}
          >
            Done
          </button>
        </div>,
        document.getElementById("window-tools")!
      )}
      <div
        className="timeline-work"
        style={{
          gridTemplateColumns:
            "minmax(0, 1fr) var(--pane-gap) " + inspector.value + "px",
        }}
      >
        <div
          className="monitor"
          data-transforming={transforming}
          onPointerDown={(e) => {
            if (!duration || e.button !== 0 || transforming) return
            clickStart.current = { x: e.clientX, y: e.clientY }
            e.currentTarget.setPointerCapture(e.pointerId)
          }}
          onPointerCancel={() => {
            clickStart.current = null
          }}
          onPointerUp={(e) => {
            const start = clickStart.current
            clickStart.current = null
            if (
              start &&
              !transforming &&
              Math.hypot(e.clientX - start.x, e.clientY - start.y) < 4
            )
              toggle()
          }}
        >
          {children ?? (
            <div className="timeline-blank">
              <Icon icon={Film01Icon} size={32} />
              Add a clip or text to start your cut.
            </div>
          )}
          {onStage && (
            <FrameControls
              key={selected.id + ":" + playhead}
              frame={frame}
              name={selected.domId!}
              position={selected.position!}
              width={video.width ?? 1920}
              height={video.height ?? 1080}
              snap={snap}
              preview={preview}
              commit={(next) => save({ ...selected, position: next })}
              exit={() => transform(undefined)}
            />
          )}
        </div>
        <EditorDivider axis="vertical" pane={inspector} />
        <div className="inspector">
          {group.length > 1 ? (
            <div className="group-actions">
              <strong>{group.length} clips selected</strong>
              <button
                className="transform-tool"
                disabled={locked}
                onClick={() => remove()}
              >
                Delete selected
              </button>
              <button
                className="transform-tool"
                disabled={locked}
                onClick={() => remove(true)}
              >
                Ripple delete
              </button>
              <small>
                ⌥← and ⌥→ nudge the group. Ripple closes gaps on the selected
                track. Press Escape to clear the selection.
              </small>
            </div>
          ) : focus ? (
            <Inspector
              key={focus.id}
              videoId={video.id}
              clip={focus}
              time={playhead}
              locked={locked}
              save={save}
              transforming={transforming}
              transform={() => {
                if (transforming) return transform(undefined)
                if (playing || !containsTime(focus, playhead))
                  seek(
                    containsTime(focus, playhead)
                      ? playhead
                      : firstFrame(focus.start)
                  )
                transform(focus.id)
              }}
            />
          ) : (
            <div className="timeline-blank">
              {data
                ? "Select a clip to adjust its timing and framing."
                : error
                  ? "Couldn’t load the timeline."
                  : "Loading timeline…"}
            </div>
          )}
        </div>
      </div>
      <EditorDivider axis="horizontal" pane={timeline} />
      <div className="timeline-panel">
        <div className="timeline-tools">
          <button disabled={locked} onClick={add} title="Add at playhead">
            <Icon icon={Add01Icon} size={15} strokeWidth={2} />
            Add
          </button>
          <button
            disabled={locked || !canSplit}
            onClick={split}
            title={"Split at playhead (" + bindings.split + ")"}
          >
            <Icon icon={ScissorIcon} size={16} />
            Split
          </button>
          <button
            aria-label="Move earlier"
            title="Swap with previous clip"
            disabled={
              group.length > 1 ||
              locked ||
              !earlier ||
              !selected ||
              end(earlier) > selected.start
            }
            onClick={() => swap(earlier)}
          >
            <Icon icon={ArrowLeft01Icon} size={16} />
          </button>
          <button
            aria-label="Move later"
            title="Swap with next clip"
            disabled={
              group.length > 1 ||
              locked ||
              !later ||
              !selected ||
              end(selected) > later.start
            }
            onClick={() => swap(later)}
          >
            <Icon icon={ArrowRight01Icon} size={16} />
          </button>
          <button
            disabled={locked || !selected}
            title="Delete clip (⌫)"
            aria-label="Delete clip"
            onClick={(e) => remove(e.shiftKey)}
          >
            <Icon icon={Delete02Icon} size={16} />
          </button>
          <div className="transport">
            <button
              title="Step back (←)"
              disabled={!duration}
              onClick={() => step(-1 / 30)}
            >
              <Icon icon={PreviousIcon} size={18} strokeWidth={1.75} />
            </button>
            <button
              disabled={!duration}
              title={"Play or pause (" + bindings.play + ")"}
              aria-label={playing ? "Pause" : "Play"}
              onClick={toggle}
            >
              <Icon
                icon={playing ? PauseIcon : PlayIcon}
                size={18}
                strokeWidth={1.75}
              />
            </button>
            <button
              title="Step forward (→)"
              disabled={!duration}
              onClick={() => step(1 / 30)}
            >
              <Icon icon={NextIcon} size={18} strokeWidth={1.75} />
            </button>
            <span>
              {stamp(playhead)} <small>/ {stamp(duration)}</small>
            </span>
            <button onClick={toggleMute} aria-label={mute ? "Unmute" : "Mute"}>
              <Icon icon={mute ? VolumeOffIcon : VolumeHighIcon} size={16} />
            </button>
          </div>
          <button
            aria-label="Snap"
            title="Snap to playhead and edges (hold ⌥ to ignore)"
            aria-pressed={snap}
            onClick={() => setSnap(!snap)}
          >
            <Icon icon={Magnet01Icon} size={16} />
          </button>
          <button
            aria-label="Zoom out"
            disabled={zoom <= 1}
            onClick={() => setZoom(zoom / 2)}
          >
            <Icon icon={ZoomOutIcon} size={16} />
          </button>
          <button
            title="Fit timeline"
            onClick={() => {
              setSpan(duration)
              setZoom(1)
            }}
          >
            Fit
          </button>
          <button
            aria-label="Zoom in"
            disabled={zoom >= 128 || px >= 1500}
            onClick={() => setZoom(zoom * 2)}
          >
            <Icon icon={ZoomInIcon} size={16} />
          </button>
        </div>
        <div className="track-scroll" ref={viewport}>
          <div className="tracks" style={{ width: trackWidth + 76 }}>
            <div
              className="time-ruler"
              role="slider"
              aria-valuenow={playhead}
              aria-valuemin={0}
              aria-valuemax={duration}
              aria-label="Playhead"
              aria-valuetext={stamp(playhead)}
              tabIndex={0}
              ref={ruler}
              onPointerDown={(e) => {
                if (e.button !== 0) return
                e.currentTarget.setPointerCapture(e.pointerId)
                seek(at(e.clientX))
              }}
              onPointerMove={(e) => {
                if (e.currentTarget.hasPointerCapture(e.pointerId))
                  seek(at(e.clientX))
              }}
            >
              {ticks}
              <b ref={cap} />
            </div>
            {rows.map((row, i) => (
              <div
                className="track-lane"
                data-track={row.track}
                key={i}
                onPointerDown={(e) => {
                  if (e.button === 0 && e.target === e.currentTarget)
                    seek(at(e.clientX))
                }}
              >
                <span> T{row.track}</span>
                {row.clips.map((c) => {
                  const item = draft?.id === c.id ? draft : c
                  const moving = item === draft
                  const offset =
                    moving && c.track !== item.track
                      ? rows.findIndex((r) => r.track === item.track) - i
                      : 0
                  return (
                    <button
                      key={c.id}
                      className="track-clip"
                      data-kind={c.kind}
                      data-moving={moving}
                      aria-pressed={group.includes(c)}
                      aria-label={c.name}
                      title={
                        c.name +
                        " · " +
                        stamp(item.start) +
                        " – " +
                        stamp(end(item))
                      }
                      style={{
                        left: item.start * px,
                        width: Math.max(item.duration * px - 2, 5),
                        top: 4 + offset * 46,
                      }}
                      onPointerDown={(e) => {
                        if (e.button !== 0 || locked) return
                        if (e.metaKey || e.shiftKey) {
                          extend(c)
                          return
                        }
                        multi([])
                        e.currentTarget.setPointerCapture(e.pointerId)
                        if (playing) seek(playhead)
                        pick(c.id)
                        drag.current = {
                          pointer: e.pointerId,
                          x: e.clientX,
                          y: e.clientY,
                          edge: (e.target as HTMLElement).dataset.trim,
                          original: c,
                        }
                      }}
                      onPointerMove={move}
                      onPointerUp={finish}
                      onPointerCancel={cancelDrag}
                      onLostPointerCapture={cancelDrag}
                      onClick={(e) => {
                        if (e.detail === 0) {
                          if (e.shiftKey || e.metaKey) extend(c)
                          else choose(c, c.start)
                        }
                      }}
                    >
                      <i data-trim="left" />
                      <Icon icon={symbols[c.kind]} size={15} />
                      {c.media &&
                        c.kind === "video" &&
                        item.duration * px > 120 && (
                          <video
                            muted
                            preload="metadata"
                            src={
                              "chop://" +
                              video.id +
                              "/assets/" +
                              c.media +
                              "#t=" +
                              round(c.sourceIn + 0.01)
                            }
                          />
                        )}
                      {c.media && c.kind === "image" && (
                        <img
                          src={"chop://" + video.id + "/assets/" + c.media}
                          alt=""
                        />
                      )}
                      {item.hasAudio && item.media && (
                        <Waveform id={video.id} clip={item} />
                      )}
                      <span>{c.name}</span>
                      <small>{round(item.duration).toFixed(2)}s</small>
                      <i data-trim="right" />
                    </button>
                  )
                })}
              </div>
            ))}
            {!rows.length && (
              <div className="empty-tracks">
                {duration
                  ? "This cut has no timed clips. Add text or footage at the playhead."
                  : "No clips yet"}
              </div>
            )}
            <div className="play-line" ref={line} />
            {draft && (
              <div
                className="edit-guides"
                style={{
                  left: 58 + draft.start * px,
                  width: draft.duration * px,
                }}
              />
            )}
          </div>
        </div>
        <div className="timeline-foot">
          {error ? (
            <div role="alert">
              {error}
              <button aria-label="Dismiss error" onClick={dismiss}>
                <Icon icon={Cancel01Icon} size={14} />
              </button>
            </div>
          ) : transforming ? (
            <span>
              Drag the selection to move · Drag a corner to scale · ⌥ ignores
              snapping · Esc to finish
            </span>
          ) : draft ? (
            <span>
              {stamp(draft.start)} – {stamp(end(draft))} · Track {draft.track}
            </span>
          ) : (
            <span>
              ⇧ Click to select more · Drag to move · Trim at either edge · ⌥←
              ⌥→ to nudge
            </span>
          )}
          <span>
            {processing
              ? "Processing clip…"
              : busy
                ? "Saving…"
                : video.width + " × " + video.height}
          </span>
        </div>
      </div>
    </div>
  )
}
