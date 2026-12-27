import { _electron as electron, expect } from "@playwright/test"
import { mkdtempSync, rmSync, existsSync, readdirSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { settingsControl } from "./settings-smoke.mjs"
import { execFileSync } from "node:child_process"

delete process.env.ELECTRON_RUN_AS_NODE
const profile = mkdtempSync(join(tmpdir(), "chop-storage-"))
let app
try {
  const sample = join(profile, "fixture.mp4")
  execFileSync("ffmpeg", [
    "-loglevel",
    "error",
    "-f",
    "lavfi",
    "-i",
    "testsrc2=size=640x360:duration=2",
    "-c:v",
    "libx264",
    sample,
  ])
  app = await electron.launch({
    cwd: import.meta.dirname,
    executablePath: process.env.CHOP_APP || (await import("electron")).default,
    args: [
      ...(process.env.CHOP_APP ? [] : ["."]),
      "--chop-test",
      "--user-data-dir=" + profile,
    ],
  })
  const page = await app.firstWindow()
  page.setDefaultTimeout(6000)
  await page.getByRole("button", { name: "Skip setup" }).click()
  await page.locator(".entry").waitFor()
  await app.evaluate(({ app, BrowserWindow }, sample) => {
    const win = BrowserWindow.getAllWindows()[0]
    win.setSize(940, 620)
    win.webContents.focus()
    const load = process
      .getBuiltinModule("node:module")
      .createRequire(app.getAppPath() + "/main.cjs")
    const { directory, importAsset } = load("./projects.cjs")
    globalThis.transfers = 0
    // Replace only the network step and use real managed file imports.
    load("./resources.cjs").download = async (root, url) => {
      globalThis.transfers++
      const { media, ...data } = await importAsset(
        { name: "Clouds at sunset.mp4", mime: "video/mp4" },
        { path: sample },
        await directory(root + "/Downloads")
      )
      return { ...data, url, download: media, src: "chop://downloads/" + media }
    }
  }, sample)
  const prefs = settingsControl(app, page)
  const storage = () => app.evaluate(() => globalThis.testState.storage)
  const open = async () => {
    await prefs("open")
    await prefs("visit", "Storage")
  }
  await open()
  expect((await storage()).days).toBe("30")
  expect((await storage()).items).toHaveLength(0)
  await prefs("set", "storage.days", "0")
  await expect.poll(async () => (await storage()).days).toBe("0")
  await expect(page.getByLabel("Move unused downloads to Trash")).toHaveValue(
    "0"
  )
  await prefs("close")
  const link = page.getByRole("textbox", { name: "Reference link" })
  const url = "https://example.org/sky"
  await link.fill(url)
  await link.press("Enter")
  await page.locator(".refcard textarea").fill("Keep the colors")
  await page.getByRole("button", { name: "Download", exact: true }).click()
  const item = async () => (await storage()).items[0]
  await expect.poll(async () => (await item())?.inUse).toBe(true)
  const { id } = await item()
  const file = join(profile, "Test Library", "Downloads", id)
  expect(existsSync(file)).toBe(true)
  await prefs("set", "storage.keep", id)
  await expect.poll(async () => (await item()).keep).toBe(true)
  await page.reload()
  await expect(page.locator(".refcard textarea")).toHaveValue("Keep the colors")
  await open()
  await expect.poll(async () => (await item())?.keep).toBe(true)
  expect((await storage()).days).toBe("0")
  await expect(page.getByRole("switch")).toBeChecked()
  await prefs("close")
  await prefs("set", "storage.release", id)
  await expect.poll(async () => (await item()).keep).toBe(false)
  await prefs("set", "storage.clear", id)
  await expect.poll(async () => (await storage()).message).toContain("in use")
  expect(existsSync(file)).toBe(true)
  await page.locator(".refcard .remove").click()
  await expect.poll(async () => (await item()).inUse).toBe(false)
  await prefs("set", "storage.clear", id)
  await expect.poll(async () => (await item()).present).toBe(false)
  expect(existsSync(file)).toBe(false)
  expect(readdirSync(profile).some((f) => f.startsWith("trashed-"))).toBe(true)
  expect((await item()).url).toBe(url)
  await prefs("set", "storage.download", id)
  await expect.poll(async () => (await item()).present).toBe(true)
  const video = await page.evaluate(async (url) => {
    const asset = await window.chop.download(crypto.randomUUID(), url)
    const id = crypto.randomUUID()
    await window.chop.save(
      {
        id,
        project: "Tests",
        title: "Saved reference",
        time: Date.now(),
        messages: [
          {
            role: "user",
            text: "Use the palette",
            assets: [
              {
                ...asset,
                id: crypto.randomUUID(),
                reference: true,
                note: "Colors",
              },
            ],
          },
        ],
      },
      {},
      false
    )
    return id
  }, url)
  expect(await app.evaluate(() => globalThis.transfers)).toBe(2)
  await prefs("set", "storage.clear", id)
  await expect.poll(async () => (await item()).present).toBe(false)
  const copies = readdirSync(join(profile, "Test Library", "Projects"), {
    recursive: true,
  }).filter((name) => name.endsWith(id))
  expect(copies).toHaveLength(2)
  expect(copies.some((path) => path.includes(video))).toBe(true)
  await prefs("set", "storage.forget", id)
  await expect.poll(async () => (await storage()).items).toHaveLength(0)
  console.log(
    "Passed offline downloads, draft protection, cleanup, redownload and local reuse"
  )
} finally {
  await app?.close()
  rmSync(profile, { recursive: true, force: true })
}
