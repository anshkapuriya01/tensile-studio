import { setTheme } from "./theme-smoke.mjs"
import { _electron as electron, expect } from "@playwright/test"
import { mkdtempSync, rmSync, readFileSync } from "node:fs"
import { join } from "node:path"
import { tmpdir } from "node:os"

delete process.env.ELECTRON_RUN_AS_NODE
const profile = mkdtempSync(join(tmpdir(), "chop-edit-"))
const app = await electron.launch({
  cwd: import.meta.dirname,
  ...(process.env.CHOP_APP && {
    env: { ...process.env, PATH: "/usr/bin:/bin:/usr/sbin:/sbin" },
  }),
  executablePath: process.env.CHOP_APP || (await import("electron")).default,
  args: [
    ...(process.env.CHOP_APP ? [] : ["."]),
    "--chop-test",
    "--user-data-dir=" + profile,
  ],
})
const p = await app.firstWindow()
const shot = async (name) => {
  if (!process.env.CHOP_SHOTS) return
  await p.waitForTimeout(300)
  await p.screenshot({
    path: join(process.env.CHOP_SHOTS, name + ".png"),
    scale: "css",
  })
}
try {
  p.setDefaultTimeout(5500)
  p.on("pageerror", (e) => console.error(e.message))
  await app.evaluate(({ BrowserWindow, Menu }) => {
    const [w] = BrowserWindow.getAllWindows()
    w.setSize(940, 620)
    w.webContents.focus()
    Menu.prototype.popup = function ({ callback }) {
      this.items.find((i) => i.id === "srt")?.click()
      callback?.()
    }
  })
  const button = (name) => p.getByRole("button", { name, exact: true })
  const click = (name) => button(name).click()
  const field = (name) => p.getByLabel(name, { exact: true })
  await expect(button("Skip setup")).toBeVisible()
  if (process.env.CHOP_APP) {
    const info = await app.evaluate(({ app }) => ({
      dir: app.getAppPath(),
      path: process.env.PATH.split(":")[0],
      ffmpeg: process.env.HYPERFRAMES_FFMPEG_PATH,
      probe: process.env.HYPERFRAMES_FFPROBE_PATH,
      speech: process.env.HYPERFRAMES_WHISPER_PATH,
      browser: process.env.HYPERFRAMES_BROWSER_PATH,
    }))
    expect(info.path).toBe(join(info.dir, "media/bin"))
    expect(info.ffmpeg).toBe(join(info.path, "ffmpeg"))
    expect(info.probe).toBe(join(info.path, "ffprobe"))
    expect(info.speech).toBe(join(info.path, "whisper-cli"))
    if (process.env.CHOP_TEST_MANAGED_BROWSER)
      expect(info.browser).toBeUndefined()
    expect(await p.evaluate(() => window.chop.tools())).toMatchObject({
      FFmpeg: true,
      FFprobe: true,
      Whisper: true,
      "yt-dlp": true,
    })
  }
  await click("Skip setup")
  await p.keyboard.press("Meta+k")
  await p.keyboard.type("Welcome to Tensile Studio")
  await p.keyboard.press("Enter")
  await expect(button("Open sample project")).toBeVisible()
  if (process.env.CHOP_SHOTS) {
    for (const theme of ["dark", "light"]) {
      await setTheme(app, p, theme)
      await shot("sample-setup-" + theme)
    }
  }
  await click("Open sample project")
  await click("Edit timeline")
  const bars = p.locator(".track-clip")
  await expect(bars).toHaveCount(2)
  await expect(p.locator(".waveform")).toBeVisible()
  await bars.last().click()
  await field("Speed (×)").fill("1.5")
  await field("Volume (%)").fill("40")
  await field("Fade out (s)").fill("0.2")
  await field("Out (s)").fill("0.3")
  await field("End (%)").fill("125")
  await click("Add at playhead")
  await expect(
    p.locator(".clip-tuning").getByText("Remove", { exact: true })
  ).toBeVisible()
  await field("Saturation (%)").fill("90")
  for (const theme of ["light", "dark"]) {
    await setTheme(app, p, theme)
    await shot("adjust-" + theme)
  }
  await click("Apply adjustments")
  await expect(field("Duration (s)")).toHaveValue("4", { timeout: 20000 })
  await expect(field("Speed (×)")).toHaveValue("1.5")
  await bars.first().click()
  await field("Size (px)").fill("92")
  await click("Apply style")
  await expect(field("Size (px)")).toBeEnabled()
  await expect(field("Size (px)")).toHaveValue("92")
  await click("Export subtitles · T1")
  await expect(p.getByText("Subtitles exported")).toBeVisible()
  expect(readFileSync(join(profile, "captions.srt"), "utf8")).toContain(
    "00:00:00,200 --> 00:00:05,800"
  )
  await bars.last().click({ modifiers: ["Shift"] })
  await expect(p.getByText("2 clips selected")).toBeVisible()
  await p.keyboard.press("Escape")
  await expect(bars).toHaveCount(2)
  await click("Done")
  await p.getByTitle("Toggle sidebar").click()
  await p.reload()
  await p.locator("aside").getByText("Orbit · Sample").first().click()
  await click("Edit timeline")
  await bars.last().click()
  await expect(field("Speed (×)")).toHaveValue("1.5")
  await expect(
    p.locator(".clip-tuning").getByText("Remove", { exact: true })
  ).toBeVisible()
  await field("Volume (%)").scrollIntoViewIfNeeded()
  await shot("sound")
  await bars.first().click()
  await expect(field("Size (px)")).toHaveValue("92")
  for (const theme of ["dark", "light"]) {
    await setTheme(app, p, theme)
    await field("Text color").scrollIntoViewIfNeeded()
    await shot("caption-" + theme)
  }
  await click("Done")
  if (process.env.CHOP_RENDER_TEST) {
    const other = await p.evaluate(() => window.chop.sample())
    await p.reload()
    await p.locator("aside").getByText("Orbit · Sample").last().click()
    if (
      !(await p
        .getByTitle("Toggle sidebar")
        .getAttribute("aria-expanded")
        .then((v) => v === "true"))
    )
      await p.getByTitle("Toggle sidebar").click()
    await click("Export")
    await expect
      .poll(() =>
        p.evaluate(async () =>
          Object.values(await window.chop.active()).some((j) => j.exporting)
        )
      )
      .toBe(true)
    expect(
      await p.evaluate((id) => window.chop.exportVideo(id), other.id)
    ).toBe(true)
    // Waiting work can be cancelled from its own row.
    const queued = p
      .locator("aside .nav-video")
      .filter({ hasText: "Queued for export" })
    await expect(queued).toHaveCount(1)
    await shot("queued")
    await queued.getByTitle("Cancel export").click()
    await expect(queued).toHaveCount(0)
    await expect(p.locator("aside")).not.toContainText("Export failed")
    await expect(p.locator(".receipt")).toContainText("Exported", {
      timeout: 180000,
    })
    await shot("exported")
  }
  console.log(
    "Passed sample, tasks, waveforms, clip adjustments, typography, SRT, multi-selection and restoration"
  )
} catch (e) {
  console.error((await p.locator("body").innerText()).slice(-1200))
  await shot("clip-failure")
  throw e
} finally {
  await app.close()
  rmSync(profile, { recursive: true, force: true })
}
