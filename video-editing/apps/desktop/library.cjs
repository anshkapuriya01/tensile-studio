const { app, protocol, ipcMain, net, dialog, shell } = require("electron")
const { mediaType, streamMedia } = require("./media.cjs")
const { randomUUID, randomBytes, subtle } = require("node:crypto")
const fs = require("node:fs/promises")
const { join, dirname, basename } = require("node:path")
const { pathToFileURL } = require("node:url")
const { Projects, atomic, mediaName, videoAssets } = require("./projects.cjs")

protocol.registerSchemesAsPrivileged([
  {
    scheme: "chop",
    privileges: {
      standard: true,
      secure: true,
      supportFetchAPI: true,
      stream: true,
      corsEnabled: true,
    },
  },
])
const playerDir = dirname(require.resolve("@hyperframes/player"))
// Keyboard events do not bubble out of the player or its sandboxed cut.
// Keep matching in the parent so changes apply to already mounted players.
const playbackKey = `window.addEventListener("keyup",e=>{
  if(e.key==="Control")parent.postMessage({type:"releaseControl"},"*")
},true)
window.addEventListener("keydown",e=>{
  if(e.isComposing||e.defaultPrevented||e.target.closest?.("textarea,input,select,[contenteditable]"))return
  const {code,ctrlKey,metaKey,shiftKey,altKey,repeat}=e
  if(!ctrlKey&&!metaKey&&["Tab","Escape","Enter"].includes(code))return
  if(code==="Space" || (ctrlKey&&code==="Tab")){
    e.preventDefault()
    e.stopPropagation()
  }
  parent.postMessage({type:"playerKey",code,ctrlKey,metaKey,shiftKey,altKey,repeat},"*")
},true)
// A trackpad pinch arrives as a wheel event with Control held.
window.addEventListener("wheel",e=>{
  if(!e.ctrlKey)return
  e.preventDefault()
  parent.postMessage({type:"pinch",delta:e.deltaY,x:e.clientX/innerWidth,y:e.clientY/innerHeight},"*")
},{passive:false})`
const player = `<!doctype html><meta charset="utf-8"><style>body{margin:0;background:black}hyperframes-player{display:block;width:100vw;height:100vh}</style><script src="hyperframes-player.global.js"></script><hyperframes-player sandbox-origin="opaque" src-carries-runtime src="index.html"></hyperframes-player><script>
${playbackKey}
const player=document.querySelector("hyperframes-player")
let sequence=0,seeking=false
function tell(type){if(seeking)return;parent.postMessage({type,sequence,time:player.currentTime,paused:player.paused},"*")}
for(const event of ['play','pause','ended'])player.addEventListener(event,()=>tell('time'))
// A paused runtime can still report its initial zero after a restore seek.
// Explicit seeks, pauses and ended events already report the paused position.
player.addEventListener("timeupdate",()=>{if(!player.paused)tell("time")})
player.addEventListener("ready",()=>tell("ready"))
window.addEventListener("message",e=>{
  if(e.source===player.shadowRoot?.querySelector("iframe")?.contentWindow && ["playerKey","releaseControl","pinch"].includes(e.data?.type)){
    parent.postMessage(e.data,"*")
    return
  }
  if(e.source===player.shadowRoot?.querySelector("iframe")?.contentWindow && ["missing","caption","surface","bounds"].includes(e.data?.type)) {
    if(e.data.type==='surface'){tell('surface');return}
    if(e.data.type!=="bounds")player.pause()
    parent.postMessage(e.data,"*")
    return
  }
  if(e.source!==parent)return
  if(e.data.sequence!=null)sequence=e.data.sequence
  if(["inspect","measure","transform"].includes(e.data.type))player.shadowRoot?.querySelector("iframe")?.contentWindow?.postMessage(e.data,"*")
  if(e.data.type==="speed")player.playbackRate=e.data.value
  if(e.data.type==="mute")player.muted=e.data.value
  if(e.data.type==="pause")player.pause()
  if(e.data.type==="toggle")player.paused?player.play():player.pause()
  if(e.data.type==="seek"){seeking=true;try{player.pause();player.seek(e.data.time)}finally{seeking=false}tell("time")}
  if(e.data.type==="replay"){player.seek(e.data.time);player.play()}
})
</script>`
const policy =
  "default-src 'none'; script-src 'self' chop: 'unsafe-inline'; style-src chop: 'unsafe-inline'; media-src chop: blob:; font-src chop: data:; img-src chop: data: blob:; connect-src 'self'; frame-src 'self' about:; base-uri 'self'; form-action 'none'"
// Only serve files a cut can be made of, including its own styles, scripts
// and SVGs. They run in the same sandbox as index.html. The realpath check below
// also rejects symlinks in any component of the project-relative path.
function isPreviewAsset(name) {
  return (
    name
      .split("/")
      .every(
        (part) => part && !part.startsWith(".") && !/[\\:\x00]/.test(part)
      ) &&
    /\.(?:mp4|m4v|mov|webm|mkv|mp3|aac|flac|ogg|m4a|wav|opus|png|jpe?g|webp|avif|gif|svg|woff2?|ttf|otf|vtt|css|m?js)$/i.test(
      name
    )
  )
}
// The cut runs in an opaque sandbox. A request started without CORS can
// still play visually, but Chromium silences it when connected to Web Audio.
// Set the mode before the preload scanner sees src, without editing the cut.
async function previewHTML(html) {
  const { parse } = await import("parse5")
  const offsets = []
  function visit(node) {
    if (node.tagName === "audio" || node.tagName === "video") {
      const start = node.sourceCodeLocation?.startTag
      if (start && !node.attrs.some((a) => a.name === "crossorigin"))
        offsets.push(start.startOffset + 1 + node.tagName.length)
    }
    for (const child of node.childNodes ?? []) visit(child)
    if (node.content) visit(node.content)
  }
  visit(parse(html, { sourceCodeLocationInfo: true }))
  const parts = []
  let last = 0
  for (const offset of offsets.sort((a, b) => a - b)) {
    parts.push(html.slice(last, offset), ' crossorigin="anonymous"')
    last = offset
  }
  return parts.join("") + html.slice(last)
}

function register(testing) {
  ipcMain.handle("chop:menu", (event, items, anchor) => {
    const { BrowserWindow, Menu } = require("electron")
    const window = BrowserWindow.fromWebContents(event.sender)
    if (!window || event.senderFrame !== event.sender.mainFrame) return null
    return new Promise((resolve) => {
      function template(items) {
        return items.map(
          ({
            label,
            id,
            checked,
            enabled,
            children,
            sublabel,
            toolTip,
            header,
          }) => {
            if (label === "-") return { type: "separator" }
            if (header) return { type: "header", label, enabled: false }
            return {
              label,
              sublabel,
              toolTip,
              enabled: enabled !== false,
              ...(checked === undefined ? {} : { type: "checkbox", checked }),
              ...(children
                ? { submenu: template(children) }
                : { id, click: () => resolve(id ?? null) }),
            }
          }
        )
      }
      const menu = Menu.buildFromTemplate(template(items))
      menu.popup({
        window,
        ...(anchor && Number.isInteger(anchor.x) && Number.isInteger(anchor.y)
          ? { x: anchor.x, y: anchor.y }
          : {}),
        callback: () => setImmediate(() => resolve(null)),
      })
    })
  })
  const config = join(app.getPath("userData"), "library.json")
  const fallback = testing
    ? join(app.getPath("userData"), "Test Library")
    : join(app.getPath("videos"), "Tensile Studio")
  let library,
    queue = Promise.resolve()
  function enqueue(task) {
    const result = queue.then(task)
    queue = result.catch(() => {})
    return result
  }
  function handle(name, fn, background = false) {
    ipcMain.handle("chop:" + name, (event, ...args) => {
      if (event.senderFrame !== event.sender.mainFrame)
        throw Error("Unauthorized")
      // Background operations reserve their video synchronously, then release
      // the library queue while the caller awaits the actual result.
      const result = enqueue(() =>
        background ? { pending: fn(...args) } : fn(...args)
      )
      return background ? result.then((r) => r.pending) : result
    })
  }
  // A poster must never block edits in the shared library queue.
  ipcMain.handle("chop:poster", async (event, id, revision) => {
    if (event.senderFrame !== event.sender.mainFrame || !revision) return
    const record = library?.records.get(id)
    if (!record) return
    const image = await require("./style-media.cjs").captureCut(
      record,
      undefined,
      revision
    )
    if (!image) return
    const { width, height } = image.getSize()
    const thumb = image.resize(
      width > height ? { width: 216 } : { height: 216 }
    )
    return "data:image/jpeg;base64," + thumb.toJPEG(85).toString("base64")
  })
  handle(
    "openTerminal",
    async () =>
      testing ||
      !(await shell.openPath("/System/Applications/Utilities/Terminal.app"))
  )
  handle("openLink", async (text) => {
    if (typeof text !== "string" || !/^https?:\/\//i.test(text)) return false
    const url = URL.parse(text)
    if (!url || url.username || url.password) return false
    if (!testing) await shell.openExternal(url.href)
    return true
  })
  const jobs = require("./agents.cjs").agents(handle, () => library, testing)
  require("./edits.cjs").edits(handle, () => library, jobs, testing)
  const { registerSuggestions, suggestionFile } = require("./suggestions.cjs")
  const reviews = registerSuggestions(handle, () => library, jobs, testing)
  const speech = new Map()
  const artwork = require("./artwork.cjs").registerArtwork(
    handle,
    () => library,
    testing
  )
  if (!testing) {
    let stopping = false
    function confirm(event) {
      if (
        stopping ||
        !(
          jobs.size ||
          speech.size ||
          artwork.size ||
          downloads.size ||
          reviews.size
        )
      )
        return
      const result = dialog.showMessageBoxSync({
        type: "question",
        buttons: ["Keep working", "Stop and quit"],
        defaultId: 0,
        cancelId: 0,
        message: "Work is still running",
        detail:
          "Quitting stops active agents, transcriptions and exports. Your saved cuts are kept.",
      })
      if (result === 0) event.preventDefault()
      else stopping = true
    }
    app.prependListener("before-quit", confirm)
    app.on("browser-window-created", (_, w) =>
      w.on("close", (event) => {
        if (!w.isFocusable()) return
        if (!stopping && jobs.size) {
          event.preventDefault()
          w.hide()
          return
        }
        confirm(event)
      })
    )
  }
  app.on("will-quit", () => speech.forEach((c) => c.abort()))
  ipcMain.handle("chop:transcribe", async (event, id, media) => {
    if (event.senderFrame !== event.sender.mainFrame || speech.has(id))
      throw Error("Transcription in progress.")
    const controller = new AbortController()
    speech.set(id, controller)
    try {
      return await require("./speech.cjs").transcript(
        library.records.get(id),
        media,
        controller.signal,
        (percent) => {
          if (!event.sender.isDestroyed())
            event.sender.send("chop:speechProgress", id, media, percent)
        }
      )
    } catch {
      if (controller.signal.aborted) return []
      throw Error("Couldn’t transcribe this clip.")
    } finally {
      speech.delete(id)
    }
  })
  handle("stopSpeech", (id) => speech.get(id)?.abort())
  handle("variation", (id) => {
    if (jobs.has(id)) throw Error("Wait for this cut to finish.")
    return require("./variations.cjs").variation(library, id)
  })
  async function models() {
    if (testing)
      return {
        claudeModels: [
          ["opus", "claude-opus-5-6"],
          ["sonnet", "claude-sonnet-5-6"],
          ["haiku", "claude-haiku-5-5"],
          ["claude-opus-5-5", "claude-opus-5-5", true],
        ].map(([slug, resolved, older = false]) => ({
          slug,
          resolved,
          older,
          levels: ["low", "medium", "high", "xhigh", "max"],
        })),
        models: [
          {
            slug: "fixture-model",
            levels: ["medium", "high"],
            defaultEffort: "medium",
          },
          ...["gpt-5.9-test", "gpt-5.10-test", "gpt-5-mini"].map((slug) => ({
            slug,
            levels: [],
            defaultEffort: "",
          })),
        ],
        codex: { model: "fixture-model", effort: "high" },
        claude: { model: "", effort: "" },
      }
    const { modelSettings, claudeModels } = require("./model-settings.cjs")
    const home = app.getPath("home")
    const [settings, claude] = await Promise.all([
      modelSettings(home),
      claudeModels(home),
    ])
    return { ...settings, claudeModels: claude }
  }
  // Asking the CLI can take a moment. Don't hold up saves behind it.
  handle("models", models, true)
  require("./titles.cjs").registerTitles({
    enqueue,
    getLibrary: () => library,
    models,
    testing,
  })
  handle("sample", async () => {
    const id = randomUUID()
    const video = await library.save(
      {
        id,
        title: "Orbit · Sample",
        project: "",
        time: Date.now(),
        messages: [
          {
            role: "user",
            text: "Make a six-second title sequence. Match the warm palette.",
            assets: [
              {
                id: "orbit",
                name: "Orbit.mp4",
                mime: "video/mp4",
                reference: false,
                note: "",
              },
              {
                id: "palette",
                name: "Palette.png",
                mime: "image/png",
                reference: true,
                note: "Use peach highlights on midnight blue.",
              },
            ],
          },
          {
            role: "assistant",
            text: "Sample cut • Try changing the title in Edit timeline, or ask for a different ending.",
            assets: [],
          },
        ],
      },
      Object.fromEntries(
        ["Orbit.mp4", "Palette.png"].map((name) => [
          name.split(".")[0].toLowerCase(),
          {
            path: join(
              __dirname,
              app.isPackaged ||
                require("node:fs").existsSync(join(__dirname, "dist", name))
                ? "dist"
                : "public",
              name
            ),
          },
        ])
      )
    )
    const record = library.records.get(id)
    const source = video.messages[0].assets[0]
    Object.assign(source, {
      duration: 6,
      hasAudio: true,
      width: 960,
      height: 540,
    })
    const html = `<!DOCTYPE html><html><body style="margin:0;background:#161524"><div id="stage" data-composition-id="orbit" data-width="960" data-height="540" data-start="0" data-duration="6"><video playsinline class="clip" id="orbit" data-start="0" data-duration="6" data-track-index="0" src="assets/${source.media}" style="position:absolute;inset:0;width:100%;height:100%"></video><div class="clip" id="title" data-start="0.2" data-duration="5.6" data-track-index="1" style="position:absolute;inset:34% 0 auto;text-align:center;font:bold 134px system-ui;color:#fff1dc;letter-spacing:-6px">Orbit</div></div></body></html>`
    await atomic(join(record.dir, "index.html"), html)
    await atomic(
      join(record.dir, "conversation.jsonl"),
      video.messages.map((m) => JSON.stringify(m)).join("\n") + "\n"
    )
    Object.assign(
      video,
      await require("./projects.cjs").inspectComposition(record, html)
    )
    return video
  })
  ipcMain.handle("chop:authStatus", async (event, agent) => {
    if (
      event.senderFrame !== event.sender.mainFrame ||
      !["Codex", "Claude Code"].includes(agent)
    )
      return "Unavailable"
    if (testing) return "Signed in"
    const codex = agent === "Codex"
    try {
      const { stdout } = await require("node:util").promisify(
        require("node:child_process").execFile
      )(
        codex ? "codex" : "claude",
        codex ? ["login", "status"] : ["auth", "status", "--json"],
        {
          cwd: app.getPath("home"),
          timeout: 7000,
          env: {
            ...process.env,
            PATH: [
              process.env.PATH,
              join(app.getPath("home"), ".local/bin"),
              join(app.getPath("home"), ".bun/bin"),
              "/opt/homebrew/bin",
              "/usr/local/bin",
            ].join(":"),
          },
        }
      )
      return codex || JSON.parse(stdout).loggedIn ? "Signed in" : "Sign in"
    } catch (e) {
      return e.code === 1 ? "Sign in" : "Check in Terminal"
    }
  })
  handle("tools", () => {
    const exists = require("node:fs").existsSync
    const folders = [
      ...process.env.PATH.split(":"),
      "/opt/homebrew/bin",
      "/usr/local/bin",
      join(app.getPath("home"), ".local/bin"),
      join(app.getPath("home"), ".bun/bin"),
    ]
    const has = (cmd) => folders.some((folder) => exists(join(folder, cmd)))
    return {
      Codex: has("codex"),
      "Claude Code": has("claude"),
      Whisper: has("whisper-cli"),
      FFmpeg: has("ffmpeg"),
      FFprobe: has("ffprobe"),

      "yt-dlp":
        exists(require("./media-tools.cjs").python) ||
        has("yt-dlp") ||
        (has("python3") &&
          exists(join(__dirname, "node_modules/chop-downloader/yt_dlp"))),
    }
  })
  handle("open", async () => {
    if (!library) {
      let root = fallback
      try {
        root = JSON.parse(await fs.readFile(config, "utf8")).root
        await fs.access(root)
      } catch (e) {
        if (e.code !== "ENOENT" || root !== fallback) throw e
      }
      library = await new Projects(root).open()
      await require("./analysis-work.cjs")
        .recoverAnalysis(library, app.getPath("userData"))
        .catch(() => {})
    }
    return library.list()
  })
  const resources = require("./resources.cjs")
  handle("styles", () => resources.styles(library.root))
  handle("styleImage", async (id, media) => {
    const { localFile } = require("./style-media.cjs")
    if (
      !/^[a-f0-9-]{36}$/.test(id) ||
      !mediaName.test(media) ||
      !/\.(png|jpe?g|webp|avif|gif)$/i.test(media)
    )
      throw Error("Invalid style image")
    const path = await localFile(
      library.root,
      "Styles/" + id + "/Assets/" + media,
      32 * 1024 * 1024
    )
    if (!path) throw Error("Missing or oversized image")
    return new Uint8Array(await fs.readFile(path)).buffer
  })
  const downloads = new Map()
  const { Downloads } = require("./downloads.cjs")
  const cache = () => new Downloads(library.root, app.getPath("userData"))
  handle("downloadStorage", (options) =>
    cache().update(
      library,
      options,
      trash,
      () =>
        downloads.size ||
        jobs.size ||
        speech.size ||
        reviews.size ||
        artwork.size
    )
  )
  ipcMain.handle("chop:download", async (event, id, url) => {
    if (event.senderFrame !== event.sender.mainFrame || downloads.has(id))
      throw Error("Invalid download")
    const controller = new AbortController()
    downloads.set(id, controller)
    try {
      const store = cache()
      const existing = await enqueue(() => store.offline(url))
      if (existing) return existing
      const result = await resources.download(
        store.root,
        url,
        controller.signal
      )
      await enqueue(() => store.remember(result))
      return result
    } finally {
      downloads.delete(id)
    }
  })
  handle("cancelDownload", (id) => downloads.get(id)?.abort())
  app.on("will-quit", () => downloads.forEach((c) => c.abort()))
  const staging = new Map()
  handle("pools", () => library.mediaList())
  const trash = testing
    ? (file) =>
        fs.rename(
          file,
          join(app.getPath("userData"), "trashed-" + randomUUID())
        )
    : (file) => shell.trashItem(file)
  const checkIdle = (id) => {
    if (jobs.has(id) || speech.has(id) || reviews.has(id))
      throw Error("Wait for this video to finish.")
  }
  handle("trashMedia", (name, media) => library.trashMedia(name, media, trash))
  handle("changeProject", (name, next) => {
    for (const [id, r] of library.records)
      if (r.video.project === name) checkIdle(id)
    if (artwork.size) throw Error("Wait for style previews to finish.")
    return library.changeProject(name, next, trash)
  })
  handle("showProject", (name) => shell.openPath(library.pools.get(name).dir))
  handle("trashVideo", (id) => {
    checkIdle(id)
    return library.trashVideo(id, trash)
  })
  handle("removeSuggestedStyle", (id, key) => {
    if (artwork.size) throw Error("Wait for style previews to finish.")
    return resources.removeSuggestedStyle(library, id, key, trash)
  })
  handle("changeStyle", (id, next) => {
    if (artwork.size) throw Error("Wait for style previews to finish.")
    return resources.changeStyle(library, id, next, trash)
  })
  handle("changeMedia", (name, ids, action) =>
    library.changeMedia(name, ids, action)
  )
  // A folder chosen in the native panel has no DOM File. Keep only an
  // opaque bookmark in unsent drafts, never a renderer-supplied path.
  // Scope grants to the local profile. Draft recovery must work after
  // restarting or re-signing Tensile Studio without opening a Keychain prompt.
  let folderKey
  async function loadFolderKey() {
    const file = join(app.getPath("userData"), "folder-grants.key")
    const bytes = await fs.readFile(file).catch(async (error) => {
      if (error.code !== "ENOENT") throw error
      const bytes = randomBytes(32)
      await fs.writeFile(file, bytes, { flag: "wx", mode: 0o600 })
      return bytes
    })
    return subtle.importKey("raw", bytes, "AES-GCM", false, [
      "encrypt",
      "decrypt",
    ])
  }
  const bookmarks = new Map()
  handle("folders", async (dropped) => {
    const paths =
      dropped ??
      (
        await dialog.showOpenDialog({
          properties: ["openDirectory", "multiSelections"],
          buttonLabel: "Attach",
        })
      ).filePaths
    return Promise.all(
      paths.map(async (path) => {
        if (!(await fs.lstat(path)).isDirectory()) throw Error("Missing folder")
        if (!bookmarks.has(path)) {
          const key = await (folderKey ??= loadFolderKey())
          const iv = randomBytes(12)
          const data = await subtle.encrypt(
            { name: "AES-GCM", iv },
            key,
            Buffer.from(path)
          )
          bookmarks.set(
            path,
            Buffer.concat([iv, Buffer.from(data)]).toString("base64")
          )
        }
        return { name: basename(path), folder: bookmarks.get(path) }
      })
    )
  })
  async function resolveSources(sources) {
    for (const source of Object.values(sources)) {
      if (source.token) source.path = staging.get(source.token)
      if (source.folder) {
        const grant = Buffer.from(source.folder, "base64")
        const key = await (folderKey ??= loadFolderKey())
        const data = await subtle.decrypt(
          { name: "AES-GCM", iv: grant.subarray(0, 12) },
          key,
          grant.subarray(12)
        )
        const result = Buffer.from(data).toString()
        if (!(await fs.lstat(result)).isDirectory())
          throw Error("Missing folder")
        source.path = result
      }
    }
  }
  handle("pool", async ({ project, items }, sources) => {
    await resolveSources(sources)
    return library.addMedia(project, items, sources)
  })
  handle("style", async (input, sources) => {
    await resolveSources(sources)
    return resources.storeStyle(library, input, sources)
  })
  handle("begin", async () => {
    const token = randomUUID()
    const path = join(app.getPath("temp"), "chop-" + token)
    await fs.writeFile(path, "", { flag: "wx", mode: 0o600 })
    staging.set(token, path)
    return token
  })
  handle("append", (token, bytes) =>
    fs.appendFile(staging.get(token), new Uint8Array(bytes))
  )
  handle("discard", async (tokens) => {
    for (const token of tokens) {
      await fs.rm(staging.get(token), { force: true })
      staging.delete(token)
    }
  })
  // Unlike a disk save, steering waits for the CLI to acknowledge the
  // instruction. Leave the main command queue free for Stop and approvals.
  ipcMain.handle("chop:deliver", async (event, input, sources) => {
    if (event.senderFrame !== event.sender.mainFrame)
      throw Error("Unauthorized")
    const job = jobs.get(input.id)
    if (!job?.deliver) return false
    await resolveSources(sources)
    return job.deliver(input, sources)
  })
  ipcMain.handle("chop:queued", async (event, input) => {
    if (event.senderFrame !== event.sender.mainFrame)
      throw Error("Unauthorized")
    return jobs.get(input.id)?.changeQueued?.(input) ?? false
  })
  handle("save", async (video, sources, migrate) => {
    if (jobs.has(video.id)) throw Error("Wait for the agent to finish.")
    await resolveSources(sources)
    return library.save(video, sources, migrate)
  })
  handle("output", async (id, href) => {
    const record = library.records.get(id)
    if (!record || typeof href !== "string") return false
    if (href.startsWith("linked/")) {
      const linked = videoAssets(record.video).find(
        (a) => a.linked && a.id === href.slice(7)
      )?.linked
      if (!(await fs.lstat(linked ?? "").catch(() => null))?.isDirectory())
        return false
      if (!testing) shell.showItemInFolder(linked)
      return true
    }
    const dir = await fs.realpath(record.dir)
    const name = decodeURIComponent(href.replace(/^\.\//, "")).replace(
      /\/$/,
      ""
    )
    if (
      name
        .split("/")
        .some((s) => !s || s.startsWith(".") || /[\\:\x00]/.test(s))
    )
      return false
    const path = join(dir, name)
    if ((await fs.realpath(path).catch(() => null)) !== path) return false
    const info = await fs.lstat(path)
    if (!info.isFile() && !info.isDirectory()) return false
    if (!testing) shell.showItemInFolder(path)
    return true
  })
  handle("reveal", (id) =>
    shell.openPath(id ? library.records.get(id).dir : library.root)
  )
  handle("choose", async () => {
    if (
      jobs.size ||
      speech.size ||
      artwork.size ||
      downloads.size ||
      reviews.size
    )
      throw Error("Agents are still working.")
    if (testing) return false
    const { filePaths, canceled } = await dialog.showOpenDialog({
      title: "Choose a Tensile Studio library folder",
      properties: ["openDirectory", "createDirectory"],
      buttonLabel: "Open Library",
    })
    if (canceled) return false
    const next = await new Projects(filePaths[0]).open()
    await require("./analysis-work.cjs")
      .recoverAnalysis(next, app.getPath("userData"))
      .catch(() => {})
    await atomic(config, { root: next.root })
    library = next
    return true
  })
  protocol.handle("chop", async (request) => {
    const { hostname, pathname } = new URL(request.url)
    if (
      hostname === "downloads" &&
      mediaName.test(pathname.slice(1)) &&
      library
    ) {
      const path = join(library.root, "Downloads", pathname.slice(1))
      if ((await fs.lstat(path).catch(() => null))?.isFile())
        return streamMedia(path, request).catch(
          () => new Response(null, { status: 404 })
        )
      return new Response(null, { status: 404 })
    }
    if (hostname === "suggestions" && library) {
      const [, id, media] = pathname.split("/")
      const file = await suggestionFile(library, id, media)
      if (!file) return new Response(null, { status: 404 })
      return net.fetch(pathToFileURL(file).href)
    }
    if (hostname === "styles" && library) {
      const [, id, media] = pathname.split("/")
      const missing = () => new Response(null, { status: 404 })
      if (!/^[a-f0-9-]{36}$/.test(id) || !mediaName.test(media))
        return missing()
      const path = join(
        await fs.realpath(library.root),
        "Styles",
        id,
        "Assets",
        media
      )
      if ((await fs.realpath(path).catch(() => null)) !== path) return missing()
      if (mediaType(path)) return streamMedia(path, request).catch(missing)
      if (/\.(png|jpg|jpeg|webp|gif|avif)$/i.test(media))
        return net.fetch(pathToFileURL(path).href)
      return missing()
    }
    if (hostname === "pool" && library) {
      const [, key, media] = pathname.split("/")
      const file = library.poolPath(key, media)
      if (
        file &&
        (await fs.lstat(dirname(file)).catch(() => null))?.isDirectory() &&
        (await fs.lstat(file).catch(() => null))?.isFile()
      ) {
        if (mediaType(file))
          return streamMedia(file, request).catch(
            () => new Response(null, { status: 404 })
          )
        if (/\.(png|jpg|jpeg|gif|webp|avif)$/i.test(file))
          return net.fetch(pathToFileURL(file).href)
      }
      return new Response(null, { status: 404 })
    }
    const record = library?.records.get(hostname)
    if (!record) return new Response(null, { status: 404 })
    if (pathname === "/player.html")
      return new Response(player, {
        headers: {
          "Content-Type": "text/html",
          "Content-Security-Policy": policy,
        },
      })
    let name
    try {
      name = decodeURIComponent(pathname.slice(1))
    } catch {
      return new Response(null, { status: 404 })
    }
    let base = record.dir
    if (
      name === "hyperframes-player.global.js" ||
      name === "hyperframe.runtime.iife.js"
    )
      base = playerDir
    else if (name !== "index.html" && !isPreviewAsset(name))
      return new Response(null, { status: 404 })
    const path = join(base, name)
    try {
      if ((await fs.realpath(path)) !== join(await fs.realpath(base), name))
        throw Error("Invalid path")
      if (mediaType(path)) return await streamMedia(path, request)
      const result = await net.fetch(pathToFileURL(path).href, {
        headers: request.headers,
      })
      const headers = new Headers(result.headers)
      headers.set("Cache-Control", "no-store")
      headers.set("Access-Control-Allow-Origin", "*")
      // An SVG opened as a document could otherwise run without the policy.
      if (/\.svg$/i.test(name)) headers.set("Content-Security-Policy", policy)
      if (name === "index.html") {
        headers.set("Content-Security-Policy", policy)
        headers.delete("content-length")
        return new Response(
          (await previewHTML(await result.text())).replace(
            /<head(?:\s[^>]*)?>|^(?![\s\S]*<head(?:\s[^>]*)?>)(?:<!doctype[^>]*>)?/i,
            (tag) =>
              tag +
              `<script>
    ${playbackKey}
    window.addEventListener('message',e=>{if(e.source===parent&&e.data?.type==='inspect')capture(document.getElementById(e.data.name))})
    window.addEventListener('message',e=>{
      if(e.source!==parent || !['measure','transform'].includes(e.data?.type))return
      const {name,x,y,scale,request}=e.data
      const node=document.getElementById(name)
      if(e.data.type==='measure'){
        requestAnimationFrame(()=>{
          const rect=node?.getBoundingClientRect()
          parent.postMessage({type:'bounds',request,rect:rect?.toJSON()},'*')
        })
      }else if(node && [x,y,scale].every(Number.isFinite)){
        node.style.translate=x+'px '+y+'px'
        node.style.scale=String(scale)
      }
    })
    document.addEventListener('click',e=>capture(e.target.closest('[data-start][data-duration][id]')))
    function capture(n){
      if(n&&!n.children.length&&n.textContent.trim()){
        const s=getComputedStyle(n)
        parent.postMessage({type:'caption',name:n.id,look:{fontFamily:s.fontFamily,fontSize:s.fontSize,fontWeight:s.fontWeight,color:s.color,letterSpacing:s.letterSpacing,textShadow:s.textShadow,textAlign:s.textAlign,lineHeight:s.lineHeight},position:Math.round(100*n.getBoundingClientRect().y/innerHeight)},'*')
      }else parent.postMessage({type:'surface'},'*')
    }
    document.addEventListener("error",e=>{if(e.target.matches?.("video,audio,img,source"))parent.postMessage({type:"missing",name:(e.target.currentSrc||e.target.src||"Media").split("/").pop()},"*")},true)</script>`
          ) + '<script src="hyperframe.runtime.iife.js"></script>',
          { headers }
        )
      }
      return new Response(result.body, { status: result.status, headers })
    } catch {
      return new Response(null, { status: 404 })
    }
  })
}
module.exports = { register }
