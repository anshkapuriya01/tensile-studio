const { ipcRenderer } = require("electron")

// Keep the underlying NSVisualEffectView in the same appearance as the renderer.
window.addEventListener("DOMContentLoaded", () => {
  const root = document.documentElement
  const focus = () =>
    root.toggleAttribute("data-inactive", !document.hasFocus())
  window.addEventListener("focus", focus)
  window.addEventListener("blur", focus)
  focus()
  const sync = () =>
    ipcRenderer.send("chop:appearance", root.dataset.appearance)
  new MutationObserver(sync).observe(root, {
    attributeFilter: ["data-appearance"],
  })
  sync()
})

const { contextBridge, webUtils } = require("electron")
// Compare file handles without exposing local paths to the web page.
const identities = new Map()
// A context menu follows the pointer, even when a different button has focus.
let contextMenu = false
window.addEventListener(
  "contextmenu",
  () => {
    contextMenu = true
    setTimeout(() => {
      contextMenu = false
    }, 0)
  },
  true
)
contextBridge.exposeInMainWorld("chop", {
  folders: (files) =>
    ipcRenderer.invoke(
      "chop:folders",
      files?.map((file) => webUtils.getPathForFile(file))
    ),
  fileIdentity(file) {
    const path = webUtils.getPathForFile(file)
    if (!path) return ""
    if (!identities.has(path)) identities.set(path, crypto.randomUUID())
    return identities.get(path)
  },
  menu(items) {
    const el = document.activeElement
    const rect = !contextMenu && el?.closest("button")?.getBoundingClientRect()
    return ipcRenderer.invoke(
      "chop:menu",
      items,
      rect ? { x: Math.round(rect.left), y: Math.round(rect.bottom + 4) } : null
    )
  },
  transcribe: async (id, media, progress) => {
    const update = (_, video, source, percent) => {
      if (video === id && source === media) progress?.(percent)
    }
    ipcRenderer.on("chop:speechProgress", update)
    try {
      return await ipcRenderer.invoke("chop:transcribe", id, media)
    } finally {
      ipcRenderer.removeListener("chop:speechProgress", update)
    }
  },
  stopSpeech: (id) => ipcRenderer.invoke("chop:stopSpeech", id),
  variation: (id) => ipcRenderer.invoke("chop:variation", id),
  lastExport: (id, action) => ipcRenderer.invoke("chop:lastExport", id, action),
  authStatus: (agent) => ipcRenderer.invoke("chop:authStatus", agent),
  sample: () => ipcRenderer.invoke("chop:sample"),
  peaks: (id, media) => ipcRenderer.invoke("chop:peaks", id, media),
  subtitles: (id, track, format) =>
    ipcRenderer.invoke("chop:subtitles", id, track, format),
  timeline: (id, change) =>
    ipcRenderer.invoke(
      change?.action === "effects" ? "chop:processClip" : "chop:timeline",
      id,
      change
    ),
  exportVideo: (id) => ipcRenderer.invoke("chop:export", id),
  tools: () => ipcRenderer.invoke("chop:tools"),
  poster: (id, revision) => ipcRenderer.invoke("chop:poster", id, revision),
  openTerminal: () => ipcRenderer.invoke("chop:openTerminal"),
  openLink: (href) => ipcRenderer.invoke("chop:openLink", href),
  output: (id, href) => ipcRenderer.invoke("chop:output", id, href),
  suggestTitle: (input) => ipcRenderer.invoke("chop:suggestTitle", input),
  models: () => ipcRenderer.invoke("chop:models"),
  preference: (key, value = "") =>
    ipcRenderer.send("chop:preferences", key, value),
  onPreference: (callback) => {
    const fn = (_, key, value) => callback(key, value)
    ipcRenderer.on("chop:preferences", fn)
    return () => ipcRenderer.removeListener("chop:preferences", fn)
  },
  ask: (id, provider, model, effort, threadId) =>
    ipcRenderer.invoke(
      "chop:ask",
      id,
      provider,
      localStorage.permissions || "full",
      model,
      effort,
      threadId
    ),
  deliver: (input, files) => transfer("chop:deliver", input, files),
  changeQueued: (input) => ipcRenderer.invoke("chop:queued", input),
  stop: (id) => ipcRenderer.invoke("chop:stop", id),
  approve: (id, requestId, allow) =>
    ipcRenderer.invoke("chop:approve", id, requestId, allow),
  active: () => ipcRenderer.invoke("chop:active"),
  progress: (callback) => {
    const listener = (_, id, state) => callback(id, state)
    ipcRenderer.on("chop:progress", listener)
    return () => ipcRenderer.removeListener("chop:progress", listener)
  },
  open: () => ipcRenderer.invoke("chop:open"),
  restart: () => ipcRenderer.send("chop:restart"),
  choose: () => ipcRenderer.invoke("chop:choose"),
  reveal: (id) => ipcRenderer.invoke("chop:reveal", id),
  styles: () => ipcRenderer.invoke("chop:styles"),
  styleImage: (id, media) => ipcRenderer.invoke("chop:styleImage", id, media),
  styleSuggestions: (videoId, agent, threadId) =>
    ipcRenderer.invoke("chop:styleSuggestions", videoId, agent, threadId),
  cancelStyleSuggestions: (videoId) =>
    ipcRenderer.invoke("chop:cancelStyleSuggestions", videoId),
  removeSuggestedStyle: (videoId, key) =>
    ipcRenderer.invoke("chop:removeSuggestedStyle", videoId, key),
  dismissStyleSuggestion: (videoId, key) =>
    ipcRenderer.invoke("chop:dismissStyleSuggestion", videoId, key),
  illustrate: (id, version, agent) =>
    ipcRenderer.invoke("chop:illustrate", id, version, agent),
  saveArtwork: (id, version, png) =>
    ipcRenderer.invoke("chop:saveArtwork", id, version, png),
  pools: () => ipcRenderer.invoke("chop:pools"),
  changeProject: (name, next) =>
    ipcRenderer.invoke("chop:changeProject", name, next),
  showProject: (name) => ipcRenderer.invoke("chop:showProject", name),
  trashVideo: (id) => ipcRenderer.invoke("chop:trashVideo", id),
  changeStyle: (id, next) => ipcRenderer.invoke("chop:changeStyle", id, next),
  trashMedia: (name, media) =>
    ipcRenderer.invoke("chop:trashMedia", name, media),
  changeMedia: (name, ids, action) =>
    ipcRenderer.invoke("chop:changeMedia", name, ids, action),
  pool: (project, items, files) =>
    transfer("chop:pool", { project, items }, files),
  saveStyle: (data, files) => transfer("chop:style", data, files),
  downloadStorage: (options) =>
    ipcRenderer.invoke("chop:downloadStorage", options),
  download: (id, url) => ipcRenderer.invoke("chop:download", id, url),
  cancelDownload: (id) => ipcRenderer.invoke("chop:cancelDownload", id),
  save: (video, files, migrate) => transfer("chop:save", video, files, migrate),
})
async function transfer(channel, video, files, migrate = false) {
  const sources = {}
  // Native drops can be cloned directly. IndexedDB and clipboard Files may
  // have no path, so transfer bounded slices instead of one giant IPC message.
  const staged = []
  try {
    for (const [id, file] of Object.entries(files)) {
      if (typeof file === "string") {
        sources[id] = { folder: file }
        continue
      }
      const path = webUtils.getPathForFile(file)
      if (path && !migrate) {
        sources[id] = { path }
        continue
      }
      const token = await ipcRenderer.invoke("chop:begin")
      staged.push(token)
      const chunk = 4 * 1024 * 1024
      for (let offset = 0; offset < file.size; offset += chunk) {
        const bytes = await file.slice(offset, offset + chunk).arrayBuffer()
        await ipcRenderer.invoke("chop:append", token, bytes)
      }
      sources[id] = { token }
    }
    return await ipcRenderer.invoke(channel, video, sources, migrate)
  } finally {
    if (staged.length)
      await ipcRenderer.invoke("chop:discard", staged).catch(() => {})
  }
}
