import { useMemo } from "react"
import {
  allMessages,
  threads,
  type Pool,
  type Thread,
  type Video,
} from "./library"
import type { Asset, Message } from "./prompt"

export function route(video: string, thread = video) {
  return thread === video ? video : "thread/" + video + "/" + thread
}

export function threadName(t: Thread) {
  if (t.threadTitle) return t.threadTitle
  const first = t.messages[0]
  const title =
    first?.text.replace(/\s+/g, " ").trim() || first?.assets[0]?.name
  return !title
    ? "New thread"
    : title.length > 54
      ? title.slice(0, 53) + "…"
      : title
}

export function withConversation(
  v: Video,
  id: string,
  messages: Message[]
): Video {
  if (v.id === id) return { ...v, messages }
  const list = v.threads ?? []
  const found = list.find((t) => t.id === id)
  const thread = { ...found, id, messages, time: v.time }
  return {
    ...v,
    threads: found
      ? list.map((t) => (t === found ? thread : t))
      : [...list, thread],
  }
}

// Keep the prompt's filename and source separate. Identically named takes
// can belong to different projects, and project names can change after send.
function libraryChoices(
  videos: Video[],
  pools: Pool[],
  archived: string[],
  project: string,
  current?: Video,
  threadId?: string
) {
  const choices: Asset[] = []
  const seen = new Set<string>()
  function addMedia(
    a: Asset,
    origin?: string,
    sourceVideo?: string,
    existing = false
  ) {
    if (a.style || a.range || a.scope || a.quote || !(a.media || a.url)) return
    const key = JSON.stringify([a.media || a.url, a.name, a.reference, a.note])
    if (seen.has(key)) return
    seen.add(key)
    choices.push({ ...a, origin, sourceVideo, existing })
  }
  function addScope(
    name: string,
    origin: string,
    scope: NonNullable<Asset["scope"]>
  ) {
    choices.push({
      id: scope.kind + "/" + (scope.videoId || "") + "/" + scope.id,
      name,
      origin,
      scope,
      reference: false,
      note: "",
    })
  }

  if (current)
    for (const t of threads(current).sort(
      (a, b) => Number(b.id === threadId) - Number(a.id === threadId)
    ))
      for (const m of t.messages)
        for (const a of m.assets) {
          if (t.id === threadId) addMedia(a, undefined, undefined, true)
          else addMedia(a, "This video · " + threadName(t), current.id)
        }
  const shared = pools.find((p) => p.project && p.project === project)
  for (const a of shared?.items ?? []) addMedia(a)
  for (const a of pools.find((p) => !p.project)?.items ?? [])
    addMedia(a, "Global media")
  for (const v of videos) {
    const origin = [
      v.project,
      archived.includes(v.id) ? "Archived" : "",
      v === current ? "This video" : "",
    ]
      .filter(Boolean)
      .join(" · ")
    addScope(v.title, origin || "No project", { kind: "video", id: v.id })
  }
  for (const p of pools) {
    if (!p.project) continue
    const count = videos.filter(
      (v) => v.project === p.project && !archived.includes(v.id)
    ).length
    addScope(
      p.project,
      count +
        (count === 1 ? " video" : " videos") +
        " · " +
        p.items.length +
        (p.items.length === 1 ? " asset" : " assets"),
      { kind: "project", id: p.key }
    )
  }
  for (const v of videos) {
    const origin = [v.project, v.title].filter(Boolean).join(" / ")
    for (const t of threads(v)) {
      if (v === current && t.id === threadId) continue
      addScope(threadName(t), origin, {
        kind: "thread",
        id: t.id,
        videoId: v.id,
      })
    }
  }
  for (const pool of pools)
    if (pool.project && pool !== shared)
      for (const a of pool.items) addMedia(a, pool.project)
  for (const v of videos)
    if (v !== current)
      for (const m of allMessages(v))
        for (const a of m.assets)
          addMedia(a, [v.project, v.title].filter(Boolean).join(" / "), v.id)
  return choices
}

// A follow-up keeps the last explicit batch, even after a project changes
// membership. A new @video or @project starts a new selection.
export function resolveTargets(
  message: Message,
  home: string,
  previous: string[],
  videos: Video[],
  pools: Pool[],
  archived: string[]
) {
  const ids = new Set<string>()
  let explicit = false
  for (const { scope } of message.assets) {
    if (!scope) continue
    if (scope.kind === "project") {
      const pool = pools.find((p) => p.key === scope.id)
      if (!pool?.project) return null
      explicit = true
      for (const v of videos)
        if (v.project === pool.project && !archived.includes(v.id))
          ids.add(v.id)
    } else if (scope.kind === "thread") {
      const v = videos.find((v) => v.id === scope.videoId)
      if (!v || !threads(v).some((t) => t.id === scope.id)) return null
    } else {
      explicit = true
      if (!videos.some((v) => v.id === scope.id)) return null
      ids.add(scope.id)
    }
  }
  ids.delete(home)
  return explicit ? [...ids] : previous
}

export function useLibraryChoices(
  videos: Video[],
  pools: Pool[],
  archived: string[],
  project: string,
  current: Video | undefined,
  threadId: string,
  archivedProjects: string[]
) {
  return useMemo(() => {
    const hidden = new Set(
      pools
        .filter(
          (p) =>
            p.project &&
            p.project !== project &&
            archivedProjects.includes(p.key)
        )
        .map((p) => p.project)
    )
    return libraryChoices(
      videos.filter((v) => !hidden.has(v.project)),
      pools.filter((p) => !hidden.has(p.project)),
      archived,
      project,
      current,
      threadId
    )
  }, [videos, pools, archived, project, current, threadId, archivedProjects])
}
