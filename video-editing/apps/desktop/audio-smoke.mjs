import { _electron as electron, expect } from "@playwright/test"
import { Projects } from "./projects.cjs"
import { mkdtempSync, writeFileSync, rmSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { execFileSync } from "node:child_process"

delete process.env.ELECTRON_RUN_AS_NODE
const profile = mkdtempSync(join(tmpdir(), "chop-audio-"))
let app
try {
  const library = await new Projects(join(profile, "Test Library")).open()
  const id = crypto.randomUUID()
  await library.save({
    id,
    title: "Tone check",
    project: "",
    time: Date.now(),
    messages: [
      { role: "user", text: "Play", assets: [] },
      { role: "assistant", text: "Ready", assets: [] },
    ],
  })
  const { dir } = library.records.get(id)
  execFileSync("ffmpeg", [
    "-loglevel",
    "error",
    "-f",
    "lavfi",
    "-i",
    "sine=frequency=500:duration=3",
    join(dir, "assets", "tone.wav"),
  ])
  writeFileSync(
    join(dir, "index.html"),
    '<html><head></head><body><div data-composition-id="stage" data-width="640" data-height="360" data-duration="3"><audio class="clip" id="tone" src="assets/tone.wav" data-start="0" data-duration="3" data-track-index="0"></audio></div></body></html>'
  )
  app = await electron.launch({
    cwd: import.meta.dirname,
    executablePath: process.env.CHOP_APP || (await import("electron")).default,
    args: [
      ...(process.env.CHOP_APP ? [] : ["."]),
      "--chop-test",
      "--mute-audio",
      "--user-data-dir=" + profile,
    ],
  })
  const p = await app.firstWindow()
  p.setDefaultTimeout(5000)
  // Sample the runtime mix upstream of Electron's muted test output.
  const button = (name) => p.getByRole("button", { name, exact: true })
  const cut = p
    .frameLocator(".composition")
    .frameLocator("iframe")
    .locator("audio")
  async function openCut() {
    await button("Tone check").click()
    await expect
      .poll(() => cut.evaluate(() => !!window.__hf?.audioMeter))
      .toBe(true)
    await cut.evaluate(() => window.__hf.audioMeter.start())
  }
  const level = () => cut.evaluate(() => window.__hf.audioMeter.read().master.l)
  const audible = () =>
    expect.poll(level, { intervals: [40, 80, 100] }).toBeGreaterThan(0.05)
  await openCut()
  await p.keyboard.press("Space")
  await audible()
  await button("Mute").click()
  await expect.poll(level).toBe(0)
  await button("Unmute").click()
  await audible()
  await p.keyboard.press("Space")
  await expect.poll(() => cut.evaluate((el) => el.paused)).toBe(true)
  await p.keyboard.press("ArrowLeft")
  await p.keyboard.press("Space")
  await audible()
  await expect
    .poll(() => cut.evaluate((el) => el.paused && el.currentTime > 2.9))
    .toBe(true)
  await p.keyboard.press("Space")
  await audible()
  await button("Library").click()
  await openCut()
  await p.keyboard.press("Space")
  await audible()
  console.log("Passed audio signal, mute, seek, replay and navigation")
} finally {
  await app?.close()
  rmSync(profile, { recursive: true, force: true })
}
