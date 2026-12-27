import {
  actionFor,
  Keybindings,
  loadKeys,
  saveKeys,
  shortcutList,
} from "./keybindings"
import {
  useState,
  useEffect,
  useRef,
  useLayoutEffect,
  useEffectEvent,
  useCallback,
} from "react"
import {
  LibraryOpenError,
  load,
  threads,
  allMessages,
  reassignStyles,
  hydrate,
  persist,
  deliver,
  type InputMode,
  type QueueAction,
  type Provider,
  type Progress,
  type Video,
} from "./library"
import {
  useLibraryChoices,
  resolveTargets,
  route,
  withConversation,
} from "./threads"
import { ThreadPicker, VideoLinks } from "./ThreadPicker"
import { restoreDraft, restored, discardDraft } from "./drafts"
import { motion } from "motion/react"
import { Icon } from "./Icon"
import { SearchField } from "./SearchField"
import { CommandMenu, type Command } from "./CommandMenu"
import {
  Settings01Icon,
  ArrowDown01Icon,
  MoreHorizontalIcon,
  Archive02Icon,
  ArchiveRestoreIcon,
  PaintbrushIcon,
  Folder02Icon,
  LayoutLeftIcon,
  LayoutRightIcon,
  Moon02Icon,
  Sun03Icon,
  ArrowLeft01Icon,
  ArrowRight01Icon,
  Add01Icon,
  Cancel01Icon,
  ChatIcon,
  Folder01Icon,
  Film01Icon,
  AlertCircleIcon,
  StopIcon,
  LibraryBigIcon,
  Search01Icon,
  CommandIcon,
  Copy01Icon,
  Edit02Icon,
  Delete02Icon,
  FolderAddIcon,
} from "@hugeicons/core-free-icons"
import { AddToChat, useChatSelection, type Quote } from "./ChatSelection"
import { StyleIdeas } from "./StyleIdeas"
import { ChatMessage } from "./ChatMessage"
import { WebLink } from "./WebLink"
import { Composer, Media, type Message } from "./Composer"
import { useDownloadStorage } from "./useDownloadStorage"
import { useAgentSettings } from "./useAgentSettings"
import { names, ProviderPicker, Reply, Turn } from "./Agent"
import { Source } from "./Source"
import { Review, type PlaybackRequest } from "./Review"
import { ManageStyles, StyleBook, type Seed } from "./Styles"
import { GettingStarted, type GuidePage } from "./GettingStarted"
import { TaskBack } from "./WorkspacePage"
import { ProjectMedia, ProjectName } from "./ProjectMedia"
import { samples, isMedia, type Asset, type LocalInput } from "./prompt"

import {
  BackToTensile,
  TensileDialogs,
  changeSetting,
  openSettings,
} from "./TensileHost"
import "./chop.css"

let startupError: "restart" | "profile" | "library" | undefined
const initial = await load().catch((error) => {
  console.error("Could not start Tensile Studio", error)
  if (!window.chop || String(error).includes("No handler registered"))
    startupError = "restart"
  else startupError = error instanceof LibraryOpenError ? "library" : "profile"
  return null
})
const draftKey = (id: string) => initial?.root + ":" + id
const newId = (project: string) => (project ? "new/" + project : "new")
const destinationsKey = draftKey("destinations")
const destinations: Record<string, string> = JSON.parse(
  localStorage.getItem(destinationsKey) || "{}"
)
const recentsKey = draftKey("recentPages")
function visit(ids: string[], address: string) {
  const page = address.startsWith("thread/") ? address.split("/")[1] : address
  return [page, ...ids.filter((id) => id !== page)].slice(0, 50)
}
function draftTitle(id: string) {
  const d = restored.get(draftKey(id))
  return (
    d?.content
      ?.map((n) => n.text || n.attrs?.item?.name)
      .join("")
      .trim() || d?.attrs?.attachments?.[0]?.name
  )
}
const draftThreadsKey = draftKey("pendingThreads")
const lastThreadKey = draftKey("lastThread")
const lastThread: Record<string, string> = JSON.parse(
  localStorage.getItem(lastThreadKey) || "{}"
)
const pendingThreads: Record<string, string> = JSON.parse(
  localStorage.getItem(draftThreadsKey) || "{}"
)
if (initial) {
  const ids = new Set([
    "new",
    ...Object.keys(destinations),
    ...initial.pools.map((pool) => newId(pool.project)),
    ...initial.videos.flatMap((v) => [
      ...threads(v).map((t) => route(v.id, t.id)),
      newId(v.project),
    ]),
    ...Object.entries(pendingThreads).map(([key, id]) => route(id, key)),
  ])
  await Promise.all([...ids].map((id) => restoreDraft(draftKey(id)))).catch(
    (error) => {
      console.error("Could not restore drafts", error)
      startupError = "profile"
    }
  )
  for (const [key, id] of Object.entries(pendingThreads)) {
    const owner = initial.videos.find((v) => v.id === id)
    if (
      !owner ||
      !draftTitle(route(id, key)) ||
      threads(owner).some((t) => t.id === key)
    )
      delete pendingThreads[key]
  }
  // An empty picker from a previous launch is not a project preference.
  if (!draftTitle("new")) delete destinations.new
}
export function App() {
  if (startupError === "restart")
    return (
      <main>
        <div className="blank">
          <h2>Restart Tensile Studio</h2>Quit and reopen the app to enable local
          projects.
        </div>
      </main>
    )
  if (startupError === "profile")
    return (
      <main>
        <div className="blank profile-error">
          <h2>Tensile Studio couldn’t open your drafts</h2>
          <p>
            If another copy of Tensile Studio is running, quit it with ⌘Q. Then
            restart this copy to load your drafts and settings.
          </p>
          <button
            className="pill"
            autoFocus
            onClick={() => window.chop.restart()}
          >
            Restart Tensile Studio
          </button>
        </div>
      </main>
    )
  if (!initial)
    return (
      <main>
        <div className="blank">
          <h2>Library unavailable</h2>Reconnect the library drive or check
          folder permissions.
          <button className="pill" onClick={() => location.reload()}>
            Try again
          </button>
          <button
            className="pill"
            onClick={() =>
              window.chop.choose().then((ok) => ok && location.reload())
            }
          >
            Open another library
          </button>
        </div>
      </main>
    )
  return <Workspace libraryData={initial} />
}
// Render one visible, source-free cut at a time. Scrolling or navigating away
// cancels queued work. A new revision always gets its own frame.
const posters = new Map<string, string>()
let rendering = Promise.resolve()
function CutPoster({ id, revision }: { id: string; revision: string }) {
  const key = id + ":" + revision
  const [src, show] = useState(() => posters.get(key))
  const tile = useRef<HTMLSpanElement>(null)
  useEffect(() => {
    if (src) return
    let visible = false
    const observer = new IntersectionObserver(([entry]) => {
      visible = entry.isIntersecting
      if (!visible) return
      rendering = rendering.then(async () => {
        if (!visible) return
        const frame =
          posters.get(key) ??
          (await window.chop.poster(id, revision).catch(() => undefined))
        if (!frame) return
        if (posters.size >= 120) posters.delete(posters.keys().next().value!)
        posters.set(key, frame)
        if (visible) show(frame)
      })
    })
    observer.observe(tile.current!)
    return () => {
      visible = false
      observer.disconnect()
    }
  }, [id, revision, key, src])
  return (
    <span className="thumb" ref={tile}>
      {src ? <img alt="" src={src} /> : <Icon icon={Film01Icon} size={20} />}
    </span>
  )
}
function Poster({ video }: { video: Video }) {
  const still = allMessages(video)
    .flatMap((m) => m.assets)
    .find((a) => !a.reference && a.mime && /^(video|image)\//.test(a.mime))
  if (!still && hasCut(video))
    return (
      <CutPoster
        key={video.revision}
        id={video.id}
        revision={video.revision!}
      />
    )
  return (
    <span className="thumb">
      {still ? <Media asset={still} /> : <Icon icon={Film01Icon} size={20} />}
    </span>
  )
}
function SidebarArchive({
  count,
  children,
}: {
  count: number
  children: () => React.ReactNode
}) {
  const [expanded, expand] = useState(false)
  return (
    <>
      <button
        className="archive-toggle"
        aria-expanded={expanded}
        onClick={() => expand(!expanded)}
      >
        <Icon icon={Archive02Icon} size={17} />
        Archived
        <small className="project-count">{count}</small>
        <Icon icon={expanded ? ArrowDown01Icon : ArrowRight01Icon} size={14} />
      </button>
      {expanded && (
        <div className="sidebar-archive scroll-fade">{children()}</div>
      )}
    </>
  )
}
function LastEdit({ time }: { time: number }) {
  const [now, setNow] = useState(Date.now)
  useEffect(() => {
    const timer = setInterval(() => setNow(Date.now()), 60000)
    return () => clearInterval(timer)
  }, [])
  const minutes = Math.max(0, Math.floor((now - time) / 60000))
  const date = new Date(time)
  if (!Number.isFinite(date.getTime())) return null
  return (
    <time dateTime={date.toISOString()} title={date.toLocaleString()}>
      {minutes === 0
        ? "Now"
        : minutes < 60
          ? minutes + "m"
          : minutes < 1440
            ? Math.floor(minutes / 60) + "h"
            : minutes < 10080
              ? Math.floor(minutes / 1440) + "d"
              : date.toLocaleDateString(undefined, {
                  month: "short",
                  day: "numeric",
                })}
    </time>
  )
}
function workingTitle(m: Message) {
  const subject = m.text
    .replace(/https?:\/\/\S+/g, "")
    .replace(/\s+/g, " ")
    .trim()
  const short =
    subject.length > 54 ? subject.slice(0, 55).replace(/\s+\S*$/, "") : subject
  return short.slice(0, 54) || m.assets[0]?.name || "Untitled video"
}
function hasCut(v: Video) {
  return Boolean(v.duration && v.revision && v.revision !== v.generated)
}
// Cancelling is a choice, not a problem to flag.
function exportFailed(job?: Progress) {
  return !!job?.exportError && job.exportError !== "Export cancelled"
}
function videoDetail(v: Video, job?: Progress) {
  if (job?.questions) return "Question for you"
  if (job?.approval) return "Needs approval"
  if (job?.error) return job.error === "Stopped" ? "Stopped" : "Needs attention"
  if (exportFailed(job)) return "Export failed"
  if (job?.waiting) return "Queued for export"
  if (job?.exporting && job.preparing) return "Preparing renderer…"
  if (job?.exporting) return "Exporting " + Math.round(job.percent ?? 0) + "%"
  if (job?.retryStatus) return "Retrying…"
  if (job?.activity) return job.activity
  const last = (
    threads(v).find((t) => t.id === lastThread[v.id]) ?? v
  ).messages.at(-1)
  if (last?.role === "user") return "Interrupted · Retry"
  const info = [v.project || (last?.provider && names[last.provider])]
  if (hasCut(v) && v.duration) {
    const seconds = Math.round(v.duration)
    info.push(
      Math.floor(seconds / 60) + ":" + String(seconds % 60).padStart(2, "0")
    )
  }
  if (v.threads?.length) info.push(v.threads.length + 1 + " threads")
  return info.filter(Boolean).join(" · ") || "Conversation"
}
type VideoLocation = "sidebar" | "library"
type ProjectLocation = "heading" | "sidebar" | "card" | "destination"

// Keep the row's layout while editing, without nesting a text field in a button.
function NameButton({
  editing,
  children,
  className = "",
  ...props
}: React.ComponentProps<"button"> & { editing: boolean }) {
  if (editing)
    return <div className={"editing-row " + className}>{children}</div>
  return (
    <button className={className} {...props}>
      {children}
    </button>
  )
}

function Workspace({
  libraryData,
}: {
  libraryData: NonNullable<typeof initial>
}) {
  const [narrow, setNarrow] = useState(() => window.innerWidth < 1050)
  useEffect(() => {
    function resized() {
      setNarrow(window.innerWidth < 1050)
    }
    window.addEventListener("resize", resized)
    return () => window.removeEventListener("resize", resized)
  }, [])
  const [unsent, setUnsent] = useState(pendingThreads)
  useEffect(() => {
    localStorage.setItem(draftThreadsKey, JSON.stringify(unsent))
  }, [unsent])
  function draftThreads(id: string) {
    return Object.keys(unsent).filter(
      (key) => unsent[key] === id && draftTitle(route(id, key))
    )
  }
  function hasDraft(v: Video) {
    return (
      threads(v).some((t) => draftTitle(route(v.id, t.id))) ||
      draftThreads(v.id).length > 0
    )
  }
  const [appearance, themeChange] = useState(
    document.documentElement.dataset.appearance || "system"
  )
  const [systemDark, setSystemDark] = useState(
    () => matchMedia("(prefers-color-scheme: dark)").matches
  )
  useEffect(() => {
    const scheme = matchMedia("(prefers-color-scheme: dark)")
    const sync = () => setSystemDark(scheme.matches)
    scheme.addEventListener("change", sync)
    return () => scheme.removeEventListener("change", sync)
  }, [])
  const theme =
    appearance === "system" ? (systemDark ? "dark" : "light") : appearance
  useLayoutEffect(() => {
    document.documentElement.dataset.appearance = appearance
    document.documentElement.dataset.theme = theme
    localStorage.theme = appearance
  }, [theme, appearance])
  const [videos, save] = useState(libraryData.videos),
    [navigation, navigate] = useState(() => ({
      stack: ["new"],
      index: 0,
      visited: visit(
        JSON.parse(localStorage.getItem(recentsKey) || "[]"),
        "new"
      ),
    })),
    [width, resize] = useState(Number(localStorage.chatWidth) || 40),
    [sidebarChoice, toggle] = useState<boolean>(),
    [filter, search] = useState(""),
    [busy, working] = useState(false),
    [error, warn] = useState(
      libraryData.warnings.length
        ? "Some videos could not be opened. Originals were preserved."
        : ""
    )
  const [pools, setPools] = useState(libraryData.pools)
  const [editor, editCut] = useState(false)
  const [mediaPage, showMedia] = useState(false)
  const [editingTitle, editTitle] = useState<{
    id: string
    row: VideoLocation
  }>()
  const [renaming, renameProject] = useState<{
    name: string
    row: ProjectLocation
  }>()
  const [removal, confirmRemoval] = useState<{
    kind: "draft" | "video" | "project"
    id: string
    title: string
  }>()
  const [naming, setNaming] = useState(false)
  const [task, setTask] = useState<{ close: () => void }>()
  const registerTask = useCallback(
    (close: (() => void) | null) => setTask(close ? { close } : undefined),
    []
  )
  const queued = useRef<Asset[]>([])
  const [styles, editStyle] = useState<Seed | null>(null)

  // Exports can finish while another video is open.
  const [exported, setExported] = useState<Record<string, boolean>>({})
  const [jobs, setJobs] = useState<Record<string, Progress>>({})
  const { stack, index, visited } = navigation
  useEffect(() => {
    localStorage.setItem(recentsKey, JSON.stringify(visited))
  }, [visited])
  const address = stack[index]
  const [, owner, sibling] = address.startsWith("thread/")
    ? address.split("/")
    : []
  const page = owner || address
  const threadId = sibling || page
  const project = page.startsWith("folder/") ? page.slice(7) : ""
  const inLibrary = page === "library" || !!project || page === "archive"
  const isArchive = page === "archive"
  const [archived, archive] = useState<string[]>(() =>
    JSON.parse(localStorage.getItem(draftKey("archived")) || "[]")
  )
  const [archivedProjects, setArchivedProjects] = useState<string[]>(() =>
    JSON.parse(localStorage.getItem(draftKey("archivedProjects")) || "[]")
  )
  const hiddenProjects = new Set(
    pools
      .filter((pool) => pool.project && archivedProjects.includes(pool.key))
      .map((pool) => pool.project)
  )
  function archiveProject(name: string, hide: boolean) {
    const key = projectPools.get(name)?.key
    if (!key) return
    const next = archivedProjects.filter((k) => k !== key)
    if (hide) next.push(key)
    localStorage.setItem(draftKey("archivedProjects"), JSON.stringify(next))
    setArchivedProjects(next)
    if (hide && project === name) library()
  }
  const [gallery, setGallery] = useState<{ project: string; filter?: string }>({
    project: "",
  })
  const video = videos.find((v) => v.id === page)
  const conversation = video
    ? (threads(video).find((t) => t.id === threadId)?.messages ?? [])
    : []
  useEffect(() => {
    if (!video) return
    lastThread[video.id] = threadId
    localStorage.setItem(lastThreadKey, JSON.stringify(lastThread))
  }, [video, threadId])
  useLayoutEffect(() => {
    if (sibling) document.querySelector<HTMLElement>(".chat .entry")?.focus()
  }, [sibling])
  const [dest, setDest] = useState(destinations)
  useEffect(() => {
    localStorage.setItem(destinationsKey, JSON.stringify(dest))
  }, [dest])
  const [briefs, setBriefs] = useState<Record<string, string>>(() =>
    JSON.parse(localStorage.getItem(draftKey("briefs")) || "{}")
  )
  useEffect(() => {
    localStorage.setItem(draftKey("briefs"), JSON.stringify(briefs))
  }, [briefs])
  // The old editor always saved a theme on first mount. Leave existing
  // profiles, imported libraries and recovered drafts in their workspace.
  const [guide, showGuide] = useState<GuidePage | null>(() => {
    if (videos.length || pools.length || draftTitle("new") || error) return null
    const saved = localStorage.gettingStarted
    if (saved === "setup" || saved === "welcome") return saved
    return saved || localStorage.theme ? null : "welcome"
  })
  const firstRun = !!guide && localStorage.gettingStarted !== "done"
  useLayoutEffect(() => {
    if (!guide || firstRun) localStorage.gettingStarted = guide ?? "done"
  }, [guide, firstRun])
  function leaveGuide() {
    showGuide(null)
    requestAnimationFrame(() =>
      document.querySelector<HTMLElement>(".entry")?.focus()
    )
  }
  const [tools, setTools] = useState<Record<string, boolean>>({})
  const [permissions, setPermissions] = useState(
    localStorage.permissions || "full"
  )
  const [folderError, setFolderError] = useState("")
  const [detected, setDetected] = useState<Provider>("codex")
  useEffect(() => {
    void window.chop
      .tools()
      .then((t) => {
        setTools(t)
        if (!t.Codex && t["Claude Code"]) setDetected("claude")
      })
      .catch(() => setTools({}))
  }, [])
  const { current, defaults, rememberThread } = useAgentSettings(
    draftKey("agentPicks"),
    address,
    detected,
    conversation.at(-1)?.provider
  )
  const {
    provider,
    model,
    choices,
    older,
    labels,
    reasoning,
    pickModel,
    pickProvider,
  } = current
  const { effort } = reasoning
  const refreshTools = useCallback(
    async () => setTools(await window.chop.tools()),
    []
  )
  const [play, request] = useState<{ id: string; value: PlaybackRequest }>()
  const [cue, setCue] = useState<{
    id: string
    media: string
    start: number
    end: number
  }>()
  const [viewing, setViewing] = useState("")
  const [unseen, flag] = useState<Record<string, boolean>>({})
  const [selected, select] = useState<Record<string, string>>({})
  function watch(value: PlaybackRequest) {
    setPreview(true)
    select((old) => ({ ...old, [page]: "cut" }))
    request({ id: page, value })
  }
  function replay(range: NonNullable<Asset["range"]>) {
    if (range.source) playSource(range.source, range.start, range.end)
    else watch({ ...range })
  }
  async function variation(v: Video) {
    try {
      const next = hydrate(await window.chop.variation(v.id))
      save((all) => [next, ...all])
      setPreview(true)
      open(next.id)
    } catch {
      warn("Couldn’t copy this cut. Check that its media is available.")
    }
  }
  function episode(v: Video) {
    const styles = [
      ...new Map(
        v.messages
          .flatMap((m) => m.assets)
          .filter((a) => a.style)
          .map((a) => [a.name, a])
      ).values(),
    ]
    queued.current = styles
      .filter(
        (a) =>
          !a.styleId ||
          samples.some(
            (s) => s.id === a.styleId && (!s.project || s.project === v.project)
          )
      )
      .map((a) => ({ ...a, id: crypto.randomUUID() }))
    const slot = "new/" + crypto.randomUUID()
    if (v.duration && v.revision && v.width && v.height) {
      const brief =
        "Match the " +
        v.width +
        " × " +
        v.height +
        " format. Aim for about " +
        Math.round(v.duration) +
        " seconds."
      setBriefs((old) => ({ ...old, [slot]: brief }))
    }
    document.querySelector<HTMLElement>("#reuse:popover-open")?.hidePopover()
    setDest((old) => ({ ...old, [slot]: v.project }))
    open(slot)
  }
  const [preview, setPreview] = useState(localStorage.preview !== "hidden")
  const [bindings, setBindings] = useState(loadKeys)
  const { storage, manageDownloads } = useDownloadStorage(libraryData.root)
  const settings = {
    storage,
    shortcuts: shortcutList(bindings),
    ...defaults,
    theme: appearance,
    root: libraryData.root,
    tools,
    permissions,
    folderError,
    canShowGuide: !task,
  }
  const snapshot = JSON.stringify(settings)
  const handlePreference = useEffectEvent((key: string, value: string) => {
    if (key.startsWith("storage.")) {
      void manageDownloads(key.slice("storage.".length), value)
      return
    }
    if (key.startsWith("shortcut.")) {
      setBindings(saveKeys(bindings, key.slice("shortcut.".length), value))
      return
    }
    switch (key) {
      case "guide":
        if (!task) showGuide("welcome")
        break
      case "tools":
        void window.chop.tools().then(setTools)
        break
      case "permissions":
        localStorage.setItem("permissions", value)
        setPermissions(value)
        break
      case "reveal":
        void window.chop.reveal()
        break
      case "choose":
        setFolderError("")
        void window.chop
          .choose()
          .then((ok) => {
            if (ok) location.reload()
          })
          .catch(() =>
            setFolderError("Finish running jobs before switching libraries.")
          )
        break
      case "theme":
        themeChange(value)
        break
      case "model":
        defaults.pickModel(value)
        break
      case "effort":
        defaults.reasoning.pick(value)
        break
      case "provider":
        if (value === "codex" || value === "claude")
          defaults.pickProvider(value)
        break
      case "settings":
        openSettings()
        break
      case "reload":
        location.reload()
        break
    }
  })
  useEffect(
    () =>
      window.chop.onPreference((key, value) => handlePreference(key, value)),
    []
  )
  useEffect(() => {
    const change = (e: Event) => {
      const [key, value] = (e as CustomEvent<[string, string]>).detail
      handlePreference(key, value)
    }
    window.addEventListener("tensile:setting", change)
    return () => window.removeEventListener("tensile:setting", change)
  }, [])
  useEffect(() => {
    window.chop.preference("state", snapshot)
  }, [snapshot])
  useEffect(() => {
    localStorage.chatWidth = String(width)
    localStorage.preview = preview ? "shown" : "hidden"
  }, [width, preview])
  useLayoutEffect(() => {
    if (preview) return
    const pane = document.querySelector(".preview")
    pane
      ?.querySelectorAll("audio,video")
      .forEach((el) => (el as HTMLMediaElement).pause())
    pane
      ?.querySelector("iframe")
      ?.contentWindow?.postMessage({ type: "pause" }, "*")
  }, [preview])
  const insert = useRef<
    ((asset: Asset["quote"] | Asset | Asset[] | Message) => void) | null
  >(null)
  const active = (id: string) =>
    Boolean(jobs[id] && !jobs[id].error && jobs[id].exporting !== false)
  useEffect(() => {
    const unsubscribe = window.chop.progress((id, job) => {
      const { named } = job
      if (named) {
        save((all) =>
          all.map((v) =>
            v.id !== id
              ? v
              : {
                  ...v,
                  title: named.title ?? v.title,
                  ...(named.threadTitle &&
                    (named.threadId === id
                      ? { threadTitle: named.threadTitle }
                      : {
                          threads: v.threads?.map((t) =>
                            t.id === named.threadId
                              ? { ...t, threadTitle: named.threadTitle }
                              : t
                          ),
                        })),
                }
          )
        )
        return
      }
      if (job.exported || job.exporting)
        setExported((old) => ({ ...old, [id]: !!job.exported }))
      if (job.preview && !job.message) flag((old) => ({ ...old, [id]: true }))
      if (job.preview && !job.message)
        save((all) =>
          all.map((v) =>
            v.id === id && v.revision !== job.preview?.revision
              ? { ...v, ...job.preview }
              : v
          )
        )
      const created = job.created
      if (created)
        save((all) => [
          hydrate(created),
          ...all.filter((v) => v.id !== created.id),
        ])
      const conversation = job.conversation
      if (conversation) {
        save((all) =>
          all.map((v) =>
            v.id === id
              ? hydrate(
                  withConversation(
                    { ...v, ...job.preview },
                    job.threadId || id,
                    conversation
                  )
                )
              : v
          )
        )
      }
      setJobs((old) => {
        const next = { ...old }
        if (job.message || job.released) delete next[id]
        else next[id] = job
        return next
      })
    })
    window.chop
      .active()
      .then((states) => setJobs((old) => ({ ...states, ...old })))
    return unsubscribe
  }, [])
  function ask(id: string, threadId = id) {
    setJobs((old) => ({
      ...old,
      [id]: { threadId, provider, activity: "Connecting…" },
    }))
    window.chop.ask(id, provider, model, effort, threadId).catch(() =>
      setJobs((old) => ({
        ...old,
        [id]: {
          threadId,
          provider,
          error: "Couldn’t start the agent. Try again.",
        },
      }))
    )
  }

  const open = useCallback(
    (id: string) => {
      showGuide(null)
      showMedia(false)
      editCut(false)
      editStyle(null)
      setNaming(false)
      editTitle(undefined)
      renameProject(undefined)
      confirmRemoval(undefined)
      navigate(({ stack, index, visited }) =>
        stack[index] === id
          ? { stack, index, visited }
          : {
              stack: [...stack.slice(0, index + 1), id],
              index: index + 1,
              visited: visit(visited, id),
            }
      )
    },
    [showMedia, editStyle, showGuide]
  )
  // The first messages often say what a video is about before any work is
  // done. Name it alongside the reply, then leave the name alone.
  function suggestName(v: Video, threadId: string, requested?: "video") {
    const thread = threads(v).find((t) => t.id === threadId)
    if (!thread) return
    const sent = thread.messages.filter((m) => m.role !== "assistant").length
    return window.chop
      .suggestTitle({
        id: v.id,
        threadId,
        provider,
        video:
          requested === "video" ||
          (sent <= 3 &&
            threadId === v.id &&
            v.title === workingTitle(v.messages[0])),
        thread: requested !== "video" || !thread.threadTitle,
      })
      .catch(() => false)
  }
  async function requestName(v: Video, threadId: string, kind?: "video") {
    if (!(await suggestName(v, threadId, kind)))
      warn("Couldn’t suggest a name from this conversation yet.")
  }
  function openVideo(v: Video, query = "") {
    setExported((old) => ({ ...old, [v.id]: false }))
    let preferred = jobs[v.id]?.ownerId ? undefined : jobs[v.id]?.threadId
    if (!preferred && query && !v.title.toLowerCase().includes(query)) {
      preferred = threads(v).find(
        (t) =>
          t.threadTitle?.toLowerCase().includes(query) ||
          t.messages.some((m) => m.text.toLowerCase().includes(query))
      )?.id
    }
    const key = preferred || lastThread[v.id]
    open(
      route(
        v.id,
        threads(v).some((t) => t.id === key) || draftThreads(v.id).includes(key)
          ? key
          : v.id
      )
    )
  }
  function newThread(v: Video) {
    if (busy) return
    if (v === video && !conversation.length && !draftTitle(address)) {
      document.querySelector<HTMLElement>(".chat .entry")?.focus()
      return
    }
    const key = crypto.randomUUID()
    setUnsent((old) => ({ ...old, [key]: v.id }))
    open(route(v.id, key))
  }
  function openMention({ scope }: Asset) {
    if (!scope) return
    if (scope.kind === "project") {
      const pool = pools.find((p) => p.key === scope.id)
      if (pool) return library(pool.project)
    } else {
      const v = videos.find((v) => v.id === (scope.videoId || scope.id))
      if (v && scope.kind === "video") return openVideo(v)
      if (v && threads(v).some((t) => t.id === scope.id))
        return open(route(v.id, scope.id))
    }
    warn("That item is no longer in this library.")
  }
  function manage(seed: Seed = {}) {
    if (
      seed.create ||
      seed.asset ||
      seed.detail ||
      seed.sample ||
      seed.suggestion
    ) {
      document
        .querySelector<HTMLElement>("#ref-history:popover-open")
        ?.hidePopover()
      editStyle({
        ...seed,
        videoId: video?.id,
        cut: !!video && hasCut(video),
        links: [...new Set(refs.flatMap((a) => (a.url ? [a.url] : [])))],
      })
      return
    }
    setGallery({ project: poolName, filter: seed.filter })
    open("styles")
  }
  function setArchived(id: string, value: boolean) {
    const ids = archived.filter((n) => n !== id)
    if (value) ids.push(id)
    localStorage.setItem(draftKey("archived"), JSON.stringify(ids))
    archive(ids)
    if (value && id === page)
      open(
        videos.find(
          (v) =>
            v.id !== id && !ids.includes(v.id) && !hiddenProjects.has(v.project)
        )?.id ?? "library"
      )
  }
  const travel = useCallback(
    (step: number) => {
      showGuide(null)
      editTitle(undefined)
      renameProject(undefined)
      confirmRemoval(undefined)
      setNaming(false)
      navigate((n) => {
        const index = Math.max(0, Math.min(n.index + step, n.stack.length - 1))
        return { ...n, index, visited: visit(n.visited, n.stack[index]) }
      })
    },
    [showGuide]
  )
  const videoJob = jobs[page]
  const currentJob =
    !videoJob?.ownerId &&
    (!videoJob?.threadId || videoJob.threadId === threadId)
      ? videoJob
      : undefined
  const queueStart = conversation.length - (currentJob?.queued || 0)
  const otherJob = active(page) && !currentJob ? videoJob : undefined
  const [selectionByThread, setSelection] = useState<Record<string, string[]>>(
    () => JSON.parse(localStorage.getItem(draftKey("batchSelection")) || "{}")
  )
  useEffect(() => {
    localStorage.setItem(
      draftKey("batchSelection"),
      JSON.stringify(selectionByThread)
    )
  }, [selectionByThread])
  function clearSelection() {
    setSelection((old) => {
      if (!(address in old)) return old
      const copy = { ...old }
      delete copy[address]
      return copy
    })
  }
  const targets =
    selectionByThread[address] ??
    conversation.findLast((m) => m.role !== "assistant")?.targets ??
    []
  const linked = videos.filter((v) => targets.includes(v.id) && v.id !== page)
  const linkedIds = linked.map((v) => v.id)
  const picker = (
    <ProviderPicker
      provider={provider}
      disabled={active(page)}
      choose={pickProvider}
      model={model}
      choices={choices}
      older={older}
      labels={labels}
      pickModel={pickModel}
      reasoning={reasoning}
    />
  )

  const styleMatches =
    !isArchive && filter.trim()
      ? samples.filter(
          (s) =>
            (!project || !s.project || s.project === project) &&
            [s.name, s.displayName, s.summary, s.detail, ...(s.links || [])]
              .join(" ")
              .toLowerCase()
              .includes(filter.trim().replace(/^#/, "").toLowerCase())
        )
      : []
  const matches = videos.filter(
    (v) =>
      archived.includes(v.id) === isArchive &&
      (isArchive || !!project || !hiddenProjects.has(v.project)) &&
      (!project || v.project === project) &&
      [
        v.title,
        v.project,
        ...threads(v).map((t) => t.threadTitle),
        ...allMessages(v).flatMap((m) => [
          m.text,
          ...m.assets.flatMap((a) => [a.name, a.note]),
        ]),
      ]
        .join(" ")
        .toLowerCase()
        .includes(filter.trim().toLowerCase())
  )
  const projects = [
    ...new Set([
      ...videos.map((v) => v.project).filter(Boolean),
      ...pools.map((p) => p.project).filter(Boolean),
    ]),
  ]
  const activeProjects = projects.filter((name) => !hiddenProjects.has(name))
  // Recently visited folders include empty projects, which have no video
  // timestamp. Use the rest of the project list to fill the five slots.
  const recentProjects = [
    ...new Set([
      ...visited
        .filter((id) => id.startsWith("folder/"))
        .map((id) => id.slice(7))
        .filter((name) => activeProjects.includes(name)),
      ...activeProjects,
    ]),
  ].slice(0, 5)
  const listedProjects = (
    isArchive ? [...hiddenProjects] : activeProjects
  ).filter((name) => name.toLowerCase().includes(filter.trim().toLowerCase()))
  const creating = page === "new" || page.startsWith("new/")
  const setup = {
    sample: async () => {
      const next = hydrate(await window.chop.sample())
      save((all) => [next, ...all])
      setPreview(true)
      open(next.id)
    },
    tools,
    refresh: refreshTools,
    choose: (next: Provider) => {
      if (video || creating) pickProvider(next)
      if (firstRun || (!video && !creating)) defaults.pickProvider(next)
    },
    agent: names[video || creating ? provider : defaults.provider],
    useDefault: firstRun || (!video && !creating),
    locked: active(page),
    hasComposer: !!video || creating,
  }
  const target = video?.project ?? dest[page] ?? (creating ? page.slice(4) : "")
  const draftList = [...restored.keys()]
    .filter((k) => k.startsWith(draftKey("new")))
    .map((k) => k.slice(draftKey("").length))
    .filter((k) => k === "new" || k.startsWith("new/"))
  // The open composer owns its live document. List it once navigation
  // has put it aside, so typing never reshuffles the sidebar.
  const sidebarDrafts = [
    ...draftList
      .map((id) => ({ id, context: dest[id] ?? id.slice(4) }))
      .filter((d) => !hiddenProjects.has(d.context)),
    ...videos
      .filter((v) => !hiddenProjects.has(v.project))
      .flatMap((v) =>
        [...threads(v).map((t) => t.id), ...draftThreads(v.id)].map((key) => ({
          id: route(v.id, key),
          context: v.title,
        }))
      ),
  ].flatMap(({ id, context }) => {
    if (id === address) return []
    const title = (draftTitle(id) || briefs[id])?.trim()
    return title
      ? [{ id, context, title: title.replace(/\s+/g, " ").slice(0, 100) }]
      : []
  })
  function setProject(name: string) {
    setDest((old) => ({ ...old, [page]: name }))
  }
  const poolName = inLibrary
    ? project
    : page === "styles"
      ? gallery.project
      : target
  const projectPools = new Map(pools.map((pool) => [pool.project, pool]))
  const shared = poolName ? (projectPools.get(poolName)?.items ?? []) : []
  const globalMedia = projectPools.get("")?.items ?? []
  useLayoutEffect(() => {
    if (queued.current.length && insert.current) {
      insert.current(queued.current)
      queued.current = []
    }
  }, [creating, address])
  async function addMedia(project: string, files: LocalInput[]) {
    const sources: Record<string, File | string> = {}
    const items = files.map((f) => {
      const id = crypto.randomUUID()
      sources[id] = "folder" in f ? f.folder : f
      return {
        id,
        name: f.name,
        mime:
          "folder" in f
            ? "inode/directory"
            : f.type || "application/octet-stream",
      }
    })
    if (!files.length && projects.includes(project)) throw Error("duplicate")
    setPools(await window.chop.pool(project, items, sources))
  }
  function startVideo(project: string) {
    const base = newId(project)
    const slot =
      (draftTitle(base) && (page === base || !project)) ||
      (dest[base] != null && dest[base] !== project)
        ? "new/" + crypto.randomUUID()
        : base
    if (slot !== base) setDest((old) => ({ ...old, [slot]: project }))
    open(slot)
  }
  function openTimeline(v: Video) {
    if (busy || active(v.id)) return
    if (v.id === page) open(address)
    else openVideo(v)
    editCut(true)
  }
  const editFromShortcut = useEffectEvent(() => {
    if (video) openTimeline(video)
  })
  const saving = useRef(false)
  async function update(v: Video, selected = v.id) {
    if (saving.current) return false
    saving.current = true
    working(true)
    try {
      const saved = await persist(v, false, selected)
      if (v.project) setPools(await window.chop.pools())
      save((all) =>
        [saved, ...all.filter((x) => x.id !== saved.id)].sort(
          (a, b) => b.time - a.time
        )
      )
      warn("")
      return true
    } catch (e) {
      console.error(e)
      const reason = String(e)
      warn(
        reason.includes("Missing folder")
          ? "An attached folder has moved or been deleted. Remove it, then attach it again."
          : reason.includes("ENOSPC")
            ? "There isn’t enough space on this Mac to save the attached files."
            : "Couldn’t save this video. Check that the attached files are still available, then try again."
      )
      return false
    } finally {
      working(false)
      saving.current = false
    }
  }
  async function changeQueued(index: number, m: Message, action: QueueAction) {
    if (!currentJob?.inputId) return
    const { inputId, provider } = currentJob
    const changed = await window.chop
      .changeQueued({ id: page, inputId, index, text: m.text, action })
      .catch(() => false)
    if (!changed)
      return warn(
        action === "steer"
          ? names[provider] +
              " couldn’t take that message now. It’s still in the queue."
          : "That message is no longer waiting in the queue."
      )
    warn("")
    if (action === "edit") insert.current?.(m)
  }
  async function send(m: Message, mode?: InputMode) {
    if (busy || (active(page) && !mode)) return false
    const ids = resolveTargets(m, page, linkedIds, videos, pools, archived)
    if (!ids) {
      warn(
        "A mentioned item is no longer available. Update the @ mention and try again."
      )
      return false
    }
    if (ids.some((id) => active(id) && jobs[id]?.ownerId !== page)) {
      warn(
        "A linked video is busy. Wait for it to finish or remove it from this message."
      )
      return false
    }
    if (mode === "steer" && ids.some((id) => jobs[id]?.ownerId !== page)) {
      warn("Choose Queue to include more videos on the next turn.")
      return false
    }
    if (ids.length) m = { ...m, targets: ids }
    const brief = creating ? briefs[page] || "" : ""
    const wrongStyle = m.assets.find(
      (a) =>
        a.styleId &&
        samples.some(
          (s) => s.id === a.styleId && s.project && s.project !== target
        )
    )
    if (wrongStyle) {
      warn(
        "#" +
          wrongStyle.name +
          " belongs to a different project. Remove it or switch projects before sending."
      )
      return false
    }
    if (mode) {
      if (!currentJob?.inputId) return false
      try {
        if (!(await deliver(page, currentJob.inputId, mode, m))) {
          warn(
            mode === "steer"
              ? names[currentJob.provider] +
                  " couldn’t take that instruction. Your draft is still here. Try Queue or send it again."
              : "The turn ended before that message could be queued. Send your draft again."
          )
          return false
        }
        clearSelection()
        warn("")
        if (target && m.assets.length) void window.chop.pools().then(setPools)
        return true
      } catch {
        warn("Couldn’t save this message. Your draft is still here.")
        return false
      }
    }
    const id = video?.id || crypto.randomUUID()
    const key = video ? threadId : id
    const next = withConversation(
      {
        id,
        title: workingTitle(m),
        project: target,
        messages: [],
        ...video,
        time: new Date().getTime(),
      },
      key,
      [...conversation, { ...m, brief, role: "user", provider }]
    )
    if (!(await update(next, key))) return false
    setUnsent((old) => {
      const copy = { ...old }
      delete copy[key]
      return copy
    })
    clearSelection()
    if (creating) {
      if (page === "new" || projects.map(newId).includes(page))
        setDest((old) => {
          const copy = { ...old }
          delete copy[page]
          return copy
        })
      setBriefs((old) => {
        const copy = { ...old }
        delete copy[page]
        return copy
      })
    }
    if (archived.includes(next.id)) setArchived(next.id, false)
    rememberThread(route(next.id, key))
    open(route(next.id, key))
    ask(next.id, key)
    const thread = threads(next).find((t) => t.id === key)!
    if (
      !thread.threadTitle &&
      thread.messages.filter((m) => m.role !== "assistant").length <= 3
    )
      void suggestName(next, key)
    return true
  }
  const allAssets = video ? allMessages(video).flatMap((m) => m.assets) : []
  const chatAssets = new Map(allAssets.map((a) => [a.id, a]))
  const refs = conversation.flatMap((m) => m.assets).filter((a) => a.reference)
  const videoFiles = [
    ...new Map(
      allAssets.filter((a) => a.media && !a.reference).map((a) => [a.media, a])
    ).values(),
  ]
  const media = videoFiles.filter(isMedia)
  const known = useLibraryChoices(
    videos,
    pools,
    archived,
    target,
    video,
    threadId,
    archivedProjects
  )
  const cut = !!video && hasCut(video)
  const visiblePreview = preview && !!(media.length || cut)
  const sidebar = sidebarChoice ?? !(narrow && visiblePreview)
  const showOriginal = !cut
  function playSource(file: string, start: number, end: number) {
    const source = media.find((a) => a.media === file)
    if (!source) return
    setPreview(true)
    select((old) => ({ ...old, [page]: source.id }))
    setCue({ id: page, media: file, start, end })
  }
  const unplaced = media.filter(
    (a) => !a.mime?.startsWith("image/") && !a.duration
  )
  const asset =
    media.find((a) => a.id === selected[page]) ??
    (showOriginal ? media[0] : undefined)
  useEffect(() => {
    if (
      visiblePreview &&
      !asset &&
      unseen[page] &&
      viewing === page + video?.revision
    ) {
      const timer = setTimeout(
        () => flag((old) => ({ ...old, [page]: false })),
        800
      )
      return () => clearTimeout(timer)
    }
  }, [page, asset, visiblePreview, unseen, viewing, video?.revision])
  function library(q = "") {
    search("")
    open(q ? "folder/" + q : "library")
    const input = document.querySelector<HTMLDivElement>(
      ".library .search-field"
    )
    input?.focus({ preventScroll: true })
    input?.scrollIntoView({ block: "nearest" })
  }
  const projectInput = naming && (
    <ProjectName
      projects={projects}
      close={() => setNaming(false)}
      save={async (name) => {
        await addMedia(name, [])
        if (creating) setProject(name)
        else library(name)
      }}
    />
  )
  function projectOptions(current: string) {
    return ["", ...activeProjects].map((name) => ({
      label: name || "No Project",
      id: "move:" + name,
      checked: name === current,
    }))
  }
  function pruneHistory(ids: Set<string>, fallback: string) {
    navigate((n) => ({
      ...n,
      stack: n.stack.map((s) =>
        ids.has(s.startsWith("thread/") ? s.split("/")[1] : s) ? fallback : s
      ),
      visited: [
        ...new Set(
          n.visited.flatMap((id) => {
            if (!ids.has(id)) return [id]
            return id === n.stack[n.index] || fallback !== "library"
              ? [fallback]
              : []
          })
        ),
      ],
    }))
  }
  async function changeProject(name: string, next: string | null) {
    if (name === next) return
    if (next && projects.includes(next)) throw Error("duplicate")
    const ids = new Set(
      videos.filter((v) => v.project === name).map((v) => v.id)
    )
    if (busy || [...ids].some(active)) throw Error("busy")
    const refreshed = await window.chop.changeProject(name, next)
    setPools(refreshed)
    // An empty new-video page has no saved draft yet. Keep its route stable
    // and update the destination even when it only exists in navigation history.
    setDest((current) => {
      const mapped = { ...current }
      const slots = new Set([...draftList, ...Object.keys(current)])
      if (visited.includes(newId(name)) || stack.includes(newId(name)))
        slots.add(newId(name))
      for (const id of slots) {
        if ((current[id] ?? id.slice(4)) === name) mapped[id] = next ?? ""
      }
      return mapped
    })
    reassignStyles(name, next)
    setGallery((g) => (g.project === name ? { ...g, project: next || "" } : g))
    save((all) =>
      next
        ? all.map((v) => (v.project === name ? { ...v, project: next } : v))
        : all.filter((v) => !ids.has(v.id))
    )
    if (!next) {
      if (hiddenProjects.has(name)) archiveProject(name, false)
      const keep = archived.filter((id) => !ids.has(id))
      archive(keep)
      localStorage.setItem(draftKey("archived"), JSON.stringify(keep))
    }
    pruneHistory(
      new Set(["folder/" + name, ...(next ? [] : ids)]),
      next ? "folder/" + next : "library"
    )
  }
  function editingProject(name: string, row: ProjectLocation) {
    return renaming?.name === name && renaming.row === row
  }
  function projectLabel(name: string, row: ProjectLocation) {
    if (!editingProject(name, row)) return name
    return (
      <ProjectName
        original={name}
        projects={projects}
        close={() =>
          renameProject((current) =>
            current === renaming ? undefined : current
          )
        }
        save={(next) => changeProject(name, next)}
      />
    )
  }
  async function projectMenu(name: string, row: ProjectLocation) {
    const locked =
      busy || videos.some((v) => v.project === name && active(v.id))
    const choice = await window.chop.menu([
      { label: "New Video", id: "new" },
      { label: "Project Media", id: "media" },
      { label: "-" },
      { label: "Rename Project…", id: "rename", enabled: !locked },
      { label: "Show in Finder", id: "show" },
      { label: "-" },
      {
        label: hiddenProjects.has(name) ? "Restore Project" : "Archive Project",
        id: "archive",
        enabled: !locked,
      },
      { label: "Move Project to Trash…", id: "trash", enabled: !locked },
    ])
    if (choice === "archive") archiveProject(name, !hiddenProjects.has(name))
    if (choice === "new") startVideo(name)
    if (choice === "show") warn(await window.chop.showProject(name))
    if (choice === "media") {
      library(name)
      showMedia(true)
    }
    if (choice === "rename") renameProject({ name, row })
    if (choice === "trash")
      confirmRemoval({ kind: "project", id: name, title: name })
  }
  function projectMore(name: string, row: ProjectLocation) {
    return (
      <button
        aria-label={"Actions for project " + name}
        aria-haspopup="menu"
        className="project-more"
        onClick={() => projectMenu(name, row)}
      >
        <Icon icon={MoreHorizontalIcon} size={16} />
      </button>
    )
  }
  function projectContext(name: string, row: ProjectLocation) {
    return (e: React.MouseEvent) => {
      e.preventDefault()
      void projectMenu(name, row)
    }
  }
  async function draftMenu(id: string, title: string, parent: string) {
    const choice = await window.chop.menu([
      { label: "Resume Draft", id: "resume" },
      { label: "Move to Project", children: projectOptions(parent) },
      { label: "-" },
      { label: "Discard Draft…", id: "discard" },
    ])
    if (choice === "resume") open(id)
    if (choice?.startsWith("move:"))
      setDest((old) => ({ ...old, [id]: choice.slice(5) }))
    if (choice === "discard") confirmRemoval({ kind: "draft", title, id })
  }
  const affected =
    removal?.kind === "project"
      ? videos.filter((v) => v.project === removal.id)
      : []
  const removalPool =
    removal?.kind === "project"
      ? pools.find((p) => p.project === removal.id)
      : undefined
  const archiveCount = affected.filter((v) => archived.includes(v.id)).length
  const projectSummary = [
    affected.length +
      " video" +
      (affected.length === 1 ? "" : "s") +
      (archiveCount ? " (" + archiveCount + " archived)" : ""),
    (removalPool?.items.length || 0) +
      " shared file" +
      (removalPool?.items.length === 1 ? "" : "s"),
  ].join(" and ")

  async function removeItem() {
    if (!removal || busy) return
    const { id, kind } = removal
    if (kind === "project") {
      if (
        affected.some(hasDraft) ||
        [...restored.values()].some((d) =>
          (
            d?.attrs?.attachments ??
            d?.content?.map((n) => n.attrs?.item) ??
            []
          ).some((a) =>
            a?.src?.startsWith("chop://pool/" + removalPool?.key + "/")
          )
        )
      ) {
        warn(
          "An unsent draft uses this project’s files or videos. Send it or remove the attachments first."
        )
        confirmRemoval(undefined)
        return
      }
    }
    if (kind !== "draft") {
      const removed = kind === "video" ? [id] : affected.map((v) => v.id)
      if (
        [...restored.values()].some((d) =>
          d?.attrs?.attachments?.some(
            (a) => a.sourceVideo && removed.includes(a.sourceVideo)
          )
        )
      ) {
        warn(
          "An unsent draft uses a file from this video. Send it or remove the attachment first."
        )
        confirmRemoval(undefined)
        return
      }
    }
    if (kind === "video" && videos.some((v) => v.id === id && hasDraft(v))) {
      warn("Send or clear the unsent message in this video first.")
      confirmRemoval(undefined)
      return
    }
    working(true)
    try {
      if (kind === "project") await changeProject(id, null)
      if (kind === "video") {
        await window.chop.trashVideo(id)
        save((all) => all.filter((v) => v.id !== id))
        setArchived(id, false)
        pruneHistory(new Set([id]), "library")
      }
      if (kind === "draft") {
        await discardDraft(draftKey(id))
        const [, videoId, pending] = id.split("/")
        if (pending && unsent[pending] === videoId) {
          setUnsent((old) => {
            const next = { ...old }
            delete next[pending]
            return next
          })
          navigate((n) => ({
            ...n,
            stack: n.stack.map((s) => (s === id ? videoId : s)),
          }))
        }
        setBriefs((old) => {
          const copy = { ...old }
          delete copy[id]
          return copy
        })
        setDest((old) => {
          const copy = { ...old }
          delete copy[id]
          return copy
        })
        if (id === "new" || id.startsWith("new/"))
          pruneHistory(new Set([id]), "library")
      }
      warn("")
    } catch {
      warn(
        "Couldn’t remove this " +
          kind +
          ". Check for running jobs and folder access."
      )
    } finally {
      working(false)
      confirmRemoval(undefined)
    }
  }
  function editingVideo(v: Video, row: VideoLocation) {
    return editingTitle?.id === v.id && editingTitle.row === row
  }
  function videoLabel(v: Video, row: VideoLocation) {
    if (!editingVideo(v, row)) return v.title
    return (
      <textarea
        rows={1}
        wrap={row === "sidebar" ? "soft" : "off"}
        key={v.id}
        className="inline-name"
        aria-label="Rename video"
        defaultValue={v.title}
        autoFocus
        onFocus={(e) => e.currentTarget.select()}
        onContextMenu={(e) => e.stopPropagation()}
        onKeyDown={(e) => {
          if (e.nativeEvent.isComposing) return
          if (e.key === "Escape") e.currentTarget.value = v.title
          if (e.key === "Escape" || e.key === "Enter") {
            e.preventDefault()
            e.stopPropagation()
            e.currentTarget.blur()
          }
        }}
        onBlur={(e) => {
          editTitle(undefined)
          const title = e.target.value.replace(/[\r\n]+/g, " ").trim()
          if (title && title !== v.title) void update({ ...v, title })
        }}
      />
    )
  }
  async function actions(v: Video, row: VideoLocation | "header" = "sidebar") {
    const hidden = archived.includes(v.id)
    const locked = busy || active(v.id)
    const id = await window.chop.menu([
      { id: "rename", label: "Rename Video…", enabled: !locked },
      { id: "suggest", label: "Suggest a Name", enabled: !busy },
      { id: "timeline", label: "Open Timeline Editor", enabled: !locked },
      { id: "thread", label: "New Thread", enabled: !busy },
      { id: "episode", label: "Next Episode", enabled: !locked },
      {
        id: "variation",
        label: "New Variation",
        enabled: hasCut(v) && !locked,
      },
      { label: "-" },
      {
        label: "Move to Project",
        children: projectOptions(v.project),
        enabled: !locked,
      },
      { label: "Show in Finder", id: "show" },
      { label: "-" },
      {
        label: hidden ? "Restore from Archive" : "Archive",
        id: "archive",
        enabled: !locked,
      },
      { label: "Move Video to Trash…", id: "trash", enabled: !locked },
    ])
    if (id) await videoAction(v, row, id)
  }
  async function videoAction(
    v: Video,
    row: VideoLocation | "header",
    id: string
  ) {
    if (id === "show") {
      warn(await window.chop.reveal(v.id))
      return
    }
    if (id === "thread") return newThread(v)
    if (id === "suggest") return requestName(v, v.id, "video")
    if (busy || active(v.id)) return
    if (id === "rename") {
      if (row === "header")
        document
          .querySelector<HTMLInputElement>('[aria-label="Video name"]')
          ?.select()
      else editTitle({ id: v.id, row })
    }
    if (id === "trash")
      confirmRemoval({ kind: "video", id: v.id, title: v.title })
    if (id === "archive") setArchived(v.id, !archived.includes(v.id))
    if (id === "timeline") openTimeline(v)
    if (id === "episode") episode(v)
    if (id === "variation" && hasCut(v)) void variation(v)
    if (id.startsWith("move:") && id.slice(5) !== v.project)
      await update({ ...v, project: id.slice(5) })
  }
  function commands(switching: boolean) {
    // Resolve IDs against the current library so renames, deletions and live
    // draft text are reflected even when the navigation stack has branched.
    const pages = new Map<string, Command>()
    function destination(
      id: string,
      label: string,
      icon: Command["icon"],
      detail?: string
    ) {
      pages.set(id, {
        label,
        icon,
        detail,
        run: () => {
          if (id === page) return
          const targetVideo = videos.find((v) => v.id === id)
          if (targetVideo) openVideo(targetVideo)
          else open(id)
        },
      })
    }
    destination("library", "Library", LibraryBigIcon)
    destination("styles", "Styles", PaintbrushIcon)
    destination("archive", "Archive", Archive02Icon)
    for (const name of activeProjects)
      destination("folder/" + name, name, Folder01Icon, "Project")
    for (const id of new Set([
      ...visited,
      ...draftList,
      ...Object.keys(briefs),
    ])) {
      if (id !== "new" && !id.startsWith("new/")) continue
      const title = draftTitle(id) || briefs[id]
      if (!title && id !== "new" && !stack.includes(id)) continue
      const parent = dest[id] ?? id.slice(4)
      if (hiddenProjects.has(parent)) continue
      destination(
        id,
        title?.slice(0, 100) || "New video",
        ChatIcon,
        [parent, title && "Draft"].filter(Boolean).join(" · ")
      )
    }
    for (const v of videos)
      if (!hiddenProjects.has(v.project))
        destination(
          v.id,
          v.title,
          Film01Icon,
          [v.project, archived.includes(v.id) ? "Archived" : "Video"]
            .filter(Boolean)
            .join(" · ")
        )
    const tabs = visited.flatMap((id) => {
      if (id !== page && archived.includes(id)) return []
      return pages.get(id) ?? []
    })
    if (switching) return tabs

    const items: Command[] = []
    function add(
      label: string,
      icon: Command["icon"],
      run: Command["run"],
      shortcut?: string,
      keywords?: string
    ) {
      items.push({ label, icon, run, shortcut, keywords })
    }
    add(
      "New video",
      Add01Icon,
      () => startVideo(project),
      bindings.video,
      "create draft"
    )
    add(
      "Search library",
      LibraryBigIcon,
      () => library(),
      bindings.library,
      "open find"
    )
    add(
      "Style library",
      PaintbrushIcon,
      () => manage(),
      undefined,
      "styles browse"
    )
    add(
      "New project",
      FolderAddIcon,
      () => {
        if (!creating || task) library()
        setNaming(true)
      },
      undefined,
      "create folder"
    )
    if (!task && page !== "styles") {
      add(
        "New style",
        PaintbrushIcon,
        () => manage({ create: true }),
        undefined,
        "create"
      )
    }
    add("Open archive", Archive02Icon, () => {
      search("")
      open("archive")
    })
    if (tabs[1])
      add("Switch to previous tab", tabs[1].icon, tabs[1].run, "⌃Tab", "recent")
    if (task || index)
      add(
        "Go back",
        ArrowLeft01Icon,
        task?.close ?? (() => travel(-1)),
        bindings.back
      )
    if (!task && index < stack.length - 1)
      add("Go forward", ArrowRight01Icon, () => travel(1), bindings.forward)
    add(
      sidebar ? "Hide sidebar" : "Show sidebar",
      LayoutLeftIcon,
      () => toggle(!sidebar),
      bindings.sidebar,
      "toggle"
    )
    if (!task && video)
      add(
        preview ? "Hide preview" : "Show preview",
        LayoutRightIcon,
        () => setPreview(!preview),
        bindings.preview,
        "toggle"
      )
    add(
      theme === "dark" ? "Switch to light mode" : "Switch to dark mode",
      theme === "dark" ? Sun03Icon : Moon02Icon,
      () => themeChange(theme === "dark" ? "light" : "dark"),
      undefined,
      "toggle appearance theme"
    )
    add(
      "Settings",
      Settings01Icon,
      () => openSettings(),
      "⌘,",
      "preferences shortcuts permissions tools system appearance"
    )
    if (!task) {
      add(
        "Set up Tensile Studio",
        Settings01Icon,
        () => showGuide("setup"),
        undefined,
        "install tools"
      )
      add(
        "Welcome to Tensile Studio",
        Film01Icon,
        () => showGuide("welcome"),
        undefined,
        "getting started sample project"
      )
    }
    if (!task && (creating || video)) {
      add(
        "Focus prompt",
        ChatIcon,
        () => document.querySelector<HTMLElement>(".entry")?.focus(),
        undefined,
        "chat message composer"
      )
      if (!busy && !active(page)) {
        for (const option of projectOptions(target)) {
          if (option.checked) continue
          const name = option.id.slice(5)
          add(
            "Move to " + option.label,
            Folder01Icon,
            () =>
              video ? update({ ...video, project: name }) : setProject(name),
            undefined,
            "change destination project"
          )
        }
      }
    }
    if (!task && creating && draftTitle(page) && !busy) {
      add("Discard draft…", Delete02Icon, () =>
        confirmRemoval({ kind: "draft", id: page, title: draftTitle(page)! })
      )
    }
    if (!task && video) {
      const action = (id: string) => () => videoAction(video, "header", id)
      add(
        "New thread in video",
        ChatIcon,
        () => newThread(video),
        bindings.thread
      )
      if (!busy && !active(video.id))
        add(
          "Timeline editor",
          Film01Icon,
          () => openTimeline(video),
          bindings.timeline
        )
      add("Show video in Finder", Folder02Icon, action("show"))
      if (!busy && !active(page)) {
        add("Rename video", Edit02Icon, action("rename"))
        add("Next episode", Add01Icon, action("episode"))
        if (cut) add("New variation", Copy01Icon, action("variation"))
        add(
          archived.includes(page) ? "Restore from archive" : "Archive video",
          Archive02Icon,
          action("archive")
        )
        add(
          "Move video to Trash…",
          Delete02Icon,
          action("trash"),
          undefined,
          "delete"
        )
      }
      if (cut)
        add("Watch current cut", Film01Icon, () => watch({ start: 0, end: 0 }))
      for (const source of media)
        add(
          "Preview " + source.name,
          Film01Icon,
          () => {
            setPreview(true)
            setCue(undefined)
            select((old) => ({ ...old, [page]: source.id }))
          },
          undefined,
          "original media"
        )
    }
    if (!task && project) {
      add("Show project in Finder", Folder02Icon, async () =>
        warn(await window.chop.showProject(project))
      )
      if (!busy && !videos.some((v) => v.project === project && active(v.id))) {
        add(
          hiddenProjects.has(project) ? "Restore project" : "Archive project",
          hiddenProjects.has(project) ? ArchiveRestoreIcon : Archive02Icon,
          () => archiveProject(project, !hiddenProjects.has(project))
        )
        add("Rename project", Edit02Icon, () =>
          renameProject({ name: project, row: "heading" })
        )
        add(
          "Move project to Trash…",
          Delete02Icon,
          () =>
            confirmRemoval({ kind: "project", id: project, title: project }),
          undefined,
          "delete"
        )
      }
    }
    // Local tools own their state and disabled checks. Expose only controls
    // in the frontmost workspace, with the same behavior as a direct click.
    const scope = document.querySelector(task ? ".task-page" : "main")
    for (const el of scope?.querySelectorAll<HTMLElement>(
      "[data-command]:is(:enabled, [data-native-search])"
    ) ?? []) {
      if (!el.getClientRects().length && !el.closest(".bins")) continue
      add(
        el.dataset.command!,
        CommandIcon,
        () => {
          if (!el.isConnected || el.matches(":disabled")) return
          el.focus({ preventScroll: true })
          if (el instanceof HTMLButtonElement) el.click()
          else el.scrollIntoView({ block: "nearest" })
        },
        el.dataset.shortcut
      )
    }
    for (const id of new Set([...visited, ...pages.keys()])) {
      const item = pages.get(id)
      if (id === page || !item?.detail) continue
      if (id.startsWith("folder/")) {
        items.push({ ...item, run: () => library(id.slice(7)) })
      } else items.push(item)
    }
    if (!task && page !== "styles") {
      for (const s of samples) {
        items.push({
          label: s.displayName || s.name,
          icon: PaintbrushIcon,
          detail: [s.project, "Style"].filter(Boolean).join(" · "),
          keywords: "#" + s.name,
          run: () => manage({ filter: s.name }),
        })
      }
    }
    return items
  }
  const [menu, setMenu] = useState<{ direction: number; items: Command[] }>()
  const [quote, setQuote] = useState<Quote>()
  useChatSelection(address, !!video && !task && !menu && !editor, setQuote)
  function showCommands(direction = 0) {
    const items = commands(direction !== 0)
    if (direction && items.length < 2) return
    setMenu({ direction, items })
  }
  const menuShortcut = useEffectEvent(showCommands)
  const libraryShortcut = useEffectEvent(() => library())
  // Only a project folder gives New video an implicit destination.
  const newFromShortcut = useEffectEvent((thread: boolean) => {
    if (!thread) startVideo(project)
    else if (video) newThread(video)
  })
  useEffect(() => {
    function menus(e: KeyboardEvent) {
      const tab = e.ctrlKey && !e.altKey && !e.metaKey && e.key === "Tab"
      if (
        (!tab && actionFor(e, bindings) !== "palette") ||
        e.isComposing ||
        document.querySelector("dialog:modal")
      )
        return
      e.preventDefault()
      e.stopPropagation()
      if (!e.repeat) menuShortcut(tab ? (e.shiftKey ? -1 : 1) : 0)
    }
    function keys(e: KeyboardEvent) {
      if (e.isComposing || e.defaultPrevented) return
      if (e.metaKey && e.key === ",") {
        e.preventDefault()
        openSettings()
        return
      }
      const action = actionFor(e, bindings)
      if (
        document.querySelector(".task-page") &&
        action !== "video" &&
        action !== "library"
      )
        return
      if (action === "back" || action === "forward") {
        e.preventDefault()
        travel(action === "back" ? -1 : 1)
      }
      if (action === "media") {
        const opener = document.querySelector<HTMLButtonElement>(
          ".media-pick,.project-shelf,.global-media"
        )
        if (opener) {
          e.preventDefault()
          opener.click()
        }
      }
      if (action === "library") {
        e.preventDefault()
        libraryShortcut()
      }
      if (action === "timeline") {
        e.preventDefault()
        editFromShortcut()
      }
      if (action === "video" || action === "thread") {
        e.preventDefault()
        newFromShortcut(action === "thread")
      }
      if (action === "sidebar" || action === "preview") {
        e.preventDefault()
        if (e.repeat || document.querySelector("dialog:modal")) return
        if (action === "preview") {
          if (document.querySelector(".workspace")) setPreview((v) => !v)
        } else toggle(!document.querySelector("main:not(.closed)"))
      }
    }
    window.addEventListener("keydown", menus, true)
    window.addEventListener("keydown", keys)
    return () => {
      window.removeEventListener("keydown", menus, true)
      window.removeEventListener("keydown", keys)
    }
  }, [travel, bindings])
  const selection = <span aria-hidden className="selection" />
  // A batch has a single conversation to steer or approve. Keep its targets
  // in Library and surface the one being inspected alongside the parent.
  const workingVideos = videos.filter(
    (v) => active(v.id) && (!jobs[v.id]?.ownerId || v.id === page)
  )
  const archivedVideos = videos.filter(
    (v) => archived.includes(v.id) && !active(v.id)
  )
  const archiveSize = hiddenProjects.size + archivedVideos.length
  const nav = (v: Video) => {
    const hidden = archived.includes(v.id)
    const job = jobs[v.id]
    const attention =
      job?.approval || job?.questions || job?.error || exportFailed(job)
    const state =
      unseen[v.id] && !attention && !active(v.id)
        ? "New cut"
        : exported[v.id] && !active(v.id) && page !== v.id
          ? "Exported"
          : videoDetail(v, job)
    const extra =
      job && !attention
        ? Object.values(jobs).filter((j) => j.ownerId === v.id).length
        : 0
    const detail = extra
      ? extra + 1 + " videos · " + state
      : v.project && state !== v.project && !state.startsWith(v.project + " · ")
        ? v.project + " · " + state
        : state
    return (
      <div
        className="nav-video"
        key={v.id}
        onContextMenu={(e) => {
          e.preventDefault()
          void actions(v)
        }}
      >
        <NameButton
          editing={editingVideo(v, "sidebar")}
          key={v.id}
          className={"video-row" + (page === v.id ? " current" : "")}
          aria-current={page === v.id ? "page" : undefined}
          aria-label={v.title}
          aria-description={detail}
          title={v.title + " — " + detail}
          onClick={() => openVideo(v)}
        >
          {page === v.id && selection}
          {(attention || active(v.id)) && (
            <span className="video-state">
              {attention ? (
                <Icon icon={AlertCircleIcon} size={16} />
              ) : (
                <i className="spinner" />
              )}
            </span>
          )}
          <span className="video-info">
            <span className="video-title">{videoLabel(v, "sidebar")}</span>
            <span className="video-detail">
              <span>{detail}</span>
              {!active(v.id) && Number.isFinite(v.time) && (
                <LastEdit time={v.time} />
              )}
            </span>
          </span>
        </NameButton>
        <div className="row-options">
          {active(v.id) && !job?.ownerId && (
            <button
              aria-label={
                (job?.exporting ? "Cancel export of " : "Stop ") + v.title
              }
              title={job?.exporting ? "Cancel export" : "Stop"}
              onClick={() => window.chop.stop(v.id)}
            >
              <Icon icon={StopIcon} size={15} />
            </button>
          )}
          {!active(v.id) && (
            <button
              className="archive-action"
              disabled={busy}
              aria-label={(hidden ? "Restore " : "Archive ") + v.title}
              title={hidden ? "Restore from Archive" : "Archive"}
              onClick={() => setArchived(v.id, !hidden)}
            >
              <Icon
                icon={hidden ? ArchiveRestoreIcon : Archive02Icon}
                size={16}
              />
            </button>
          )}
          <button
            title="More actions"
            aria-label={"Video actions for " + v.title}
            onClick={() => actions(v)}
          >
            <Icon icon={MoreHorizontalIcon} size={15} />
          </button>
        </div>
      </div>
    )
  }
  const projectRow = (p: string) => {
    const count = videos.filter(
      (v) => !archived.includes(v.id) && v.project === p
    ).length
    const summary = count + " video" + (count === 1 ? "" : "s")
    return (
      <div
        key={projectPools.get(p)?.key ?? p}
        className="project-row"
        onContextMenu={projectContext(p, "sidebar")}
      >
        <NameButton
          editing={editingProject(p, "sidebar")}
          aria-label={p}
          aria-description={summary}
          title={p + " — " + summary}
          className={project === p ? "current" : ""}
          onClick={() => library(p)}
        >
          {project === p && selection}
          <Icon icon={Folder01Icon} size={17} />
          <span>{projectLabel(p, "sidebar")}</span>
          <small className="project-count">{count}</small>
        </NameButton>
        {projectMore(p, "sidebar")}
      </div>
    )
  }
  const recent = videos
    .filter(
      (v) =>
        !active(v.id) &&
        !archived.includes(v.id) &&
        !hiddenProjects.has(v.project)
    )
    .sort(
      (a, b) =>
        Number(!!jobs[b.id]?.error || !!unseen[b.id]) -
        Number(!!jobs[a.id]?.error || !!unseen[a.id])
    )
  const visible = recent.filter(
    (v, i) =>
      i < 6 || jobs[v.id]?.error || unseen[v.id] || exportFailed(jobs[v.id])
  )
  if (
    video &&
    !archived.includes(video.id) &&
    !hiddenProjects.has(video.project) &&
    !active(video.id) &&
    !visible.includes(video)
  )
    visible.push(video)
  const warning = error && !removal && (
    <div role="alert" className={video ? "handoff chat-warning" : undefined}>
      <span>{error}</span>
      <button onClick={() => warn("")}>Dismiss</button>
    </div>
  )
  const workspace = (
    <TaskBack.Provider value={registerTask}>
      <ManageStyles.Provider value={manage}>
        <TensileDialogs state={settings} send={changeSetting} />
        <main className={sidebar ? "" : "closed"}>
          <header>
            {window.tensile && <BackToTensile />}
            <button
              className="toggle-sidebar"
              aria-label="Toggle sidebar"
              title={"Toggle sidebar (" + bindings.sidebar + ")"}
              aria-expanded={sidebar}
              onClick={() => toggle(!sidebar)}
            >
              <Icon icon={LayoutLeftIcon} size={18} />
            </button>
            <nav>
              <button
                aria-label="Back"
                disabled={!task && !index}
                onClick={task?.close ?? (() => travel(-1))}
              >
                <Icon icon={ArrowLeft01Icon} size={19} strokeWidth={2} />
              </button>
              <button
                aria-label="Forward"
                disabled={!!task || index === stack.length - 1}
                onClick={() => travel(1)}
              >
                <Icon icon={ArrowRight01Icon} size={19} strokeWidth={2} />
              </button>
            </nav>
            {video && (
              <div className="window-title" key={video.id}>
                <button
                  title="Show in Library"
                  onClick={() => library(video.project)}
                >
                  {video.project || "Library"} /
                </button>
                <input
                  disabled={busy || active(page)}
                  key={video.title}
                  aria-label="Video name"
                  onKeyDown={(e) => {
                    if (e.key === "Escape") {
                      e.currentTarget.value = video.title
                      e.currentTarget.blur()
                    }
                    if (e.key === "Enter") e.currentTarget.blur()
                  }}
                  defaultValue={video.title}
                  onBlur={async (e) => {
                    if (
                      e.target.value.trim() &&
                      e.target.value.trim() !== video.title
                    ) {
                      if (
                        !(await update({
                          ...video,
                          title: e.target.value.trim(),
                        }))
                      )
                        e.target.value = video.title
                    } else e.target.value = video.title
                  }}
                />
                <button
                  onContextMenu={(e) => {
                    e.preventDefault()
                    void actions(video, "header")
                  }}
                  className="video-options"
                  aria-label="Video actions"
                  onClick={() => actions(video, "header")}
                >
                  <Icon icon={MoreHorizontalIcon} size={17} />
                </button>
              </div>
            )}
            {video && (
              <ThreadPicker
                key={"picker/" + video.id}
                rename={
                  busy || active(page)
                    ? undefined
                    : (id, threadTitle) => {
                        const next =
                          video.id === id
                            ? { ...video, threadTitle }
                            : {
                                ...video,
                                threads: video.threads?.map((t) =>
                                  t.id === id ? { ...t, threadTitle } : t
                                ),
                              }
                        void update(next, id)
                      }
                }
                suggest={busy ? undefined : (id) => void requestName(video, id)}
                video={video}
                videos={videos}
                threadId={threadId}
                job={videoJob}
                draftTitle={(key) => draftTitle(route(page, key))}
                drafts={draftThreads(video.id)}
                open={open}
                create={() => newThread(video)}
              />
            )}
            {creating &&
              (projectInput || (
                <NameButton
                  editing={editingProject(target, "destination")}
                  onContextMenu={(e) => {
                    if (target) {
                      e.preventDefault()
                      void projectMenu(target, "destination")
                    }
                  }}
                  className="destination"
                  aria-label="Destination project"
                  title={target || "No project"}
                  onClick={async () => {
                    const choice = await window.chop.menu([
                      ...projectOptions(target),
                      { label: "-" },
                      { label: "New Project…", id: "create" },
                    ])
                    if (choice === "create") setNaming(true)
                    else if (choice !== null) setProject(choice.slice(5))
                  }}
                >
                  <Icon icon={Folder01Icon} size={15} />
                  <span>
                    {target
                      ? projectLabel(target, "destination")
                      : "No project"}
                  </span>
                  <Icon icon={ArrowDown01Icon} size={14} />
                </NameButton>
              ))}
            <div id="window-tools" />
            {video && (
              <button
                className="toggle-preview"
                aria-label={preview ? "Hide preview" : "Show preview"}
                aria-expanded={preview}
                title={
                  (preview ? "Hide" : "Show") +
                  " preview (" +
                  bindings.preview +
                  ")"
                }
                onClick={() => setPreview(!preview)}
              >
                <Icon icon={LayoutRightIcon} size={18} />
              </button>
            )}
            {inLibrary && !isArchive && (
              <button
                className="window-action"
                onClick={() => startVideo(project)}
              >
                <Icon icon={Add01Icon} strokeWidth={2.3} size={16} />
                New video
              </button>
            )}
          </header>
          <aside inert={!sidebar} aria-hidden={!sidebar}>
            <button
              className={creating ? "current" : ""}
              onClick={() => startVideo(project)}
            >
              {creating && selection}
              <Icon icon={creating ? ChatIcon : Add01Icon} size={19} />
              New video<kbd>{bindings.video}</kbd>
            </button>
            <button
              className={page === "library" && !project ? "current" : ""}
              onClick={() => library()}
            >
              {page === "library" && !project && selection}
              <Icon icon={LibraryBigIcon} size={19} />
              Library
            </button>
            <button
              aria-label="Style library"
              className={page === "styles" ? "current" : ""}
              onClick={() => manage({})}
            >
              {page === "styles" && selection}
              <Icon icon={PaintbrushIcon} size={19} /> Styles
            </button>
            <div className="sidebar-list scroll-fade">
              {workingVideos.length > 0 && (
                <>
                  <h3>Working</h3>
                  {workingVideos
                    .sort(
                      (a, b) =>
                        Number(
                          !!(jobs[b.id]?.approval || jobs[b.id]?.questions)
                        ) -
                        Number(
                          !!(jobs[a.id]?.approval || jobs[a.id]?.questions)
                        )
                    )
                    .map(nav)}
                </>
              )}
              {sidebarDrafts.length > 0 && (
                <>
                  <h3>Drafts</h3>
                  {sidebarDrafts.map(({ id, title, context }) => (
                    <div className="sidebar-draft" key={id}>
                      <button
                        title={[context, title].filter(Boolean).join(" · ")}
                        aria-label={"Resume draft " + title}
                        onClick={() => open(id)}
                      >
                        <Icon icon={Edit02Icon} size={16} />
                        <span>
                          {title}
                          {context && <small>{context}</small>}
                        </span>
                      </button>
                      <button
                        disabled={busy}
                        title="Discard draft"
                        aria-label={"Discard draft " + title}
                        onClick={() =>
                          confirmRemoval({ kind: "draft", title, id })
                        }
                      >
                        <Icon icon={Cancel01Icon} size={15} />
                      </button>
                    </div>
                  ))}
                </>
              )}
              {visible.length > 0 && (
                <>
                  <h3>Recent</h3>
                  {visible.map(nav)}
                </>
              )}
              {activeProjects.length > 0 && (
                <>
                  <h3>Recent projects</h3>
                  {recentProjects.map(projectRow)}
                </>
              )}
            </div>
            {archiveSize > 0 && (
              <SidebarArchive count={archiveSize}>
                {() => (
                  <>
                    {[...hiddenProjects].map(projectRow)}
                    {archivedVideos.map(nav)}
                  </>
                )}
              </SidebarArchive>
            )}
            <div className="foot">
              <button title="Settings" onClick={() => openSettings()}>
                <Icon icon={Settings01Icon} size={17} />
              </button>
              <button
                className="bottom"
                title={"Command palette (" + bindings.palette + ")"}
                aria-label="Command palette"
                onClick={() => showCommands()}
              >
                <Icon icon={Search01Icon} size={17} />
              </button>
            </div>
          </aside>
          <section className="surface">
            {busy && (
              <div className="saving" role="status">
                Saving locally…
              </div>
            )}
            {removal && (
              <div
                className="remove-confirmation"
                role="alert"
                onKeyDown={(e) => {
                  if (e.key === "Escape") confirmRemoval(undefined)
                }}
              >
                <div>
                  <strong>
                    {removal.kind === "draft" ? "Discard" : "Move"} “
                    {removal.title}”
                    {removal.kind !== "draft" ? " to Trash" : ""}?
                  </strong>
                  <small>
                    {removal.kind === "project"
                      ? "The project folder contains " +
                        projectSummary +
                        ". Saved styles stay in your library."
                      : removal.kind === "video"
                        ? "Includes this video’s chat, cuts and exports. Shared media stays in the project."
                        : "This unsent draft will be deleted permanently."}
                  </small>
                </div>
                <button autoFocus onClick={() => confirmRemoval(undefined)}>
                  Cancel
                </button>
                <button className="danger" disabled={busy} onClick={removeItem}>
                  {removal.kind === "draft" ? "Discard" : "Move to Trash"}
                </button>
              </div>
            )}
            {!video && warning}
            {creating ? (
              <div className="start">
                <motion.div layoutId="prompt" className="homebox">
                  <div className="mark" aria-hidden>
                    <span className="tensile-mark" />
                  </div>
                  {briefs[page] != null && (
                    <div className="episode">
                      <input
                        aria-label="Episode format"
                        placeholder="Optional format and length"
                        value={briefs[page]}
                        onChange={(e) =>
                          setBriefs((old) => ({
                            ...old,
                            [page]: e.target.value,
                          }))
                        }
                      />
                    </div>
                  )}
                  <Composer
                    insertRef={insert}
                    key={page}
                    agent={picker}
                    known={known}
                    pending={active(page)}
                    draftId={draftKey(page)}
                    restored={restored.get(draftKey(page))}
                    openMedia={() => showMedia(true)}
                    projectName={target}
                    send={send}
                  />
                </motion.div>
              </div>
            ) : page === "styles" ? (
              <StyleBook
                projects={projects}
                agent={{ provider, model, effort }}
                page
                key={gallery.filter}
                seed={{ filter: gallery.filter }}
                project={gallery.project}
                close={() => travel(-1)}
                onUseStyle={(a) => {
                  queued.current = [a]
                  const prev = stack[index - 1]
                  if (
                    prev === "new" ||
                    prev?.startsWith("new/") ||
                    prev?.startsWith("thread/") ||
                    videos.some((v) => v.id === prev)
                  )
                    travel(-1)
                  else startVideo(gallery.project)
                }}
              />
            ) : inLibrary ? (
              <div
                className="library"
                key={project ? (projectPools.get(project)?.key ?? page) : page}
              >
                <div className="library-heading">
                  <h1
                    onContextMenu={
                      project && !editingProject(project, "heading")
                        ? projectContext(project, "heading")
                        : undefined
                    }
                  >
                    {(project || isArchive) && (
                      <>
                        <button
                          className="breadcrumb"
                          onClick={() => {
                            if (hiddenProjects.has(project)) {
                              search("")
                              open("archive")
                            } else library()
                          }}
                        >
                          {hiddenProjects.has(project) ? "Archive" : "Library"}
                        </button>
                        <Icon
                          icon={ArrowRight01Icon}
                          size={17}
                          strokeWidth={2.5}
                        />
                      </>
                    )}
                    <span
                      onDoubleClick={() => {
                        if (project && !editingProject(project, "heading"))
                          renameProject({ name: project, row: "heading" })
                      }}
                    >
                      {project
                        ? projectLabel(project, "heading")
                        : isArchive
                          ? "Archive"
                          : "Library"}
                    </span>
                    {project && projectMore(project, "heading")}
                  </h1>
                  {hiddenProjects.has(project) && (
                    <button
                      disabled={busy}
                      onClick={() => archiveProject(project, false)}
                    >
                      <Icon icon={ArchiveRestoreIcon} size={16} /> Restore
                      project
                    </button>
                  )}
                  {!project && !isArchive && (
                    <>
                      <button
                        className="global-media"
                        data-command="Global media"
                        data-shortcut={bindings.media}
                        onClick={() => showMedia(true)}
                      >
                        <Icon icon={Film01Icon} size={16} /> Global media
                      </button>
                      <button
                        onClick={() => {
                          search("")
                          open("archive")
                        }}
                      >
                        <Icon icon={Archive02Icon} size={16} />
                        Archive
                      </button>
                      {projectInput || (
                        <button onClick={() => setNaming(true)}>
                          <Icon icon={Add01Icon} strokeWidth={2.3} size={16} />
                          New project
                        </button>
                      )}
                    </>
                  )}
                </div>
                <SearchField
                  autoFocus
                  placeholder={
                    project
                      ? "Search this project"
                      : isArchive
                        ? "Search archive"
                        : "Search videos, projects, notes and styles"
                  }
                  value={filter}
                  onChange={search}
                />
                <div className="page-results scroll-fade">
                  {!project && listedProjects.length > 0 && (
                    <>
                      <h2 className="section-name">
                        {isArchive ? "Archived projects" : "Projects"}
                      </h2>
                      <div className="folders">
                        {listedProjects.map((name) => {
                          const count = videos.filter(
                            (v) =>
                              v.project === name && !archived.includes(v.id)
                          ).length
                          return (
                            <div
                              className="project-row"
                              key={projectPools.get(name)?.key ?? name}
                              onContextMenu={projectContext(name, "card")}
                            >
                              <NameButton
                                editing={editingProject(name, "card")}
                                onClick={() => library(name)}
                              >
                                <Icon icon={Folder02Icon} size={26} />
                                <span>
                                  {projectLabel(name, "card")}
                                  <small>
                                    {count === 1
                                      ? "1 video"
                                      : count + " videos"}
                                  </small>
                                </span>
                              </NameButton>
                              {projectMore(name, "card")}
                            </div>
                          )
                        })}
                      </div>
                    </>
                  )}
                  {project && (
                    <button
                      onContextMenu={projectContext(project, "heading")}
                      className="project-shelf"
                      data-command="Project media"
                      data-shortcut={bindings.media}
                      onClick={() => showMedia(true)}
                    >
                      <div>
                        Project media
                        <small>
                          {shared.length
                            ? shared.length +
                              " shared " +
                              (shared.length === 1 ? "file" : "files")
                            : "Import footage to share across videos"}
                        </small>
                      </div>
                      {shared.slice(0, 4).map((a) => (
                        <span key={a.media} className="thumb">
                          <Media asset={a} />
                        </span>
                      ))}
                      <Icon icon={ArrowRight01Icon} size={18} />
                    </button>
                  )}
                  {styleMatches.length > 0 && (
                    <div className="project-list">
                      {styleMatches.map((s) => (
                        <button
                          key={s.name}
                          onClick={() => manage({ filter: s.name })}
                        >
                          #{s.name}
                        </button>
                      ))}
                    </div>
                  )}
                  {!isArchive &&
                    draftList.map((id) => {
                      const name = draftTitle(id) || briefs[id]
                      const parent = dest[id] ?? id.slice(4)
                      return name &&
                        (project
                          ? project === parent
                          : !hiddenProjects.has(parent)) &&
                        name.toLowerCase().includes(filter.toLowerCase()) ? (
                        <div
                          key={id}
                          className="project-row draft-row"
                          onContextMenu={(e) => {
                            e.preventDefault()
                            void draftMenu(id, name, parent)
                          }}
                        >
                          <button className="resume" onClick={() => open(id)}>
                            Resume draft · {parent && parent + " / "}
                            {name.slice(0, 60)}
                          </button>
                          <button
                            className="project-more"
                            aria-label="Draft actions"
                            aria-haspopup="menu"
                            onClick={() => draftMenu(id, name, parent)}
                          >
                            <Icon icon={MoreHorizontalIcon} size={16} />
                          </button>
                        </div>
                      ) : null
                    })}
                  {matches.length > 0 ? (
                    <h2 className="section-name">
                      {isArchive
                        ? "Archived videos"
                        : project
                          ? "Videos"
                          : "All videos"}
                    </h2>
                  ) : (
                    !styleMatches.length &&
                    (project || !listedProjects.length) && (
                      <div className="blank">
                        <Icon
                          icon={isArchive ? Archive02Icon : Film01Icon}
                          size={28}
                        />
                        <h2>
                          {filter
                            ? "No matching videos"
                            : isArchive
                              ? "No archived videos"
                              : "No videos yet"}
                        </h2>
                        {filter && (
                          <button className="pill" onClick={() => search("")}>
                            Clear search
                          </button>
                        )}
                      </div>
                    )
                  )}
                  {matches.map((v) => (
                    <div
                      className="item"
                      key={v.id}
                      onContextMenu={(e) => {
                        e.preventDefault()
                        void actions(v, "library")
                      }}
                    >
                      <NameButton
                        editing={editingVideo(v, "library")}
                        onClick={() =>
                          openVideo(v, filter.trim().toLowerCase())
                        }
                      >
                        <Poster video={v} />
                        <span>
                          {videoLabel(v, "library")}
                          <small>
                            {active(v.id) && v.project ? v.project + " · " : ""}
                            {videoDetail(v, jobs[v.id])}
                          </small>
                        </span>
                        <LastEdit time={v.time} />
                      </NameButton>
                      {!active(v.id) && (
                        <button
                          className="archive-action"
                          disabled={busy}
                          title={isArchive ? "Restore from Archive" : "Archive"}
                          aria-label={
                            (isArchive ? "Restore " : "Archive ") + v.title
                          }
                          onClick={() => setArchived(v.id, !isArchive)}
                        >
                          <Icon
                            icon={
                              isArchive ? ArchiveRestoreIcon : Archive02Icon
                            }
                            size={16}
                          />
                        </button>
                      )}
                      <button
                        className="more"
                        onClick={() => actions(v, "library")}
                        aria-label={"Actions for " + v.title}
                      >
                        <Icon icon={MoreHorizontalIcon} size={17} />
                      </button>
                    </div>
                  ))}
                </div>
              </div>
            ) : (
              video && (
                <div
                  className={
                    visiblePreview ? "workspace" : "workspace chat-only"
                  }
                  key={video.id}
                >
                  <div className="chat" style={{ width: width + "%" }}>
                    <StyleIdeas
                      key={threadId}
                      threadId={threadId}
                      id={video.id}
                      agent={{ provider, model, effort }}
                      tools={tools}
                      active={active(page)}
                      turn={conversation.length}
                      editing={!!styles}
                      sending={conversation.at(-1)?.role === "user"}
                      controls={
                        <>
                          {media.length > 0 && (
                            <button onClick={() => showMedia(true)}>
                              Media · {media.length}
                            </button>
                          )}
                          {refs.length > 0 && (
                            <button popoverTarget="ref-history">
                              References · {refs.length}
                            </button>
                          )}
                          {refs.length > 0 && (
                            <div
                              id="ref-history"
                              className="floating reference-history"
                              popover="auto"
                            >
                              {refs.map((a) => (
                                <div key={a.id}>
                                  <b>{a.name}</b>
                                  <p>{a.note || "Reference"}</p>
                                  {a.url && <WebLink href={a.url} />}
                                  {a.src && isMedia(a) && (
                                    <Media asset={a} player />
                                  )}
                                  <button onClick={() => manage({ asset: a })}>
                                    Save as style
                                  </button>
                                </div>
                              ))}
                            </div>
                          )}
                          {!visiblePreview && cut ? (
                            <button onClick={() => watch({ start: 0, end: 0 })}>
                              {unseen[page] ? "Watch new cut" : "Watch cut"}
                            </button>
                          ) : null}
                        </>
                      }
                    >
                      {!conversation.length && (
                        <div className="thread-empty">
                          <Icon icon={ChatIcon} size={26} />
                          <strong>New thread</strong>
                          <span>
                            This thread shares the cut and media. Use @ to bring
                            in another conversation or video.
                          </span>
                        </div>
                      )}
                      {conversation.map((m, j) =>
                        m.role === "assistant" ? (
                          <div className="answer" key={j}>
                            <Reply
                              id={page}
                              provider={m.provider ?? "codex"}
                              text={m.text}
                              workers={m.workers}
                              resolvedModel={m.resolvedModel}
                              usage={
                                j === conversation.length - 1 ? m : undefined
                              }
                              saveStyle={() => manage({ detail: m.text })}
                            />
                            {m.targets?.some((id) => id !== page) && (
                              <VideoLinks
                                videos={videos.filter(
                                  (v) =>
                                    m.targets?.includes(v.id) && v.id !== page
                                )}
                                open={openVideo}
                              />
                            )}
                            {j === conversation.length - 1 &&
                              (!m.targets?.length ||
                                m.targets.includes(page)) &&
                              video.revision &&
                              video.revision !== video.generated &&
                              (() => {
                                const point = conversation[j - 1]?.assets.find(
                                  (a) => a.range && !a.range.source
                                )?.range
                                return (
                                  <div className="replay">
                                    <button
                                      className="pill"
                                      onClick={() =>
                                        watch({
                                          start: point?.start || 0,
                                          end: point?.end || 0,
                                        })
                                      }
                                    >
                                      {point ? "Replay section" : "Watch cut"}
                                    </button>
                                  </div>
                                )
                              })()}
                          </div>
                        ) : (
                          <ChatMessage
                            key={j}
                            message={m}
                            onNavigate={openMention}
                            replay={replay}
                            assets={chatAssets}
                            queue={
                              j < queueStart
                                ? undefined
                                : {
                                    change: currentJob?.inputId
                                      ? (action) =>
                                          changeQueued(
                                            j - queueStart,
                                            m,
                                            action
                                          )
                                      : undefined,
                                  }
                            }
                          />
                        )
                      )}

                      {unplaced.length > 0 && (
                        <div className="status">
                          Some clips couldn’t be timed. Check FFprobe and the
                          source files.
                        </div>
                      )}
                      {!!conversation.length &&
                        !otherJob &&
                        conversation.at(-1)?.role !== "assistant" && (
                          <Turn
                            job={
                              !currentJob?.processing &&
                              currentJob?.exporting == null
                                ? currentJob
                                : undefined
                            }
                            id={page}
                            provider={provider}
                            retry={() => ask(page, threadId)}
                            setup={() => showGuide("setup")}
                          />
                        )}
                    </StyleIdeas>
                    {conversation.at(-1)?.provider &&
                      conversation.at(-1)?.provider !== provider && (
                        <small className="handoff">
                          {names[provider]} will receive this thread and its
                          files.{" "}
                          <button
                            onClick={() =>
                              pickProvider(conversation.at(-1)!.provider!)
                            }
                          >
                            Undo switch
                          </button>
                        </small>
                      )}
                    {otherJob && (
                      <div className="handoff job-handoff">
                        <i className="spinner" />
                        <span>
                          {otherJob.ownerId
                            ? otherJob.activity
                            : "Another thread is working on this cut"}
                        </span>
                        <button
                          onClick={() =>
                            open(
                              route(otherJob.ownerId || page, otherJob.threadId)
                            )
                          }
                        >
                          View thread
                        </button>
                      </div>
                    )}
                    {!!linked.length && (
                      <VideoLinks
                        videos={[video, ...linked]}
                        open={openVideo}
                        select={(ids) =>
                          setSelection((old) => ({ ...old, [address]: ids }))
                        }
                      />
                    )}
                    {warning}
                    <motion.div layoutId="prompt">
                      <Composer
                        key={threadId}
                        compact
                        replay={replay}
                        insertRef={insert}
                        agent={picker}
                        known={known}
                        pending={active(page) && !currentJob?.inputId}
                        responding={
                          currentJob?.inputId ? currentJob.provider : undefined
                        }
                        draftId={draftKey(address)}
                        restored={restored.get(draftKey(address))}
                        openMedia={() => showMedia(true)}
                        projectName={target}
                        send={send}
                      />
                    </motion.div>
                  </div>
                  <div
                    role="separator"
                    aria-label="Resize conversation"
                    aria-orientation="vertical"
                    aria-valuenow={width}
                    aria-valuemin={30}
                    aria-valuemax={65}
                    tabIndex={0}
                    onDoubleClick={() => resize(40)}
                    onKeyDown={(e) => {
                      if (e.key === "ArrowLeft" || e.key === "ArrowRight") {
                        e.preventDefault()
                        resize(
                          Math.min(
                            65,
                            Math.max(
                              30,
                              width + (e.key === "ArrowRight" ? 5 : -5)
                            )
                          )
                        )
                      }
                    }}
                    onPointerDown={(e) =>
                      e.currentTarget.setPointerCapture(e.pointerId)
                    }
                    onPointerMove={(e) => {
                      if (e.currentTarget.hasPointerCapture(e.pointerId)) {
                        const rect =
                          e.currentTarget.parentElement!.getBoundingClientRect()
                        resize(
                          Math.round(
                            Math.min(
                              65,
                              Math.max(
                                30,
                                (100 * (e.clientX - rect.left)) / rect.width
                              )
                            )
                          )
                        )
                      }
                    }}
                  />
                  <motion.div
                    className="preview"
                    initial={{ opacity: 0, x: 28, scale: 0.985 }}
                    animate={{ opacity: 1, x: 0, scale: 1 }}
                  >
                    {editor || asset || cut ? (
                      <>
                        {!editor && asset ? (
                          <Source
                            cue={
                              cue?.id === page && cue.media === asset.media
                                ? cue
                                : undefined
                            }
                            key={asset.id}
                            locked={busy || active(page)}
                            onEdit={(preview) => {
                              save((all) =>
                                all.map((v) =>
                                  v.id === page ? { ...v, ...preview } : v
                                )
                              )
                              select((old) => ({ ...old, [page]: "cut" }))
                            }}
                            asset={asset}
                            video={video}
                            attach={(a) => insert.current?.(a)}
                          />
                        ) : (
                          <Review
                            key={editor ? "editor" : "review"}
                            openEditor={() => openTimeline(video)}
                            closeEditor={
                              editor
                                ? () => {
                                    if (cut)
                                      select((old) => ({
                                        ...old,
                                        [page]: "cut",
                                      }))
                                    editCut(false)
                                  }
                                : undefined
                            }
                            onReady={setViewing}
                            request={play?.id === page ? play.value : undefined}
                            video={video}
                            job={videoJob}
                            disabled={busy || active(page)}
                            attach={(a) => insert.current?.(a)}
                            update={(changes) =>
                              save((all) =>
                                all.map((v) =>
                                  v.id === page ? { ...v, ...changes } : v
                                )
                              )
                            }
                          />
                        )}
                        <div className="choices">
                          {cut && media.length > 0 && (
                            <button
                              className="pill"
                              aria-pressed={!asset}
                              onClick={() => watch({ start: 0, end: 0 })}
                            >
                              {asset && unseen[page]
                                ? "Watch new cut"
                                : "Current cut"}
                            </button>
                          )}
                          {media.map((a) => (
                            <button
                              className="thumb"
                              key={a.id}
                              aria-pressed={asset?.id === a.id}
                              title={a.name}
                              onClick={() => {
                                setCue(undefined)
                                select((old) => ({ ...old, [page]: a.id }))
                              }}
                            >
                              <Media asset={a} />
                            </button>
                          ))}
                        </div>
                      </>
                    ) : (
                      <div className="blank">
                        <Icon icon={Film01Icon} size={32} />
                        <h2>Preview</h2>Your video will appear here when there’s
                        a cut.
                      </div>
                    )}
                  </motion.div>
                </div>
              )
            )}
          </section>
          {mediaPage && (
            <ProjectMedia
              name={poolName}
              library={inLibrary}
              items={shared}
              globalMedia={globalMedia}
              videoId={video?.id}
              videoMedia={video ? videoFiles : undefined}
              projects={activeProjects}
              trash={async (pool, asset) => {
                for (const draft of restored.values()) {
                  const items =
                    draft?.attrs?.attachments ??
                    draft?.content?.map((n) => n.attrs?.item) ??
                    []
                  if (items.some((a) => a?.src === asset.src))
                    throw Error("draft")
                }
                setPools(await window.chop.trashMedia(pool, asset.media!))
              }}
              change={async (pool, assets, action) => {
                setPools(
                  await window.chop.changeMedia(
                    pool,
                    assets.map((a) => a.media!),
                    action
                  )
                )
              }}
              add={addMedia}
              close={() => showMedia(false)}
              onSelection={(items) => {
                if (inLibrary) {
                  queued.current = items
                  startVideo(project)
                } else requestAnimationFrame(() => insert.current?.(items))
              }}
            />
          )}
          {styles && (
            <StyleBook
              agent={{ provider, model, effort }}
              project={poolName}
              seed={styles}
              close={() => editStyle(null)}
              onUseStyle={
                inLibrary
                  ? undefined
                  : (a) => requestAnimationFrame(() => insert.current?.(a))
              }
            />
          )}
          {guide && (
            <GettingStarted
              setup={setup}
              page={guide}
              change={showGuide}
              close={leaveGuide}
              firstRun={firstRun}
            />
          )}
        </main>
        {menu && <CommandMenu {...menu} close={() => setMenu(undefined)} />}
      </ManageStyles.Provider>
    </TaskBack.Provider>
  )
  return (
    <Keybindings value={bindings}>
      {workspace}
      {quote && !task && !menu && (
        <AddToChat
          quote={quote}
          insert={insert}
          close={() => setQuote(undefined)}
        />
      )}
    </Keybindings>
  )
}
