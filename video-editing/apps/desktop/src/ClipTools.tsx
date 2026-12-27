import { useState, useEffect, memo } from "react"
import type { Clip, Effects, Operation } from "./Review"
import { Icon } from "./Icon"
import {
  VolumeHighIcon,
  VolumeOffIcon,
  ArrowDown01Icon,
} from "@hugeicons/core-free-icons"

const waveCache = new Map<string, Promise<number[]>>()
export const Waveform = memo(function Waveform({
  id,
  clip,
}: {
  id: string
  clip: Clip
}) {
  const [wave, setWave] = useState<number[]>([])
  const media = clip.media
  useEffect(() => {
    if (!media) return
    let live = true
    if (waveCache.size > 64) waveCache.delete(waveCache.keys().next().value!)
    if (!waveCache.has(media))
      waveCache.set(
        media,
        window.chop.peaks(id, media).catch(() => [])
      )
    void waveCache.get(media)!.then((data) => {
      if (live) setWave(data)
    })
    return () => {
      live = false
    }
  }, [id, media])
  const { effects, sourceLength } = clip
  if (!wave.length || !sourceLength || !effects) return null
  const samples = wave.length / sourceLength
  const start = clip.sourceIn * samples
  const span = clip.duration * effects.speed * samples
  const peaks = []
  for (let i = 0; i < 256; i++) {
    const t = (i / 256) * clip.duration
    const ramp = Math.min(
      1,
      effects.fadeIn ? t / effects.fadeIn : 1,
      effects.fadeOut ? (clip.duration - t) / effects.fadeOut : 1
    )
    const peak = Math.max(
      0,
      ...wave.slice(
        Math.floor(start + (i * span) / 256),
        Math.ceil(start + ((i + 1) * span) / 256)
      )
    )
    const height = effects.muted
      ? 0
      : Math.min(9, Math.sqrt(((peak * effects.gain) / 100) * ramp) * 1.8)
    peaks.push("M" + i + " " + (10 - height) + "V" + (10 + height))
  }
  return (
    <svg
      className="waveform"
      aria-hidden
      viewBox="0 0 256 20"
      preserveAspectRatio="none"
    >
      <path stroke="currentColor" d={peaks.join("")} />
    </svg>
  )
})

type Props = {
  clip: Clip
  save: (op: Operation) => Promise<string | undefined>
  videoId: string
}
function Choice({
  label,
  value,
  options,
  change,
}: {
  label: string
  value: string
  options: string[]
  change: (s: string) => void
}) {
  return (
    <button
      type="button"
      className="transform-tool"
      aria-label={label}
      onClick={async () => {
        const id = await window.chop.menu(
          options.map((name) => ({
            label: name,
            id: name,
            checked: name === value,
          }))
        )
        if (id) change(id)
      }}
    >
      {value}
      <Icon icon={ArrowDown01Icon} size={13} />
    </button>
  )
}

export function CaptionTools({ clip, save, videoId }: Props) {
  const type = clip.typography!
  const [font, setFont] = useState(
    ["system-ui", "Georgia", "Helvetica", "Arial", "Menlo"].includes(type.font)
      ? type.font
      : "system-ui"
  )
  const [weight, setWeight] = useState(
    ["400", "600", "700", "900"].includes(type.weight) ? type.weight : "700"
  )
  const [track, setTrack] = useState(false)
  const [notice, show] = useState("")
  async function exportText() {
    const format = await window.chop.menu([
      { label: "SubRip (.srt)", id: "srt" },
      { label: "WebVTT (.vtt)", id: "vtt" },
    ])
    if (!format) return
    try {
      if (await window.chop.subtitles(videoId, clip.track, format))
        show("Subtitles exported")
    } catch {
      show("Couldn’t export this track.")
    }
  }
  return (
    <form
      className="clip-tuning"
      onSubmit={(e) => {
        e.preventDefault()
        const data = new FormData(e.currentTarget)
        void save({
          action: "type",
          id: clip.id,
          values: {
            font,
            weight: Number(weight),
            color: String(data.get("color")),
            size: Number(data.get("size")),
          },
          track,
        })
      }}
    >
      <h3>Typography</h3>
      <div className="field-pair">
        <Choice
          label="Font family"
          options={["system-ui", "Georgia", "Helvetica", "Arial", "Menlo"]}
          value={font}
          change={setFont}
        />
        <Choice
          label="Font weight"
          options={["400", "600", "700", "900"]}
          value={weight}
          change={setWeight}
        />
        <label>
          Size (px)
          <input
            required
            type="number"
            min="1"
            max="1000"
            name="size"
            defaultValue={type.size || 64}
          />
        </label>
        <label>
          Text color
          <input
            type="text"
            name="color"
            pattern="#[a-fA-F0-9]{6}"
            title="Six-digit hex color"
            defaultValue={
              /^#[a-f0-9]{6}$/i.test(type.color) ? type.color : "#ffffff"
            }
          />
        </label>
      </div>
      <label className="all-track">
        <input
          type="checkbox"
          checked={track}
          onChange={(e) => setTrack(e.target.checked)}
        />
        All text on track {clip.track}
      </label>
      <button className="transform-tool">Apply style</button>
      <button type="button" className="transform-tool" onClick={exportText}>
        Export subtitles · T{clip.track}
      </button>
      {notice && <small role="status">{notice}</small>}
    </form>
  )
}

export function EffectsTools({ clip, save, time }: Props & { time: number }) {
  const e = clip.effects!
  const [muted, mute] = useState(e.muted)
  const [transition, setTransition] = useState(e.transition)
  const [keys, setKeys] = useState(e.keyframes)
  const at =
    Math.round(((time - clip.start) / clip.duration) * 1000000) / 1000000
  const [busy, working] = useState(false)
  function field(
    key: Exclude<keyof Effects, "muted" | "transition" | "keyframes">,
    label: string,
    min = 0,
    max = clip.duration * 2
  ) {
    return (
      <label>
        {label}
        <input
          type="number"
          step="any"
          required
          min={min}
          max={max}
          name={key}
          defaultValue={e[key]}
        />
      </label>
    )
  }
  return (
    <form
      className="clip-tuning"
      onSubmit={async (ev) => {
        ev.preventDefault()
        const form = new FormData(ev.currentTarget)
        const values = { ...e, muted, transition, keyframes: keys }
        for (const key of Object.keys(e) as (keyof Effects)[])
          if (
            key !== "muted" &&
            key !== "transition" &&
            key !== "keyframes" &&
            form.has(key)
          )
            values[key] = Number(form.get(key))
        working(true)
        try {
          await save({ action: "effects", id: clip.id, values })
        } finally {
          working(false)
        }
      }}
    >
      <h3>Playback</h3>
      <div className="field-pair">
        {field("speed", "Speed (×)", 0.5, 2)}
        {clip.hasAudio && field("gain", "Volume (%)", 0, 200)}
      </div>
      {clip.hasAudio && (
        <>
          <button
            type="button"
            className="transform-tool"
            aria-pressed={muted}
            onClick={() => mute(!muted)}
          >
            <Icon icon={muted ? VolumeOffIcon : VolumeHighIcon} size={15} />
            {muted ? "Unmute clip" : "Mute clip"}
          </button>
          <div className="field-pair">
            {field("fadeIn", "Fade in (s)")}
            {field("fadeOut", "Fade out (s)")}
          </div>
        </>
      )}
      {clip.kind === "video" && (
        <>
          <h3>Transition</h3>
          <Choice
            label="Fade through"
            options={["Black", "White", "Warm"]}
            value={transition}
            change={setTransition}
          />
          <div className="field-pair">
            {field("enter", "In (s)")}
            {field("exit", "Out (s)")}
          </div>
          <h3>Zoom keyframes</h3>
          <div className="field-pair">
            {field("zoom", "Start (%)", 100, 300)}
            {field("zoomEnd", "End (%)", 100, 300)}
          </div>
          {keys.map((k) => (
            <div className="field-pair" key={k.at}>
              <label>
                {(k.at * clip.duration).toFixed(2)}s (%)
                <input
                  required
                  type="number"
                  min={100}
                  max={300}
                  value={k.zoom || ""}
                  onChange={(ev) =>
                    setKeys(
                      keys.map((point) =>
                        point === k
                          ? { ...k, zoom: Number(ev.target.value) }
                          : point
                      )
                    )
                  }
                />
              </label>
              <button
                type="button"
                onClick={() => setKeys(keys.filter((point) => point !== k))}
              >
                Remove
              </button>
            </div>
          ))}
          <button
            type="button"
            className="transform-tool"
            disabled={
              at <= 0 ||
              at >= 1 ||
              keys.length >= 12 ||
              keys.some((k) => Math.abs(k.at - at) * clip.duration < 1 / 30)
            }
            onClick={() =>
              setKeys([...keys, { at, zoom: 110 }].sort((a, b) => a.at - b.at))
            }
          >
            Add at playhead
          </button>
          <h3>Color</h3>
          <div className="field-pair">
            {field("brightness", "Brightness", -100, 100)}
            {field("contrast", "Contrast (%)", 0, 200)}
            {field("saturation", "Saturation (%)", 0, 300)}
          </div>
        </>
      )}
      <button className="transform-tool" disabled={busy}>
        {busy ? "Processing…" : "Apply adjustments"}
      </button>
      <small>
        Processes a local copy. Speed changes the clip length and leaves other
        clips in place.
      </small>
    </form>
  )
}
