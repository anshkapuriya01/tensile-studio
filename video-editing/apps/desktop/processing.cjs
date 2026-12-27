const fs = require("node:fs/promises")
const { join } = require("node:path")
const { randomUUID } = require("node:crypto")
const { spawn, execFile } = require("node:child_process")
const { promisify } = require("node:util")
const { directory, mediaName, videoAssets, probe } = require("./projects.cjs")
const env = () => ({
  ...process.env,
  PATH: process.env.PATH + ":/opt/homebrew/bin:/usr/local/bin",
})

async function original(record, media) {
  if (
    !mediaName.test(media) ||
    !videoAssets(record.video).some(
      (a) =>
        !a.reference && a.media === media && /^(video|audio)\//.test(a.mime)
    )
  )
    throw Error("Choose an imported clip.")
  const root = await fs.realpath(record.dir)
  const file = join(root, "assets", media)
  if ((await fs.realpath(file)) !== file || !(await fs.lstat(file)).isFile())
    throw Error("Original unavailable.")
  return file
}

// Stream mono samples into fixed-size peak bins. Never buffer an entire recording.
async function peaks(record, media) {
  const file = await original(record, media)
  const { duration, hasAudio } = await probe(file)
  if (!duration || !hasAudio) return []
  const count = Math.min(24000, Math.ceil(duration * 80))
  const values = Array(count).fill(0)
  const child = spawn(
    "ffmpeg",
    [
      "-nostdin",
      "-loglevel",
      "error",
      "-protocol_whitelist",
      "file,pipe",
      "-i",
      file,
      "-vn",
      "-ac",
      "1",
      "-ar",
      "8000",
      "-f",
      "u8",
      "pipe:1",
    ],
    { env: env(), stdio: ["ignore", "pipe", "ignore"], timeout: 120000 }
  )
  let i = 0
  child.stdout.on("data", (chunk) => {
    for (const n of chunk) {
      const b = Math.floor((i++ * count) / (8000 * duration))
      if (b < count) values[b] = Math.max(values[b], Math.abs(n - 128))
    }
  })
  return new Promise((resolve, reject) => {
    child.on("error", reject)
    child.on("close", (code) => resolve(code ? [] : values))
  })
}

const defaults = {
  speed: 1,
  gain: 100,
  fadeIn: 0,
  fadeOut: 0,
  brightness: 0,
  contrast: 100,
  saturation: 100,
  enter: 0,
  exit: 0,
  zoom: 100,
  zoomEnd: 100,
}
const limits = {
  speed: [0.5, 2],
  gain: [0, 200],
  brightness: [-100, 100],
  contrast: [0, 200],
  saturation: [0, 300],
  zoom: [100, 300],
  zoomEnd: [100, 300],
}
const transitions = ["Black", "White", "Warm"]
function validKeys(keys) {
  return (
    Array.isArray(keys) &&
    keys.length <= 12 &&
    keys.every(
      (k, i) =>
        k &&
        Number.isFinite(k.at) &&
        k.at > 0 &&
        k.at < 1 &&
        (!i || keys[i - 1].at < k.at) &&
        Number.isFinite(k.zoom) &&
        k.zoom >= 100 &&
        k.zoom <= 300
    )
  )
}
function settings(attrs) {
  const current = { ...defaults }
  for (const key of Object.keys(current)) {
    const value = Number(attrs["data-chop-" + key.toLowerCase()])
    if (Number.isFinite(value)) current[key] = value
  }
  current.transition = transitions.includes(attrs["data-chop-transition"])
    ? attrs["data-chop-transition"]
    : "Black"
  current.keyframes = []
  try {
    const keys = JSON.parse(attrs["data-chop-keyframes"] || "[]")
    if (validKeys(keys)) current.keyframes = keys
  } catch {
    /* Ignore unrecognized metadata from external edits. */
  }
  return current
}

// Always render from the original in-point. Reapplying controls never compounds loss.
async function processClip(record, comp, clip, values, signal) {
  const file = await original(record, clip.media)
  const {
    duration: sourceDuration,
    hasAudio,
    width,
    height,
  } = await probe(file)
  const duration = Number(
    ((clip.duration * clip.effects.speed) / values.speed).toFixed(6)
  )
  const start = clip.sourceIn
  if (
    !Number.isFinite(start) ||
    start < 0 ||
    !Number.isFinite(duration) ||
    duration < 0.03 ||
    start + duration * values.speed > sourceDuration + 0.02
  )
    throw Error("Check the source range.")
  for (const key of Object.keys(defaults)) {
    const [min, max] = limits[key] || [0, duration]
    if (!Number.isFinite(values[key]) || values[key] < min || values[key] > max)
      throw Error(key + " must be between " + min + " and " + max + ".")
  }
  const {
    speed,
    gain,
    fadeIn,
    fadeOut,
    brightness,
    contrast,
    saturation,
    enter,
    exit,
    zoom,
    zoomEnd,
  } = values
  if (fadeIn + fadeOut > duration || enter + exit > duration)
    throw Error("Fades must fit inside the clip.")
  const video = clip.kind === "video"
  const vf = ["setpts=(PTS-STARTPTS)/" + speed, "fps=30"]
  if (brightness || contrast !== 100 || saturation !== 100)
    vf.push(
      "eq=brightness=" +
        brightness / 100 +
        ":contrast=" +
        contrast / 100 +
        ":saturation=" +
        saturation / 100
    )
  const keys = values.keyframes ?? []
  if (!validKeys(keys)) throw Error("Check zoom keyframes.")
  if (keys.length || zoom !== 100 || zoomEnd !== 100) {
    const frames = Math.max(1, Math.round(duration * 30) - 1)
    // Key positions are fractions of the clip, so retiming preserves the motion.
    let curve = String(zoom / 100),
      previous = { at: 0, zoom }
    for (const key of [...keys, { at: 1, zoom: zoomEnd }]) {
      curve += `+(${(key.zoom - previous.zoom) / 100})*clip((on/${frames}-${previous.at})/${key.at - previous.at},0,1)`
      previous = key
    }
    vf.push(
      `zoompan=z='${curve}':x='iw/2-iw/zoom/2':y='ih/2-ih/zoom/2':d=1:s=${width}x${height}:fps=30`
    )
  }
  const transition = transitions.includes(values.transition)
    ? values.transition
    : "Black"
  const color = transition === "Warm" ? "0xffead2" : transition.toLowerCase()
  if (enter) vf.push(`fade=in:d=${enter}:c=${color}`)
  if (exit) vf.push(`fade=out:st=${duration - exit}:d=${exit}:c=${color}`)
  vf.push("pad=ceil(iw/2)*2:ceil(ih/2)*2")
  const af = [
    "asetpts=PTS-STARTPTS",
    "atempo=" + speed,
    "volume=" + (values.muted ? 0 : gain / 100),
  ]
  if (fadeIn) af.push("afade=in:d=" + fadeIn)
  if (fadeOut) af.push("afade=out:st=" + (duration - fadeOut) + ":d=" + fadeOut)
  const folder = await directory(join(record.dir, "edit"))
  const name = "adjust-" + randomUUID() + (video ? ".mp4" : ".m4a")
  const output = join(folder, name)
  const args = [
    "-nostdin",
    "-v",
    "error",
    "-protocol_whitelist",
    "file,pipe",
    "-ss",
    String(start),
    "-t",
    String(duration * speed),
    "-i",
    file,
    ...(video
      ? [
          "-map",
          "0:v:0",
          "-vf",
          vf.join(","),
          "-c:v",
          "libx264",
          "-crf",
          "17",
          "-preset",
          "veryfast",
          "-pix_fmt",
          "yuv420p",
        ]
      : ["-vn"]),
    ...(hasAudio
      ? ["-map", "0:a:0", "-af", af.join(","), "-c:a", "aac", "-b:a", "192k"]
      : ["-an"]),
    "-t",
    String(duration),
    output,
  ]
  try {
    await promisify(execFile)("ffmpeg", args, {
      env: env(),
      signal,
      timeout: 1800000,
    })
  } catch {
    await fs.rm(output, { force: true })
    throw Error(
      signal?.aborted
        ? "Cancelled"
        : "Couldn’t process this clip. Check FFmpeg and available space."
    )
  }
  const set = (key, value) =>
    comp.setAttribute(clip.id, key, value === null ? null : String(value))
  set("src", "edit/" + name)
  set("data-chop-original", clip.media)
  set("data-chop-in", start)
  set("data-chop-transition", transition)
  set("data-chop-keyframes", JSON.stringify(keys))
  for (const key of Object.keys(defaults))
    set("data-chop-" + key.toLowerCase(), values[key])
  set("data-volume", null)
  set("muted", values.muted ? "" : null)
  set("data-playback-start", null)
  set("data-media-start", 0)
  set("data-playback-rate", null)
  comp.setTiming(clip.id, { duration })
}
module.exports = { peaks, settings, processClip }
