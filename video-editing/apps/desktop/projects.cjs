const fs = require("node:fs/promises")
const { createReadStream, constants } = require("node:fs")
const { randomUUID, createHash } = require("node:crypto")
const { join, extname, dirname, isAbsolute } = require("node:path")
const { execFile } = require("node:child_process")
const { promisify } = require("node:util")

const uuid = /^[a-f0-9]{8}-(?:[a-f0-9]{4}-){3}[a-f0-9]{12}$/
const mediaName = /^[a-f0-9]{64}\.[a-z0-9]{1,12}$/
const hash = (text) => createHash("sha256").update(text).digest("hex")
const safe = (name) =>
  name
    .replace(/[^\p{L}\p{N} _-]/gu, " ")
    .trim()
    .slice(0, 44) || "Untitled"
const read = async (path) => JSON.parse(await fs.readFile(path, "utf8"))
async function atomic(path, data) {
  const tmp = path + "." + randomUUID() + ".tmp"
  try {
    await fs.writeFile(
      tmp,
      typeof data === "string" ? data : JSON.stringify(data, null, 2),
      { flag: "wx" }
    )
    await fs.rename(tmp, path)
  } finally {
    await fs.rm(tmp, { force: true })
  }
}
async function directory(path) {
  await fs.mkdir(path, { recursive: true })
  if (!(await fs.lstat(path)).isDirectory())
    throw Error("Expected a project directory")
  return path
}
async function folders(root) {
  return (await fs.readdir(root, { withFileTypes: true }))
    .filter((d) => d.isDirectory() && !d.name.startsWith("."))
    .map((d) => join(root, d.name))
}
async function clone(from, to) {
  const info = await fs.lstat(from)
  if (info.isDirectory() && from.endsWith(".folder")) {
    const existing = await fs.lstat(to).catch((e) => {
      if (e.code !== "ENOENT") throw e
    })
    if (!existing) return copyFolder(from, to)
    if (!existing.isDirectory()) throw Error("Invalid folder")
    return
  }
  if (!info.isFile()) throw Error("Invalid media")
  try {
    await fs.copyFile(
      from,
      to,
      constants.COPYFILE_FICLONE | constants.COPYFILE_EXCL
    )
  } catch (e) {
    if (e.code !== "EEXIST" || !(await fs.lstat(to)).isFile()) throw e
  }
}
// Publish only complete snapshots. Never follow links or copy special files
// from a selected folder into the agent's workspace.
async function copyFolder(from, to) {
  if (!(await fs.lstat(from)).isDirectory()) throw Error("Missing folder")
  const temp = join(dirname(to), "." + randomUUID())
  try {
    await fs.cp(from, temp, {
      recursive: true,
      mode: constants.COPYFILE_FICLONE,
      filter: async (path) => {
        const entry = await fs.lstat(path)
        return entry.isDirectory() || entry.isFile()
      },
    })
    await fs.rename(temp, to)
  } finally {
    await fs.rm(temp, { recursive: true, force: true })
  }
}

async function probe(path) {
  const { stdout } = await promisify(execFile)(
    "ffprobe",
    [
      "-v",
      "error",
      "-show_entries",
      "format=duration:stream=width,height,codec_type",
      "-of",
      "json",
      path,
    ],
    {
      timeout: 30000,
      env: {
        ...process.env,
        PATH: process.env.PATH + ":/opt/homebrew/bin:/usr/local/bin",
      },
    }
  )
  const data = JSON.parse(stdout)
  const { width, height } = data.streams.find((s) => s.width) || {}
  return {
    width,
    height,
    hasAudio: data.streams.some((s) => s.codec_type === "audio"),
    duration: Number(data.format.duration) || 0,
  }
}
async function importAsset(a, source, dir) {
  if ((await fs.lstat(source.path)).isDirectory()) {
    const media = hash(randomUUID()) + ".folder"
    await copyFolder(source.path, join(dir, media))
    return { ...a, mime: "inode/directory", media }
  }
  const temp = join(dir, "." + randomUUID())
  try {
    await clone(source.path, temp)
    const digest = createHash("sha256")
    for await (const chunk of createReadStream(temp)) digest.update(chunk)
    const ext = extname(a.name).toLowerCase()
    const name =
      digest.digest("hex") + (/^\.[a-z0-9]{1,12}$/.test(ext) ? ext : ".bin")
    const dest = join(dir, name)
    // Publish the completed copy without replacing an existing shared asset.
    try {
      await fs.link(temp, dest)
    } catch (e) {
      if (e.code !== "EEXIST") await clone(temp, dest)
      else if (!(await fs.lstat(dest)).isFile()) throw e
    }
    return {
      ...a,
      media: name,
      ...(/^(audio|video|image)\//.test(a.mime)
        ? await probe(dest).catch(() => ({ duration: 0 }))
        : {}),
    }
  } finally {
    await fs.rm(temp, { force: true })
  }
}

// The original conversation keeps its path and uses the video ID as its ID.
function conversationPath(dir, videoId, threadId = videoId) {
  if (threadId === videoId) return join(dir, "conversation.jsonl")
  if (typeof threadId !== "string" || !uuid.test(threadId))
    throw Error("Invalid thread")
  return join(dir, "Threads", threadId + ".jsonl")
}
function workers(value) {
  if (!Array.isArray(value)) return
  return value.filter(
    (w) =>
      typeof w?.id === "string" &&
      typeof w.label === "string" &&
      ["starting", "running", "completed", "failed", "stopped"].includes(
        w.status
      ) &&
      (w.activity == null || typeof w.activity === "string")
  )
}
function targets(value) {
  if (Array.isArray(value))
    return value.filter((id) => typeof id === "string" && uuid.test(id))
}
function validScope({ kind, id, videoId }) {
  if (typeof id !== "string" || !id) return false
  if (kind === "project") return true
  if (!uuid.test(id)) return false
  return (
    kind === "video" ||
    (kind === "thread" && typeof videoId === "string" && uuid.test(videoId))
  )
}
async function readConversation(path) {
  if (!(await fs.lstat(path)).isFile()) throw Error("Invalid conversation")
  const messages = (await fs.readFile(path, "utf8"))
    .trim()
    .split("\n")
    .filter(Boolean)
    .map((line) => JSON.parse(line))
  if (!messages.length) throw Error("Missing conversation")
  for (const m of messages) {
    if (typeof m.text !== "string" || !Array.isArray(m.assets))
      throw Error("Invalid message")
    if (m.workers != null) m.workers = workers(m.workers)
    if (m.targets != null) m.targets = targets(m.targets)
    for (const a of m.assets) {
      delete a.file
      delete a.folder
      delete a.src
      if (typeof a.origin !== "string") delete a.origin
      if (typeof a.linked !== "string" || !isAbsolute(a.linked)) delete a.linked
      if (typeof a.sourceVideo !== "string") delete a.sourceVideo
      if (
        typeof a.name !== "string" ||
        typeof a.id !== "string" ||
        (a.scope && !validScope(a.scope)) ||
        (a.quote && typeof a.quote.text !== "string") ||
        (a.media && (!mediaName.test(a.media) || typeof a.mime !== "string"))
      )
        throw Error("Invalid asset")
    }
  }
  return messages
}
async function readThreads(dir, video, warnings) {
  const folder = join(dir, "Threads")
  const threads = []
  const meta = new Map()
  if (video.threads && !Array.isArray(video.threads)) warnings.push(folder)
  for (const thread of Array.isArray(video.threads) ? video.threads : []) {
    if (
      typeof thread?.id !== "string" ||
      !uuid.test(thread.id) ||
      thread.id === video.id ||
      !Number.isFinite(thread.time) ||
      meta.has(thread.id)
    ) {
      warnings.push(folder)
      continue
    }
    meta.set(thread.id, thread)
  }
  try {
    if (!(await fs.lstat(folder)).isDirectory())
      throw Error("Invalid thread folder")
    // The conversation and the manifest are separate atomic writes. Recover a
    // thread even if the app closed between them or an older version saved.
    for (const name of await fs.readdir(folder)) {
      if (!name.endsWith(".jsonl")) continue
      const id = name.slice(0, -6)
      if (uuid.test(id) && id !== video.id && !meta.has(id)) meta.set(id, null)
    }
  } catch (error) {
    if (error.code !== "ENOENT" || meta.size) warnings.push(folder)
    return []
  }
  for (const [id, saved] of meta) {
    const path = conversationPath(dir, video.id, id)
    try {
      const messages = await readConversation(path)
      const time = saved?.time ?? (await fs.lstat(path)).mtimeMs
      threads.push({
        id,
        time,
        messages,
        threadTitle:
          typeof saved?.threadTitle === "string"
            ? saved.threadTitle
            : undefined,
      })
    } catch {
      // One damaged thread must not hide the cut or its other chats.
      warnings.push(path)
    }
  }
  return threads
}
function videoAssets(video) {
  return [video, ...(video.threads || [])].flatMap((thread) =>
    thread.messages.flatMap((m) => m.assets)
  )
}

// Imports are source material. Only a real edit populates the stage.
function emptyStage(assets) {
  const first = assets.find(
    (a) => !a.reference && a.media && a.width && a.height
  )
  const portrait = first && first.height > first.width
  const [width, height] = portrait ? [1080, 1920] : [1920, 1080]
  const html = `<!doctype html><html><head>
<meta charset="utf-8">
<style>body{margin:0;background:black}video,img{position:absolute;inset:0;width:100%;height:100%;object-fit:contain}</style></head><body>
<div id="stage" data-composition-id="stage" data-start="0" data-width="${width}" data-height="${height}" data-duration="0">
</div></body></html>
`
  return { html, width, height, duration: 0 }
}
// Replies saved by earlier versions describe their limits in a sentence.
function limits(value) {
  if (typeof value === "string") return value.slice(0, 256)
  if (!Array.isArray(value)) return
  const list = value
    .filter((l) => typeof l?.label === "string" && Number.isFinite(l.used))
    .slice(0, 4)
    .map(({ label, used, resetsAt }) => ({
      label: label.slice(0, 24),
      used,
      resetsAt: Number.isFinite(resetsAt) ? resetsAt : undefined,
    }))
  return list.length ? list : undefined
}
class Projects {
  constructor(root) {
    this.root = root
    this.pools = new Map()
    this.records = new Map()
    this.warnings = []
    this.links = new Set()
  }
  // The empty media destination means the library collection. It never joins
  // the project map, so unfiled videos cannot silently populate Global media.
  mediaPool(name) {
    return name === "" ? this.globalMedia : this.pools.get(name)
  }
  async openPool(dir, key) {
    const pool = { dir, key, items: new Map(), removed: new Map() }
    try {
      await directory(dir)
      const entries = await read(join(dir, "media.json"))
      if (Array.isArray(entries)) this.indexMedia(pool, entries)
      else {
        if (
          entries?.version !== 2 ||
          !Array.isArray(entries.items) ||
          !Array.isArray(entries.removed)
        )
          throw Error("Invalid media index")
        this.indexMedia(pool, entries.removed)
        pool.removed = pool.items
        pool.items = new Map()
        this.indexMedia(pool, entries.items)
      }
    } catch (e) {
      if (e.code !== "ENOENT") {
        this.warnings.push(dir)
        pool.invalid = true
      }
    }
    return pool
  }
  async open() {
    this.globalMedia = await this.openPool(
      join(this.root, "Global Media"),
      hash("")
    )
    this.base = await directory(join(this.root, "Projects"))
    for (const project of await folders(this.base)) {
      try {
        if (!(await fs.readdir(project)).includes("project.json")) continue
        const { name, key } = await read(join(project, "project.json"))
        const videos = join(project, "Videos")
        if (!(await fs.lstat(videos)).isDirectory())
          throw Error("Invalid videos folder")
        if (name && typeof name === "string")
          this.pools.set(name, await this.openPool(project, key || hash(name)))
        for (const dir of await folders(videos)) {
          try {
            const v = await read(join(dir, "video.json"))
            if (
              typeof v.id !== "string" ||
              !uuid.test(v.id) ||
              this.records.has(v.id) ||
              typeof v.title !== "string" ||
              typeof name !== "string"
            )
              throw Error("Invalid video")
            if (typeof v.threadTitle !== "string") delete v.threadTitle
            const messages = await readConversation(conversationPath(dir, v.id))
            const threads = await readThreads(dir, v, this.warnings)
            const preview = await inspectComposition(
              { dir, video: v },
              undefined,
              true
            ).catch(() => null)
            if (preview) Object.assign(v, preview)
            const video = { ...v, project: name, messages, threads }
            this.remember(name, videoAssets(video))
            this.records.set(v.id, { dir, video })
          } catch {
            this.warnings.push(dir)
          }
        }
      } catch {
        this.warnings.push(project)
      }
    }
    return this
  }
  list() {
    return {
      root: this.root,
      pools: this.mediaList(),
      warnings: this.warnings,
      videos: [...this.records.values()]
        .map((r) => r.video)
        .sort((a, b) => b.time - a.time),
    }
  }
  async ensureProject(project) {
    if (typeof project !== "string" || (project && !project.trim()))
      throw Error("Invalid project")
    const existing = this.pools.get(project)
    if (existing) return existing.dir
    // A project's location and media URLs survive title changes, including
    // reuse of the old title by another project.
    let key = hash(project)
    let path = join(
      this.base,
      project ? safe(project) + " - " + key.slice(0, 10) : "Unfiled"
    )
    if (
      project &&
      [...this.pools.values()].some(
        (pool) => pool.dir === path || pool.key === key
      )
    ) {
      key = hash(randomUUID())
      path = join(this.base, safe(project) + " - " + key.slice(0, 10))
    }
    const projectDir = await directory(path)
    await directory(join(projectDir, "Videos"))
    const manifest = join(projectDir, "project.json")
    try {
      await fs.writeFile(
        manifest,
        JSON.stringify({ version: 1, name: project, key }, null, 2),
        { flag: "wx" }
      )
    } catch (e) {
      if (e.code !== "EEXIST" || (await read(manifest)).name !== project)
        throw e
    }
    if (project)
      this.pools.set(project, {
        dir: projectDir,
        key,
        items: new Map(),
        removed: new Map(),
      })
    return projectDir
  }
  remember(project, assets) {
    this.indexMedia(this.pools.get(project), assets)
  }
  indexMedia(pool, assets) {
    if (!pool) return
    for (const a of assets) {
      if (
        !a ||
        a.reference ||
        !mediaName.test(a.media) ||
        typeof a.name !== "string" ||
        typeof a.mime !== "string" ||
        pool.removed.has(a.media) ||
        pool.items.has(a.media)
      )
        continue
      const { media, mime, width, height, duration, hasAudio } = a
      pool.items.set(media, {
        media,
        name: a.name,
        mime,
        width,
        height,
        duration,
        hasAudio,
        reference: false,
        note: "",
        id: randomUUID(),
        src: "chop://pool/" + pool.key + "/" + media,
      })
    }
  }
  mediaList() {
    const list = [...this.pools]
    if (this.globalMedia.items.size) list.push(["", this.globalMedia])
    return list.map(([project, p]) => ({
      project,
      key: p.key,
      items: [...p.items.values()],
    }))
  }
  async addMedia(name, items, sources) {
    if (name !== "") await this.ensureProject(name)
    const pool = this.mediaPool(name)
    const dir = pool.dir
    if (pool.invalid) throw Error("Could not read project media index")
    const assets = await directory(join(dir, "Assets"))
    const imported = []
    for (const { id, name, mime } of items) {
      if (
        !uuid.test(id) ||
        typeof name !== "string" ||
        typeof mime !== "string"
      )
        throw Error("Invalid attachment")
      imported.push(await importAsset({ id, name, mime }, sources[id], assets))
    }
    await this.storePool(name, imported)
    return this.mediaList()
  }
  // Saved edits and pending drafts keep their own references. Remember explicit
  // removals so rediscovering an edit on launch can't add them back to the grid.
  async storePool(name, imported, remove = []) {
    const pool = this.mediaPool(name)
    if (!pool || pool.invalid) throw Error("Unavailable project media")
    const previous = {
      items: new Map(pool.items),
      removed: new Map(pool.removed),
    }
    const list = (map) =>
      [...map.values()].map(
        ({ name, mime, media, duration, hasAudio, width, height }) => ({
          name,
          mime,
          media,
          duration,
          hasAudio,
          width,
          height,
        })
      )
    try {
      for (const media of remove) {
        pool.removed.set(media, pool.items.get(media))
        pool.items.delete(media)
      }
      for (const item of imported) {
        pool.removed.delete(item.media)
        pool.items.delete(item.media)
      }
      this.indexMedia(pool, imported)
      await atomic(join(pool.dir, "media.json"), {
        version: 2,
        items: list(pool.items),
        removed: list(pool.removed),
      })
    } catch (error) {
      Object.assign(pool, previous)
      throw error
    }
  }
  async changeProject(name, next, trash) {
    const pool = this.pools.get(name)
    if (!pool || pool.invalid || !name) throw Error("Unavailable project")
    if (
      next !== null &&
      (typeof next !== "string" ||
        !next.trim() ||
        next !== next.trim() ||
        next.length > 80 ||
        this.pools.has(next))
    )
      throw Error("Invalid project name")
    for (const folder of [this.base, pool.dir]) {
      if (!(await fs.lstat(folder)).isDirectory())
        throw Error("Invalid project folder")
    }
    const manifest = join(pool.dir, "project.json")
    const original = await read(manifest)
    if (original.name !== name) throw Error("Project changed on disk")
    const affected = [...this.records].filter(
      ([, r]) => r.video.project === name
    )
    if (
      affected.some(
        ([, r]) => !r.dir.startsWith(join(pool.dir, "Videos") + "/")
      )
    )
      throw Error("Inconsistent project folders")
    // Styles are separate library assets. Keep them usable even on removal.
    const resources = require("./resources.cjs")
    const rollback = []
    try {
      for (const s of await resources.styles(this.root)) {
        if (s.project !== name) continue
        const path = join(this.root, "Styles", s.id, "style.json")
        const before = await read(path)
        await atomic(path, { ...before, project: next || undefined })
        rollback.push([path, before])
      }
      if (next === null) await trash(pool.dir)
      else await atomic(manifest, { ...original, name: next, key: pool.key })
    } catch (error) {
      for (const [path, data] of rollback) await atomic(path, data)
      throw error
    }
    // Keep the renamed folder in its original position in Recent projects.
    if (next) {
      this.pools = new Map(
        [...this.pools].map(([key, value]) => [
          key === name ? next : key,
          value,
        ])
      )
    } else {
      this.pools.delete(name)
    }
    for (const [id, r] of affected) {
      if (next) r.video.project = next
      else this.records.delete(id)
    }
    return this.mediaList()
  }
  async trashVideo(id, trash) {
    const record = this.records.get(id)
    if (
      !record ||
      !(await fs.lstat(record.dir)).isDirectory() ||
      (await read(join(record.dir, "video.json"))).id !== id
    )
      throw Error("Unavailable video")
    if (record.video.project) await this.storePool(record.video.project, [])
    await trash(record.dir)
    this.records.delete(id)
  }
  async trashMedia(name, media, trash) {
    const pool = this.mediaPool(name)
    const item = pool?.items.get(media)
    if (!item || typeof media !== "string" || !mediaName.test(media))
      throw Error("Unknown asset")
    const folder = join(pool.dir, "Assets")
    const file = join(folder, media)
    for (const path of [this.base, pool.dir, folder]) {
      if (!(await fs.lstat(path)).isDirectory())
        throw Error("Invalid project folder")
    }
    const info = await fs.lstat(file)
    if (!info.isFile() && !(media.endsWith(".folder") && info.isDirectory()))
      throw Error("Invalid asset")
    await this.storePool(name, [], [media])
    try {
      await trash(file)
    } catch (error) {
      await this.storePool(name, [item])
      throw error
    }
    return this.mediaList()
  }
  async changeMedia(name, ids, action) {
    const pool = this.mediaPool(name)
    if (
      !pool ||
      pool.invalid ||
      !Array.isArray(ids) ||
      !ids.length ||
      new Set(ids).size !== ids.length
    )
      throw Error("Unknown project media")
    if (action.copy && action.sourceVideo && action.to === "") {
      const record = this.records.get(action.sourceVideo)
      if (!record || this.globalMedia.invalid) throw Error("Unavailable media")
      const assets = videoAssets(record.video)
      const pending = ids
        .map((id) => {
          const asset = assets.find((a) => !a.reference && a.media === id)
          if (!asset || !mediaName.test(id)) throw Error("Unknown video asset")
          return asset
        })
        .filter((a) => !this.globalMedia.items.has(a.media))
      const destination = await directory(join(this.globalMedia.dir, "Assets"))
      for (const item of pending)
        await clone(
          join(record.dir, "assets", item.media),
          join(destination, item.media)
        )
      await this.storePool("", pending)
      return this.mediaList()
    }
    const items = ids.map((id) => {
      const item = (action.restore ? pool.removed : pool.items).get(id)
      if (!item || !mediaName.test(id)) throw Error("Unknown asset")
      return item
    })
    if (action.title !== undefined) {
      if (
        items.length !== 1 ||
        typeof action.title !== "string" ||
        !action.title.trim() ||
        action.title.length > 255 ||
        /[\\/\x00]/.test(action.title)
      )
        throw Error("Invalid media name")
      items[0] = { ...items[0], name: action.title.trim() }
    }
    if (action.restore || action.to === name) await this.storePool(name, items)
    else {
      if (action.to !== null) {
        const target = this.mediaPool(action.to)
        if (!target || target.invalid) throw Error("Unknown destination")
        const destination = await directory(join(target.dir, "Assets"))
        const source = await directory(join(pool.dir, "Assets"))
        for (const item of items)
          await clone(join(source, item.media), join(destination, item.media))
        // Publish the destination before detaching the sources. Duplicate content
        // already present in the destination retains its existing display name.
        await this.storePool(
          action.to,
          items.filter((item) => !target.items.has(item.media))
        )
      }
      if (!action.copy || action.to === null)
        await this.storePool(name, [], ids)
    }
    return this.mediaList()
  }
  poolPath(key, media) {
    if (!mediaName.test(media)) return
    for (const pool of [this.globalMedia, ...this.pools.values()])
      if (
        pool.key === key &&
        (pool.items.has(media) || pool.removed.has(media))
      )
        return join(pool.dir, "Assets", media)
  }
  // A mention stores a library identity, never a renderer-supplied file path.
  // Copy the referenced media into this edit so either video can move later.
  mediaSource(raw, current, project) {
    const { media, sourceVideo, poolKey } = raw
    if (!mediaName.test(media)) throw Error("Unavailable project asset")
    if (poolKey) {
      const path = this.poolPath(poolKey, media)
      if (!path) throw Error("Unavailable project asset")
      return path
    }
    const pool = this.pools.get(project)
    if (!sourceVideo && (pool?.items.has(media) || pool?.removed.has(media)))
      return join(pool.dir, "Assets", media)
    const source = sourceVideo ? this.records.get(sourceVideo) : current
    if (
      !source ||
      !videoAssets(source.video).some(
        (a) => a.media === media && (sourceVideo || !a.reference)
      )
    )
      throw Error("Unavailable project asset")
    return join(source.dir, "assets", media)
  }
  // Only new messages enter this path, both on a fresh turn and while steering.
  // Never re-import the files or style snapshots in earlier messages.
  async prepareMessages(input, sources, dir, projectDir) {
    const { id, project } = input
    const current = this.records.get(id)
    const assets = await directory(join(dir, "assets"))
    const messages = []
    for (const m of input.messages) {
      const items = []
      for (const raw of m.assets) {
        const a = { ...raw }
        if (a.media) {
          const from = this.mediaSource(raw, current, project)
          if (!(await fs.lstat(dirname(from))).isDirectory())
            throw Error("Unavailable project asset")
          delete a.poolKey
          delete a.sourceVideo
          await clone(from, join(assets, a.media))
        }
        if (a.style && a.styleId) {
          const style = (
            await require("./resources.cjs").styles(this.root)
          ).find((s) => s.id === a.styleId)
          if (style) {
            a.instructions = style.detail
            a.styleLinks = style.links
            a.styleFiles = []
            for (const f of style.assets) {
              // Older styles may still contain full downloads. Their links
              // travel with the style without copying the video every time.
              if (
                f.url &&
                f.mime?.startsWith("video/") &&
                style.links.includes(f.url)
              )
                continue
              await clone(
                join(this.root, "Styles", style.id, "Assets", f.media),
                join(assets, f.media)
              )
              a.styleFiles.push({ name: f.name, file: "assets/" + f.media })
            }
          }
        }
        const source =
          sources[a.id] ??
          (!a.media && a.download && mediaName.test(a.download)
            ? { path: join(this.root, "Downloads", a.download) }
            : undefined)
        let item = a
        // A folder can hold a whole project. Leave it in place unless the
        // user asked for a copy. The path comes from the native grant, or
        // from a queued message that was moved back to the message box.
        const { linked, copy } = a
        delete a.linked
        delete a.copy
        const folder =
          source && !copy && (await fs.lstat(source.path)).isDirectory()
            ? await fs.realpath(source.path)
            : this.links.has(linked) && !source
              ? linked
              : undefined
        if (folder) {
          this.links.add(folder)
          item = { ...a, mime: "inode/directory", linked: folder }
        } else if (source || a.media) {
          const shared = await directory(
            join(projectDir, a.reference ? "References" : "Assets")
          )
          if (a.media) await clone(join(assets, a.media), join(shared, a.media))
          else {
            item = await importAsset(a, source, shared)
            await clone(join(shared, item.media), join(assets, item.media))
          }
        } else if (a.mime) throw Error("Missing media")
        items.push(item)
      }
      messages.push({
        text: m.text,
        opening: m.opening,
        mentions: Array.isArray(m.mentions) ? m.mentions : undefined,
        brief: typeof m.brief === "string" ? m.brief : undefined,
        assets: items,
        role: m.role,
        provider: m.provider,
        workers: workers(m.workers),
        targets: targets(m.targets),
        tokens:
          Number.isSafeInteger(m.tokens) && m.tokens > 0 ? m.tokens : undefined,
        contextSize:
          Number.isSafeInteger(m.contextSize) && m.contextSize > 0
            ? m.contextSize
            : undefined,
        limits: limits(m.limits),
        resolvedModel:
          typeof m.resolvedModel === "string" ? m.resolvedModel : undefined,
      })
    }
    return messages
  }
  // Apply a generated title without replacing one the user chose meanwhile.
  // An agent may be working in this folder, so only its metadata changes.
  async retitle(id, threadId, title, before, apply) {
    const record = this.records.get(id)
    if (!record) return null
    const { video, dir } = record
    const primary = threadId === id
    const thread = primary
      ? video
      : video.threads?.find((t) => t.id === threadId)
    if (!thread) return null
    const names = {
      title: apply.video && video.title === before.title ? title : undefined,
      threadTitle:
        apply.thread && thread.threadTitle === before.thread
          ? title
          : undefined,
    }
    if (!names.title && !names.threadTitle) return null
    const file = join(dir, "video.json")
    const meta = await read(file)
    if (names.title) meta.title = title
    if (names.threadTitle) {
      const saved = primary
        ? meta
        : meta.threads?.find((t) => t.id === threadId)
      if (!saved) return null
      saved.threadTitle = title
    }
    await atomic(file, meta)
    if (names.title) video.title = title
    if (names.threadTitle) thread.threadTitle = title
    return names
  }
  async save(input, sources = {}, migration = false) {
    const { id, title, project, time, threadId = id } = input
    if (
      !uuid.test(id) ||
      typeof title !== "string" ||
      typeof project !== "string"
    )
      throw Error("Invalid video")
    const current = this.records.get(id)
    if (current && migration) return current.video
    const previous = current?.video
    const primary = threadId === id
    const threads = [...(previous?.threads || [])]
    const position = threads.findIndex((t) => t.id === threadId)
    const selected = primary
      ? input
      : input.threads?.find((t) => t.id === threadId)
    if (
      !selected?.messages?.length ||
      (!primary &&
        (!previous ||
          typeof threadId !== "string" ||
          !uuid.test(threadId) ||
          !Number.isFinite(time)))
    )
      throw Error("Invalid thread")
    // Only append to the selected thread. An old renderer snapshot of any
    // sibling must never replace a newer reply, including during moves.
    const history = (primary ? previous : threads[position])?.messages || []
    if (
      history.some((m, i) => {
        const sent = selected.messages[i]
        return (
          !sent ||
          m.text !== sent.text ||
          m.role !== sent.role ||
          m.assets.length !== sent.assets.length ||
          m.assets.some((a, j) => a.id !== sent.assets[j].id)
        )
      })
    )
      throw Error("Conversation changed. Reopen the video.")
    if (previous?.project && previous.project !== project)
      await this.storePool(previous.project, [])
    const projectDir = await this.ensureProject(project)
    const parent = await directory(join(projectDir, "Videos"))
    const dir =
      current?.dir ?? (await directory(join(parent, "." + randomUUID())))
    try {
      if (previous && previous.project !== project) {
        const assets = await directory(join(dir, "assets"))
        for (const a of videoAssets(previous)) {
          if (!a.media) continue
          const shared = await directory(
            join(projectDir, a.reference ? "References" : "Assets")
          )
          await clone(join(assets, a.media), join(shared, a.media))
        }
      }
      const appended = await this.prepareMessages(
        { id, project, messages: selected.messages.slice(history.length) },
        sources,
        dir,
        projectDir
      )
      const updated = [...history, ...appended]
      const threadTitle =
        typeof selected.threadTitle === "string"
          ? selected.threadTitle.trim().slice(0, 120) || undefined
          : undefined
      if (!primary) {
        const thread = {
          id: threadId,
          time: appended.length ? time : threads[position].time,
          messages: updated,
          threadTitle,
        }
        if (position === -1) threads.push(thread)
        else threads[position] = thread
      }
      const messages = primary ? updated : previous.messages
      const assets = videoAssets({ messages, threads })
      const index = join(dir, "index.html")
      const { html, ...dimensions } = emptyStage(assets)
      const generated =
        !current || hash(await fs.readFile(index)) === previous.generated
      const meta = {
        id,
        title,
        time,
        version: 1,
        threadTitle: primary ? threadTitle : previous.threadTitle,
        threads: threads.length
          ? threads.map(({ id, time, threadTitle }) => ({
              id,
              time,
              threadTitle,
            }))
          : undefined,
        ...(generated
          ? dimensions
          : {
              width: previous.width,
              height: previous.height,
              duration: previous.duration,
            }),
        generated: generated ? hash(html) : previous.generated,
      }
      if (generated && meta.generated !== previous?.generated) {
        if (previous?.duration)
          await require("./history.cjs").snapshot(
            dir,
            "assembly",
            await fs.readFile(index, "utf8")
          )
        await atomic(index, html)
      }
      if (appended.length) {
        if (!primary) await directory(join(dir, "Threads"))
        await atomic(
          conversationPath(dir, id, threadId),
          updated.map((m) => JSON.stringify(m)).join("\n") + "\n"
        )
      }
      await atomic(join(dir, "video.json"), meta)
      // A generated title leaves the folder in place, because the agent's
      // session belongs to its path. Only an explicit change moves it.
      const target =
        previous && previous.title === title && previous.project === project
          ? dir
          : join(parent, safe(title) + " - " + id)
      if (dir !== target) await fs.rename(dir, target)
      const video = {
        ...meta,
        project,
        messages,
        threads,
        revision: generated ? undefined : previous?.revision,
      }
      this.remember(project, assets)
      this.records.set(id, { dir: target, video })
      return video
    } catch (error) {
      if (!current) await fs.rm(dir, { recursive: true, force: true })
      throw error
    }
  }
}
async function inspectComposition(record, source, reopening = false) {
  const html =
    source ?? (await fs.readFile(join(record.dir, "index.html"), "utf8"))
  const revision = hash(html)
  // A restored assembly can have different timing from the last saved message.
  const generated = revision === record.video.generated
  if (!reopening && !source && generated) return null
  const { parse } = await import("parse5")
  const doc = parse(html, { sourceCodeLocationInfo: true })
  function stage(node) {
    if (node.attrs?.some((a) => a.name === "data-composition-id")) return node
    for (const child of node.childNodes ?? []) {
      const root = stage(child)
      if (root) return root
    }
  }
  const root = stage(doc)
  if (!root?.sourceCodeLocation?.endTag) return null
  const [duration, width, height] = ["duration", "width", "height"].map(
    (attr) => Number(root.attrs.find((a) => a.name === "data-" + attr)?.value)
  )
  if ([duration, width, height].every((n) => Number.isFinite(n) && n > 0))
    return {
      duration,
      width,
      height,
      revision: reopening && generated ? undefined : revision,
    }
  return null
}
module.exports = {
  conversationPath,
  videoAssets,
  clone,
  probe,
  importAsset,
  directory,
  Projects,
  atomic,
  mediaName,
  inspectComposition,
}
