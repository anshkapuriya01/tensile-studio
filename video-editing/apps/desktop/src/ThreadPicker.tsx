import { useBindings } from "./keybindings"
import { useEffect, useLayoutEffect, useRef, useState } from "react"
import {
  Add01Icon,
  AlertCircleIcon,
  Edit02Icon,
  Film01Icon,
  ArrowDown01Icon,
} from "@hugeicons/core-free-icons"
import { Icon } from "./Icon"
import { threads, type Progress, type Video } from "./library"
import { route, threadName } from "./threads"
import "./threads.css"

export function ThreadPicker({
  video,
  videos,
  threadId,
  job,
  drafts,
  draftTitle,
  open,
  create,
  rename,
  suggest,
}: {
  video: Video
  videos: Video[]
  threadId: string
  job?: Progress
  drafts: string[]
  draftTitle: (id: string) => string | undefined
  open: (route: string) => void
  create: () => void
  rename?: (id: string, title: string) => void
  suggest?: (id: string) => void
}) {
  const bindings = useBindings()
  const [editing, edit] = useState<string>()
  const strip = useRef<HTMLDivElement>(null)
  const [edges, setEdges] = useState({ before: false, after: false })
  const saved = threads(video)
  const tabs = [
    ...saved.map((t) => ({
      id: t.id,
      saved: true,
      label: threadName(t),
      draft: !!draftTitle(t.id) && t.id !== threadId,
    })),
    ...[
      ...drafts,
      // A blank new thread has no draft yet, but it is the page you are on.
      ...(saved.some((t) => t.id === threadId) || drafts.includes(threadId)
        ? []
        : [threadId]),
    ].map((id) => ({
      id,
      saved: false,
      label: draftTitle(id)?.slice(0, 54) || "New thread",
      draft: id !== threadId,
    })),
  ]
  const others = videos.flatMap((v) =>
    v === video
      ? []
      : threads(v)
          .filter((t) => t.messages.some((m) => m.targets?.includes(video.id)))
          .map((t) => ({
            id: route(v.id, t.id),
            label: threadName(t),
            sublabel: v.title,
          }))
  )
  const multiple = tabs.length > 1 || others.length > 0
  const names = tabs.map((t) => t.label).join("\n")
  function measure() {
    const el = strip.current
    if (!el) return
    const before = el.scrollLeft > 1
    const after = el.scrollLeft < el.scrollWidth - el.clientWidth - 1
    setEdges((old) =>
      old.before === before && old.after === after ? old : { before, after }
    )
  }
  // Keep the open thread in view as tabs are added, renamed or squeezed.
  useLayoutEffect(() => {
    strip.current
      ?.querySelector("[aria-current]")
      ?.scrollIntoView({ block: "nearest", inline: "nearest" })
  }, [threadId, names, multiple])
  useEffect(() => {
    const el = strip.current
    if (!el) return
    const observer = new ResizeObserver(() => {
      el.querySelector("[aria-current]")?.scrollIntoView({
        block: "nearest",
        inline: "nearest",
      })
      measure()
    })
    observer.observe(el)
    if (el.firstElementChild) observer.observe(el.firstElementChild)
    return () => observer.disconnect()
  }, [multiple])
  function state(id: string) {
    if (job?.ownerId || (job?.threadId || video.id) !== id) return
    if (job?.error && job.error !== "Stopped") return "Needs attention"
    if (job?.approval || job?.questions) return "Waiting for you"
    return job?.activity && !job.error ? "Working" : undefined
  }
  const threadActions = (id: string) => [
    { id: "rename:" + id, label: "Rename Thread…", enabled: !!rename },
    { id: "suggest:" + id, label: "Suggest a Name", enabled: !!suggest },
  ]
  function act(result: string | null) {
    if (!result) return
    if (result === "new") create()
    else if (result.startsWith("rename:")) edit(result.slice(7))
    else if (result.startsWith("suggest:")) suggest?.(result.slice(8))
    else open(result)
  }
  async function choose() {
    act(
      await window.chop.menu([
        {
          id: "new",
          label: "New Thread",
          sublabel: "Same cut and media · " + bindings.thread,
        },
        ...(saved.some((t) => t.id === threadId)
          ? threadActions(threadId)
          : []),
        { label: "-" },
        ...tabs.map((t, i) => ({
          id: route(video.id, t.id),
          label: t.label,
          sublabel: [
            !t.saved
              ? "Unsent draft"
              : i === 0
                ? "Original thread"
                : "Thread " + (i + 1),
            t.saved && t.draft && "Draft",
            state(t.id),
          ]
            .filter(Boolean)
            .join(" · "),
          checked: t.id === threadId,
        })),
        ...(others.length
          ? [
              { label: "-" },
              { label: "From other videos", enabled: false },
              ...others,
            ]
          : []),
      ])
    )
  }
  return (
    <div className="thread-picker">
      {(multiple || editing) && (
        <div
          className="thread-tabs"
          ref={strip}
          data-before={edges.before || undefined}
          data-after={edges.after || undefined}
          onScroll={measure}
          onWheel={(e) => {
            // A mouse wheel only scrolls vertically.
            if (!e.deltaX) e.currentTarget.scrollLeft += e.deltaY
          }}
        >
          <div className="thread-list" role="group" aria-label="Threads">
            {tabs.map(({ id, label, saved, draft }) => {
              const status = state(id)
              return editing === id ? (
                <input
                  key={id}
                  className="rename-thread"
                  defaultValue={label}
                  aria-label="Thread name"
                  maxLength={120}
                  autoFocus
                  onFocus={(e) => e.currentTarget.select()}
                  onKeyDown={(e) => {
                    if (e.nativeEvent.isComposing) return
                    if (e.key === "Escape") e.currentTarget.value = label
                    if (e.key === "Escape" || e.key === "Enter") {
                      e.preventDefault()
                      e.stopPropagation()
                      e.currentTarget.blur()
                    }
                  }}
                  onBlur={(e) => {
                    edit(undefined)
                    const value = e.target.value.trim()
                    if (value && value !== label) rename?.(id, value)
                  }}
                />
              ) : (
                <button
                  key={id}
                  className="thread-tab"
                  aria-current={id === threadId ? "page" : undefined}
                  aria-description={
                    [status, draft && "Unsent draft"]
                      .filter(Boolean)
                      .join(" · ") || undefined
                  }
                  title={[label, status].filter(Boolean).join(" · ")}
                  onClick={() => {
                    if (id !== threadId) open(route(video.id, id))
                  }}
                  onDoubleClick={() => {
                    if (saved && rename) edit(id)
                  }}
                  onContextMenu={async (e) => {
                    e.preventDefault()
                    if (saved) act(await window.chop.menu(threadActions(id)))
                  }}
                >
                  {status === "Working" ? (
                    <i className="spinner" />
                  ) : status ? (
                    <Icon icon={AlertCircleIcon} size={14} />
                  ) : (
                    draft && <Icon icon={Edit02Icon} size={13} />
                  )}
                  <span>{label}</span>
                </button>
              )
            })}
          </div>
        </div>
      )}
      {multiple && (
        <button
          className="pick-thread"
          aria-haspopup="menu"
          aria-label="Switch thread"
          title="All threads"
          onClick={choose}
        >
          <Icon icon={ArrowDown01Icon} size={14} strokeWidth={2} />
        </button>
      )}
      <button
        className="new-thread"
        aria-label="New thread"
        title={"New thread in this video (" + bindings.thread + ")"}
        onClick={create}
      >
        <Icon icon={Add01Icon} size={16} strokeWidth={2} />
        {!multiple && "New thread"}
      </button>
    </div>
  )
}

export function VideoLinks({
  videos,
  open,
  select,
}: {
  videos: Video[]
  open: (v: Video) => void
  select?: (ids: string[]) => void
}) {
  if (!videos.length) return null
  const count = videos.length
  async function choose() {
    if (!select && count === 1) return open(videos[0]!)
    const result = await window.chop.menu([
      {
        label: select ? "Videos for follow-ups" : "Updated cuts",
        enabled: false,
      },
      ...videos.map((v, i) => ({
        id: v.id,
        label: v.title,
        sublabel: select && i === 0 ? "This video" : v.project,
      })),
      ...(select
        ? [
            { label: "-" },
            ...(count > 2
              ? [
                  {
                    label: "Remove from Follow-ups",
                    children: videos.slice(1).map((v) => ({
                      id: "remove:" + v.id,
                      label: v.title,
                      sublabel: v.project,
                    })),
                  },
                ]
              : []),
            { label: "Use Only This Video", id: "reset" },
          ]
        : []),
    ])
    if (result === "reset") select?.([])
    if (result?.startsWith("remove:"))
      select?.(
        videos
          .slice(1)
          .map((v) => v.id)
          .filter((id) => id !== result.slice(7))
      )
    const target = videos.find((v) => v.id === result)
    if (target) open(target)
  }
  return (
    <div className={select ? "batch-selection" : "batch-results"}>
      <button
        onClick={choose}
        aria-haspopup={select || count > 1 ? "menu" : undefined}
      >
        <Icon icon={Film01Icon} size={15} />
        <span>
          {select
            ? count + " videos"
            : count > 1
              ? "Review " + count + " cuts"
              : videos[0]!.title}
        </span>
        {(select || count > 1) && (
          <Icon icon={ArrowDown01Icon} size={13} strokeWidth={2} />
        )}
      </button>
      {select && <span>Included in follow-ups</span>}
    </div>
  )
}
