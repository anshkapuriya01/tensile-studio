// Small self-contained visual references. A linked source never needs to be
// duplicated into the style library or into every video that uses the style.
const fs = require("node:fs/promises")
const { execFile } = require("node:child_process")
const { promisify } = require("node:util")
const { join, basename, extname } = require("node:path")
const { createHash, randomUUID } = require("node:crypto")
const { inspectComposition, mediaName } = require("./projects.cjs")

function links(...groups) {
  return [
    ...new Set(
      groups.flat().filter((value) => {
        if (
          typeof value !== "string" ||
          value.length > 8192 ||
          !URL.canParse(value)
        )
          return false
        const u = new URL(value)
        return (
          ["https:", "http:"].includes(u.protocol) && !u.username && !u.password
        )
      })
    ),
  ]
}

async function localFile(root, name, max = Infinity) {
  if (
    typeof name !== "string" ||
    name
      .split("/")
      .some((p) => !p || p === "." || p === ".." || p.includes("\\"))
  )
    return
  if (!(await fs.lstat(root)).isDirectory()) return
  const file = join(await fs.realpath(root), name)
  const stat = await fs.lstat(file).catch(() => null)
  if (stat?.isFile() && stat.size <= max && (await fs.realpath(file)) === file)
    return file
}

async function still(dir, data, name, id = randomUUID()) {
  const ext = extname(name).slice(1).toLowerCase()
  const mime = {
    png: "image/png",
    jpeg: "image/jpeg",
    jpg: "image/jpeg",
    webp: "image/webp",
  }[ext]
  if (!mime || !data.length) return
  const media = createHash("sha256").update(data).digest("hex") + "." + ext
  const file = join(dir, media)
  await fs.writeFile(file, data, { flag: "wx" }).catch(async (e) => {
    if (e.code !== "EEXIST" || !(await fs.lstat(file)).isFile()) throw e
  })
  return { id, name, mime, media, reference: true, note: "" }
}

async function imageFile(dir, root, name) {
  const file = await localFile(root, name, 12 * 1024 * 1024)
  if (!file) return
  const bytes = await fs.readFile(file)
  // Only accept raster stills, even if a tool suggested the wrong extension.
  if (!(
    (/\.jpe?g$/i.test(file) && bytes[0] === 255 && bytes[1] === 216) ||
    (/\.png$/i.test(file) &&
      bytes.subarray(0, 8).toString("hex") === "89504e470d0a1a0a") ||
    (/\.webp$/i.test(file) && bytes.toString("ascii", 8, 12) === "WEBP")
  ))
    return
  return still(dir, bytes, basename(name))
}

async function referenceFrame(dir, root, media, source, second) {
  if (!mediaName.test(media)) return
  const path = await localFile(root, media)
  if (!path) return
  const duration = Number(source.duration) || 0
  const seek = Number.isFinite(second)
    ? Math.max(0, second)
    : Math.min(duration * 0.25, 5)
  const { stdout } = await promisify(execFile)(
    "ffmpeg",
    [
      "-nostdin",
      "-loglevel",
      "error",
      "-protocol_whitelist",
      "file,pipe",
      "-ss",
      String(Math.min(seek, Math.max(0, duration - 0.1))),
      "-i",
      path,
      "-frames:v",
      "1",
      "-vf",
      "scale=1280:1280:force_original_aspect_ratio=decrease",
      "-q:v",
      "3",
      "-f",
      "image2pipe",
      "-vcodec",
      "mjpeg",
      "pipe:1",
    ],
    {
      encoding: "buffer",
      maxBuffer: 5 * 1024 * 1024,
      timeout: 15000,
      env: {
        ...process.env,
        PATH: process.env.PATH + ":/opt/homebrew/bin:/usr/local/bin",
      },
    }
  )
  return still(dir, stdout, "Reference frame.jpg", source.id)
}

// The cut is HTML, so use the same sandboxed player and local-only media
// protocol as Review. Never seek the user's player or activate a real window.
async function captureCut(record, second, revision) {
  if (!(process.versions.electron || globalThis.tensile) || !record) return
  const cut = await inspectComposition(record)
  if (!cut || (revision && cut.revision !== revision)) return
  const scale = Math.min(1, 960 / Math.max(cut.width, cut.height))
  const at = Number.isFinite(second) ? second : Math.min(5, cut.duration * 0.25)
  const time = Math.min(Math.max(0, cut.duration - 0.05), Math.max(0, at))
  const url = "chop://" + record.video.id + "/player.html"
  const seek = `
      const p = document.querySelector("hyperframes-player")
      const wait = ms => new Promise(resolve => setTimeout(resolve, ms))
      for (let n=0;n<80 && !(p.duration>0);n++) await wait(50)
      if (!(p.duration>0)) throw Error("Unavailable cut")
      p.pause()
      p.seek(${time})
      await wait(350)
    `
  if (globalThis.tensile) {
    const shot = await globalThis.tensile.ask("capture", {
      url,
      script: seek,
      width: Math.max(1, Math.round(cut.width * scale)),
      height: Math.max(1, Math.round(cut.height * scale)),
    })
    if (!shot) return
    // Tensile already made the one smaller size anyone asks for.
    const image = (data) => ({
      getSize: () => ({ width: shot.width, height: shot.height }),
      resize: () => image(shot.thumb),
      toJPEG: () => Buffer.from(data, "base64"),
    })
    return image(shot.full)
  }
  const { BrowserWindow } = require("electron")
  const frame = new BrowserWindow({
    show: false,
    frame: false,
    focusable: false,
    skipTaskbar: true,
    width: Math.max(1, Math.round(cut.width * scale)),
    height: Math.max(1, Math.round(cut.height * scale)),
    webPreferences: {
      sandbox: true,
      contextIsolation: true,
      nodeIntegration: false,
      backgroundThrottling: false,
      offscreen: true,
    },
  })
  const page = frame.webContents
  page.setAudioMuted(true)
  page.setWindowOpenHandler(() => ({ action: "deny" }))
  page.on("will-navigate", (e) => e.preventDefault())
  const limit = setTimeout(() => frame.destroy(), 6000)
  try {
    await frame.loadURL(url)
    await page.executeJavaScript(`(async () => {${seek}})()`)
    const image = await page.capturePage()
    if (!image.isEmpty()) return image
  } finally {
    clearTimeout(limit)
    if (!frame.isDestroyed()) frame.destroy()
  }
}
async function cutFrame(dir, record, second) {
  const image = await captureCut(record, second)
  if (image) return still(dir, image.toJPEG(85), "Cut frame.jpg")
}

module.exports = {
  links,
  imageFile,
  referenceFrame,
  cutFrame,
  captureCut,
  localFile,
}
