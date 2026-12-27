const fs = require("node:fs/promises")
const { createHash } = require("node:crypto")
const { join } = require("node:path")
const { atomic, mediaName, videoAssets } = require("./projects.cjs")

const day = 86400000
const valid = (file) =>
  typeof file === "string" &&
  mediaName.test(file) &&
  /\.(mp4|mov|webm|mkv|m4v|m4a|mp3)$/.test(file)
function source(url) {
  const link = typeof url === "string" && URL.parse(url)
  if (
    link &&
    ["http:", "https:"].includes(link.protocol) &&
    !link.username &&
    !link.password
  )
    return link.href
}
async function stat(file) {
  return fs.lstat(file).catch((error) => {
    if (error.code !== "ENOENT") throw error
  })
}

// URLs and retention choices stay in the app profile, scoped to the library.
// All mutations run on the library queue, including completed network requests.
class Downloads {
  constructor(root, profile) {
    this.root = root
    this.folder = join(root, "Downloads")
    const key = createHash("sha256").update(root).digest("hex")
    this.index = join(profile, "downloads-" + key + ".json")
  }
  async read() {
    try {
      const data = JSON.parse(await fs.readFile(this.index, "utf8"))
      if (data.version !== 1 || !Array.isArray(data.items))
        throw Error("Invalid downloads index")
      return new Map(
        data.items
          .filter(
            (i) =>
              valid(i.id) &&
              source(i.url) &&
              typeof i.name === "string" &&
              typeof i.keep === "boolean"
          )
          .map((i) => [i.id, i])
      )
    } catch (e) {
      if (e.code !== "ENOENT") throw e
      return new Map()
    }
  }
  write(items) {
    return atomic(this.index, { version: 1, items: [...items.values()] })
  }
  async file(id) {
    const dir = await stat(this.folder)
    if (!dir) return
    if (!dir.isDirectory()) throw Error("Invalid downloads folder")
    const info = await stat(join(this.folder, id))
    if (info?.isFile()) return info
  }
  async remember(asset) {
    const { download: id, name, mime } = asset
    const url = source(asset.url)
    if (!valid(id) || !url) throw Error("Invalid download")
    const items = await this.read()
    for (const item of items.values())
      if (item.id !== id && item.removed && item.url === url)
        items.delete(item.id)
    const previous = items.get(id)
    items.set(id, {
      id,
      name,
      mime,
      url,
      used: Date.now(),
      inUse: false,
      keep: !!previous?.keep,
      width: asset.width,
      height: asset.height,
      duration: asset.duration,
      hasAudio: asset.hasAudio,
    })
    await this.write(items)
  }
  async offline(url) {
    const items = await this.read()
    const href = source(url)
    for (const item of items.values()) {
      if (item.url !== href || !(await this.file(item.id))) continue
      item.used = Date.now()
      await this.write(items)
      return {
        download: item.id,
        name: item.name,
        mime: item.mime,
        width: item.width,
        height: item.height,
        duration: item.duration,
        hasAudio: item.hasAudio,
        url: item.url,
        src: "chop://downloads/" + item.id,
      }
    }
  }
  async update(library, { root, drafts, action, ids = [], days }, trash, busy) {
    if (this.root !== root || !Array.isArray(drafts) || !Array.isArray(ids))
      throw Error("Library changed")
    const now = Date.now()
    const items = await this.read()
    const before = JSON.stringify([...items.values()])
    const protectedFiles = new Set()
    const existing = new Map()
    // Migrate older downloads only when a saved source identifies the file.
    for (const { video, dir } of library.records.values()) {
      for (const asset of videoAssets(video)) {
        if (!valid(asset.download)) continue
        existing.set(asset.download, asset)
        if (
          !mediaName.test(asset.media) ||
          !(await stat(join(dir, "assets", asset.media)))?.isFile()
        )
          protectedFiles.add(asset.download)
      }
    }
    for (const asset of drafts) {
      if (!valid(asset.download)) continue
      protectedFiles.add(asset.download)
      existing.set(asset.download, asset)
    }
    for (const [id, asset] of existing) {
      if (items.has(id) || !source(asset.url) || !(await this.file(id)))
        continue
      items.set(id, {
        id,
        url: source(asset.url),
        name: asset.name || id,
        mime: asset.mime,
        width: asset.width,
        height: asset.height,
        duration: asset.duration,
        hasAudio: asset.hasAudio,
        used: now,
        keep: false,
        inUse: false,
      })
    }
    const rows = []
    const selected = new Set(ids)
    const cutoff =
      action === "sweep" && [7, 30, 90].includes(days) ? now - days * day : 0
    for (const item of items.values()) {
      const { id } = item
      const info = await this.file(id)
      const inUse = protectedFiles.has(id)
      if (item.inUse !== inUse || (info && item.removed)) item.used = now
      item.inUse = inUse
      if (!info && action === "forget" && selected.has(id) && !inUse) {
        items.delete(id)
        continue
      }
      if (
        info &&
        selected.has(id) &&
        (action === "keep" || action === "release")
      ) {
        item.keep = action === "keep"
        item.used = now
      }
      const expired =
        cutoff > 0 && Math.max(item.used, info?.mtimeMs || 0) <= cutoff
      const clear = action === "clear" && selected.has(id)
      let present = !!info
      if (info && !inUse && !item.keep && (clear || expired) && !busy()) {
        // Never cross into project media, staging folders, or symlinks.
        const current = await this.file(id)
        if (
          current?.ino === info.ino &&
          current.mtimeMs === info.mtimeMs &&
          !busy()
        ) {
          await trash(join(this.folder, id))
          present = false
        }
      }
      item.removed = !present
      rows.push({
        id,
        name: item.name,
        url: item.url,
        size: present ? info.size : 0,
        keep: item.keep,
        inUse,
        present,
        used: item.used,
      })
    }
    if (before !== JSON.stringify([...items.values()])) await this.write(items)
    return rows.sort((a, b) => b.used - a.used)
  }
}
module.exports = { Downloads }
