import { get, set } from "idb-keyval"
import {
  samples,
  type Style,
  type Asset,
  type Message,
  type LocalFolder,
} from "./prompt"

export type DownloadItem = {
  id: string
  name: string
  url: string
  size: number
  inUse: boolean
  keep: boolean
  present: boolean
}
export type MenuItem = {
  header?: boolean
  label: string
  sublabel?: string
  toolTip?: string
  id?: string
  checked?: boolean
  enabled?: boolean
  children?: MenuItem[]
}
export type Provider = "codex" | "claude"
export type StyleSuggestion = Style & {
  operation: "create" | "update" | "remove"
  requestedName?: string
  requestedProject?: string
  key: string
  videoId: string
  reason: string
  updated: number
  proposal: { videoId: string; key: string }
}
export type PreviewAgent = { provider: Provider; model: string; effort: string }
export type ModelSettings = Record<
  Provider,
  { model: string; effort: string }
> & {
  models: { slug: string; levels: string[]; defaultEffort: string }[]
  claudeModels?: {
    slug: string
    resolved: string
    older: boolean
    levels: string[]
  }[]
}
export type PlanLimit = { label: string; used: number; resetsAt?: number }
export type InputMode = "steer" | "queue"
export type QueueAction = "steer" | "edit" | "remove"
export type Progress = {
  named?: { threadId: string; title?: string; threadTitle?: string }
  threadId?: string
  ownerId?: string
  released?: boolean
  batchRequest?: boolean
  created?: Video
  workers?: {
    id: string
    label: string
    status: "starting" | "running" | "completed" | "failed" | "stopped"
    activity?: string
  }[]
  inputId?: string
  queued?: number
  conversation?: Message[]
  continuing?: boolean
  plan?: { step: string; status: "pending" | "inProgress" | "completed" }[]
  started?: number
  steps?: {
    id: string
    label: string
    detail?: string
    started: number
    ended?: number
    failed?: boolean
  }[]
  tokens?: number
  contextSize?: number
  limits?: PlanLimit[] | string
  resolvedModel?: string
  provider: Provider
  waiting?: boolean
  processing?: boolean
  processed?: boolean
  processingError?: string
  exporting?: boolean
  preparing?: boolean
  exported?: string
  exportError?: string
  percent?: number
  activity?: string
  retryStatus?: string
  text?: string
  approval?: string
  requestId?: string
  // Set when the request can be allowed for the rest of the thread.
  rules?: string[]
  questions?: {
    question: string
    isSecret?: boolean
    options?: { label: string; description?: string }[]
  }[]
  message?: Message
  error?: string
  preview?: Partial<Video>
}
export type Thread = {
  threadTitle?: string
  id: string
  messages: Message[]
  time: number
}
export type Video = Thread & {
  threads?: Thread[]
  revision?: string
  title: string
  project: string
  duration?: number
  width?: number
  height?: number
  generated?: string
}
export type MediaChange = {
  to: string | null
  title?: string
  restore?: boolean
  copy?: boolean
  sourceVideo?: string
}
export type Pool = { key: string; project: string; items: Asset[] }
type Library = {
  pools: Pool[]
  videos: Video[]
  root: string
  warnings: string[]
}
declare global {
  interface Window {
    chop: {
      restart(): void
      menu(items: MenuItem[]): Promise<string | null>
      folders(files?: File[]): Promise<LocalFolder[]>
      fileIdentity(file: File): string
      transcribe(
        id: string,
        media: string,
        progress: (percent: number | null) => void
      ): Promise<{ text: string; start: number; end: number }[]>
      stopSpeech(id: string): Promise<void>
      variation(id: string): Promise<Video>
      lastExport(
        id: string,
        action?: "play" | "reveal"
      ): Promise<{ current: boolean; name: string } | null>
      peaks(id: string, media: string): Promise<number[]>
      subtitles(id: string, track: number, format: string): Promise<boolean>
      timeline(id: string): Promise<import("./Review").Timeline>
      timeline(
        id: string,
        change: import("./Review").Change
      ): Promise<{ preview: Partial<Video>; selectedId?: string }>
      exportVideo(id: string): Promise<boolean>
      pools(): Promise<Pool[]>
      changeProject(name: string, next: string | null): Promise<Pool[]>
      showProject(name: string): Promise<string>
      trashVideo(id: string): Promise<void>
      changeStyle(id: string, next: string | null): Promise<void>
      trashMedia(name: string, media: string): Promise<Pool[]>
      changeMedia(
        name: string,
        ids: string[],
        action: MediaChange
      ): Promise<Pool[]>
      pool(
        project: string,
        items: { name: string; mime: string; id: string }[],
        files: Record<string, File | string>
      ): Promise<Pool[]>
      styles(): Promise<Style[]>
      styleImage(id: string, media: string): Promise<ArrayBuffer>
      styleSuggestions(
        videoId: string,
        refresh?: PreviewAgent,
        threadId?: string
      ): Promise<StyleSuggestion[]>
      cancelStyleSuggestions(videoId: string): Promise<void>
      dismissStyleSuggestion(videoId: string, key: string): Promise<void>
      removeSuggestedStyle(videoId: string, key: string): Promise<void>
      illustrate(
        id: string,
        version: string,
        agent: PreviewAgent
      ): Promise<string>
      saveArtwork(id: string, version: string, png: string): Promise<string>
      saveStyle(
        style: Style,
        files: Record<string, File | string>
      ): Promise<Style>
      downloadStorage(options: {
        root: string
        action: string
        ids: string[]
        days: number
        drafts: Partial<Asset>[]
      }): Promise<DownloadItem[]>
      download(id: string, url: string): Promise<Partial<Asset>>
      cancelDownload(id: string): Promise<void>
      poster(id: string, revision: string): Promise<string | undefined>
      openLink(href: string): Promise<boolean>
      output(id: string, href: string): Promise<boolean>
      models(): Promise<ModelSettings>
      suggestTitle(input: {
        id: string
        threadId: string
        provider: Provider
        video: boolean
        thread: boolean
      }): Promise<boolean>
      preference(key: string, value?: string): void
      onPreference(callback: (key: string, value: string) => void): () => void
      ask(
        id: string,
        provider: Provider,
        model: string,
        effort: string,
        threadId?: string
      ): Promise<void>
      deliver(
        input: {
          id: string
          inputId: string
          mode: InputMode
          message: Message
        },
        files: Record<string, File | string>
      ): Promise<boolean>
      approve(
        id: string,
        requestId: string,
        allow: boolean | string[] | "thread"
      ): Promise<void>
      changeQueued(input: {
        id: string
        inputId: string
        index: number
        text: string
        action: QueueAction
      }): Promise<boolean>
      stop(id: string): Promise<void>
      progress(callback: (id: string, job: Progress) => void): () => void
      active(): Promise<Record<string, Progress>>
      authStatus(agent: string): Promise<string>
      sample(): Promise<Video>
      tools(): Promise<Record<string, boolean>>
      openTerminal(): Promise<boolean>
      open(): Promise<Library>
      choose(): Promise<boolean>
      reveal(id?: string): Promise<string>
      save(
        video: Video & { threadId?: string },
        files: Record<string, File | string>,
        migrate: boolean
      ): Promise<Video>
    }
  }
}
export function threads(v: Video): Thread[] {
  return [v, ...(v.threads ?? [])]
}
export function allMessages(v: Video) {
  return threads(v).flatMap((t) => t.messages)
}
export function hydrate(v: Video) {
  for (const m of allMessages(v))
    for (const a of m.assets) {
      if (a.media) a.src = "chop://" + v.id + "/assets/" + a.media
      else if (a.linked) a.src = "chop://" + v.id + "/linked/" + a.id
    }
  return v
}
function serialize(m: Message, files: Record<string, File | string>) {
  return {
    ...m,
    assets: m.assets.map(({ file, folder, ...a }: Asset) => {
      if (folder) files[a.id] = folder
      if (file) {
        files[a.id] = file
        a.mime = a.mime || file.type || "application/octet-stream"
      }
      // A draft can be reassigned before the first send. Identify its original
      // library pool by stable key so the saved edit receives its own copy.
      const origin = a.src?.match(/^chop:\/\/pool\/([a-f0-9]{64})\//)?.[1]
      delete a.src
      if (origin) return { ...a, poolKey: origin }
      return a
    }),
  }
}
export function deliver(
  id: string,
  inputId: string,
  mode: InputMode,
  m: Message
) {
  const files: Record<string, File | string> = {}
  return window.chop.deliver(
    { id, inputId, mode, message: serialize(m, files) },
    files
  )
}
export async function persist(v: Video, migrate = false, threadId = v.id) {
  const files: Record<string, File | string> = {}
  const messages = v.messages.map((m) => serialize(m, files))
  return hydrate(
    await window.chop.save(
      {
        ...v,
        threadId,
        messages,
        threads: v.threads?.map((t) => ({
          ...t,
          messages: t.messages.map((m) => serialize(m, files)),
        })),
      },
      files,
      migrate
    )
  )
}
export function reassignStyles(name: string, next: string | null) {
  samples.forEach((style, i) => {
    if (style.project === name)
      samples[i] = { ...style, project: next || undefined }
  })
}
export class LibraryOpenError extends Error {}
export async function load() {
  // Older builds don't take the app lock. Check the profile before touching
  // the library with potentially unavailable preferences.
  const migrated = await get("chop.migrated.v1")
  const library = await window.chop.open().catch((cause) => {
    throw new LibraryOpenError(String(cause), { cause })
  })
  library.videos.forEach(hydrate)
  samples.splice(
    0,
    samples.length,
    ...(await window.chop.styles().catch(() => []))
  )
  if (!migrated) {
    const old: Video[] = (await get("chop.videos")) ?? []
    let failed = false
    for (const video of old) {
      if (library.videos.some((v) => v.id === video.id)) continue
      try {
        library.videos.push(await persist(video, true))
      } catch {
        failed = true
        library.warnings.push(video.title)
      }
    }
    if (!failed) await set("chop.migrated.v1", true)
    library.videos.sort((a, b) => b.time - a.time)
  }
  return library
}
