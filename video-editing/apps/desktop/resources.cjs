const { spawn } = require("node:child_process")
const { join, extname } = require("node:path")
const fs = require("node:fs/promises")
const { randomUUID } = require("node:crypto")
const {
  atomic,
  importAsset,
  mediaName,
  directory,
  clone,
  videoAssets,
} = require("./projects.cjs")

const { styleTitle } = require("./style-name.mjs")
const { links, referenceFrame, cutFrame } = require("./style-media.cjs")
const { suggestions, suggestionFile, dismiss } = require("./suggestions.cjs")
const validId = (id) => /^[0-9a-f-]{36}$/.test(id)
function captionLook(look) {
  if (!look || typeof look !== "object") return
  const allowed = [
    "fontFamily",
    "fontSize",
    "fontWeight",
    "color",
    "letterSpacing",
    "textShadow",
    "textAlign",
    "lineHeight",
    "top",
  ]
  return Object.fromEntries(
    Object.entries(look).filter(
      ([k, v]) => allowed.includes(k) && typeof v === "string" && v.length < 512
    )
  )
}
async function styles(root) {
  const base = await directory(join(root, "Styles"))
  const all = []
  for (const folder of await fs.readdir(base, { withFileTypes: true })) {
    if (!folder.isDirectory() || !validId(folder.name)) continue
    try {
      const dir = join(base, folder.name)
      if (
        !(await fs.lstat(join(dir, "style.json"))).isFile() ||
        !(await fs.lstat(join(dir, "style.md"))).isFile()
      )
        continue
      const data = JSON.parse(
        await fs.readFile(join(dir, "style.json"), "utf8")
      )
      if (
        data.id !== folder.name ||
        typeof data.name !== "string" ||
        !data.assets.every((a) => mediaName.test(a.media))
      )
        continue
      if (data.displayName) data.displayName = styleTitle(data.displayName)
      data.links = links(data.links ?? data.assets.map((a) => a.url))
      data.look = captionLook(data.look)
      data.detail = await fs.readFile(join(dir, "style.md"), "utf8")
      all.push(data)
    } catch {
      /* Leave incomplete or externally edited folders intact. */
    }
  }
  return all.sort((a, b) => a.name.localeCompare(b.name))
}
async function storeStyle(library, input, sources) {
  const all = await styles(library.root)
  const name = input.name.trim(),
    detail = input.detail.trim()
  if (!/^[\p{L}\p{N}_-]{1,48}$/u.test(name))
    throw Error(
      "Use letters, numbers, spaces, underscores or hyphens in the style name."
    )
  if (
    all.some(
      (s) => s.id !== input.id && s.name.toLowerCase() === name.toLowerCase()
    )
  )
    throw Error("This style name is already in use.")
  const old = all.find((s) => s.id === input.id)
  const { videoId, key } = input.proposal || {}
  let suggestion
  if (input.proposal) {
    suggestion = (await suggestions(library, videoId)).find(
      (s) => s.key === key
    )
    if (
      !suggestion ||
      suggestion.operation === "remove" ||
      suggestion.id !== input.id ||
      (input.version && input.version !== old?.version)
    )
      throw Error(
        "This suggestion has changed. Review the latest version before saving."
      )
  }
  if (suggestion?.id && (input.project || undefined) !== suggestion.project)
    throw Error("The style’s project has changed. Refresh and review again.")
  if (input.project && !library.pools.has(input.project))
    throw Error("Unavailable project.")
  const id = old?.id ?? randomUUID()
  const dir = await directory(join(library.root, "Styles", id))
  const folder = await directory(join(dir, "Assets"))
  const source = old
  const assets = (source?.assets ?? []).filter(
    (a) => !input.removed?.includes(a.id)
  )
  const extra = {
    links: links(
      input.links ?? [
        ...(suggestion?.links ?? old?.links ?? []),
        ...input.assets.map((a) => a.url),
      ]
    ),
    community: old?.community ?? input.community,
    originVideo: old?.originVideo || videoId || input.originVideo,
    summary: input.summary ?? suggestion?.summary ?? old?.summary,
    look: captionLook(input.look),
    sample: input.sample,
    displayName: styleTitle(input.displayName) || undefined,
    project: input.project,
  }
  for (const a of suggestion?.assets || []) {
    if (
      input.removed?.includes(a.id) ||
      assets.some((v) => v.media === a.media)
    )
      continue
    const path = await suggestionFile(library, videoId, a.media)
    if (!path) throw Error("Missing suggested image. Refresh and try again.")
    await clone(path, join(folder, a.media))
    const file = { ...a }
    delete file.src
    assets.push(file)
  }
  for (const a of input.assets) {
    if (assets.some((v) => v.id === a.id)) continue
    if (links(a.url).length && a.mime?.startsWith("video/")) {
      // Keep only a small still alongside the source URL. The user's own
      // downloaded copy remains available in its original project or draft.
      const record =
        library.records.get(extra.originVideo) ??
        [...library.records.values()].find((r) =>
          videoAssets(r.video).some((v) => v.media === a.media)
        )
      const capture = (root, media) =>
        referenceFrame(folder, root, media, a).catch(() => undefined)
      const still =
        (a.media &&
          record &&
          (await capture(join(record.dir, "assets"), a.media))) ||
        (a.download &&
          (await capture(join(library.root, "Downloads"), a.download)))
      if (still) assets.push(still)
      continue
    }
    if (sources[a.id]) assets.push(await importAsset(a, sources[a.id], folder))
    else if (a.download && mediaName.test(a.download)) {
      await clone(
        join(library.root, "Downloads", a.download),
        join(folder, a.download)
      )
      assets.push({ ...a, media: a.download })
    } else if (
      a.media &&
      mediaName.test(a.media) &&
      !assets.some((v) => v.media === a.media)
    ) {
      const r = [...library.records.values()].find((r) =>
        videoAssets(r.video).some((v) => v.media === a.media)
      )
      const pool = [library.globalMedia, ...library.pools.values()].find((p) =>
        p.items.has(a.media)
      )
      const source = r
        ? join(r.dir, "assets", a.media)
        : pool
          ? join(pool.dir, "Assets", a.media)
          : null
      if (!source) throw Error("Missing style reference")
      await clone(source, join(folder, a.media))
      assets.push(a)
    }
  }
  if (input.cover === "cut") {
    const frame = await cutFrame(
      folder,
      library.records.get(videoId || input.originVideo || extra.originVideo)
    ).catch(() => null)
    if (!frame)
      throw Error("Couldn’t capture this cut. Choose another preview.")
    if (!assets.some((a) => a.media === frame.media)) assets.push(frame)
    extra.cover = frame.media
  }
  if (!detail && !assets.length && !extra.links.length)
    throw Error("Add instructions or attach a file.")
  extra.version = randomUUID()
  const reference = assets.find((a) => a.id === input.cover)
  extra.cover ??=
    reference?.media ||
    (input.cover === undefined ? suggestion?.cover : null) ||
    "none"
  if (input.cover === "keep" && source?.cover && mediaName.test(source.cover)) {
    extra.cover = source.cover
  }
  await atomic(join(dir, "style.md"), detail)
  await atomic(join(dir, "style.json"), {
    name,
    id,
    assets,
    ...extra,
  })
  if (suggestion) await dismiss(library, videoId, key).catch(() => {})
  return { id, name, detail, assets, ...extra }
}

async function download(root, url, signal) {
  const link = new URL(url)
  if (
    !["http:", "https:"].includes(link.protocol) ||
    link.username ||
    link.password
  )
    throw Error("Use a public video URL.")
  const folder = await directory(join(root, "Downloads"))
  const work = await fs.mkdtemp(join(folder, ".download-"))
  try {
    const { python, bin } = require("./media-tools.cjs")
    const standalone = require("node:fs").existsSync(python)
    const moduleDir = join(__dirname, "node_modules", "chop-downloader")
    const bundled = require("node:fs").existsSync(join(moduleDir, "yt_dlp"))
    const env = {
      ...process.env,
      ...(standalone && { ELECTRON_RUN_AS_NODE: "1" }),
      PATH:
        process.env.PATH +
        ":/opt/homebrew/bin:/usr/local/bin:" +
        require("node:os").homedir() +
        "/.local/bin",
      PYTHONPATH: moduleDir,
      PYTHONDONTWRITEBYTECODE: "1",
    }
    const args = [
      "--ignore-config",
      "--no-playlist",
      "--no-cache-dir",
      "--no-progress",
      "--retries",
      "1",
      "--socket-timeout",
      "20",
      "--max-filesize",
      "4G",
      "--no-js-runtimes",
      "--js-runtimes",
      standalone ? "node:" + process.execPath : "node",
      ...(standalone ? ["--ffmpeg-location", bin] : []),
      "-S",
      "vcodec:h264,acodec:aac,ext:mp4:m4a",
      "--merge-output-format",
      "mp4",
      "-o",
      "video.%(ext)s",
      "--print",
      "after_move:%(title)s",
      "--",
      link.href,
    ]
    const child = spawn(
      standalone ? python : bundled ? "python3" : "yt-dlp",
      standalone
        ? ["-I", "-B", "-m", "yt_dlp", ...args]
        : bundled
          ? ["-m", "yt_dlp", ...args]
          : args,
      { cwd: work, env, signal, stdio: ["ignore", "pipe", "pipe"] }
    )
    let title = "",
      reason = ""
    child.stdout.on("data", (data) => (title = (title + data).slice(-500)))
    child.stderr.on("data", (data) => (reason = (reason + data).slice(-1200)))
    await new Promise((resolve, reject) => {
      child.on("error", (e) =>
        reject(
          Error(
            e.code === "ENOENT"
              ? "The video downloader is unavailable. Reinstall Tensile Studio and try again."
              : e.message
          )
        )
      )
      child.on("close", (code) =>
        code === 0
          ? resolve()
          : reject(
              Error(reason.trim().split("\n").at(-1) || "Video unavailable.")
            )
      )
    })
    const name = (await fs.readdir(work)).find((f) =>
      /^video\.(mp4|mov|webm|mkv|m4v|m4a|mp3)$/i.test(f)
    )
    if (!name) throw Error("No supported media file was downloaded.")
    const ext = extname(name)
    const item = await importAsset(
      {
        name: (title.trim().slice(0, 115) || link.hostname) + ext,
        mime:
          {
            ".webm": "video/webm",
            ".mov": "video/quicktime",
            ".m4a": "audio/mp4",
            ".mp3": "audio/mpeg",
            ".mkv": "video/x-matroska",
          }[ext] || "video/mp4",
      },
      { path: join(work, name) },
      folder
    )
    const { media, ...data } = item
    return {
      ...data,
      url: link.href,
      download: media,
      src: "chop://downloads/" + media,
    }
  } finally {
    await fs.rm(work, { recursive: true, force: true })
  }
}
async function changeStyle(library, id, next, trash) {
  const style = (await styles(library.root)).find((s) => s.id === id)
  if (!style || (next !== null && next !== "" && !library.pools.has(next)))
    throw Error("Unavailable style or project")
  const dir = join(library.root, "Styles", style.id)
  if (next === null) return trash(dir)
  const path = join(dir, "style.json")
  const before = JSON.parse(await fs.readFile(path, "utf8"))
  await atomic(path, { ...before, project: next || undefined })
}
async function removeSuggestedStyle(library, videoId, key, trash) {
  const target = (await suggestions(library, videoId)).find(
    (s) => s.key === key
  )
  if (!target?.id || target.operation !== "remove")
    throw Error(
      "This removal suggestion has changed. Refresh and review again."
    )
  await changeStyle(library, target.id, null, trash)
  await dismiss(library, videoId, key).catch(() => {})
}
module.exports = {
  changeStyle,
  styles,
  storeStyle,
  download,
  removeSuggestedStyle,
}
