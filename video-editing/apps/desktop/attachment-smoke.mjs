import { setTheme } from "./theme-smoke.mjs"
import { _electron as electron, expect } from "@playwright/test"
import {
  mkdtempSync,
  mkdirSync,
  readdirSync,
  renameSync,
  writeFileSync,
  rmSync,
} from "node:fs"
import { execFileSync } from "node:child_process"
import { join } from "node:path"

import { tmpdir } from "node:os"

delete process.env.ELECTRON_RUN_AS_NODE
const profile = mkdtempSync(join(tmpdir(), "chop-inputs-"))
let app, p, entry, cards
async function launch(firstRun = false) {
  app = await electron.launch({
    cwd: import.meta.dirname,
    executablePath: process.env.CHOP_APP || (await import("electron")).default,
    args: [
      ...(process.env.CHOP_APP ? [] : ["."]),
      "--chop-test",
      "--user-data-dir=" + profile,
    ],
  })
  p = await app.firstWindow()
  p.setDefaultTimeout(5000)
  await app.evaluate(({ BrowserWindow }) => {
    const [w] = BrowserWindow.getAllWindows()
    w.setSize(940, 620)
    w.webContents.focus()
  })
  entry = p.locator(".entry")
  cards = p.locator(".refcard")
  if (firstRun) await p.getByRole("button", { name: "Skip setup" }).click()
  await entry.waitFor()
}
try {
  await launch(true)
  const folder = join(profile, "Brand Kit")
  mkdirSync(join(folder, "Logos"), { recursive: true })
  writeFileSync(join(folder, "Logos", "colors.txt"), "indigo")
  const zip = join(profile, "Chop-Brand-Kit.zip")
  execFileSync("/usr/bin/zip", ["-q", "-r", zip, "Logos"], { cwd: folder })
  const key = (name) => p.keyboard.press(name)
  const button = (name) => p.getByRole("button", { name, exact: true })
  await expect(entry).toHaveText("")
  await expect(cards).toHaveCount(0)
  const pick = p.waitForEvent("filechooser")
  await button("Add media").click()
  await (await pick).setFiles(zip)
  await expect(cards).toHaveText(/Chop-Brand-Kit.zip/)
  await entry.evaluate((el) => {
    const data = new DataTransfer()
    data.items.add(new File(["brief content"], "BRIEF"))
    el.dispatchEvent(
      new ClipboardEvent("paste", {
        clipboardData: data,
        bubbles: true,
        cancelable: true,
      })
    )
  })
  await expect(cards).toHaveCount(2)
  await app.evaluate(({ dialog }, path) => {
    const original = dialog.showOpenDialog
    dialog.showOpenDialog = async () => {
      dialog.showOpenDialog = original
      return { filePaths: [path], canceled: false }
    }
  }, folder)
  await button("Add reference folder").click()
  await expect(p.getByLabel("What to reference from Brand Kit")).toBeFocused()
  await p.keyboard.type("Match the colors")
  await key("Enter")
  await expect(entry).toBeFocused()
  const extra = join(profile, "Extras")
  mkdirSync(join(extra, "Empty"), { recursive: true })
  writeFileSync(join(extra, "notes.md"), "notes")
  // Electron reads .asar files as folders unless told not to.
  writeFileSync(join(extra, "default_app.asar"), "archive")
  const session = await p.context().newCDPSession(p)
  const box = await p.locator('[data-zone="media"]').boundingBox()
  for (const type of ["dragEnter", "dragOver", "drop"]) {
    await session.send("Input.dispatchDragEvent", {
      type,
      x: box.x + 30,
      y: box.y + 20,
      data: { items: [], files: [extra], dragOperationsMask: 1 },
    })
  }
  await expect(cards).toHaveCount(4)
  await session.detach()
  // Folders link in place by default. Extras asks for its own copy.
  const card = (name) => cards.filter({ hasText: name })
  await expect(card("Brand Kit")).toContainText("Linked reference")
  await expect(card("Extras")).toContainText("Linked folder")
  await app.evaluate(({ Menu }) => {
    const popup = Menu.prototype.popup
    Menu.prototype.popup = function ({ callback }) {
      Menu.prototype.popup = popup
      this.items.find((i) => i.id === "copy").click()
      callback?.()
    }
  })
  await card("Extras").locator("button[aria-haspopup=menu]").click()
  await expect(card("Extras")).not.toContainText("Linked")
  await entry.click()
  await p.keyboard.type("Check brand inputs")
  for (const theme of ["light", "dark"]) {
    if ((await p.locator("html").getAttribute("data-theme")) !== theme)
      await setTheme(app, p, theme)
    if (process.env.CHOP_SHOTS) {
      await p.waitForTimeout(450)
      await p.screenshot({
        path: join(process.env.CHOP_SHOTS, "attachments-" + theme + ".png"),
        scale: "css",
      })
    }
  }
  await app.close()
  await launch()
  await expect(entry).toHaveText("Check brand inputs")
  await expect(cards).toHaveCount(4)
  await expect(p.getByLabel("What to reference from Brand Kit")).toHaveValue(
    "Match the colors"
  )
  await expect(cards.locator("video,audio,img")).toHaveCount(0)
  await entry.click()
  await key("Enter")
  await expect(p.locator(".messages .answer .reply").last()).toContainText(
    "Read brand inputs"
  )
  await expect(p.locator(".sent-file")).toHaveCount(4)
  const output = p.locator(".reply .output-link")
  await expect(output).toHaveText("Brand ZIP")
  await output.click()
  await expect(p.locator(".reply [role=status]")).toHaveCount(0)
  await expect(p.getByText(/couldn’t be timed/)).toHaveCount(0)
  await expect(cards).toHaveCount(0)
  rmSync(zip)
  rmSync(extra, { recursive: true })
  const library = readdirSync(profile, { recursive: true })
  expect(library.some((f) => f.endsWith(".folder/notes.md"))).toBe(true)
  expect(library.some((f) => f.endsWith(".folder/default_app.asar"))).toBe(true)
  expect(library.filter((f) => f.endsWith("Logos/colors.txt"))).toEqual([
    "Brand Kit/Logos/colors.txt",
  ])
  await p.reload()
  await button("Check brand inputs").click()
  await button("View Brand Kit").click()
  await expect(
    p.getByRole("region", { name: "Attachment details" })
  ).toContainText("Match the colors")
  await button("Show in Finder").click()
  await expect(p.getByText("moved or been deleted")).toHaveCount(0)
  renameSync(folder, folder + " moved")
  await button("Show in Finder").click()
  await expect(p.getByText("moved or been deleted")).toBeVisible()
  if (process.env.CHOP_SHOTS)
    await p.screenshot({
      path: join(process.env.CHOP_SHOTS, "linked-folder-missing.png"),
      scale: "css",
    })
  renameSync(folder + " moved", folder)
  await key("Escape")
  await entry.click()
  await p.keyboard.type("Recheck brand inputs")
  await key("Enter")
  await expect(p.locator(".messages .answer .reply")).toHaveCount(2)
  await expect(p.locator(".messages .answer .reply").last()).toContainText(
    "Read brand inputs"
  )
  // Discarding a reply or an unsent sibling must leave the video intact.
  await entry.click()
  await p.keyboard.type("Original thread draft")
  await key("Meta+Shift+n")
  await expect(entry).toHaveText("")
  await p.keyboard.type("Unsent sibling")
  await button("Style library").click()
  const sidebar = p.locator("aside")
  await expect(sidebar.locator(".sidebar-draft")).toHaveCount(2)
  for (const theme of ["light", "dark"]) {
    await setTheme(app, p, theme)
    await expect(p.locator(".style-empty")).toContainText("No saved styles")
    if (process.env.CHOP_SHOTS) {
      await p.waitForTimeout(450)
      await p.screenshot({
        path: join(process.env.CHOP_SHOTS, "empty-styles-" + theme + ".png"),
        scale: "css",
      })
    }
  }
  await p.reload()
  await button("Resume draft Unsent sibling").press("Enter")
  await expect(entry).toHaveText("Unsent sibling")
  await expect(p.locator(".thread-empty")).toBeVisible()
  await button("Resume draft Original thread draft").click()
  await expect(entry).toHaveText("Original thread draft")
  await button("Discard draft Unsent sibling").click()
  await button("Discard").click()
  await expect(sidebar.locator(".sidebar-draft")).toHaveCount(0)
  await button("Style library").click()
  await button("Discard draft Original thread draft").click()
  await button("Discard").click()
  await expect(sidebar.locator(".sidebar-draft")).toHaveCount(0)
  await button("Check brand inputs").click()
  await expect(entry).toHaveText("")
  await expect(p.locator(".messages .answer .reply")).toHaveCount(2)
  await p.reload()
  await expect(sidebar.locator(".sidebar-draft")).toHaveCount(0)
  await button("Check brand inputs").click()
  await expect(entry).toHaveText("")
  await expect(p.locator(".messages .answer .reply")).toHaveCount(2)
  console.log(
    "Passed ZIP, folder and extensionless file through draft restoration and agent follow-up"
  )
} finally {
  await app?.close()
  rmSync(profile, { recursive: true, force: true })
}
