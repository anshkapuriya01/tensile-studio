const { join, dirname } = require("node:path")
const fs = require("node:fs/promises")
const { spawn } = require("node:child_process")
const { createInterface } = require("node:readline")
const { once } = require("node:events")
const { tmpdir } = require("node:os")
const { mediaName, directory, atomic, videoAssets } = require("./projects.cjs")
async function transcript(record, media, signal, progress) {
  if (
    !mediaName.test(media) ||
    !videoAssets(record.video).some((a) => a.media === media && !a.reference)
  )
    throw Error("Select a source clip.")
  const file = join(
    await directory(join(record.dir, "Transcripts")),
    media + ".json"
  )
  if ((await fs.lstat(file).catch(() => null))?.isFile())
    return JSON.parse(await fs.readFile(file, "utf8"))
  const dir = await fs.mkdtemp(join(tmpdir(), "chop-speech-"))
  try {
    const cli = join(
      dirname(require.resolve("hyperframes/package.json")),
      "bin/hyperframes.mjs"
    )
    const child = spawn(
      process.execPath,
      [
        cli,
        "transcribe",
        join(record.dir, "assets", media),
        "--dir",
        dir,
        "--json",
        "--engine",
        "whisper",
        "--no-runtime-install",
        "--language",
        "en",
      ],
      {
        signal,
        timeout: 1800000,
        stdio: ["ignore", "ignore", "pipe"],
        env: {
          ...process.env,
          ELECTRON_RUN_AS_NODE: "1",
          HYPERFRAMES_NO_TELEMETRY: "1",
          PATH: process.env.PATH + ":/opt/homebrew/bin:/usr/local/bin",
        },
      }
    )
    // Forward only the model download progress, never transcript content.
    let last
    createInterface({ input: child.stderr }).on("line", (line) => {
      if (signal.aborted || !line.startsWith("{")) return
      let event
      try {
        event = JSON.parse(line)
      } catch {
        return
      }
      if (event.type !== "progress") return
      const percent =
        event.phase === "download" && event.totalBytes > 0
          ? Math.floor((event.receivedBytes / event.totalBytes) * 100)
          : null
      if (last !== percent) progress(percent)
      last = percent
    })
    const [code] = await once(child, "close")
    if (code !== 0) throw Error("Transcription stopped.")
    const words = JSON.parse(
      await fs.readFile(join(dir, "transcript.json"), "utf8")
    )
    if (!words.length) throw Error("No speech detected.")
    await atomic(file, words)
    return words
  } finally {
    await fs.rm(dir, { recursive: true, force: true })
  }
}
module.exports = { transcript }
