import { _electron as electron, expect } from "@playwright/test"
import { execFileSync } from "node:child_process"
import { mkdtempSync, rmSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"

delete process.env.ELECTRON_RUN_AS_NODE
const profile = mkdtempSync(join(tmpdir(), "chop-startup-"))
const options = {
  cwd: import.meta.dirname,
  executablePath: process.env.CHOP_APP || (await import("electron")).default,
  args: [
    ...(process.env.CHOP_APP ? [] : ["."]),
    "--chop-test",
    "--user-data-dir=" + profile,
  ],
}
let first, second
try {
  // A missing library still offers a different folder and an in-place retry.
  const config = join(profile, "library.json")
  writeFileSync(config, JSON.stringify({ root: join(profile, "Offline") }))
  first = await electron.launch(options)
  const page = await first.firstWindow()
  await expect(page.getByText("Library unavailable")).toBeVisible()
  await expect(page.getByText("Open another library")).toBeVisible()
  rmSync(config)
  page.setDefaultTimeout(5000)
  await page.getByText("Try again").click()
  await page.getByRole("button", { name: "Skip setup" }).press("Enter")
  const entry = page.locator(".entry")
  await expect(entry).toBeVisible()
  // The composer takes focus on recovery. Type directly, without asking the
  // hidden window to scroll an already focused field into view for a click.
  await expect(entry).toBeFocused()
  const draft = "Unsent draft before another launch"
  await page.keyboard.type(draft)
  await expect(entry).toHaveText(draft)
  await page.evaluate(() => (localStorage.theme = "light"))
  await page.reload()
  await expect(entry).toHaveText(draft)
  await first.evaluate(({ app }) => {
    app.once("second-instance", () => (globalThis.receivedLaunch = true))
  })
  execFileSync(options.executablePath, options.args, {
    cwd: options.cwd,
    timeout: 10000,
  })
  await expect
    .poll(() => first.evaluate(() => globalThis.receivedLaunch))
    .toBe(true)
  await expect(entry).toHaveText(draft)
  expect(first.windows()).toHaveLength(1)

  // Emulate a pre-lock build that owns Chromium's open databases.
  await first.evaluate(({ app }) => app.releaseSingleInstanceLock())
  second = await electron.launch(options)
  const blocked = await second.firstWindow()
  await second.evaluate(({ BrowserWindow }) => {
    const [window] = BrowserWindow.getAllWindows()
    window.setSize(940, 620)
  })
  // Chromium retries opening the locked database before reporting failure.
  await expect(
    blocked.getByText("Tensile Studio couldn’t open your drafts")
  ).toBeVisible({ timeout: 20000 })
  await expect(blocked.getByText("Open another library")).toHaveCount(0)
  const restart = blocked.getByRole("button", {
    name: "Restart Tensile Studio",
  })
  await expect(restart).toBeFocused()
  for (const instance of [first, second])
    expect(
      await instance.evaluate(({ BrowserWindow }) =>
        BrowserWindow.getAllWindows().every((window) => !window.isVisible())
      )
    ).toBe(true)
  if (process.env.CHOP_SHOTS) {
    for (const theme of ["dark", "light"]) {
      await blocked.evaluate(
        (t) => (document.documentElement.dataset.theme = t),
        theme
      )
      await blocked.waitForTimeout(450)
      await blocked.screenshot({
        path: join(
          process.env.CHOP_SHOTS,
          "drafts-unavailable-" + theme + ".png"
        ),
        scale: "css",
      })
    }
  }
  await first.close()
  first = undefined
  // Keep Playwright in control of the replacement process.
  await second.evaluate(({ app }) => {
    app.relaunch = () => (globalThis.relaunchRequested = true)
    app.once("before-quit", (e) => {
      e.preventDefault()
      globalThis.restarting = globalThis.relaunchRequested
    })
  })
  await blocked.keyboard.press("Enter")
  await expect
    .poll(() => second.evaluate(() => globalThis.restarting))
    .toBe(true)
  await second.close()
  second = undefined
  first = await electron.launch(options)
  const reopened = await first.firstWindow()
  await expect(reopened.locator(".entry")).toHaveText(draft)
  await expect(reopened.locator("html")).toHaveAttribute("data-theme", "light")
  console.log(
    "Passed duplicate launch, library retry, draft and settings recovery"
  )
} finally {
  await first?.close()
  await second?.close()
  rmSync(profile, { recursive: true, force: true })
}
