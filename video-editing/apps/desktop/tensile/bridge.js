function bridge(secret) {
  // window.chop for the page inside Tensile Studio: preload.cjs, over requests instead of Electron's messages.
  // host.cjs puts this at the top of index.html.
  document.documentElement.dataset.host = "tensile"
  const native = (message) =>
    window.webkit?.messageHandlers.tensile.postMessage(message)
  const listeners = new Map()
  function on(channel, fn) {
    if (!listeners.has(channel)) listeners.set(channel, new Set())
    listeners.get(channel).add(fn)
    return () => listeners.get(channel).delete(fn)
  }
  // Files dropped here or picked in a panel, as Tensile saw them on disk. The page itself only gets a File.
  let disk = []
  function pathOf(file) {
    const same = disk.filter(
      (f) =>
        f.name === file.name.normalize("NFC") &&
        (f.folder || f.size === file.size)
    )
    return same.length === 1 ? same[0].path : ""
  }
  window.tensile = {
    event: (channel, args) =>
      listeners.get(channel)?.forEach((fn) => fn(...args)),
    files: (files) => {
      disk = files.map((f) => ({ ...f, name: f.name.normalize("NFC") }))
    },
    attention: (text) =>
      window.dispatchEvent(
        new CustomEvent("tensile:attention", { detail: text })
      ),
    back: () => native({ do: "back" }),
  }
  async function invoke(channel, ...args) {
    const headers = { "X-Tensile": secret }
    let body
    const last = args.at(-1)
    if (last instanceof ArrayBuffer || ArrayBuffer.isView(last)) {
      headers["X-Args"] = encodeURIComponent(JSON.stringify(args.slice(0, -1)))
      body = last
    } else body = JSON.stringify(args)
    const reply = await fetch("/call/" + encodeURIComponent(channel), {
      method: "POST",
      headers,
      body,
    })
    if (!reply.ok)
      throw Error(
        `Error invoking remote method '${channel}': Error: ${reply.status}`
      )
    if (reply.headers.get("Content-Type") === "application/octet-stream")
      return reply.arrayBuffer()
    const { value, error } = await reply.json()
    if (error) throw Error(error)
    return value
  }
  const method =
    (name) =>
    (...args) =>
      invoke("chop:" + name, ...args)

  const identities = new Map()
  let contextMenu = false
  window.addEventListener(
    "contextmenu",
    () => {
      contextMenu = true
      setTimeout(() => (contextMenu = false), 0)
    },
    true
  )
  // WebKit's own menu offers Reload and Back, which mean nothing here. Text fields keep theirs.
  window.addEventListener("contextmenu", (e) => {
    if (!e.target.closest?.("input,textarea,[contenteditable]"))
      e.preventDefault()
  })
  window.addEventListener("mousedown", (e) => {
    if (e.button || !e.target.closest?.("header,.window-drag")) return
    if (
      e.target.closest(
        "button,a,input,textarea,select,[contenteditable],[role=button]"
      )
    )
      return
    native({ do: e.detail === 2 ? "zoom" : "drag" })
  })
  window.addEventListener("DOMContentLoaded", () => {
    const root = document.documentElement
    const focus = () =>
      root.toggleAttribute("data-inactive", !document.hasFocus())
    window.addEventListener("focus", focus)
    window.addEventListener("blur", focus)
    focus()
    const app = document.getElementById("root")
    const loaded = () => {
      if (!app.childElementCount) return false
      native({ do: "ready" })
      return true
    }
    if (!loaded())
      new MutationObserver(
        (_, watch) => loaded() && watch.disconnect()
      ).observe(app, {
        childList: true,
      })
  })

  async function transfer(channel, video, files, migrate = false) {
    const sources = {}
    const staged = []
    try {
      for (const [id, file] of Object.entries(files)) {
        if (typeof file === "string") {
          sources[id] = { folder: file }
          continue
        }
        const path = pathOf(file)
        if (path && !migrate) {
          sources[id] = { path }
          continue
        }
        const token = await invoke("chop:begin")
        staged.push(token)
        const chunk = 4 * 1024 * 1024
        for (let offset = 0; offset < file.size; offset += chunk)
          await invoke(
            "chop:append",
            token,
            await file.slice(offset, offset + chunk).arrayBuffer()
          )
        sources[id] = { token }
      }
      return await invoke(channel, video, sources, migrate)
    } finally {
      if (staged.length) await invoke("chop:discard", staged).catch(() => {})
    }
  }

  const chop = {
    // The settings read the page's state themselves.
    preference() {},
    onPreference: (fn) => on("chop:preferences", fn),
    folders: (files) => invoke("chop:folders", files?.map(pathOf)),
    fileIdentity(file) {
      const key =
        pathOf(file) || [file.name, file.size, file.lastModified].join("|")
      if (!identities.has(key)) identities.set(key, crypto.randomUUID())
      return identities.get(key)
    },
    menu(items) {
      const el = document.activeElement
      const rect =
        !contextMenu && el?.closest("button")?.getBoundingClientRect()
      return invoke(
        "chop:menu",
        items,
        rect
          ? { x: Math.round(rect.left), y: Math.round(rect.bottom + 4) }
          : null
      )
    },
    async transcribe(id, media, progress) {
      const off = on("chop:speechProgress", (video, source, percent) => {
        if (video === id && source === media) progress?.(percent)
      })
      try {
        return await invoke("chop:transcribe", id, media)
      } finally {
        off()
      }
    },
    timeline: (id, change) =>
      invoke(
        change?.action === "effects" ? "chop:processClip" : "chop:timeline",
        id,
        change
      ),
    exportVideo: method("export"),
    ask: (id, provider, model, effort, threadId) =>
      invoke(
        "chop:ask",
        id,
        provider,
        localStorage.permissions || "full",
        model,
        effort,
        threadId
      ),
    changeQueued: method("queued"),
    progress: (fn) => on("chop:progress", fn),
    restart: () => native({ do: "restart" }),
    deliver: (input, files) => transfer("chop:deliver", input, files),
    pool: (project, items, files) =>
      transfer("chop:pool", { project, items }, files),
    saveStyle: (data, files) => transfer("chop:style", data, files),
    save: (video, files, migrate) =>
      transfer("chop:save", video, files, migrate),
  }
  for (const name of [
    "stopSpeech",
    "variation",
    "lastExport",
    "authStatus",
    "sample",
    "peaks",
    "subtitles",
    "tools",
    "poster",
    "openTerminal",
    "openLink",
    "output",
    "suggestTitle",
    "models",
    "stop",
    "approve",
    "active",
    "open",
    "choose",
    "reveal",
    "styles",
    "styleImage",
    "styleSuggestions",
    "cancelStyleSuggestions",
    "removeSuggestedStyle",
    "dismissStyleSuggestion",
    "illustrate",
    "saveArtwork",
    "pools",
    "changeProject",
    "showProject",
    "trashVideo",
    "changeStyle",
    "trashMedia",
    "changeMedia",
    "downloadStorage",
    "download",
    "cancelDownload",
  ])
    chop[name] = method(name)
  window.chop = chop
}
