import { useRef, useState, useEffect } from "react"
import { Icon } from "./Icon"
import { SearchField } from "./SearchField"
import { Add01Icon, ArrowRight01Icon } from "@hugeicons/core-free-icons"
import { Media } from "./Composer"
import { usePlaybackShortcut } from "./usePlaybackShortcut"
import type { Asset } from "./prompt"
import type { Video } from "./library"

const played = new WeakSet<object>()
type Word = { text: string; start: number; end: number }
function phrases(words: Word[]) {
  const groups: Word[][] = []
  for (const w of words) {
    const group = groups.at(-1)
    if (!group || group.length >= 12 || /[.!?]$/.test(group.at(-1)!.text))
      groups.push([w])
    else group.push(w)
  }
  return groups.map((g) => ({
    text: g.map((w) => w.text).join(" "),
    start: g[0].start,
    end: g.at(-1)!.end,
  }))
}
export function Source({
  asset,
  locked,
  onEdit,
  video,
  attach,
  cue,
}: {
  cue?: { start: number; end: number }
  locked: boolean
  onEdit: (patch: Partial<Video>) => void
  asset: Asset
  video: Video
  attach: (a: Asset) => void
}) {
  const [raw, set] = useState<Word[]>([])
  const words = phrases(raw)
  const [selecting, mode] = useState(false)
  const [selection, select] = useState<number[]>([])
  const [editing, edit] = useState(false)
  const first = raw[Math.min(...selection)],
    last = raw[Math.max(...selection)]
  async function cut(action: "insert" | "remove") {
    if (!first || !last) return
    player()?.pause()
    edit(true)
    warn("")
    try {
      const { preview } = await window.chop.timeline(video.id, {
        revision: (video.revision ?? video.generated)!,
        transcript: { media, start: first.start, end: last.end, mode: action },
      })
      onEdit(preview)
    } catch (e) {
      warn(String(e).split("Error: ").at(-1) || "Can’t edit this range.")
    } finally {
      edit(false)
    }
  }
  const [modelProgress, setModelProgress] = useState<number | null>(null)
  const [busy, working] = useState(false)
  const [error, warn] = useState("")
  const [filter, search] = useState("")
  const screen = useRef<HTMLDivElement>(null)
  function player() {
    return screen.current?.querySelector<HTMLMediaElement>("video,audio")
  }
  usePlaybackShortcut(player, (el) => {
    if (el.paused) void el.play().catch(() => {})
    else el.pause()
  })
  const speech = asset.hasAudio || asset.mime?.startsWith("audio")
  const media = asset.media!
  useEffect(
    () => () => {
      void window.chop.stopSpeech(video.id)
    },
    [video.id]
  )
  useEffect(() => {
    if (!cue || played.has(cue)) return
    const el = player()
    if (!el) return
    function begin() {
      if (!el || played.has(cue!)) return
      played.add(cue!)
      el.currentTime = cue!.start
      void el.play().catch(() => {})
    }
    function stop() {
      if (el && cue!.end > cue!.start && el.currentTime >= cue!.end) {
        el.pause()
        cleanup()
      }
    }
    function cleanup() {
      el?.removeEventListener("loadedmetadata", begin)
      el?.removeEventListener("timeupdate", stop)
      el?.removeEventListener("pause", cleanup)
    }
    el.addEventListener("timeupdate", stop)
    el.addEventListener("pause", cleanup)
    if (el.readyState) begin()
    else el.addEventListener("loadedmetadata", begin)
    return cleanup
  }, [cue])
  const stopPreview = useRef<() => void>(() => {})
  useEffect(() => () => stopPreview.current(), [])
  function play(t: number, until?: number) {
    stopPreview.current()
    const el = player()
    if (el) {
      el.currentTime = t
      if (until != null) {
        const stop = () => {
          if (el.currentTime >= until) el.pause()
        }
        const cleanup = () => {
          el.removeEventListener("timeupdate", stop)
          el.removeEventListener("pause", cleanup)
        }
        el.addEventListener("timeupdate", stop)
        el.addEventListener("pause", cleanup)
        stopPreview.current = cleanup
      }
      void el.play().catch((e) => {
        if (e.name !== "AbortError") warn("Couldn’t play the source.")
      })
    }
  }
  async function transcribe() {
    if (busy) {
      await window.chop.stopSpeech(video.id)
      return
    }
    working(true)
    warn("")
    try {
      const transcript = await window.chop.transcribe(
        video.id,
        media,
        setModelProgress
      )
      if (transcript.length) set(transcript)
    } catch {
      warn(
        "Couldn’t transcribe this clip. Check for English speech and an internet connection for the first download, then try again."
      )
    } finally {
      setModelProgress(null)
      working(false)
    }
  }
  return (
    <>
      <div className="source-heading">
        <small title={asset.name}>Original · {asset.name}</small>
        {asset.mime && /^(audio|video)\//.test(asset.mime) && (
          <button
            className="pill source-comment"
            data-command="Comment on original"
            onClick={() => {
              const el = player()
              if (!el) return
              el.pause()
              const start = el.currentTime
              attach({
                id: crypto.randomUUID(),
                reference: false,
                name: asset.name + " · " + start.toFixed(1) + "s",
                note: "",
                range: { start, end: start, source: media },
              })
            }}
          >
            <Icon icon={Add01Icon} size={14} strokeWidth={2.3} />
            Comment here
          </button>
        )}
        {speech && !words.length && (
          <button
            className="pill"
            title="Transcribe English on this Mac. The first use downloads a 488 MB speech model."
            data-command={busy ? "Cancel transcription" : "Transcribe locally"}
            onClick={transcribe}
          >
            {busy ? "Transcribing… Cancel" : "Transcribe locally"}
          </button>
        )}
      </div>
      <div className="source-screen" ref={screen}>
        <Media asset={asset} player />
      </div>
      <div className="speech">
        {modelProgress !== null && (
          <small role="status">
            Downloading speech model · {modelProgress}%
          </small>
        )}
        {error && <small>{error}</small>}
        {words.length > 0 && (
          <details open>
            <summary>
              <Icon icon={ArrowRight01Icon} size={14} strokeWidth={2} />{" "}
              Transcript · {asset.name}
            </summary>
            <div className="word-actions">
              <button
                className="pill"
                aria-pressed={selecting}
                onClick={() => {
                  mode(!selecting)
                  select([])
                  warn("")
                }}
              >
                {selecting ? "Done" : "Edit by word"}
              </button>
              {selecting && (
                <>
                  <button
                    className="pill"
                    disabled={!first || editing}
                    onClick={() => play(first.start, last.end)}
                  >
                    Preview
                  </button>
                  <button
                    className="pill"
                    disabled={!first || editing || locked}
                    onClick={() => cut("insert")}
                  >
                    Append
                  </button>
                  <button
                    className="pill"
                    disabled={!first || editing || locked || !video.duration}
                    onClick={() => cut("remove")}
                  >
                    Cut out
                  </button>
                </>
              )}
            </div>
            {selecting ? (
              <>
                <small>Choose the first and last word.</small>
                <div className="speech-lines word-list">
                  {raw.map((w, i) => (
                    <button
                      key={i}
                      aria-pressed={
                        i >= Math.min(...selection) &&
                        i <= Math.max(...selection)
                      }
                      onClick={() => {
                        select(selection.length === 1 ? [selection[0], i] : [i])
                        const el = player()
                        if (el) {
                          el.pause()
                          el.currentTime = w.start
                        }
                      }}
                    >
                      {w.text}
                    </button>
                  ))}
                </div>
              </>
            ) : (
              <>
                <SearchField
                  placeholder="Find a line"
                  command="Search transcript"
                  value={filter}
                  onChange={search}
                />
                <div className="speech-lines scroll-fade">
                  {words
                    .filter((w) =>
                      w.text.toLowerCase().includes(filter.toLowerCase())
                    )
                    .map((w, i) => (
                      <div key={i} className="line">
                        <button onClick={() => play(w.start)}>
                          <small>{w.start.toFixed(1)}s</small> {w.text}
                        </button>
                        <button
                          title="Use this quote in the prompt"
                          onClick={() =>
                            attach({
                              id: crypto.randomUUID(),
                              reference: false,
                              name:
                                asset.name + " · " + w.start.toFixed(1) + "s",
                              note: w.text,
                              range: {
                                start: w.start,
                                end: w.end,
                                source: media,
                              },
                            })
                          }
                        >
                          <Icon icon={Add01Icon} strokeWidth={2.3} size={15} />
                        </button>
                      </div>
                    ))}
                </div>
              </>
            )}
          </details>
        )}
      </div>
    </>
  )
}
