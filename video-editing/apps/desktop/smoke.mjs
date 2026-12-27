import { setTheme } from "./theme-smoke.mjs"
import { searchControl } from "./search-smoke.mjs"
import { settingsControl } from "./settings-smoke.mjs"
import { librarySmoke } from "./library-smoke.mjs"
import { threadSmoke } from "./thread-smoke.mjs"
import { _electron as electron, expect } from "@playwright/test"
import {
  mkdtempSync,
  rmSync,
  readFileSync,
  readdirSync,
  unlinkSync,
  writeFileSync,
} from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { execFileSync } from "node:child_process"
delete process.env.ELECTRON_RUN_AS_NODE
const profile = mkdtempSync(join(tmpdir(), "chop-test-"))
const sample = join(profile, "Kyoto.mp4")
const shot = async (name, page = p) => {
  if (process.env.CHOP_SHOTS) {
    await p.waitForTimeout(450)
    await page.screenshot({
      path: join(process.env.CHOP_SHOTS, name + ".png"),
      scale: "css",
    })
  }
}
execFileSync("ffmpeg", [
  "-loglevel",
  "error",
  "-f",
  "lavfi",
  "-i",
  "testsrc2=size=640x360:duration=3",
  "-c:v",
  "libx264",
  sample,
])
const app = await electron.launch({
  cwd: import.meta.dirname,
  executablePath: process.env.CHOP_APP || (await import("electron")).default,
  args: [
    ...(process.env.CHOP_APP ? [] : ["."]),
    "--chop-test",
    "--user-data-dir=" + profile,
  ],
})
let p
try {
  p = await app.firstWindow()
  // A poster may temporarily put a different window first in Electron's list.
  const workspaceWindow = await app.browserWindow(p)
  // The hidden window never receives a macOS activation event.
  await workspaceWindow.evaluate((win) => win.webContents.focus())
  // Exercise the real Electron menu templates without displaying native UI.
  await app.evaluate(({ Menu }) => {
    Menu.prototype.popup = function ({ callback }) {
      const flatten = (menu) =>
        menu.items.flatMap((item) => [
          item,
          ...(item.submenu ? flatten(item.submenu) : []),
        ])
      const items = flatten(this)
      globalThis.currentModels = this.items
        .filter((item) => item.id?.startsWith("model:"))
        .map((item) => item.id)
      globalThis.olderModels = this.items
        .find((item) => item.label === "Older models")
        ?.submenu?.items.map((item) => item.id)
      globalThis.menuSections = items
        .filter((item) => item.type === "header")
        .map((item) => item.label)
      globalThis.menuChecked = items
        .filter((item) => item.checked)
        .map((item) => item.id)
      globalThis.menuDetails = items.map((item) => [item.label, item.sublabel])
      globalThis.menuShown = items
        .filter((item) => item.enabled)
        .map((item) => item.id)
      const pick = items.find((i) => i.id === globalThis.menuPick)
      globalThis.menuPick = null
      if (pick?.enabled) pick.click()
      callback?.()
    }
  })
  const chooseNative = async (trigger, id, options) => {
    await app.evaluate((_, value) => {
      globalThis.menuPick = value
      globalThis.menuShown = null
    }, id)
    await trigger.click(options)
    await expect
      .poll(() => app.evaluate(() => globalThis.menuShown || []))
      .toContain(id)
  }
  const agentChoice = (id) =>
    chooseNative(
      p.locator(
        `[data-control=${id.split(":")[0]}]:visible, [data-control=combined]:visible`
      ),
      id
    )
  const combined = p.locator("[data-control=combined]")
  async function checkToolbar() {
    const geometry = await p.locator(".mini .tools").evaluate((bar) => {
      const buttons = [...bar.querySelectorAll("button")].filter(
        (el) => el.offsetWidth
      )
      const { left, right } = bar.getBoundingClientRect()
      return buttons.every((button) => {
        const rect = button.getBoundingClientRect()
        return (
          rect.left >= left - 1 &&
          rect.right <= right + 1 &&
          bar.offsetHeight === 32
        )
      })
    })
    expect(geometry).toBe(true)
  }
  expect(
    await app.evaluate(({ BrowserWindow }) =>
      BrowserWindow.getAllWindows().every((w) => !w.isVisible())
    )
  ).toBe(true)
  p.setDefaultTimeout(5000)
  p.on("console", (msg) => {
    if (msg.type() === "error")
      console.log(msg.text().slice(0, 300), msg.location().url)
  })
  const errors = []
  p.on("pageerror", (e) => {
    errors.push(e)
    console.error(e)
  })
  const entry = p.locator(".entry"),
    menu = p.getByRole("listbox")
  const type = (t) => p.keyboard.type(t),
    key = (k) => p.keyboard.press(k)
  const add = () => p.locator("input[type=file]").setInputFiles(sample)
  await p.getByRole("button", { name: "Skip setup" }).press("Enter")
  await entry.waitFor()
  const toggleTheme = async () =>
    setTheme(
      app,
      p,
      (await p.locator("html").getAttribute("data-theme")) === "dark"
        ? "light"
        : "dark"
    )
  expect(await app.evaluate(({ nativeTheme }) => nativeTheme.themeSource)).toBe(
    "dark"
  )
  await expect(p.locator("html")).toHaveAttribute("data-appearance", "dark")
  await expect(p.getByTitle("Toggle appearance")).toHaveCount(0)
  await p.getByLabel("Style library").click()
  await expect(p.locator(".style-empty")).toContainText("No saved styles")
  expect(await p.evaluate(() => window.chop.styles())).toEqual([])
  // Only the isolated test library has fixtures for picker and editing tests.
  await p.evaluate(async () => {
    localStorage.removeItem((await window.chop.open()).root + ":recentPages")
    for (const [name, detail] of [
      ["PopCaptions", "Bold, word by word"],
      ["WarmFilm", "Warm tones, fine grain"],
      ["FastCuts", "Short, rhythmic cuts"],
    ])
      await window.chop.saveStyle({ name, detail, assets: [] }, {})
  })
  await p.reload()
  await entry.waitFor()
  await expect(p.locator(".agent-trigger:visible")).toHaveCount(3)
  await expect(combined).toBeHidden()
  await expect(p.locator("[data-control=model]")).toHaveAttribute(
    "data-command",
    "Change model"
  )
  await expect(p.locator("[data-control=model]")).toContainText("fixture-model")
  await expect(p.locator("[data-control=effort]")).toContainText("High")
  async function checkModelGroups() {
    expect(await app.evaluate(() => globalThis.currentModels)).toEqual([
      "model:",
      "model:fixture-model",
      "model:gpt-5.10-test",
      "model:gpt-5-mini",
    ])
    expect(await app.evaluate(() => globalThis.olderModels)).toEqual([
      "model:gpt-5.9-test",
    ])
  }
  await agentChoice("model:gpt-5.9-test")
  await checkModelGroups()
  await expect(p.locator("[data-control=model]")).toContainText("GPT-5.9 Test")
  await agentChoice("model:")
  await shot("home")
  await expect(p.locator(".homebox .bins")).toBeVisible()
  await expect(p.locator(".reference-entry input")).toHaveAttribute(
    "placeholder",
    /inspiration/
  )
  await expect(p.locator(".homebox .bins")).toContainText(
    "Add files or folders"
  )
  const prefs = settingsControl(app, p)
  async function preferences() {
    expect((await prefs("open")).page).toBe("General")
    expect(app.windows()).toHaveLength(1)
    await expect(p.locator(".settings nav button")).toHaveCount(6)
  }
  await preferences()
  await expect.poll(async () => (await prefs()).state.theme).toBe("dark")
  await prefs("set", "theme", "light")
  await expect(p.locator("html")).toHaveAttribute("data-theme", "light")
  await prefs("set", "theme", "system")
  await expect
    .poll(() => app.evaluate(({ nativeTheme }) => nativeTheme.themeSource))
    .toBe("system")
  await prefs("set", "theme", "dark")
  await expect(p.locator("html")).toHaveAttribute("data-theme", "dark")
  expect((await prefs()).state).not.toHaveProperty("preview")
  await prefs("visit", "Tools")
  expect((await prefs()).state.tools).toHaveProperty("FFmpeg")
  await expect(p.locator(".settings")).toContainText("FFmpeg")
  expect((await prefs("press", "Meta+[")).page).toBe("Storage")
  expect((await prefs("press", "Meta+]")).page).toBe("Tools")
  const agentState = (await prefs("visit", "Agents")).state
  expect(agentState.reasoning.defaultEffort).toBe("high")
  expect(agentState.reasoning.defaultModel).toBe("fixture-model")
  expect(agentState.older).toEqual(["gpt-5.9-test"])
  // Nothing prompts unless someone chooses a stricter mode.
  expect(agentState.permissions).toBe("full")
  await p.getByLabel("Permission mode").selectOption("ask")
  await expect.poll(async () => (await prefs()).state.permissions).toBe("ask")
  await expect(p.locator(".settings")).toContainText("asks before running")
  await shot("settings-agents")
  for (const page of ["Library", "Shortcuts", "Agents"])
    expect((await prefs("visit", page)).page).toBe(page)
  await prefs("set", "permissions", "quiet")
  await expect.poll(async () => (await prefs()).state.permissions).toBe("quiet")
  await prefs("set", "permissions", "edit")
  await expect.poll(async () => (await prefs()).state.permissions).toBe("edit")
  await prefs("set", "permissions", "auto")
  await expect.poll(async () => (await prefs()).state.permissions).toBe("auto")
  const binding = async (id) =>
    (await prefs()).state.shortcuts.find((item) => item.id === id).keys
  await prefs("visit", "Shortcuts")
  await prefs("record", "Toggle sidebar")
  expect((await prefs("press", "Meta+p")).warning).toContain("Toggle preview")
  expect((await prefs("press", "Meta+m")).warning).toContain("reserved")
  expect((await prefs("press", "j")).warning).toContain("Command")
  expect((await prefs("press", "Escape")).recording).toBe(0)
  expect(await binding("sidebar")).toBe("⌘S")
  await prefs("record", "Toggle sidebar")
  await prefs("press", "Meta+j")
  await expect.poll(() => binding("sidebar")).toBe("⌘J")
  await prefs("close")
  await entry.click()
  await type("test")
  await key("Meta+s")
  await expect(p.locator("aside")).toBeVisible()
  await key("Meta+j")
  await expect(p.locator("aside")).toBeHidden()
  await key("Meta+j")
  await expect(p.locator("aside")).toBeVisible()
  await expect(entry).toHaveText("test")
  await key("Meta+a")
  await key("Backspace")
  await preferences()
  await prefs("visit", "Agents")
  await p.getByLabel("Default agent").selectOption("claude")
  await expect.poll(async () => (await prefs()).state.provider).toBe("claude")
  await prefs("close")
  // An explicit model in the current draft stays with its original agent.
  await expect(p.locator("[data-control=agent]")).toHaveText("Codex")
  await agentChoice("agent:claude")
  await prefs("set", "model", "opus")
  await expect(p.locator("[data-control=model]")).toHaveText("Opus 5.6")
  await prefs("set", "effort", "medium")
  await expect(p.locator("[data-control=effort]")).toHaveText("Medium")
  await agentChoice("model:sonnet")
  await expect(p.locator("[data-control=model]")).toHaveText("Sonnet 5.6")
  expect(await app.evaluate(() => globalThis.testState.model)).toBe("opus")
  await p.reload()
  await entry.waitFor()
  await expect(p.locator("[data-control=model]")).toHaveText("Sonnet 5.6")
  await preferences()
  expect(await binding("sidebar")).toBe("⌘J")
  await prefs("visit", "Shortcuts")
  await prefs("record", "Toggle preview")
  await prefs("press", "Meta+s")
  await expect.poll(() => binding("preview")).toBe("⌘S")
  expect((await prefs("reset", "Toggle sidebar")).warning).toContain(
    "Toggle preview"
  )
  await prefs("reset", "Toggle preview")
  await expect.poll(() => binding("preview")).toBe("⌘P")
  await prefs("reset", "Toggle sidebar")
  await expect.poll(() => binding("sidebar")).toBe("⌘S")
  await prefs("set", "provider", "codex")
  await expect.poll(async () => (await prefs()).state.provider).toBe("codex")
  await prefs("close")
  expect(await prefs()).toBeNull()
  await agentChoice("agent:codex")
  await expect(p.locator("[data-control=model]")).toHaveText("fixture-model")
  console.log("Passed settings, shortcut recording and restored preferences")
  await entry.click()
  const click = (name) => p.getByRole("button", { name, exact: true }).click()
  const clear = async () => {
    await key("Meta+a")
    await key("Backspace")
  }
  const paste = async (text, target = entry) =>
    target.evaluate((el, text) => {
      const data = new DataTransfer()
      data.setData("text/plain", text)
      el.dispatchEvent(
        new ClipboardEvent("paste", {
          clipboardData: data,
          bubbles: true,
          cancelable: true,
        })
      )
    }, text)
  const size = async (w, h) =>
    workspaceWindow.evaluate((win, [w, h]) => win.setSize(w, h), [w, h])
  const palette = p.getByRole("dialog", { name: "Command palette" })
  const tabs = p.getByRole("dialog", { name: "Recent tabs" })
  const chosen = p.locator("dialog [aria-selected=true]")
  const search = searchControl(p)
  const searchField = p.locator(".search-field:visible")
  async function checkOverlap(field, list) {
    const box = await field.boundingBox()
    const results = await list.boundingBox()
    const overlap = box.y + box.height - results.y
    expect(overlap).toBeGreaterThan(10)
    expect(overlap).toBeLessThan(box.height)
    await expect(list).toHaveCSS("mask-image", /linear-gradient/)
    expect(
      await list.evaluate((el) =>
        parseFloat(getComputedStyle(el).scrollPaddingTop)
      )
    ).toBeGreaterThanOrEqual(overlap)
  }
  async function checkSearch(placeholder) {
    await expect(searchField).toHaveCount(1)
    const input = searchField.getByRole("searchbox")
    await search.placeholder(placeholder)
    await expect(searchField).toHaveCSS("height", "42px")
    await expect(searchField).toHaveCSS("border-radius", "22px")
    await expect(searchField.locator("label svg")).toHaveCSS("width", "21px")
    await expect(searchField.locator("label svg mask")).toHaveCount(0)
    await expect(input).toHaveCSS("height", "42px")
    await expect(input).toHaveCSS("font-size", "14px")
    await expect(input).toHaveCSS("line-height", "22px")
    await expect(input).toHaveCSS("box-shadow", "none")
    await expect(input).toHaveCSS("border-width", "0px")
    expect(
      await input.evaluate(
        (el) =>
          el.getBoundingClientRect().x -
          el.closest(".search-field").getBoundingClientRect().x
      )
    ).toBeCloseTo(45)
    await checkOverlap(
      searchField,
      p.locator(":is(.style-filters, .search-field):visible + .scroll-fade")
    )
    if (placeholder !== "Find a line") {
      const pane = await p.locator(".surface:visible").boundingBox()
      const row =
        placeholder === "Search styles"
          ? p.locator(".style-filters")
          : searchField
      if (pane.width < 810)
        expect((await row.boundingBox()).x - pane.x).toBeCloseTo(48)
    }
  }
  async function command(query) {
    await key("Meta+k")
    await expect(palette.getByRole("combobox")).toBeFocused()
    await type(query)
    await key("Enter")
    await expect(palette).toHaveCount(0)
  }
  await size(940, 620)
  for (const appearance of ["dark", "light"]) {
    await expect(entry).toBeEmpty()
    if (appearance === "light") {
      await preferences()
      await prefs("close")
    }
    await shot("new-video-" + appearance)
    await command("set up tensile")
    await expect(
      p.getByRole("heading", { name: "Set up Tensile Studio" })
    ).toBeInViewport({ ratio: 1 })
    await expect(
      p.getByRole("button", { name: "Back to video" })
    ).toBeInViewport()
    await expect(p.locator(".guide-checks section").first()).toContainText(
      /Signed in|Not installed/
    )
    await shot("setup-" + appearance)
    await click("Check again")
    await expect(p.getByText("Checked just now")).toBeVisible()
    await key("Escape")
    await expect(entry).toBeFocused()
    await toggleTheme()
  }
  await type("Edit my footage")
  await command("set up tensile")
  await click("Back to video")
  await expect(entry).toHaveText("Edit my footage")
  await expect(entry).toBeFocused()
  await key("Meta+z")
  await expect(entry).toBeEmpty()
  await key("Control+Tab")
  await expect(tabs).toHaveCount(0)
  await type("Unsent keyboard draft")
  await key("Meta+s")
  await expect(p.locator("main")).toHaveClass("closed")
  await key("Meta+s")
  await expect(p.locator("main")).not.toHaveClass("closed")
  await expect(entry).toHaveText("Unsent keyboard draft")
  await expect(p.locator(".archive-toggle")).toHaveCount(0)
  await key("Meta+k")
  await expect(palette.getByRole("combobox")).toBeFocused()
  const searchBox = palette.getByRole("combobox")
  const commandList = palette.getByRole("listbox")
  await checkOverlap(palette.locator(".command-search"), commandList)
  await key("ArrowUp")
  await expect
    .poll(() => commandList.evaluate((el) => el.scrollTop))
    .toBeGreaterThan(0)
  await key("ArrowDown")
  await expect.poll(() => commandList.evaluate((el) => el.scrollTop)).toBe(0)
  await expect(searchBox).toHaveCSS("height", "36px")
  await expect(palette.locator(".command-search svg mask")).toHaveCount(0)
  await shot("palette-dark")
  await key("ArrowDown")
  await expect(chosen).toContainText("Search library")
  await type("nothingshouldmatchthis")
  await expect(palette.getByRole("status")).toContainText("No matching")
  await shot("palette-empty")
  await key("Enter")
  await key("Escape")
  await expect(entry).toBeFocused()
  await expect(entry).toHaveText("Unsent keyboard draft")
  await command("new style")
  const styleEditor = p.locator(".style-editor")
  await expect(styleEditor).toBeVisible()
  await key("Meta+k")
  await expect(palette).toBeVisible()
  await key("Escape")
  await expect(styleEditor).toBeVisible()
  await key("Escape")
  await expect(styleEditor).toHaveCount(0)
  await key("Meta+Shift+k")
  await checkSearch("Search videos, projects, notes and styles")
  await shot("library-search-dark")
  await search.focused()
  await command("style library")
  await expect(p.locator(".style-browser")).toBeVisible()
  await checkSearch("Search styles")
  await search.focused()
  await shot("styles-search-dark")
  await search.press("type")
  await search.value("x")
  await expect(p.locator(".style-empty")).toContainText("No matching styles")
  await search.press("palette")
  await expect(palette).toBeVisible()
  await key("Escape")
  await search.focused()
  await search.value("x")
  await search.press("tab")
  await expect(
    p.getByRole("button", {
      name: "Clear query",
    })
  ).toBeFocused()
  await key("Shift+Tab")
  await search.focused()
  await search.press("escape")
  await search.value("")
  await search.focused()
  await search.fill("nothingmatches")
  await expect(p.locator(".style-empty")).toContainText("No matching styles")
  await search.clear()
  await search.focused()
  await expect(p.locator(".style-empty")).toHaveCount(0)
  await p.keyboard.down("Control")
  await key("Tab")
  await expect(chosen).toContainText("Library")
  await expect(tabs.locator(":scope > :not([role=listbox])")).toHaveCount(0)
  await shot("switcher-dark")
  await key("Tab")
  await expect(chosen).toContainText("Unsent keyboard draft")
  await key("Shift+Tab")
  await expect(chosen).toContainText("Library")
  await key("Escape")
  await p.keyboard.up("Control")
  await expect(p.locator(".style-browser")).toBeVisible()
  await key("Control+Tab")
  await expect(p.locator(".library")).toBeVisible()
  await key("Control+Tab")
  await expect(p.locator(".style-browser")).toBeVisible()
  await command("light mode")
  await checkSearch("Search styles")
  await shot("styles-search-light")
  await click("Command palette")
  await shot("palette-light")
  await type("style")
  await shot("palette-results-light")
  await key("Escape")
  await p.keyboard.down("Control")
  await key("Shift+Tab")
  await expect(chosen).toContainText("Unsent keyboard draft")
  await shot("switcher-light")
  await p.keyboard.up("Control")
  await expect(entry).toHaveText("Unsent keyboard draft")
  await command("library search")
  await checkSearch("Search videos, projects, notes and styles")
  await shot("library-search-light")
  await command("unsent keyboard")
  await command("dark mode")
  await command("discard draft")
  await expect(p.locator(".remove-confirmation")).toBeVisible()
  await key("Escape")
  await expect(entry).toHaveText("Unsent keyboard draft")
  await p.reload()
  await entry.waitFor()
  await key("Control+Tab")
  await expect(p.locator(".library .search-field")).toBeVisible()
  await command("unsent keyboard")
  await expect(entry).toHaveText("Unsent keyboard draft")
  await entry.click()
  await clear()
  await type("Restore this draft")
  await key("Meta+n")
  const draft = p.locator(".sidebar-draft")
  await expect(draft).toHaveCount(1)
  for (const theme of ["light", "dark"]) {
    await setTheme(app, p, theme)
    await shot("drafts-" + theme)
  }
  await draft
    .getByRole("button", { name: "Resume draft Restore this draft" })
    .press("Enter")
  await expect(entry).toHaveText("Restore this draft")
  await key("Meta+n")
  await draft.getByTitle("Discard draft").press("Enter")
  await key("Escape")
  await expect(draft).toHaveCount(1)
  await draft.getByTitle("Discard draft").click()
  await click("Discard")
  await expect(draft).toHaveCount(0)
  await key("Meta+n")
  await expect(entry).toHaveText("")
  await p.reload()
  await entry.waitFor()
  await expect(entry).toHaveText("")
  await expect(draft).toHaveCount(0)
  console.log("Passed sidebar draft recovery, discard and recent tab switching")
  await size(1512, 948)
  await expect(p.locator(".homebox")).toHaveCSS("width", "652px")
  await expect(p.locator(".composer")).toHaveCSS("height", "112px")
  async function checkIcons(selector, count, size, stroke = 1.5) {
    const icons = p.locator(selector)
    await expect(icons).toHaveCount(count)
    for (const icon of await icons.all()) {
      // Icon.tsx draws small icons larger than the design's size.
      const drawn = size + (size <= 16 ? 4 : size <= 20 ? 3 : 0)
      await expect(icon).toHaveCSS("width", drawn + "px")
      await expect(icon.locator("path").first()).toHaveCSS(
        "stroke-width",
        stroke + "px"
      )
    }
  }
  const sidebarIcons = "aside > button > svg"
  await checkIcons(sidebarIcons, 3, 19)
  await shot("retina")
  // Hidden windows cannot be natively activated. Exercise the preload focus attribute.
  {
    await p.evaluate(() =>
      document.documentElement.setAttribute("data-inactive", "")
    )
    await shot("inactive")
    await p.evaluate(() =>
      document.documentElement.removeAttribute("data-inactive")
    )
  }
  const mediaAdd = p.getByRole("button", { name: "Add media", exact: true })
  const referenceLink = p.getByRole("textbox", { name: "Reference link" })
  const refHead = p.locator('[data-zone="references"] .bin-add')
  // The two book outlines in the Library glyph share a spine. At half
  // opacity the intersection must be just as faint as any other stroke.
  const maxAlpha = await p
    .locator("aside > button")
    .filter({ hasText: "Library" })
    .locator("svg")
    .evaluate(async (svg) => {
      const glyph = svg.cloneNode(true)
      glyph.style.color = "rgb(0 0 0 / 50%)"
      glyph.setAttribute("width", "96")
      glyph.setAttribute("height", "96")
      const image = new Image()
      image.src =
        "data:image/svg+xml," +
        encodeURIComponent(new XMLSerializer().serializeToString(glyph))
      await image.decode()
      const ctx = new OffscreenCanvas(96, 96).getContext("2d")
      ctx.drawImage(image, 0, 0)
      return Math.max(
        ...ctx.getImageData(0, 0, 96, 96).data.filter((_, i) => i % 4 === 3)
      )
    })
  expect(maxAlpha).toBeGreaterThanOrEqual(127)
  expect(maxAlpha).toBeLessThanOrEqual(128)
  const fileActions = p.locator(
    '.bins .bin-head button:not([aria-label*="folder"]) > svg:last-child'
  )
  await expect(fileActions).toHaveCount(3)
  const glyphs = await fileActions.evaluateAll((icons) =>
    icons.map((icon) =>
      [...icon.querySelectorAll("path")].map((path) => path.getAttribute("d"))
    )
  )
  expect(glyphs[0]).toEqual(glyphs[2])
  expect(glyphs[0]).not.toEqual(glyphs[1])
  await expect(fileActions.locator("path").first()).toHaveCSS(
    "stroke-width",
    "1.5px"
  )
  await expect(fileActions.nth(1).locator("path").first()).toHaveCSS(
    "stroke-width",
    "1.5px"
  )
  await click("Add media from link")
  const mediaLink = p.getByRole("textbox", { name: "Media link" })
  await expect(mediaLink).toBeFocused()
  let chooserOpened = false
  const recordChooser = () => {
    chooserOpened = true
  }
  p.on("filechooser", recordChooser)
  await shot("media-link-dark")
  await click("Close media link")
  await expect(mediaAdd).toBeVisible()
  await expect(entry).toBeFocused()
  await click("Add media from link")
  await mediaLink.fill("bad link")
  await key("Enter")
  await expect(p.locator('[data-zone="media"] [role=alert]')).toBeVisible()
  await click("Close media link")
  await click("Add media from link")
  await expect(mediaLink).toHaveValue("")
  p.off("filechooser", recordChooser)
  expect(chooserOpened).toBe(false)
  await key("Escape")
  await expect(entry).toBeFocused()
  await mediaAdd.hover()
  await shot("media-hover")
  await expect(mediaAdd).toHaveCSS("background-color", "rgba(0, 0, 0, 0)")
  await refHead.hover()
  await shot("reference-hover")
  await entry.evaluate((el) => el.blur())
  await paste("https://example.com/hover", p.locator("body"))
  await expect(p.locator(".refcard textarea")).toBeFocused()
  await expect(p.locator(".refcard")).toHaveCount(1)
  await click("Remove example.com")
  await refHead.click()
  await expect(referenceLink).toBeFocused()
  await expect(p.locator(".reference-link")).toHaveCount(0)
  await expect(referenceLink).toHaveCSS("box-shadow", "none")
  await shot("reference-entry")
  await paste(" https://example.com/idea ", referenceLink)
  await expect(p.locator(".refcard textarea")).toBeFocused()
  await expect(entry).toHaveText("")
  await expect(referenceLink).toHaveValue("")
  await refHead.hover()
  await paste("https://example.com/note", p.locator(".refcard textarea"))
  await p.locator(".refcard textarea").fill("The caption style")
  const sourceLink = p
    .locator(".refcard")
    .getByRole("link", { name: "example.com" })
  await expect(sourceLink).toHaveAttribute("href", "https://example.com/idea")
  await sourceLink.press("Enter")
  await expect(p.locator(".refcard textarea")).toHaveValue("The caption style")
  await shot("reference-link")
  await expect(entry).toHaveText("")
  await p.locator(".refcard textarea").focus()
  await expect(p.locator(".refcard")).toHaveCount(1)
  await refHead.click()
  await expect(referenceLink).toBeFocused()
  await referenceLink.fill("javascript:alert(1)")
  await key("Enter")
  await expect(p.locator(".reference-entry [role=alert]")).toBeVisible()
  const alert = await p.locator(".reference-entry [role=alert]").boundingBox()
  const header = await p
    .locator('[data-zone="references"] .bin-head')
    .boundingBox()
  expect(alert.y).toBeGreaterThanOrEqual(header.y)
  expect(alert.y + alert.height).toBeLessThanOrEqual(header.y + header.height)
  await shot("reference-error")
  await paste("https://example.org/second", referenceLink)
  await expect(p.locator(".refcard")).toHaveCount(2)
  await expect(p.locator(".refcard textarea").last()).toBeFocused()
  await click("Clear references")
  await refHead.click()
  await expect(referenceLink).toBeFocused()
  await referenceLink.fill("https://example.com/reference")
  await shot("reference-typed")
  await key("Enter")
  await expect(p.locator(".refcard textarea")).toBeFocused()
  await click("Remove example.com")
  const stylesButton = p
    .locator(".homebox")
    .getByRole("button", { name: "Styles", exact: true })
  await chooseNative(stylesButton, "pick:2")
  expect(await app.evaluate(() => globalThis.menuDetails)).toContainEqual([
    "WarmFilm",
    "Warm tones, fine grain",
  ])
  await expect(entry).toHaveText("#WarmFilm")
  await expect(menu).toHaveCount(0)
  await key("Backspace")
  await expect(entry).toHaveText("")
  await toggleTheme()
  await expect
    .poll(() => app.evaluate(({ nativeTheme }) => nativeTheme.themeSource))
    .toBe("light")
  await shot("light")
  await preferences()
  await prefs("close")
  // The mark takes the text colour, so it stays dark on the light page.
  const mark = await p.locator(".mark").boundingBox()
  const darkest = () =>
    workspaceWindow.evaluate(
      async (win, bounds) => {
        const capture = await win.webContents.capturePage(bounds)
        const pixels = capture.toBitmap()
        let min = 255
        for (let i = 0; i < pixels.length; i += 4)
          min = Math.min(min, pixels[i] + 255 - pixels[i + 3])
        return min
      },
      {
        x: Math.round(mark.x),
        y: Math.round(mark.y),
        width: mark.width,
        height: mark.height,
      }
    )
  await expect.poll(darkest).toBeLessThan(80)
  await mediaAdd.hover()
  await shot("media-light")
  await expect(mediaAdd).toHaveCSS("background-color", "rgba(0, 0, 0, 0)")
  await refHead.click()
  await referenceLink.fill("https://example.com/" + "long-link-".repeat(30))
  await expect(refHead).toBeInViewport({ ratio: 1 })
  await shot("long-link")
  await click("Add link")
  await expect(p.locator(".refcard textarea")).toBeFocused()
  await click("Remove example.com")
  await refHead.click()
  await referenceLink.fill("partial")
  await key("Escape")
  await expect(entry).toBeFocused()
  await expect(referenceLink).toHaveValue("")
  const picking = p.waitForEvent("filechooser")
  await click("Choose reference files")
  await (await picking).setFiles(sample)
  await expect(p.getByLabel("What to reference from Kyoto.mp4")).toBeFocused()
  await expect(entry).toHaveText("")
  await shot("local-reference")
  await click("Remove Kyoto.mp4")
  await toggleTheme()
  await expect
    .poll(() => app.evaluate(({ nativeTheme }) => nativeTheme.themeSource))
    .toBe("dark")
  await size(1340, 860)
  await expect(p.locator(".send")).toBeDisabled()
  await p.locator(".style-button").click()
  await key("Escape")
  await expect(entry).toHaveText("")
  await type("Before  after")

  for (let i = 0; i < 6; i++) await key("ArrowLeft")
  await type("#wAr")
  await expect(menu.getByRole("option")).toHaveCount(1)
  await expect(menu.getByRole("option")).toHaveCSS("font-weight", "400")
  await key("Tab")
  await expect(entry).toHaveText("Before #WarmFilm after")
  await clear()
  await type("Before  after")
  for (let i = 0; i < 6; i++) await key("ArrowLeft")
  await chooseNative(stylesButton, "pick:0")
  await expect(entry).toHaveText("Before #FastCuts after")
  await expect(entry).toBeFocused()
  await clear()
  await type("Edit #war")
  await expect(menu.getByRole("option")).toHaveCount(1)
  await chooseNative(stylesButton, "pick:0")
  await expect(entry).toHaveText("Edit #WarmFilm")
  await expect(menu).toHaveCount(0)
  await clear()
  await type("#missing")
  await expect(menu).toContainText("No matching")
  await key("Escape")
  await expect(menu).toBeHidden()
  await clear()
  await type("#cut")
  await expect(menu.getByRole("option")).toHaveCount(1)
  await menu.getByRole("option").click()
  await expect(entry).toHaveText("#FastCuts")
  await key("Backspace")
  await expect(entry).toHaveText("")
  await type("#Warm")
  await key("Enter")
  await key("Backspace")
  await expect(p.locator(".refcard")).toHaveCount(0)
  await entry.evaluate((el) => {
    const data = new DataTransfer()
    for (let i = 0; i < 40; i++)
      data.items.add(
        new File([""], "track" + i + ".wav", { type: "audio/wav" })
      )
    el.dispatchEvent(
      new DragEvent("drop", {
        bubbles: true,
        cancelable: true,
        dataTransfer: data,
      })
    )
  })
  await expect(p.locator(".refcard")).toHaveCount(40)
  await shot("forty")
  await expect(entry.locator(".token")).toHaveCount(0)
  await type("Use @track39")
  await expect(menu.getByRole("option")).toHaveCount(1)
  await key("Tab")
  await expect(entry).toContainText("@track39.wav")
  await key("Backspace")
  await expect(p.locator(".refcard")).toHaveCount(40)
  await chooseNative(
    p.getByRole("button", { name: "Mention attachment" }),
    "pick:39"
  )
  await expect(entry).toContainText("@track39.wav")
  await key("Backspace")
  await type("@")
  await key("ArrowUp")
  await expect(menu.getByRole("option", { selected: true })).toContainText(
    "track39"
  )
  const selectedFile = menu.getByRole("option", { selected: true })
  const firstFile = menu.getByRole("option").first()
  await expect(selectedFile).toHaveCSS("font-weight", "400")
  await expect(firstFile).toHaveCSS("font-weight", "400")
  await expect(selectedFile).toHaveCSS(
    "color",
    await firstFile.evaluate((el) => getComputedStyle(el).color)
  )
  await expect(selectedFile).not.toHaveCSS(
    "background-color",
    "rgba(0, 0, 0, 0)"
  )
  await key("Escape")
  await key("Backspace")
  await click("Clear media")
  await key("Meta+z")
  await expect(p.locator(".refcard")).toHaveCount(40)
  await key("Meta+Shift+z")
  await expect(p.locator(".refcard")).toHaveCount(0)
  await p.locator('[data-zone="references"]').evaluate((el) => {
    const data = new DataTransfer()
    data.items.add(new File([""], "timing.wav", { type: "audio/wav" }))
    el.dispatchEvent(
      new DragEvent("drop", {
        bubbles: true,
        cancelable: true,
        dataTransfer: data,
      })
    )
  })
  await expect(p.getByLabel("What to reference from timing.wav")).toBeFocused()
  await key("Enter")
  await type(" @tim")
  await key("Enter")
  await type("and @tim")
  await key("Enter")
  await expect(entry.locator(".ref-token")).toHaveCount(2)
  await expect(p.locator(".refcard")).toHaveCount(1)
  await click("Remove timing.wav")
  await expect(entry.locator(".ref-token")).toHaveCount(0)
  await key("Meta+z")
  await expect(entry.locator(".ref-token")).toHaveCount(2)
  await key("Meta+Shift+z")
  await expect(p.locator(".refcard")).toHaveCount(0)
  await clear()
  await p.locator('[data-zone="media"] .bin-add small').evaluate((el) => {
    const data = new DataTransfer()
    for (const name of ["one", "two", "three"])
      data.items.add(new File([name], name + ".wav", { type: "audio/wav" }))
    const zone = el.closest("[data-zone]")
    for (const target of [el, zone])
      target.dispatchEvent(
        new DragEvent("drop", {
          bubbles: true,
          cancelable: true,
          dataTransfer: data,
        })
      )
  })
  await expect(p.locator(".refcard")).toHaveCount(3)
  await expect(p.locator(".ideas")).toHaveCount(0)
  await click("Clear media")
  await p.locator('[data-zone="media"]').evaluate((el) => {
    const data = new DataTransfer()
    for (const content of ["a", "b"])
      data.items.add(new File([content], "take.wav", { type: "audio/wav" }))
    for (const name of ["dragover", "drop"])
      el.dispatchEvent(
        new DragEvent(name, {
          bubbles: true,
          cancelable: true,
          dataTransfer: data,
        })
      )
  })
  await expect(p.locator('[data-zone="media"] .refcard')).toHaveCount(2)
  await expect(p.locator(".bins")).toContainText("take (2).wav")
  await expect(entry).toHaveText("")
  await click("Clear media")
  await paste("See (https://example.org/cut(2)), then https://example.org.")
  await expect(entry.locator(".draft-url")).toHaveText([
    "https://example.org/cut(2)",
    "https://example.org",
  ])
  await click("Use link as reference")
  await expect(p.locator(".inline-link")).toHaveAttribute(
    "title",
    "https://example.org/"
  )
  await click("Use link as reference")
  await expect(p.locator(".inline-link")).toHaveCount(0)
  await click("Clear references")
  await entry.click()
  await clear()
  await type("Try ")
  await paste("https://www.youtube.com/watch?v=example")
  await expect(entry).toContainText(
    "Try https://www.youtube.com/watch?v=example"
  )
  await expect(p.locator(".refcard")).toHaveCount(0)
  await click("Use link as reference")
  await p.locator("textarea").fill("The way the captions move")
  const libraryTab = p.locator("aside button").filter({ hasText: "Library" })
  await libraryTab.click()
  // Sample immediately so a sliding highlight can't pass after settling.
  expect(
    await libraryTab
      .locator(".selection")
      .evaluate((el) => getComputedStyle(el).transform)
  ).toBe("none")
  await click("Back")
  await expect(p.locator("textarea")).toHaveValue("The way the captions move")
  await entry.click()
  await key("Meta+ArrowRight")
  await type(" and #pop")
  await key("Enter")
  await add()
  await size(940, 620)
  await toggleTheme()
  await click("Add media from link")
  await mediaLink.fill("https://example.com/clip")
  await shot("media-link-small-light")
  await click("Close media link")
  await expect(p.locator('[data-zone="media"] .refcard')).toHaveCount(1)
  await expect(entry).toContainText("Try https://www.youtube.com")
  await shot("small")
  await expect(p.locator(".bins")).toBeInViewport({ ratio: 1 })
  await chooseNative(
    p.locator(".refcard").getByText("Media", { exact: true }),
    "reference"
  )
  await expect(p.locator("textarea")).toHaveCount(2)
  await expect(p.locator("textarea").last()).toBeFocused()
  await expect(
    p
      .locator(".refcard")
      .getByRole("button", { name: /^(Captions|Pacing|Color)$/ })
  ).toHaveCount(0)
  await expect(p.getByLabel("What to reference from Kyoto.mp4")).toHaveValue("")
  await type("Match the intro")
  await key("Enter")
  await expect(entry).toBeFocused()
  await type(" @kyo")
  await key("Enter")
  await entry.locator(".ref-token").last().click()
  await expect(p.locator("textarea").last()).toHaveValue("Match the intro")
  await shot("two-ref")
  await click("Preview reference Kyoto.mp4")
  const annotator = p.getByRole("region", { name: "Reference preview" })
  await expect
    .poll(() => annotator.locator("video").evaluate((v) => v.readyState))
    .toBeGreaterThan(1)
  await annotator.locator("video").evaluate((v) => (v.currentTime = 1.5))
  await click("Add timestamp")
  await type("Keep this pause")
  await expect(annotator.locator("textarea")).toHaveValue(
    "Match the intro\n00:01.5 Keep this pause"
  )
  await shot("annotate")
  await key("Meta+Enter")
  await expect(annotator).toHaveCount(0)
  await expect(p.locator(".refcard textarea").last()).toHaveValue(
    "Match the intro\n00:01.5 Keep this pause"
  )
  await toggleTheme()
  await size(1340, 860)
  await entry.click()
  await clear()
  await expect(p.locator(".refcard")).toHaveCount(2)
  await click("Clear references")
  await expect(p.locator(".refcard")).toHaveCount(0)
  console.log(
    "Passed picker, mid-prompt insertion, references, navigation and compact window"
  )

  await type("Cut ")
  await add()
  await type("into a reel with #")
  await expect(menu.locator(".pick-art")).toHaveCount(0)
  await shot("picker")
  await key("ArrowUp")
  await expect(menu.getByRole("option", { selected: true })).toContainText(
    "WarmFilm"
  )
  await key("Enter")
  await expect(entry).toContainText("#WarmFilm")
  const styleToken = entry.locator(".style-token")
  const hoverCard = p.getByRole("tooltip")
  await expect(styleToken).not.toHaveAttribute("title")
  await styleToken.hover()
  await expect(hoverCard).toContainText("Warm tones")
  await expect(hoverCard.locator(".style-symbol")).toBeVisible()
  await expect(entry).toBeFocused()
  await key("Escape")
  await expect(hoverCard).toHaveCount(0)
  await expect(entry).toContainText("#WarmFilm")
  await expect(entry).toBeFocused()
  await shot("assets")
  await key("Meta+z")
  await expect(entry.locator(".style-token")).toHaveCount(0)
  await key("Meta+Shift+z")
  await expect(entry.locator(".style-token")).toHaveCount(1)
  await p.locator(".send").click()

  // Undo and editing replace the player iframe.
  const playerDuration = async (locator) => {
    try {
      return await locator.evaluate((el) => el.duration)
    } catch (error) {
      if (
        /Frame was detached|Execution context was destroyed/i.test(
          error.message
        )
      )
        return -1
      throw error
    }
  }
  const assembly = p
    .frameLocator("iframe.composition")
    .locator("hyperframes-player")
  await expect(assembly).toBeVisible()
  await expect.poll(() => playerDuration(assembly)).toBe(3)
  await assembly.evaluate((el) => el.play())
  await expect
    .poll(() => assembly.evaluate((el) => el.currentTime))
    .toBeGreaterThan(0.1)
  await assembly.evaluate((el) => el.pause())
  await shot("assembly")
  const bins = p.locator(".compact .bins")
  await expect(bins).toBeHidden()
  await checkIcons(sidebarIcons, 3, 19)
  const composerIcons = ".mini :is(.toggle-targets, .media-pick) > svg"
  await checkIcons(composerIcons, 2, 17)
  const tones = await p
    .locator(composerIcons)
    .evaluateAll((icons) => icons.map((icon) => getComputedStyle(icon).color))
  expect(tones[0]).toBe(tones[1])
  await click("Add media or references")
  await expect(bins).toBeVisible()
  await key("Escape")
  await expect(bins).toBeHidden()
  await click("Add media or references")
  await refHead.click()
  await expect(referenceLink).toBeFocused()
  await key("Escape")
  await expect(bins).toBeHidden()
  const simulateDrag = (target, name) =>
    target.evaluate((el, event) => {
      const data = new DataTransfer()
      data.items.add(new File([""], "music.wav", { type: "audio/wav" }))
      el.dispatchEvent(
        new DragEvent(event, {
          bubbles: true,
          cancelable: true,
          dataTransfer: data,
        })
      )
    }, name)
  await simulateDrag(p.locator(".messages"), "dragenter")
  await expect(bins).toBeVisible()
  await simulateDrag(p.locator(".messages"), "dragleave")
  await expect(bins).toBeHidden()
  await simulateDrag(p.locator(".messages"), "dragover")
  await expect(bins).toBeVisible()
  await simulateDrag(refHead, "dragover")
  await expect(p.locator('[data-zone="references"]')).toHaveClass(/over/)
  await shot("drag")
  await simulateDrag(refHead, "drop")
  await expect(p.getByLabel("What to reference from music.wav")).toBeFocused()
  await click("Remove music.wav")
  await expect(bins).toBeHidden()
  const samplePlayhead = (cursor) =>
    cursor.evaluate(async (line) => {
      const start = performance.now()
      const points = []
      while (points.length < 16 && performance.now() - start < 1200) {
        await new Promise(requestAnimationFrame)
        points.push(line.getBoundingClientRect().x)
      }
      return [...new Set(points)]
    })
  await p.locator(".screen").click({ position: { x: 1, y: 1 } })
  await key("Space")
  await expect.poll(() => assembly.evaluate((el) => el.paused)).toBe(false)
  expect((await samplePlayhead(p.locator(".scrub b"))).length).toBeGreaterThan(
    7
  )
  await key("Space")
  await expect.poll(() => assembly.evaluate((el) => el.paused)).toBe(true)
  await key("ArrowRight")
  await expect
    .poll(() => assembly.evaluate((el) => el.currentTime))
    .toBeGreaterThan(1)
  await key("c")
  await expect(entry.locator(".token")).toHaveCount(1)
  await type("leave room")
  await expect(entry).toContainText("leave room")
  await expect.poll(() => assembly.evaluate((el) => el.paused)).toBe(true)
  await clear()
  await expect(
    p.locator(".choices").getByText("Current cut", { exact: true })
  ).toBeVisible()
  await click("Hide preview")
  await expect(p.locator(".preview")).toBeHidden()
  await shot("chat-only")
  await key("Meta+p")
  await expect(assembly).toBeVisible()
  await key("Meta+p")
  await expect(p.locator(".preview")).toBeHidden()
  await key("Meta+Shift+Backslash")
  await expect(assembly).toBeVisible()
  await expect.poll(() => playerDuration(assembly)).toBe(3)
  await p.locator(".toggle-preview").focus()
  await key("Space")
  await expect.poll(() => assembly.evaluate((el) => el.paused)).toBe(false)
  await p.getByTitle("Toggle sidebar").focus()
  await key("Space")
  await expect.poll(() => assembly.evaluate((el) => el.paused)).toBe(true)
  await expect(p.locator("aside")).toBeVisible()
  await key("Meta+,")
  await expect.poll(async () => (await prefs())?.page).toBe("General")
  await prefs("visit", "Shortcuts")
  await prefs("record", "Play or pause")
  await prefs("press", "j")
  await expect.poll(() => binding("play")).toBe("J")
  await prefs("close")
  await p.locator("iframe.composition").focus()
  await key("j")
  await expect.poll(() => assembly.evaluate((el) => el.paused)).toBe(false)
  await key("j")
  await expect.poll(() => assembly.evaluate((el) => el.paused)).toBe(true)
  await prefs("open")
  await prefs("visit", "Shortcuts")
  await prefs("reset", "all")
  await expect.poll(() => binding("play")).toBe("Space")
  await prefs("close")
  // Zoom keeps its scale through a resize, and refits in one step.
  const film = p.locator("iframe.composition")
  const ratio = () =>
    film.evaluate((el) => {
      const pane = el.parentElement
      const fit = Math.min(
        pane.clientWidth,
        (pane.clientHeight * el.offsetWidth) / el.offsetHeight
      )
      return Math.round((el.offsetWidth / fit) * 100) / 100
    })
  const level = p.locator(".zoom-level")
  const refit = p.getByRole("button", { name: "Fit preview", exact: true })
  await expect.poll(ratio).toBe(1)
  await expect(refit).toHaveCount(0)
  await chooseNative(level, "2")
  await expect(level).toHaveText("200%")
  await expect.poll(ratio).toBe(2)
  const scrolled = () =>
    p.locator(".screen").evaluate((el) => [el.scrollLeft, el.scrollTop])
  expect((await scrolled())[0]).toBeGreaterThan(50)
  const area = await p.locator(".screen").boundingBox()
  await p.mouse.move(area.x + area.width / 2, area.y + area.height / 2)
  const start = (await scrolled())[0]
  await p.mouse.wheel(60, 0)
  await expect
    .poll(async () => (await scrolled())[0])
    .toBeGreaterThan(start + 30)
  await shot("preview-zoomed")
  const before = await film.evaluate((el) => el.offsetWidth)
  await size(1100, 680)
  await expect
    .poll(() => film.evaluate((el) => el.offsetWidth))
    .not.toBe(before)
  await expect.poll(ratio).toBe(2)
  await size(1340, 860)
  await refit.click()
  await expect.poll(ratio).toBe(1)
  await p.mouse.move(area.x + area.width / 2, area.y + area.height / 2)
  await p.keyboard.down("Control")
  await p.mouse.wheel(0, -40)
  await p.keyboard.up("Control")
  await expect.poll(ratio).toBeGreaterThan(1.2)
  await film.focus()
  await key("Shift+z")
  await expect.poll(ratio).toBe(1)
  await key("=")
  await expect(level).toHaveText("150%")
  await key("-")
  await expect(level).toHaveText("Fit")
  await expect.poll(ratio).toBe(1)
  // Chromium needs a frame or two to route clicks to a resized iframe.
  await p.waitForTimeout(100)
  // Space must also work after a click focuses the embedded player.
  await p.locator("iframe.composition").click()
  await expect.poll(() => assembly.evaluate((el) => el.paused)).toBe(false)
  await key("Space")
  await expect.poll(() => assembly.evaluate((el) => el.paused)).toBe(true)
  await key("Meta+k")
  await expect(palette.getByRole("combobox")).toBeFocused()
  await type("export")
  await expect(chosen).toContainText("Export video")
  await shot("palette-export")
  await key("Escape")
  await p.locator("iframe.composition").focus()
  await p.keyboard.down("Control")
  await key("Tab")
  await expect(tabs).toBeVisible()
  await key("Escape")
  await p.keyboard.up("Control")
  await command("mute audio")
  await expect(
    p.getByRole("button", { name: "Unmute", exact: true })
  ).toBeVisible()
  await command("unmute audio")
  const slider = p.getByRole("slider")
  const grip = slider.locator('[data-edge="in"]')
  const scrub = await slider.boundingBox()
  const dragTimeline = async (from, to) => {
    await p.mouse.move(scrub.x + scrub.width * from, scrub.y + 8)
    await p.mouse.down()
    await p.mouse.move(scrub.x + scrub.width * to, scrub.y + 8, { steps: 6 })
    await p.mouse.up()
  }
  await dragTimeline(0.2, 0.8)
  await expect(grip).toHaveCount(0)
  await expect(slider).toHaveAttribute("aria-valuetext", "00:02.4")
  await dragTimeline(0.8, 0.2)
  await expect(grip).toHaveCount(0)
  await expect(slider).toHaveAttribute("aria-valuetext", "00:00.6")
  const selectRange = p.getByRole("button", { name: "Select range" })
  await selectRange.click()
  await expect(selectRange).toHaveAttribute("aria-pressed", "true")
  await key("Escape")
  await expect(selectRange).toHaveAttribute("aria-pressed", "false")
  await selectRange.click()
  await shot("select-range")
  await dragTimeline(0.2, 0.8)
  await expect(grip).toHaveCSS("animation-name", "none")
  await expect(slider).toHaveAttribute("aria-valuetext", "00:00.6 – 00:02.4")
  await shot("range")
  const edge = await grip.boundingBox()
  await p.mouse.move(edge.x + 3, edge.y + 10)
  await p.mouse.down()
  await expect(slider).toHaveAttribute("aria-valuetext", "00:00.6 – 00:02.4")
  await p.mouse.move(edge.x + 3 + scrub.width * 0.1, edge.y + 10, { steps: 7 })
  await p.mouse.up()
  await expect(slider).toHaveAttribute("aria-valuetext", "00:00.9 – 00:02.4")
  await click("Play")
  await expect.poll(() => assembly.evaluate((el) => el.paused)).toBe(false)
  await expect.poll(() => assembly.evaluate((el) => el.paused)).toBe(true)
  await expect
    .poll(() => assembly.evaluate((el) => el.currentTime))
    .toBeCloseTo(2.4, 1)
  await click("Comment on range")
  await expect(entry).toContainText("00:00.9 – 00:02.4")
  await expect(entry).toBeFocused()
  await expect(grip).toHaveCount(0)
  await entry.locator(".time-token").click()
  await expect.poll(() => assembly.evaluate((el) => el.paused)).toBe(false)
  await click("Pause")
  await chooseNative(p.getByTitle("Playback speed"), "1.25")
  await expect.poll(() => assembly.evaluate((el) => el.playbackRate)).toBe(1.25)
  await chooseNative(p.getByTitle("Playback speed"), "1")
  await click("Mute")
  await click("Unmute")
  await clear()
  await expect(selectRange).toHaveAttribute("aria-pressed", "false")
  await p.keyboard.down("Shift")
  await dragTimeline(0.9, 0.2)
  await p.keyboard.up("Shift")
  await expect(slider).toHaveAttribute("aria-valuetext", "00:00.6 – 00:02.7")
  await click("Clear selection")
  await slider.press("Home")
  await expect(slider).toHaveAttribute("aria-valuetext", "00:00.0")
  await expect
    .poll(() => assembly.evaluate((el) => el.currentTime))
    .toBeCloseTo(0, 2)
  await slider.press("Shift+ArrowRight")
  await expect(slider).toHaveAttribute("aria-valuetext", "00:00.0 – 00:00.1")
  await key("Escape")
  await expect(grip).toHaveCount(0)
  for (const name of ["Loop", "Cut out"])
    await expect(p.getByText(name, { exact: true })).toHaveCount(0)
  async function trim() {
    await selectRange.click()
    const bar = await p.getByRole("slider").boundingBox()
    await p.mouse.move(bar.x + 0.5, bar.y + 8)
    await p.mouse.down()
    await p.mouse.move(bar.x + bar.width / 3, bar.y + 8, { steps: 5 })
    await p.mouse.up()
    await chooseNative(slider, "trim", { button: "right" })
    await expect
      .poll(() => playerDuration(assembly).catch(() => -1))
      .toBeCloseTo(2, 1)
  }
  for (const name of ["Play all", "Timeline", "Versions"])
    await expect(p.getByRole("button", { name, exact: true })).toHaveCount(0)
  await toggleTheme()
  await size(940, 620)
  await expect(p.locator("aside")).toBeHidden()
  await shot("light-review")
  const addFiles = await p.locator(".mini .toggle-targets").boundingBox()
  const sendButton = await p.locator(".mini .send").boundingBox()
  expect(Math.abs(addFiles.y - sendButton.y)).toBeLessThan(3)
  await expect(p.locator(".review-actions")).toBeInViewport({ ratio: 1 })
  await size(1340, 860)
  await expect(p.locator("aside")).toBeVisible()
  await toggleTheme()
  await trim()
  await expect(p.getByRole("button", { name: "Compare" })).toHaveCount(0)
  await p.getByRole("slider").focus()
  await key("Meta+z")
  await expect.poll(() => playerDuration(assembly)).toBe(3)
  if (process.env.CHOP_RENDER_TEST) {
    await click("Export")
    await expect(p.locator(".notice")).toContainText("Exported", {
      timeout: 90000,
    })
    const seconds = execFileSync("ffprobe", [
      "-v",
      "error",
      "-show_entries",
      "format=duration",
      "-of",
      "csv=p=0",
      join(profile, "export.mp4"),
    ])
    expect(Number(seconds)).toBeCloseTo(3, 1)
    await trim()
    await expect(p.locator(".receipt")).toContainText("Changed since export")
    await p.getByRole("slider").focus()
    await key("Meta+z")
    await expect(p.locator(".receipt")).toContainText("Exported")
  }
  console.log("Passed range feedback, cut removal and manual undo")
  const editor = p.getByRole("region", { name: "Timeline editor" })
  const bars = editor.locator(".track-clip")
  const timelineMenu = () =>
    chooseNative(p.locator(".video-options"), "timeline")
  const field = (name) => editor.getByLabel(name, { exact: true })
  const changeField = async (name, value) => {
    await field(name).fill(value)
    await field(name).press("Enter")
    await expect(field(name)).toHaveValue(value)
    await expect(field(name)).toBeEnabled()
  }
  const gripStyle = (divider) =>
    divider.evaluate((el) => {
      const grip = getComputedStyle(el, "::after")
      return {
        width: grip.width,
        height: grip.height,
        radius: grip.borderRadius,
        color: grip.backgroundColor,
      }
    })
  const conversationGrip = await gripStyle(p.getByRole("separator"))
  await expect(editor).toHaveCount(0)
  await entry.click()
  await type("Keep my review draft")
  await click("Edit timeline")
  await expect(bars).toHaveCount(1)
  await checkIcons(".transport button:nth-child(-n+3) svg", 3, 18, 1.75)
  const editorHeader = await p.locator(".timeline-heading").boundingBox()
  const nav = await p.locator("header nav").boundingBox()
  expect(
    Math.abs(editorHeader.y + editorHeader.height / 2 - nav.y - nav.height / 2)
  ).toBeLessThan(2)
  const divider = (pane) =>
    editor.getByRole("separator", { name: "Resize " + pane })
  const inspector = divider("inspector")
  const timeline = divider("timeline")
  expect(await gripStyle(inspector)).toEqual(conversationGrip)
  expect(await gripStyle(timeline)).toEqual({
    ...conversationGrip,
    width: conversationGrip.height,
    height: conversationGrip.width,
  })
  const widthBefore = Number(await inspector.getAttribute("aria-valuenow"))
  const heightBefore = Number(await timeline.getAttribute("aria-valuenow"))
  const resizePane = async (which, dx, dy) => {
    const r = await which.boundingBox()
    await p.mouse.move(r.x + r.width / 2, r.y + r.height / 2)
    await p.mouse.down()
    await p.mouse.move(r.x + r.width / 2 + dx, r.y + r.height / 2 + dy, {
      steps: 5,
    })
    await p.mouse.up()
  }
  // At minimum height only one of the two lanes fits below the pinned ruler.
  const checkTrackScroll = async (appearance) => {
    const height = Number(await timeline.getAttribute("aria-valuenow"))
    await timeline.press("Home")
    const tracks = editor.locator(".track-scroll")
    const footer = editor.locator(".timeline-foot")
    const area = await tracks.boundingBox()
    const ruler = await field("Playhead").boundingBox()
    const foot = await footer.boundingBox()
    expect(area.y + area.height).toBeLessThanOrEqual(foot.y)
    const bottom = await tracks.evaluate(
      (el) => el.scrollHeight - el.clientHeight
    )
    expect(bottom).toBeGreaterThan(0)
    await p.mouse.move(area.x + area.width / 2, ruler.y + ruler.height + 20)
    await p.mouse.wheel(0, 300)
    // scrollTop can include fractional CSS pixels on Retina displays.
    await expect
      .poll(async () =>
        Math.abs((await tracks.evaluate((el) => el.scrollTop)) - bottom)
      )
      .toBeLessThanOrEqual(1)
    expect((await field("Playhead").boundingBox()).y).toBe(ruler.y)
    expect((await footer.boundingBox()).y).toBe(foot.y)
    const last = await bars.last().boundingBox()
    expect(last.y).toBeGreaterThanOrEqual(ruler.y + ruler.height)
    expect(last.y + last.height).toBeLessThanOrEqual(foot.y)
    await shot("timeline-scrolled-" + appearance)
    await p.mouse.wheel(0, -300)
    await expect.poll(() => tracks.evaluate((el) => el.scrollTop)).toBe(0)
    await resizePane(
      timeline,
      0,
      Number(await timeline.getAttribute("aria-valuenow")) - height
    )
  }
  await resizePane(inspector, -35, 0)
  await expect(inspector).toHaveAttribute(
    "aria-valuenow",
    String(widthBefore + 35)
  )
  await inspector.press("ArrowRight")
  await expect(editor.locator(".inspector")).toHaveCSS(
    "width",
    widthBefore + 25 + "px"
  )
  await resizePane(timeline, 0, -40)
  await expect(editor.locator(".timeline-panel")).toHaveCSS(
    "height",
    heightBefore + 40 + "px"
  )
  const monitor = await editor.locator(".monitor").boundingBox()
  expect(
    (await editor.locator(".inspector").boundingBox()).x -
      monitor.x -
      monitor.width
  ).toBe(5)
  expect(
    (await editor.locator(".timeline-panel").boundingBox()).y -
      monitor.y -
      monitor.height
  ).toBe(5)
  await field("Playhead").press("Home")
  await expect.poll(() => playerDuration(assembly)).toBe(3)
  await key("Space")
  await expect.poll(() => assembly.evaluate((el) => el.paused)).toBe(false)
  const line = editor.locator(".play-line")
  const points = await samplePlayhead(line)
  expect(points.length).toBeGreaterThan(7)
  expect(points).toEqual(points.toSorted((a, b) => a - b))
  await key("Space")
  await expect.poll(() => assembly.evaluate((el) => el.paused)).toBe(true)
  await expect(
    editor.getByRole("button", { name: "Play", exact: true })
  ).toBeVisible()
  await expect.poll(() => samplePlayhead(line)).toHaveLength(1)
  await field("Playhead").press("Home")
  await click("Transform")
  const handles = editor.locator(".frame-plane i")
  await expect(handles).toHaveCount(4)
  for (const handle of await handles.all())
    await expect(handle).toBeInViewport({ ratio: 1 })
  await shot("timeline-video-transform")
  await key("Escape")
  await expect(handles).toHaveCount(0)
  await key("Shift+ArrowRight")
  await expect(field("Playhead")).toHaveAttribute("aria-valuetext", "00:01.000")
  await key("Meta+b")
  await expect(bars).toHaveCount(2)
  await expect(field("Source in (s)")).toHaveValue("1")
  const dragClip = async (locator, fraction, cancel = false) => {
    const r = await locator.boundingBox()
    const bar = locator.locator(
      "xpath=ancestor-or-self::button[contains(@class,'track-clip')]"
    )
    const start = (await bar.count()) ? await bar.boundingBox() : null
    const ruler = await field("Playhead").boundingBox()
    await p.mouse.move(r.x + r.width / 2, r.y + r.height / 2)
    await p.mouse.down()
    await p.mouse.move(
      r.x + r.width / 2 + ruler.width * fraction,
      r.y + r.height / 2,
      { steps: 6 }
    )
    if (start) {
      await expect(bar).toHaveCSS("scale", "none")
      const current = await bar.boundingBox()
      if ((await locator.getAttribute("data-trim")) === "left")
        expect(current.x + current.width).toBeCloseTo(start.x + start.width, 1)
      else expect(current.width).toBe(start.width)
    }
    if (cancel) await key("Escape")
    await p.mouse.up()
  }
  await click("Move earlier")
  await expect(field("Start (s)")).toHaveValue("0")
  await expect(field("Source in (s)")).toHaveValue("1")
  await click("Undo edit")
  await expect(field("Start (s)")).toHaveValue("1")
  await dragClip(bars.last().locator('[data-trim="left"]'), 0.1)
  await expect(field("Source in (s)")).toHaveValue(/^1\.[23]/)
  await expect(field("Start (s)")).toHaveValue(
    await field("Source in (s)").inputValue()
  )
  const fixedWidth = (await bars.first().boundingBox()).width
  await dragClip(bars.last(), -0.05)
  await expect(field("Start (s)")).toHaveValue(/^1\.1/)
  await expect(field("Start (s)")).toBeEnabled()
  expect((await bars.first().boundingBox()).width).toBe(fixedWidth)
  await key("Meta+z")
  await expect(field("Start (s)")).toHaveValue(/^1\.[23]/)
  await key("Meta+Shift+z")
  await expect(field("Start (s)")).toHaveValue(/^1\.1/)
  await changeField("Start (s)", "1.125")
  await chooseNative(editor.getByTitle("Add at playhead"), "title")
  await expect(bars).toHaveCount(3)
  // Pin a repeating frame boundary even if the player is still seeking when
  // the title is inserted. Transform must stay active on that exact frame.
  const movedTitle = (await field("Start (s)").inputValue()) !== "1.166667"
  if (movedTitle) await changeField("Start (s)", "1.166667")
  await changeField("Text", "Kyoto at dawn")
  await changeField("Duration (s)", "1.5")
  await changeField("Y (px)", "80")
  await expect(editor.locator(".track-lane")).toHaveCount(2)
  await expect.poll(() => playerDuration(assembly)).toBeCloseTo(2.825, 1)
  await dragClip(editor.locator(".monitor"), 0.05)
  await expect(field("X (px)")).toHaveValue("0")
  await expect.poll(() => assembly.evaluate((el) => el.paused)).toBe(true)
  await click("Transform")
  const frameBox = editor.locator(".frame-box")
  await expect(frameBox).toBeVisible()
  await shot("timeline-transform")
  await dragClip(frameBox, 0.05, true)
  await expect(field("X (px)")).toHaveValue("0")
  await dragClip(handles.last(), -0.04)
  await expect(field("Scale (%)")).not.toHaveValue("100")
  await expect(field("Scale (%)")).toBeEnabled()
  await click("Undo edit")
  await expect(field("Scale (%)")).toHaveValue("100")
  await expect(frameBox).toBeVisible()
  await dragClip(frameBox, 0.05)
  await expect(field("X (px)")).not.toHaveValue("0")
  await expect(field("X (px)")).toBeEnabled()
  await click("Undo edit")
  await expect(field("X (px)")).toHaveValue("0")
  await expect.poll(() => playerDuration(assembly)).toBeCloseTo(2.825, 1)
  await expect(frameBox).toBeVisible()
  await key("Escape")
  await expect(frameBox).toHaveCount(0)
  await shot("timeline-dark")
  await click("Zoom in")
  await click("Fit")
  await size(940, 620)
  await expect(editor.getByLabel("Zoom in")).toBeInViewport({ ratio: 1 })
  await timeline.hover()
  await shot("timeline-dark-small")
  await checkTrackScroll("dark")
  await size(1340, 860)
  await click("Done")
  await expect(entry).toHaveText("Keep my review draft")
  if (process.env.CHOP_RENDER_TEST) {
    await click("Export")
    await expect(p.locator(".receipt")).toContainText("Exported", {
      timeout: 90000,
    })
    const duration = execFileSync("ffprobe", [
      "-v",
      "error",
      "-show_entries",
      "format=duration",
      "-of",
      "csv=p=0",
      join(profile, "export.mp4"),
    ])
    expect(Number(duration)).toBeCloseTo(2.825, 1)
  }
  await toggleTheme()
  await size(940, 620)
  await key("Meta+Shift+e")
  await expect(bars).toHaveCount(3)
  await expect(inspector).toHaveAttribute(
    "aria-valuenow",
    String(widthBefore + 25)
  )
  await expect(timeline).toHaveAttribute(
    "aria-valuenow",
    String(heightBefore + 40)
  )
  await inspector.dblclick()
  await timeline.dblclick()
  await expect(inspector).toHaveAttribute("aria-valuenow", "222")
  await expect(timeline).toHaveAttribute("aria-valuenow", "225")
  await bars.first().click()
  await expect(field("Text")).toHaveValue("Kyoto at dawn")
  await expect(editor.getByText("Reset frame")).toBeInViewport({ ratio: 1 })
  await inspector.hover()
  await shot("timeline-light-small")
  await checkTrackScroll("light")
  await field("Text").fill("discard me")
  await key("Escape")
  await expect(field("Text")).toHaveValue("Kyoto at dawn")
  await key("Backspace")
  await expect(bars).toHaveCount(2)
  await key("Meta+z")
  await expect(bars).toHaveCount(3)
  await click("Back")
  await expect(editor).toHaveCount(0)
  await size(1340, 860)
  await toggleTheme()
  await timelineMenu()
  const edits = movedTitle ? 9 : 8
  for (let i = 0; i < edits; i++) {
    await click("Undo edit")
    await expect(editor.getByTitle("Add at playhead")).toBeEnabled()
  }
  await expect(bars).toHaveCount(1)
  await expect.poll(() => playerDuration(assembly)).toBe(3)
  await key("Escape")
  await expect(editor).toHaveCount(0)
  await entry.click()
  await clear()
  console.log(
    "Passed manual timeline editing, keyboard, preview, draft and history"
  )
  await p.getByTitle("Kyoto.mp4", { exact: true }).last().click()
  await p.locator(".source-screen video").waitFor()
  await shot("review")
  const player = p.locator(".source-screen video")
  await p.locator(".choices .thumb[aria-pressed=true]").focus()
  await key("Space")
  await expect
    .poll(() => player.evaluate((el) => el.currentTime))
    .toBeGreaterThan(0.1)
  await player.focus()
  await key("Space")
  await expect.poll(() => player.evaluate((el) => el.paused)).toBe(true)
  await click("Comment here")
  await expect(entry.locator(".time-token")).toContainText("Kyoto.mp4")
  await entry.locator(".time-token").click()
  await expect.poll(() => player.evaluate((el) => el.paused)).toBe(false)
  await player.evaluate((el) => el.pause())
  await clear()
  await p.getByRole("separator").press("ArrowRight")
  await expect(p.getByRole("separator")).toHaveAttribute("aria-valuenow", "45")
  await entry.click()
  await type("A shorter intro")
  await key("Shift+Enter")
  await type("with #film")
  await key("Enter")
  await expect(entry).toContainText("#WarmFilm")
  await styleToken.hover()
  await expect(hoverCard).toBeInViewport({ ratio: 1 })
  expect((await hoverCard.boundingBox()).y).toBeLessThan(
    (await styleToken.boundingBox()).y
  )
  await key("Enter")
  await expect(hoverCard).toHaveCount(0)
  await expect(p.locator(".messages .answer .reply")).toHaveCount(2)
  await entry.click()
  await type("Keep this draft")
  await command("rename video")
  await expect(p.getByLabel("Video name")).toBeFocused()
  await p.getByLabel("Video name").fill("Japan reel")
  await p.getByLabel("Video name").press("Enter")
  await key("Meta+Shift+k")
  await click("New project")
  await expect(p.getByLabel("Project name")).toHaveValue("New project")
  expect(
    await p
      .getByLabel("Project name")
      .evaluate((el) => el.selectionEnd - el.selectionStart)
  ).toBe(11)
  await key("Escape")
  await expect(p.getByLabel("Project name")).toHaveCount(0)
  await click("New project")
  await p.getByLabel("Project name").fill("Temporary")
  await p.getByLabel("Project name").press("Enter")
  // Editing changes only selection, never the label's type or position.
  const nameMetrics = (element) =>
    element.evaluate((el) => {
      const style = getComputedStyle(el)
      const { x, y, width, height } = el.getBoundingClientRect()
      return [style.font, style.letterSpacing, x, y, width, height]
    })
  const renameInPlace = async (root, label, name) => {
    await expect(root.locator(label)).toHaveText(name)
    await root.locator(".project-more").click({ trial: true })
    const metrics = await nameMetrics(root.locator(label))
    await chooseNative(root.locator(".project-more"), "rename")
    const field = root.getByLabel("Project name")
    await expect(field).toBeFocused()
    await expect(field).toHaveValue(name)
    expect(
      await field.evaluate((el) => [el.selectionStart, el.selectionEnd])
    ).toEqual([0, name.length])
    expect(await nameMetrics(field)).toEqual(metrics)
    await expect(field).toHaveCSS("background-color", "rgba(0, 0, 0, 0)")
    await expect(field).toHaveCSS("box-shadow", "none")
    await expect(field).toHaveCSS("outline-style", "none")
  }
  // Measure the heading after the Library entrance animation has finished.
  await expect(p.locator(".library .breadcrumb")).toBeVisible()
  await expect(p.locator(".library")).toHaveCSS("transform", "none")
  await renameInPlace(p.locator(".library-heading"), "h1 > span", "Temporary")
  const projectPage = await p.locator(".library").elementHandle()
  await shot("rename-heading")
  await p.getByLabel("Project name").fill("Test rename")
  await p.getByLabel("Project name").press("Enter")
  await expect(p.locator(".library-heading")).toContainText("Test rename")
  // The folder should retain scroll and focus state instead of remounting.
  expect(await projectPage.evaluate((el) => el.isConnected)).toBe(true)
  // A blank new video has a destination even before it has a saved draft.
  await chooseNative(p.locator("aside .project-more"), "new")
  await chooseNative(p.getByLabel("Destination project"), "rename", {
    button: "right",
  })
  await expect(p.locator("header .inline-name")).toBeFocused()
  await type("Updated")
  await key("Enter")
  await expect(p.getByLabel("Destination project")).toHaveText("Updated")
  await click("Back")
  await expect(p.locator(".library-heading")).toContainText("Updated")
  await p.locator(".breadcrumb").click()
  await chooseNative(p.locator(".folders .project-more"), "rename")
  await expect(p.locator(".folders .inline-name")).toBeFocused()
  await expect(p.locator(".breadcrumb")).toHaveCount(0)
  await shot("rename-card")
  await type("Discard this")
  await key("Escape")
  await expect(p.locator(".folders .project-row")).toContainText("Updated")
  await chooseNative(p.locator(".folders .project-row"), "trash", {
    button: "right",
  })
  await expect(p.locator(".remove-confirmation")).toBeVisible()
  await shot("confirm-trash")
  await key("Escape")
  await expect(p.locator(".remove-confirmation")).toHaveCount(0)
  await chooseNative(p.locator("aside .project-more"), "trash")
  await click("Move to Trash")
  await expect(p.locator(".folders .project-row")).toHaveCount(0)
  await chooseNative(p.locator(".item .more"), "rename")
  await expect
    .poll(() =>
      p
        .getByLabel("Rename video")
        .evaluate((el) => el.selectionEnd - el.selectionStart)
    )
    .toBe(10)
  await type("Renamed")
  await key("Enter")
  await expect(p.locator(".item")).toContainText("Renamed")
  await chooseNative(p.locator(".nav-video"), "rename", { button: "right" })
  await p.getByLabel("Rename video").fill("Japan reel")
  await key("Enter")
  await expect(p.locator(".item")).toContainText("Japan reel")
  await chooseNative(p.locator(".item"), "trash", { button: "right" })
  await click("Move to Trash")
  await expect(p.getByRole("alert")).toContainText("unsent message")
  await click("Dismiss")
  await expect(p.locator(".item")).toHaveCount(1)
  await click("New project")
  await p.getByLabel("Project name").fill("Japan")
  await p.getByLabel("Project name").press("Enter")
  await p.locator(".breadcrumb").click()
  await chooseNative(p.locator(".item .more"), "move:Japan")
  await expect(p.locator(".video-row")).toContainText("Japan")
  await search.fill("unrelated")
  await click("Clear search")
  await p
    .locator("aside")
    .getByRole("button", { name: "Japan", exact: true })
    .click()
  await shot("library")
  await p.locator(".item button").first().click()
  await expect(entry).toHaveText("Keep this draft")
  const sidebarProject = p.locator("aside .project-row")
  await renameInPlace(sidebarProject, "button > span:not(.selection)", "Japan")
  await shot("rename-sidebar")
  await type("Kyoto")
  await key("Enter")
  await expect(sidebarProject).toContainText("Kyoto")
  await expect(p.locator(".window-title")).toContainText("Kyoto")
  await expect(entry).toHaveText("Keep this draft")
  await chooseNative(sidebarProject, "rename", { button: "right" })
  await expect(sidebarProject.getByLabel("Project name")).toBeFocused()
  await type("Japan")
  await entry.click()
  await expect(p.locator(".window-title")).toContainText("Japan")
  await expect(entry).toHaveText("Keep this draft")
  await size(940, 620)
  // Leave the draft in place while switching between a combined anchored
  // menu and individual pickers. Exercise the minimum split with all tools.
  await expect(combined).toBeVisible()
  const split = p.getByRole("separator", { name: "Resize conversation" })
  for (let i = 0; i < 3; i++) await split.press("ArrowLeft")
  await expect(split).toHaveAttribute("aria-valuenow", "30")
  await checkToolbar()
  await expect(p.locator(".agent-trigger:visible")).toHaveCount(0)
  await app.evaluate(() => {
    globalThis.menuPick = "agent:claude"
  })
  await expect(combined).toHaveAttribute(
    "data-command",
    "Change agent, model or reasoning effort"
  )
  await combined.press("Enter")
  await expect(combined).toHaveAccessibleName(/Claude Code/)
  await checkModelGroups()
  expect(await app.evaluate(() => globalThis.menuSections)).toEqual([
    "Agent",
    "Model",
    "Reasoning effort",
  ])
  expect(await app.evaluate(() => globalThis.menuChecked)).toEqual([
    "agent:codex",
    "model:",
    "effort:",
  ])
  await agentChoice("model:sonnet")
  await agentChoice("effort:medium")
  await expect(combined).toHaveAccessibleName(/Sonnet 5\.6.*Medium/)
  await expect(entry).toHaveText("Keep this draft")
  await shot("combined-dark")
  await size(1100, 680)
  await toggleTheme()
  await size(940, 620)
  await shot("combined-light")
  await size(1512, 948)
  await toggleTheme()
  for (let i = 0; i < 5; i++) await split.press("ArrowRight")
  await expect(p.locator(".agent-trigger:visible")).toHaveCount(3)
  await expect(p.locator("[data-control=model]")).toHaveText("Sonnet 5.6")
  await checkToolbar()
  await agentChoice("agent:codex")
  for (let i = 0; i < 2; i++) await split.press("ArrowLeft")
  await size(940, 620)
  await expect(combined).toBeVisible()
  await expect(entry).toHaveText("Keep this draft")
  await entry.click()
  await key("Meta+ArrowRight")
  await add()
  await key("Shift+Enter")
  await type("new line #")
  await expect(menu).toBeInViewport({ ratio: 1 })
  await expect(p.locator(".mini .send")).toBeInViewport({ ratio: 1 })
  await expect(combined).toHaveAccessibleName(/Codex.*fixture-model.*High/)
  await checkToolbar()
  await shot("compact")
  await key("Escape")
  await refHead.click()
  await expect(referenceLink).toBeFocused()
  await expect(referenceLink).toHaveCSS("box-shadow", "none")
  await shot("compact-entry")
  await paste("https://example.com/pacing", referenceLink)
  await expect(p.locator(".refcard textarea")).toBeFocused()
  await expect(p.locator(".bin-head").first()).toBeInViewport({ ratio: 1 })
  await expect(p.locator(".bin-head").last()).toBeInViewport({ ratio: 1 })
  await shot("compact-both")
  await click("Remove example.com")
  await size(1340, 860)
  await expect
    .poll(() =>
      p
        .locator(".surface")
        .evaluate((el) => Math.round(el.getBoundingClientRect().left))
    )
    .toBe(275)
  // Check intermediate frames as well as the final state. An instant jump
  // used to pass the visibility check while breaking the pane transition.
  await p.emulateMedia({ reducedMotion: "no-preference" })
  const sampleSidebar = () =>
    p.evaluate(async () => {
      const pane = document.querySelector(".surface")
      const start = performance.now(),
        positions = []
      document.querySelector('[aria-label="Toggle sidebar"]').click()
      do {
        await new Promise(requestAnimationFrame)
        positions.push(Math.round(pane.getBoundingClientRect().left))
      } while (performance.now() - start < 540)
      return positions
    })
  const closing = await sampleSidebar()
  expect(closing.at(-1)).toBe(5)
  expect(closing.some((x) => x > 8 && x < 272)).toBe(true)
  await expect(p.locator("aside")).toBeHidden()
  const opening = await sampleSidebar()
  expect(opening.at(-1)).toBe(275)
  expect(opening.some((x) => x > 8 && x < 272)).toBe(true)
  await p.emulateMedia({ reducedMotion: "reduce" })
  await key("Meta+\\")
  await expect(p.locator("aside")).toBeHidden()
  await key("Meta+\\")
  await expect(p.locator("aside")).toBeVisible()
  await p.emulateMedia({ reducedMotion: "no-preference" })
  console.log(
    "Passed playback, follow-up, project edit, search, draft restoration and sidebar"
  )
  await p.reload()
  await p
    .locator("aside")
    .getByRole("button", { name: "Japan reel", exact: true })
    .click()

  await expect.poll(() => playerDuration(assembly)).toBe(3)
  await expect(p.locator(".messages .answer .reply")).toHaveCount(2)
  await expect(entry).toContainText("Keep this draft")
  await expect(p.locator(".bins")).toContainText("Kyoto.mp4")
  await key("Meta+n")
  await expect(p.locator(".homebox")).toBeVisible()
  await expect(p.getByLabel("Destination project")).toHaveText("No project")
  await entry.click()
  await type("Another Japan video")
  await paste("https://example.com/clip", referenceLink)
  await p.locator("textarea").fill("Match the opening shot")
  await p.locator(".send").click()
  await expect(p.locator(".messages")).toContainText("Match the opening shot")
  await expect(p.locator(".preview .blank")).toBeHidden()
  await expect(p.locator(".messages .answer .reply")).toHaveCount(1)
  await command("Japan reel")
  await p.keyboard.down("Control")
  await key("Tab")
  await expect(chosen).toContainText("Another Japan video")
  await shot("switcher-videos")
  await key("Escape")
  await p.keyboard.up("Control")
  await expect(entry).toContainText("Keep this draft")
  await key("Control+Tab")
  await expect(p.getByLabel("Video name")).toHaveValue("Another Japan video")
  await key("Meta+[")
  await expect(entry).toContainText("Keep this draft")
  await key("Control+Tab")
  await expect(p.getByLabel("Video name")).toHaveValue("Another Japan video")
  await p
    .locator("aside")
    .getByRole("button", { name: "Japan", exact: true })
    .click()
  await expect(p.locator(".item")).toHaveCount(1)
  await expect(p.locator(".item")).toContainText("Japan reel")
  await p.locator(".breadcrumb").click()
  await expect(p.locator(".item")).toHaveCount(2)
  await expect(
    p.locator(".video-row").filter({ hasText: "Japan reel" })
  ).toContainText("Japan · 0:03")
  await expect(p.locator(".project-count").first()).toHaveText("1")
  await p.locator(".item").first().hover()
  await shot("all-projects")
  await key("Meta+Shift+k")
  await search.focused()
  await search.fill("Japan")
  await shot("library-search-results")
  await clear()
  const recent = p.locator(".nav-video").filter({ hasText: "Japan reel" })
  await expect(recent.locator(".video-state")).toHaveCount(0)
  await expect(recent.locator(".archive-action")).toBeVisible()
  await recent.getByTitle("More actions").hover()
  const rowBounds = await recent.boundingBox()
  const moreBounds = await recent.getByTitle("More actions").boundingBox()
  expect(
    rowBounds.y + rowBounds.height - moreBounds.y - moreBounds.height
  ).toBeGreaterThanOrEqual(4)
  await shot("video-actions")
  await recent.locator(".video-row").hover()
  await p.mouse.down()
  try {
    await expect
      .poll(async () => (await recent.boundingBox()).width / rowBounds.width)
      .toBeCloseTo(0.965, 2)
    const pressed = await recent.getByTitle("More actions").boundingBox()
    expect(pressed.width / moreBounds.width).toBeCloseTo(0.965, 2)
    expect(
      (await recent.locator(".video-row").boundingBox()).width / rowBounds.width
    ).toBeCloseTo(0.965, 2)
    await shot("pressed-video")
  } finally {
    await p.mouse.move(2, 2)
    await p.mouse.up()
  }
  await expect
    .poll(async () => (await recent.boundingBox()).width)
    .toBeCloseTo(rowBounds.width)
  await recent.locator(".archive-action").click()
  await expect(
    p.locator(".video-row").filter({ hasText: "Japan reel" })
  ).toHaveCount(0)
  await click("Archive")
  await checkSearch("Search archive")
  const disclosure = p.locator(".archive-toggle")
  await expect(disclosure).toHaveAttribute("aria-expanded", "false")
  await disclosure.press("Enter")
  await expect(p.locator(".sidebar-archive .video-row")).toContainText(
    "Japan reel"
  )
  await expect(p.locator(".sidebar-archive .archive-action")).toHaveAttribute(
    "title",
    "Restore from Archive"
  )
  await disclosure.press("Space")
  await expect(p.locator(".sidebar-archive")).toHaveCount(0)
  await expect(p.locator(".item")).toHaveCount(1)
  await shot("archive")
  await p.locator(".item .archive-action").click()
  await expect(
    p.locator(".video-row").filter({ hasText: "Japan reel" })
  ).toHaveCount(1)
  await p.locator(".breadcrumb").click()
  await expect(
    p.locator("aside h3").filter({ hasText: /^Recent$/ })
  ).toBeVisible({ timeout: 8000 })
  // A second video can reuse a managed clip with the original no longer available.
  const bytes = readFileSync(sample)
  unlinkSync(sample)
  await p
    .locator("aside")
    .getByRole("button", { name: "Japan", exact: true })
    .click()
  await p.locator(".project-shelf").click()
  await expect(p.locator(".pool-cell")).toHaveCount(1)
  await shot("project-media")
  await click("Close media")
  await p.locator("header .window-action").click()
  await expect(entry).toHaveText("")
  await type("Second edit ")
  await click("Project media")
  await p
    .locator(".pool")
    .getByRole("button", { name: "Kyoto.mp4", exact: true })
    .click()
  await click("Add to Media")
  await expect(p.locator(".bins")).toContainText("Kyoto.mp4")
  await shot("project")
  await p.locator(".send").click()

  await expect.poll(() => playerDuration(assembly)).toBe(3)
  await expect(p.locator(".messages .answer .reply")).toHaveCount(1)
  await entry.click()
  await click("Project media")
  await p
    .locator(".pool")
    .getByRole("button", { name: "Kyoto.mp4", exact: true })
    .click()
  await click("Add to Media")
  await expect(p.locator(".bins")).toContainText("Kyoto.mp4")
  await p.locator(".send").click()
  await expect.poll(() => playerDuration(assembly)).toBe(3)
  await expect(p.locator(".messages .answer .reply")).toHaveCount(2)
  await assembly.evaluate((el) => el.seek(2.2))
  await expect
    .poll(() => assembly.evaluate((el) => el.currentTime))
    .toBeCloseTo(2.2, 1)
  const root = join(profile, "Test Library", "Projects")
  const japan = join(
    root,
    readdirSync(root).find((f) => f.startsWith("Japan "))
  )
  expect(readdirSync(join(japan, "Assets"))).toHaveLength(1)
  const dirs = readdirSync(join(japan, "Videos"))
  expect(dirs).toHaveLength(2)
  const videoDir = join(
    japan,
    "Videos",
    dirs.find((f) => f.startsWith("Second edit"))
  )
  const index = join(videoDir, "index.html")
  expect(readFileSync(index, "utf8")).toContain('data-duration="3"')
  expect(
    readFileSync(join(videoDir, "conversation.jsonl"), "utf8")
      .trim()
      .split("\n")
  ).toHaveLength(4)
  expect(readFileSync(index, "utf8")).toContain(" muted playsinline")
  const edited = readFileSync(index, "utf8") + "<!-- external -->"
  writeFileSync(index, edited)
  await entry.click()
  await type("Retain the external edit")
  await key("Enter")
  await expect(p.locator(".messages .answer .reply")).toHaveCount(3)
  expect(readFileSync(index, "utf8")).toBe(edited)
  // Seed the original prototype format, including a pathless File stored in IndexedDB.
  await p.evaluate(async (data) => {
    const req = indexedDB.open("keyval-store")
    await new Promise((resolve) => (req.onsuccess = resolve))
    const tx = req.result.transaction("keyval", "readwrite")
    const store = tx.objectStore("keyval")
    store.delete("chop.migrated.v1")
    const file = new File([data], "Old.mp4", { type: "video/mp4" })
    store.put(
      [
        {
          id: crypto.randomUUID(),
          project: "Earlier",
          title: "Legacy video",
          time: 1,
          messages: [
            {
              text: "Test legacy",
              assets: [
                {
                  id: crypto.randomUUID(),
                  name: file.name,
                  file,
                  reference: false,
                  note: "",
                },
              ],
            },
          ],
        },
      ],
      "chop.videos"
    )
    await new Promise((resolve) => (tx.oncomplete = resolve))
    req.result.close()
  }, new Uint8Array(bytes))
  await p.reload()
  await p
    .locator("aside")
    .getByRole("button", { name: "Legacy video", exact: true })
    .click()
  await expect(p.locator(".source-screen video")).toBeVisible()
  await p.reload()
  await p
    .locator("aside")
    .getByRole("button", { name: "Earlier", exact: true })
    .click()
  await expect(p.locator(".item")).toHaveCount(1)
  expect(
    await p.evaluate(async () => {
      const req = indexedDB.open("keyval-store")
      await new Promise((resolve) => (req.onsuccess = resolve))
      const get = req.result
        .transaction("keyval")
        .objectStore("keyval")
        .get("chop.videos")
      await new Promise((resolve) => (get.onsuccess = resolve))
      return get.result[0].messages[0].assets[0].file.size
    })
  ).toBe(bytes.length)
  const { Projects } = await import("./projects.cjs")
  const reopened = (
    await new Projects(join(profile, "Test Library")).open()
  ).list()
  expect(reopened.warnings).toEqual([])
  expect(reopened.videos).toHaveLength(4)
  expect(
    reopened.videos.find((v) => v.title.startsWith("Second edit")).messages
  ).toHaveLength(6)
  console.log(
    "Passed shared projects, cut playback, external changes and legacy migration"
  )
  await p
    .locator("aside")
    .getByRole("button", { name: "Legacy video", exact: true })
    .click()
  await click("Send to Codex")
  const replies = p.locator(".messages .answer .reply")
  await expect(replies).toHaveCount(1)
  await key("Meta+n")
  await size(940, 620)
  await type("Retry and wait")
  await key("Enter")
  const retryStatus = p.locator(".turn .activity-title")
  await expect(retryStatus).toHaveText("Codex is busy · Retrying automatically")
  await expect(p.locator(".video-row.current")).toContainText("Retrying…")
  await shot("codex-retry-dark")
  await toggleTheme()
  await shot("codex-retry-light")
  await toggleTheme()
  await libraryTab.click()
  await click("Back")
  await expect(retryStatus).toHaveText("Codex is busy · Retrying automatically")
  await click("Stop")
  await expect(p.locator(".turn")).toContainText("Stopped")
  await expect(retryStatus).toHaveCount(0)
  // Queue first, then steer the still-running turn. Its reply must land
  // before the queued prompt and both must survive a renderer reload.
  await key("Meta+n")
  await type("Steering test")
  await key("Enter")
  const modePicker = p.locator(".mini .send-mode")
  async function checkModeAppearance() {
    await p.mouse.move(12, 12)
    const muted = await p
      .locator(".composer.mini")
      .evaluate((el) => getComputedStyle(el).color)
    await expect(modePicker).toHaveCSS("color", muted)
    await expect(modePicker).toHaveCSS("font-weight", "400")
    await checkToolbar()
  }
  await expect(modePicker).toHaveText("Steer")
  await checkModeAppearance()
  await checkIcons(
    '.mini :is([data-control="agent"], [data-control="model"], .send-mode) > svg',
    3,
    13,
    2
  )
  await preferences()
  await prefs("close")
  await expect(p.locator(".turn summary")).toContainText(
    "Adjust caption timing"
  )
  await p.locator(".turn summary").click()
  await expect(p.locator(".agent-plan")).toContainText(
    "Check the source footage"
  )
  await entry.click()
  await type("Try a rejected steer")
  await key("Enter")
  await expect(p.getByText(/Codex couldn’t take/)).toBeVisible()
  await expect(entry).toHaveText("Try a rejected steer")
  await expect(entry).toBeFocused()
  await expect(p.locator(".turn summary")).toBeVisible()
  await clear()
  await chooseNative(modePicker, "queue")
  await expect(modePicker).toHaveText("Queue")
  await click("Add media or references")
  await paste("https://example.com/next-turn", referenceLink)
  await entry.click()
  await type("Follow up on the edit")
  await key("Enter")
  await expect(p.locator(".queued-note")).toHaveText("Queued")
  await expect(entry).toHaveText("")
  await p.reload()
  await click("Steering test")
  await expect(p.locator(".queued-note")).toHaveCount(1)
  await expect(modePicker).toHaveText("Queue")
  await chooseNative(modePicker, "steer")
  await expect(modePicker).toHaveText("Steer")
  await p
    .locator("input[type=file]")
    .setInputFiles({ name: "Kyoto.mp4", mimeType: "video/mp4", buffer: bytes })
  const steerUrl = "https://example.com/current-turn"
  await paste(steerUrl, referenceLink)
  await entry.click()
  await type("Use this clip")
  await shot("steer-dark")
  await toggleTheme()
  await shot("steer-light")
  await checkModeAppearance()
  await toggleTheme()
  await entry.click()
  await key("Enter")
  await expect(replies).toHaveCount(3)
  await expect(replies.last()).toContainText("Resumed with codex")
  await expect(modePicker).toHaveCount(0)
  await expect(p.locator(".queued-note")).toHaveCount(0)
  const savedSteering = (
    await new Projects(join(profile, "Test Library")).open()
  )
    .list()
    .videos.find((v) => v.title === "Steering test")
  expect(savedSteering.messages.map((m) => m.role)).toEqual([
    "user",
    "assistant",
    "user",
    "assistant",
    "user",
    "assistant",
  ])
  expect(savedSteering.messages[1].text).toBe("I’ll adjust the captions.")
  expect(savedSteering.messages[2].text).toContain("Use this clip")
  expect(savedSteering.messages[2].assets[0].media).toMatch(/\.mp4$/)
  expect(savedSteering.messages[4].text).toBe("Follow up on the edit")
  const steered = await p.evaluate(
    (id) => window.chop.styleSuggestions(id),
    savedSteering.id
  )
  expect(steered[0].links).toEqual([steerUrl])
  // Claude takes messages mid-turn too. Queued ones can still be sent now,
  // edited or removed.
  await agentChoice("agent:claude")
  await entry.click()
  await type("Permission test")
  await key("Enter")
  await expect(p.locator(".turn summary")).toContainText(
    "Waiting for permission"
  )
  await expect(modePicker).toHaveText("Steer")
  await checkModeAppearance()
  await chooseNative(modePicker, "queue")
  await expect(modePicker).toHaveText("Queue")
  await entry.click()
  await type("After permission")
  await expect(p.locator(".mini .send")).toBeInViewport({ ratio: 1 })
  await shot("claude-queue")
  await click("Queue")
  const waiting = p.locator(".sent").filter({ has: p.locator(".queued") })
  await expect(waiting).toHaveCount(1)
  const queue = async (text) => {
    await entry.click()
    await type(text)
    await key("Enter")
    await expect(entry).toHaveText("")
  }
  await queue("Drop this one")
  await queue("Fix this one")
  await queue("Send this one")
  await expect(waiting).toHaveCount(4)
  await waiting.first().scrollIntoViewIfNeeded()
  await p.mouse.move(12, 12)
  await shot("queued-actions")
  await toggleTheme()
  await shot("queued-actions-light")
  await toggleTheme()
  const queuedAction = (text, name) =>
    waiting.filter({ hasText: text }).getByRole("button", { name }).click()
  await queuedAction("Drop this one", "Remove queued message")
  await expect(p.locator(".sent", { hasText: "Drop this one" })).toHaveCount(0)
  await entry.click()
  await type("Unsent thought")
  await queuedAction("Fix this one", "Edit")
  await expect(entry).toHaveText(/^Fix this one\s+Unsent thought$/)
  await expect(entry).toBeFocused()
  await clear()
  await queuedAction("Send this one", "Send now")
  await expect(waiting).toHaveCount(1)
  await expect(waiting).toContainText("After permission")
  // Command-Return does the opposite of the selected mode.
  await entry.click()
  await type("Straight in")
  await key("Meta+Enter")
  await expect(entry).toHaveText("")
  await expect(waiting).toHaveCount(1)
  await expect(p.locator(".sent > .sent-bubble").nth(-3)).toHaveText(
    "Send this one"
  )
  await expect(p.locator(".sent > .sent-bubble").nth(-2)).toHaveText(
    "Straight in"
  )
  await shot("queued-sent")
  await chooseNative(modePicker, "steer")
  await click("Allow for this thread")
  await expect(replies).toHaveCount(5)
  await expect(replies.last()).toContainText("Resumed with claude")
  await expect(replies.last().locator(".token-usage")).toHaveText(
    /6% of 5h limit.*30% of weekly limit/
  )
  await shot("claude-usage")
  await agentChoice("agent:codex")
  console.log(
    "Passed live steering, rejection, queue ordering, and restoration"
  )
  await size(1340, 860)
  await key("Meta+n")
  await type("What can you do?")
  await key("Enter")
  await expect(replies).toContainText(["Connected with codex"])
  await expect(replies.locator(".token-usage")).toContainText("12% context")
  await expect(replies.locator(".token-usage")).toContainText("22% of 5h limit")
  await shot("no-media")
  await replies.last().hover()
  await replies.last().getByRole("button", { name: "Save as style" }).click()
  await expect(p.getByLabel("Style instructions")).toHaveValue(/Connected/)
  await click("Close styles")
  const follow = async (text) => {
    await entry.click()
    await type(text)
    await key("Enter")
  }
  await agentChoice("model:fixture-model")
  await agentChoice("effort:high")
  await entry.click()
  const chatUrl = "https://example.com/watch?v=1&t=12"
  await paste(chatUrl)
  await expect(entry).toHaveText(chatUrl)
  await expect(p.locator(".refcard")).toHaveCount(0)
  await key("Enter")
  await expect(p.locator(".messages .chat-url")).toHaveAttribute(
    "href",
    chatUrl
  )
  expect(
    await p.evaluate(() => window.chop.openLink("javascript:alert(1)"))
  ).toBe(false)
  await expect(replies.last()).toContainText("Resumed with codex")
  await expect(replies.last()).toContainText("fixture-model high")
  await follow("Permission test")
  await expect(p.locator(".video-row.current")).toContainText("Needs approval")
  await expect(p.locator(".turn summary")).toContainText(
    "Waiting for permission"
  )
  await p.locator(".turn summary").click()
  await expect(p.locator(".activity-log")).toContainText("Inspecting media")
  await expect(p.locator(".activity-log")).toContainText("Running FFmpeg")
  await expect(p.locator(".activity-log")).not.toContainText("token")
  await shot("approval")
  await click("Decline")
  await expect(replies).toHaveCount(3)
  await follow("Question test")
  await expect(p.locator(".video-row.current")).toContainText(
    "Question for you"
  )
  await p.getByLabel("Which style?").fill("Pop")
  await click("Continue")
  await expect(replies).toHaveCount(4)
  await follow("Make a title")
  await expect.poll(() => playerDuration(assembly)).toBe(4)
  await agentChoice("agent:claude")
  await agentChoice("model:sonnet")
  await agentChoice("effort:medium")
  await expect(p.locator(".handoff")).toContainText("Claude")
  await follow("Hello Claude")
  await expect(replies.last()).toContainText("Connected with claude")
  await expect(replies.last()).toContainText("sonnet medium")
  await expect(replies.last()).toContainText("fixture-claude")
  await follow("Permission test")
  await expect(combined).toBeDisabled()
  await checkToolbar()
  await click("Allow once")
  await expect(replies.last()).toContainText("Resumed with claude")
  await follow("Partial cut")
  await expect(p.locator(".turn")).toContainText("incomplete")
  await expect.poll(() => playerDuration(assembly)).toBe(4)
  const settingsButton = p.getByTitle("Settings", { exact: true })
  await preferences()
  await prefs("visit", "Agents")
  expect((await prefs()).state.provider).toBe("codex")
  await prefs("set", "model", "gpt-5-mini")
  await expect.poll(async () => (await prefs()).state.model).toBe("gpt-5-mini")
  await prefs("close")
  await expect(p.locator("[data-control=model]")).toHaveText("Sonnet 5.6")
  await key("Meta+Shift+n")
  await expect(p.locator(".thread-empty")).toBeVisible()
  await expect(p.locator("[data-control=model]")).toHaveText("GPT-5 Mini")
  await key("Meta+[")
  await expect(p.locator("[data-control=model]")).toHaveText("Sonnet 5.6")
  await prefs("set", "model", "")
  await expect
    .poll(() => app.evaluate(() => globalThis.testState.model))
    .toBe("")
  await follow("Show early preview")
  await expect.poll(() => playerDuration(assembly)).toBe(5)
  // Replacing the preview's document must leave open settings alone.
  await preferences()
  await prefs("visit", "Shortcuts")
  await prefs("close")
  await click("Stop")
  await expect(p.locator(".turn")).toContainText("Stopped")
  await p.reload()
  await entry.waitFor()
  await expect.poll(() => prefs()).toBeNull()
  await key("Meta+Shift+k")
  const titlePoster = p
    .locator(".item")
    .filter({ hasText: "What can you do?" })
    .locator(".thumb img")
  await expect
    .poll(() => titlePoster.evaluate((img) => img.naturalWidth), {
      timeout: 10000,
    })
    .toBeGreaterThan(50)
  const green = await titlePoster.evaluate((img) => {
    const context = document.createElement("canvas").getContext("2d")
    // Sample the teal background away from the black title in the center.
    context.drawImage(img, 0, 0, 16, 9)
    return context.getImageData(2, 2, 1, 1).data[1]
  })
  expect(green).toBeGreaterThan(150)
  await shot("generated-poster")
  await p
    .locator("aside")
    .getByRole("button", { name: "What can you do?", exact: true })
    .click()
  await expect(replies).toHaveCount(7)
  await expect.poll(() => playerDuration(assembly)).toBe(5)
  await settingsButton.click()
  await expect.poll(async () => (await prefs())?.page).toBe("General")
  await prefs("close")
  await key("Meta+,")
  await expect.poll(async () => (await prefs())?.page).toBe("General")
  await prefs("close")
  console.log(
    "Passed text-only chat, provider switch, approval, interruption, resumption and reload"
  )
  await key("Meta+n")
  await expect(p.getByLabel("Destination project")).toHaveText("No project")
  await chooseNative(p.getByLabel("Destination project"), "move:Earlier")
  await paste("https://example.com/visual", referenceLink)
  await p.locator("textarea").fill("Use short amber captions")
  await click("Save as style")
  await p.getByLabel("Style name").fill("AmberCaps")
  await expect(p.getByLabel("Category")).toHaveCount(0)
  await expect(
    p.getByLabel("Show in the # picker only in Earlier")
  ).not.toBeChecked()
  await p.getByLabel("Show in the # picker only in Earlier").check()
  await p
    .locator(".stylebook input[type=file]")
    .setInputFiles({ name: "sample.mp4", mimeType: "video/mp4", buffer: bytes })
  await chooseNative(p.getByLabel("Style preview"), "asset:0")
  await expect(p.getByLabel("Style preview")).toContainText("sample.mp4")
  await shot("create-style")
  await click("Save and use")
  await expect(entry).toContainText("#AmberCaps")
  await entry.click()
  await clear()
  await click("Remove example.com")
  await expect(p.locator(".refcard")).toHaveCount(0)
  await p.reload()
  await entry.waitFor()
  await expect(p.locator(".refcard")).toHaveCount(0)
  await expect(entry).toHaveText("")
  await type("Use #amb")
  await expect(menu.getByRole("option")).toHaveCount(0)
  await key("Escape")
  await clear()
  await chooseNative(p.getByLabel("Destination project"), "move:Earlier")
  await entry.click()
  await type("Use #amb")
  await expect(menu.getByRole("option")).toHaveCount(1)
  await key("Enter")
  await expect(entry).toContainText("#AmberCaps")
  await key("Enter")
  await expect(replies).toHaveCount(1)
  const saved = (await p.evaluate(() => window.chop.open())).videos.find((v) =>
    v.title.includes("AmberCaps")
  )
  expect(saved.messages[0].assets[0].styleFiles).toHaveLength(1)
  expect(saved.messages[0].assets[0].instructions).toContain("amber captions")
  await key("Meta+Shift+k")
  await click("Style library")
  await expect(p.locator(".style-browser .catalog")).toContainText("AmberCaps")
  // Keep tab widths stable and use the Mac system font without faux bold.
  const styleTabs = p.getByRole("group", { name: "Style library views" })
  for (const name of ["My styles", "Community"]) {
    const tab = styleTabs.getByRole("button", { name })
    await expect(tab).toHaveCSS("font-synthesis-weight", "none")
    await expect(tab).toHaveCSS("font-weight", "500")
  }
  await expect
    .poll(() =>
      p
        .locator(".catalog article[data-style=AmberCaps] video")
        .evaluate((el) => el.videoWidth)
    )
    .toBe(640)
  await expect(p.locator('[data-style="WarmFilm"] .style-cover')).toHaveCount(0)
  await shot("styles")
  await size(940, 620)
  await toggleTheme()
  await shot("styles-small")
  // Hold the lazy import so the first frame is observable even on a warm disk.
  await app.evaluate(({ session }) => {
    session.defaultSession.webRequest.onBeforeRequest(
      { urls: ["file:///*/assets/Community-*.js"] },
      (_, resume) => {
        globalThis.resumeCommunity = () => resume({})
      }
    )
  })
  await p.locator(".style-browser").evaluate(async (pane) => {
    await Promise.all(
      pane.getAnimations().map((animation) => animation.finished)
    )
  })
  const tabPosition = await styleTabs.boundingBox()
  const communityTab = styleTabs.getByRole("button", { name: "Community" })
  await communityTab.press("Enter")
  await expect(communityTab).toHaveAttribute("aria-pressed", "true")
  await expect(p.locator(".community")).toHaveCount(0)
  expect(await styleTabs.boundingBox()).toEqual(tabPosition)
  await shot("styles-loading")
  await expect
    .poll(() => app.evaluate(() => !!globalThis.resumeCommunity))
    .toBe(true)
  await styleTabs.getByRole("button", { name: "My styles" }).press("Space")
  await expect(p.locator(".style-scope")).toBeVisible()
  await app.evaluate(({ session }) => {
    session.defaultSession.webRequest.onBeforeRequest(null)
    globalThis.resumeCommunity()
  })
  await chooseNative(p.locator(".style-scope"), "global")
  await expect(p.locator(".catalog article")).toHaveCount(3)
  await expect(p.locator(".catalog")).not.toContainText("Duplicate")
  await expect(p.locator(".catalog .style-more")).toHaveCount(3)
  await chooseNative(p.locator(".style-scope"), "p:Earlier")
  await expect(p.locator(".catalog article")).toHaveCount(1)
  await chooseNative(p.locator(".style-scope"), "all")
  await toggleTheme()
  await size(1340, 860)
  await search.fill("AmberCaps")
  const animated = p.getByRole("button", {
    name: "Edit AmberCaps",
    exact: true,
  })
  await animated.hover()
  if (
    !(await p.evaluate(
      () => matchMedia("(prefers-reduced-motion: reduce)").matches
    ))
  ) {
    await expect
      .poll(() =>
        animated
          .locator(".motion-demo")
          .evaluate((el) => el.muted && !el.paused)
      )
      .toBe(true)
    await p.mouse.move(1, 1)
    await expect(animated.locator(".motion-demo")).toHaveCount(0)
  }
  await click("Edit AmberCaps")
  await expect(
    p
      .locator(".stylebook")
      .evaluate((el) => getComputedStyle(el, "::backdrop").backdropFilter)
  ).resolves.toBe("none")
  await p.getByLabel("Style instructions").fill("New timing")
  await click("Save style")
  await expect(p.locator(".catalog")).toContainText("New timing")
  await expect(p.locator("article[data-style=AmberCaps] video")).toBeVisible()
  await click("Edit AmberCaps")
  await size(940, 620)
  const coverPicker = p.getByLabel("Style preview")
  await coverPicker.scrollIntoViewIfNeeded()
  await coverPicker.hover()
  await p.mouse.down()
  await expect(coverPicker).toHaveCSS("scale", "none")
  await shot("style-preview-pressed")
  await p.mouse.up()
  await chooseNative(coverPicker, "agent")
  await expect(coverPicker).toHaveAttribute("aria-expanded", "false")
  await shot("style-compact")
  await expect(
    p.getByRole("button", { name: "Save style", exact: true })
  ).toBeInViewport({ ratio: 1 })
  await click("Save style")
  await size(1340, 860)
  const cover = p.locator("article[data-style=AmberCaps] img")
  await expect.poll(() => cover.evaluate((el) => el.naturalWidth)).toBe(640)
  await shot("generated")
  await p.reload()
  await entry.waitFor()
  await click("Style library")
  await expect(cover).toBeVisible()
  await search.fill("AmberCaps")
  await click("Edit AmberCaps")
  await expect(p.getByLabel("Style preview")).toContainText(
    "Keep current preview"
  )
  await chooseNative(p.getByLabel("Style preview"), "none")
  await click("Save style")
  await expect(p.locator(".stylebook")).toHaveCount(0)
  await expect(
    p.locator("article[data-style=AmberCaps] .style-cover")
  ).toHaveCount(0)
  await key("Escape")
  if (process.env.CHOP_DOWNLOAD_TEST) {
    const { createServer } = await import("node:http")
    const server = createServer((req, res) => {
      res.writeHead(200, {
        "content-type": "video/mp4",
        "content-length": bytes.length,
      })
      res.end(bytes)
    })
    await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve))
    try {
      await key("Meta+n")
      await entry.click()
      const sourceUrl =
        "http://127.0.0.1:" + server.address().port + "/source.mp4"
      await click("Add media from link")
      await paste(sourceUrl, mediaLink)
      await expect(p.locator('[data-zone="media"] video')).toBeVisible({
        timeout: 20000,
      })
      await expect(p.locator(".send")).toBeEnabled()
      await p.locator(".send").click()
      await expect(p.locator(".source-screen video")).toBeVisible()
      await key("Meta+n")
      await paste(sourceUrl, referenceLink)
      await click("Download")
      await expect(p.locator(".refcard video")).toBeVisible({ timeout: 20000 })
      await p.locator(".refcard textarea").fill("Watch the pacing")
      await click("Save as style")
      await expect(p.locator(".style-source .source-url")).toHaveText(sourceUrl)
      await click("Close styles")
      await chooseNative(
        p.locator(".refcard").getByText("Reference", { exact: true }),
        "media"
      )
      await p.locator(".send").click()
      await expect(p.locator(".source-screen video")).toBeVisible()
      await p.locator(".sent-item").click()
      await expect(p.locator(".sent-inspector .chat-url")).toHaveAttribute(
        "href",
        sourceUrl
      )
      await key("Escape")
    } finally {
      server.close()
    }
  }
  console.log("Passed reusable style library and selected reference checks")
  await key("Meta+n")
  await key("Meta+,")
  await expect.poll(async () => (await prefs())?.page).toBe("General")
  await key("Meta+,")
  expect(app.windows()).toHaveLength(1)
  for (const theme of ["light", "dark"]) {
    await prefs("set", "theme", theme)
    await expect(p.locator("html")).toHaveAttribute("data-theme", theme)
  }
  await prefs("close")
  writeFileSync(sample, bytes)
  await add()
  await p.locator(".send").click()
  await expect(p.locator(".source-screen video")).toBeVisible()
  await expect(replies).toHaveCount(1)
  await follow("Nested media")
  await expect(p.getByText("Current cut", { exact: true })).toBeVisible()
  await expect
    .poll(() =>
      p
        .frames()
        .find(
          (f) => f.url().startsWith("chop:") && f.url().includes("index.html")
        )
        ?.evaluate(() => document.querySelector("video")?.videoWidth)
    )
    .toBe(640)
  // Check actual decoded frames. The HyperFrames clock can advance even
  // when a non-seekable video remains stuck at its first frame.
  const cutFrame = p
    .frames()
    .find((f) => f.url().startsWith("chop:") && f.url().includes("index.html"))
  await cutFrame.evaluate(() => {
    const v = document.querySelector("video")
    const capture = (_, frame) => {
      v.dataset.presented = String(frame.mediaTime)
      v.requestVideoFrameCallback(capture)
    }
    v.requestVideoFrameCallback(capture)
  })
  const presented = () =>
    cutFrame.evaluate(() =>
      Number(document.querySelector("video").dataset.presented)
    )
  const bar = p.getByRole("slider")
  for (const portion of [0.75, 0.25, 0.5]) {
    const rect = await bar.boundingBox()
    await p.mouse.click(rect.x + rect.width * portion, rect.y + rect.height / 2)
    await expect
      .poll(async () => Math.abs((await presented()) - 3 * portion))
      .toBeLessThan(0.09)
  }
  await assembly.evaluate((el) => el.play())
  await expect.poll(presented).toBeGreaterThan(1.85)
  await assembly.evaluate((el) => el.pause())
  console.log("Passed forward and backward scrubs and resumed video frames")
  console.log(
    "Passed model dispatch, pane controls, original-only mode and nested media"
  )
  await key("Meta+Shift+k")
  await click("New project")
  await p.getByLabel("Project name").fill("Weekly reels")
  await p.getByLabel("Project name").press("Enter")
  await size(940, 620)
  for (const theme of ["dark", "light"]) {
    if (theme === "light") await command("light mode")
    await expect(p.locator("html")).toHaveAttribute("data-theme", theme)
    await checkSearch("Search this project")
    await checkIcons(".library-heading h1 > svg", 1, 17, 2.5)
    await shot("project-search-" + theme)
    await p.locator(".project-shelf").click()
    await expect(p.locator(".pool-empty")).toBeVisible()
    await search.focused()
    await checkSearch("Search media")
    await checkIcons(".pool-crumb + svg", 1, 17, 2.5)
    await shot("media-search-" + theme)
    await search.fill("missing")
    await key("Meta+k")
    await key("Escape")
    await search.value("missing")
    await search.focused()
    await checkSearch("Search media")
    await search.clear()
    await search.focused()
    if (theme === "dark") await key("Escape")
  }
  await command("dark mode")
  await size(1340, 860)
  await checkSearch("Search media")
  console.log("Passed search and focus restoration in project media")
  const upload = p.locator(".pool input[type=file]")
  await upload.setInputFiles([
    { name: "Intro clip.mp4", mimeType: "video/mp4", buffer: bytes },
    { name: "Duplicate.mp4", mimeType: "video/mp4", buffer: bytes },
  ])
  await expect(p.locator(".pool-cell")).toHaveCount(1)
  const details = p.getByRole("dialog", { name: "Media details" })
  await chooseNative(p.locator("button.media-details"), "edit")
  await expect(details.getByLabel("Name")).toHaveValue("Intro clip.mp4")
  await expect(details.getByLabel("Project")).toHaveValue("Weekly reels")
  await details.getByLabel("Name").fill("a/b")
  await expect(details.getByRole("button", { name: "Done" })).toBeDisabled()
  await key("Escape")
  await expect(details).toHaveCount(0)
  await click("Intro clip.mp4")
  await p.locator(".pool-footer").getByText("Remove", { exact: true }).click()
  await expect(p.locator(".pool-cell")).toHaveCount(0)
  await click("Undo removal")
  await chooseNative(p.locator(".pool-cell"), "move:Japan", { button: "right" })
  await expect(p.locator(".pool-cell")).toHaveCount(0)
  await upload.setInputFiles([
    { name: "Intro clip.mp4", mimeType: "video/mp4", buffer: bytes },
  ])
  await expect(p.locator(".pool-cell")).toHaveCount(1)
  await chooseNative(p.locator(".pool-cell"), "trash", { button: "right" })
  await expect(
    p.getByRole("button", { name: "Move to Trash", exact: true })
  ).toBeVisible()
  await key("Escape")
  await expect(p.locator(".pool-cell")).toHaveCount(1)
  await chooseNative(p.locator(".pool-cell"), "trash", { button: "right" })
  await click("Move to Trash")
  await expect(p.locator(".pool-cell")).toHaveCount(0)
  await upload.setInputFiles([
    { name: "Intro clip.mp4", mimeType: "video/mp4", buffer: bytes },
  ])
  await click("Preview Intro clip.mp4")
  await expect
    .poll(() => p.locator(".pool-player video").evaluate((el) => el.videoWidth))
    .toBe(640)
  await key("Escape")
  await checkSearch("Search media")
  await search.fill("unlisted")
  await expect(p.locator(".pool-empty")).toHaveText("No matching media")
  await search.fill("intro")
  await chooseNative(p.locator("button.media-details"), "edit")
  await details.getByRole("button", { name: "Done" }).click()
  await expect(details).toHaveCount(0)
  await click("Intro clip.mp4")
  await shot("selected-media")
  await p.locator(".pool-footer .solid").click()
  await expect(p.locator(".bins")).toContainText("Intro clip.mp4")
  await paste("https://example.com/captions", referenceLink)
  await p.locator(".refcard textarea").fill("Use the bouncing letters")
  await shot("project-note")
  await p.reload()
  await p
    .locator("aside")
    .getByRole("button", { name: "Weekly reels", exact: true })
    .click()
  await p.locator("header .window-action").click()
  await expect(p.locator(".bins")).toContainText("Intro clip.mp4")
  await expect(entry).toHaveText("")
  await expect(p.locator(".refcard textarea")).toHaveValue(
    "Use the bouncing letters"
  )
  await p.locator(".send").click()
  await expect(replies).toHaveCount(1)
  await click("Project media")
  await expect(p.locator(".pool-cell")).toHaveCount(1)
  await p.locator(".pool-tabs button").filter({ hasText: "This video" }).click()
  await expect(p.locator(".pool-cell")).toHaveCount(1)
  await click("Close media")
  await p.reload()
  await p
    .locator("aside")
    .getByRole("button", { name: "Weekly reels", exact: true })
    .click()
  await expect(p.locator(".project-shelf")).toContainText("1 shared file")
  await key("Meta+Shift+m")
  await expect(p.locator(".pool-cell")).toHaveCount(1)
  console.log(
    "Passed project creation, direct imports, deduplication, preview, search, reuse and reload"
  )
  await click("Close media")

  await expect(p.getByLabel("Project notes")).toHaveCount(0)
  await key("Meta+n")
  await expect(p.getByLabel("Destination project")).toContainText(
    "Weekly reels"
  )
  const duration = () => playerDuration(assembly)
  await add()
  await follow("Check #WarmFilm first")
  await expect(replies).toHaveCount(1)

  await expect.poll(duration).toBe(3)
  await p.getByRole("slider").focus()
  await key("ArrowRight")
  await key("i")
  await key("ArrowRight")
  await key("o")
  const previousFrame = await p.locator("iframe.composition").elementHandle()
  await chooseNative(slider, "trim", { button: "right" })
  await p.waitForFunction((el) => !el.isConnected, previousFrame)
  await expect.poll(duration).toBeCloseTo(2.9, 1)
  await chooseNative(p.locator(".video-options"), "variation")
  await expect(replies).toContainText("Independent copy")
  await expect.poll(duration).toBeCloseTo(2.9, 1)
  await chooseNative(p.locator(".video-options"), "episode")
  await expect(p.getByLabel("Episode format")).toHaveValue(/1920/)
  await expect(entry).toContainText("#WarmFilm")
  await expect(p.locator(".refcard")).toHaveCount(0)
  await entry.click()
  await type("Episode two")
  await expect(entry).toContainText("Episode two")
  await p.reload()
  await entry.waitFor()
  await key("Meta+Shift+k")
  await p.locator(".resume").filter({ hasText: "Episode two" }).click()
  await expect(p.getByLabel("Episode format")).toHaveValue(/1920/)
  await expect(entry).toContainText("Episode two")
  await shot("episode")
  await p.locator(".send").click()
  await expect(replies).toHaveCount(1)
  await expect(p.locator(".sent-notes")).toContainText("1920")
  await follow("Make a title")
  await expect.poll(duration).toBe(4)
  await p.locator(".edit-caption").click()
  await shot("edit-caption")
  await expect(p.getByText("Save look", { exact: true })).toBeVisible()
  await click("Save look")
  await expect(p.getByLabel("Style instructions")).toHaveValue(/fontFamily/)
  await click("Close styles")
  await p.getByLabel("Caption", { exact: true }).fill("Luma")
  await key("Enter")
  await expect(p.locator(".edit-caption")).toContainText("Luma")
  await expect(p.getByRole("button", { name: "Compare" })).toHaveCount(0)
  console.log(
    "Passed cut, independent variation, episode drafts and editable text"
  )
  if (process.env.CHOP_SPEECH_TEST) {
    const wav = join(profile, "Speech.wav")
    const aiff = join(profile, "Speech.aiff")
    execFileSync("say", [
      "-o",
      aiff,
      "Our first hundred customers came from one post. Here is what we learned.",
    ])
    execFileSync("ffmpeg", [
      "-loglevel",
      "error",
      "-i",
      aiff,
      "-ar",
      "16000",
      wav,
    ])
    await key("Meta+n")
    await p.locator("input[type=file]").setInputFiles(wav)
    await follow("Find an opening")
    await expect(replies).toHaveCount(1)
    await expect(p.locator(".source-screen audio")).toBeVisible()
    await expect(
      p.getByRole("button", { name: "Transcribe locally" })
    ).toBeInViewport({ ratio: 1 })
    await click("Transcribe locally")
    await expect(p.locator(".speech")).toContainText(/customers/i, {
      timeout: 300000,
    })
    await size(940, 620)
    await checkSearch("Find a line")
    await shot("transcript")
    await command("search transcript")
    await search.focused()
    await search.fill("nothingmatches")
    await expect(p.locator(".speech .line")).toHaveCount(0)
    await checkSearch("Find a line")
    await search.clear()
    await p.locator(".speech summary").click()
    await p.locator(".speech summary").click()
    await command("light mode")
    await checkSearch("Find a line")
    await shot("transcript-light")
    await command("dark mode")
    await size(1340, 860)
    await p.locator(".speech .line button").nth(1).click()
    await expect(entry).toContainText("Speech.wav")
    await click("Edit by word")
    await p.locator(".word-list button").first().click()
    await p.locator(".word-list button").nth(3).click()
    await shot("speech-selection")
    await p
      .locator(".word-actions")
      .getByRole("button", { name: "Preview" })
      .click()
    await click("Append")
    await expect(p.locator(".open-timeline")).toBeVisible()
    await expect(entry).toContainText("Speech.wav")
    console.log(
      "Passed local transcription, attaching a quote and editing speech by word"
    )
  }
  // Portrait originals must leave room for the transcript and thumbnail strip.
  await key("Meta+n")
  await size(940, 620)
  const portrait = join(profile, "Portrait.mp4")
  execFileSync("ffmpeg", [
    "-loglevel",
    "error",
    "-f",
    "lavfi",
    "-i",
    "testsrc2=size=450x980:duration=1",
    "-f",
    "lavfi",
    "-i",
    "sine=duration=1",
    "-c:v",
    "libx264",
    "-c:a",
    "aac",
    portrait,
  ])
  const originals = [portrait, sample]
  for (let i = 0; i < 2; i++)
    await p.locator("input[type=file]").setInputFiles(originals)
  await expect(p.locator(".refcard")).toHaveCount(2)
  await follow("Browse originals")
  await expect(replies).toHaveCount(1)
  const transcribe = p.getByRole("button", { name: "Transcribe locally" })
  await expect(transcribe).toBeInViewport({ ratio: 1 })
  await expect(p.locator(".choices")).toBeInViewport({ ratio: 1 })
  await expect(p.locator(".choices .thumb")).toHaveCount(2)
  // Portrait media should crop around its center inside each thumbnail.
  for (const selector of [".choices .thumb", ".sent-art"]) {
    const video = p.locator(selector + " video").first()
    await expect
      .poll(() => video.evaluate((el) => el.videoHeight))
      .toBeGreaterThan(0)
    expect(
      await video.evaluate((el) => {
        const box = el.parentElement
        return (
          el.clientHeight === box.clientHeight &&
          el.clientWidth === box.clientWidth
        )
      })
    ).toBe(true)
  }
  await expect(p.locator("iframe.composition")).toHaveCount(0)
  const frameRect = await p.locator(".source-screen video").boundingBox()
  const transcribeRect = await transcribe.boundingBox()
  expect(transcribeRect.y + transcribeRect.height).toBeLessThanOrEqual(
    frameRect.y
  )
  expect(frameRect.y + frameRect.height).toBeLessThanOrEqual(
    (await p.locator(".choices").boundingBox()).y
  )
  await shot("portrait")
  await size(1340, 860)
  await chooseNative(p.locator(".video-options"), "move:Japan")
  await expect(p.locator(".video-row.current")).toContainText("Japan")
  await follow("Permission test")
  await expect(p.locator(".video-row.current")).toContainText(
    "Japan · Needs approval"
  )
  await shot("working")
  await click("Decline")
  await expect(replies).toHaveCount(2)
  await chooseNative(p.locator(".video-options"), "archive")
  await expect(
    p.locator(".video-row").filter({ hasText: "Browse originals" })
  ).toHaveCount(0)
  await p.reload()
  await entry.waitFor()
  await key("Meta+Shift+k")
  await click("Archive")
  await expect(p.locator(".item")).toContainText("Browse originals")
  await chooseNative(p.locator(".item .more"), "archive")
  await key("Meta+n")
  await entry.click()
  await type("Keep this prompt ")
  await click("Style library")
  await p
    .locator('[data-style="PopCaptions"] button')
    .filter({ hasText: "Use" })
    .click()
  await expect(entry).toContainText("Keep this prompt")
  await expect(entry).toContainText("#PopCaptions")
  console.log(
    "Passed portrait preview, repeat file selection, active project, persisted archive and gallery insertion"
  )
  // A large collection should remain navigable with the sidebar open.
  const { mkdirSync } = await import("node:fs")
  for (let i = 0; i < 150; i++) {
    const id = crypto.randomUUID()
    const path = join(profile, "Test Library", "Styles", id)
    mkdirSync(path, { recursive: true })
    const name = "SeriesCaptionWithAnExtraLongHandle" + i
    writeFileSync(
      join(path, "style.json"),
      JSON.stringify({
        id,
        name,
        ...(i === 0 ? { category: "Legacy" } : {}),
        assets: [],
      })
    )
    writeFileSync(
      join(path, "style.md"),
      "Use #ffcc77 for the speaker and show the topic in line " + i + "."
    )
  }
  await p.reload()
  await entry.waitFor()
  await size(940, 620)
  await p.getByRole("button", { name: "Style library", exact: true }).click()
  const gallery = p.locator(".style-browser")
  await expect(gallery.locator("article")).toHaveCount(154)
  await expect(gallery).not.toContainText("Legacy")
  await expect(gallery.getByRole("group", { name: "Categories" })).toHaveCount(
    0
  )
  await expect(
    gallery.evaluate((el) => el.scrollWidth <= el.clientWidth)
  ).resolves.toBe(true)
  await expect(searchField.getByRole("searchbox")).toHaveCSS(
    "box-shadow",
    "none"
  )
  expect(
    await gallery.locator(".style-card").evaluateAll((cards) => {
      const rect = (i) => cards[i].getBoundingClientRect()
      return (
        rect(0).top === rect(1).top &&
        rect(0).right < rect(1).left &&
        rect(2).top > rect(0).bottom
      )
    })
  ).toBe(true)
  await shot("many-styles")
  await expect(gallery).toHaveCSS("transform", "none")
  const beforeScroll = await searchField.boundingBox()
  const galleryResults = gallery.locator(".page-results")
  const fade = () =>
    galleryResults.evaluate((el) =>
      parseFloat(getComputedStyle(el).getPropertyValue("--scroll-fade-t"))
    )
  await expect.poll(fade).toBe(0)
  await galleryResults.evaluate((el) => el.scrollTo(0, 80))
  await expect.poll(fade).toBeGreaterThanOrEqual(30)
  await shot("styles-overlap")
  await checkSearch("Search styles")
  expect(await searchField.boundingBox()).toEqual(beforeScroll)
  await expect(gallery.locator(".style-heading")).toBeInViewport({ ratio: 1 })
  await expect(gallery.locator(".style-tabs")).toBeInViewport({ ratio: 1 })
  await command("search styles")
  await search.focused()
  await expect(searchField).toBeInViewport({ ratio: 1 })
  await checkSearch("Search styles")
  await search.fill("line 149.")
  await expect(gallery.locator("article")).toHaveCount(1)
  await expect.poll(fade).toBe(0)
  await gallery.getByRole("button", { name: "Use", exact: true }).click()
  await expect(entry).toContainText("#SeriesCaptionWithAnExtraLongHandle149")
  await entry.click()
  await key("Meta+ArrowRight")
  await type(" #Handle102")
  await expect(menu.getByRole("option")).toHaveCount(1)
  await key("Enter")
  await expect(entry).toContainText("#SeriesCaptionWithAnExtraLongHandle102")
  console.log(
    "Passed gallery search, prompt insertion and keyboard filtering across 154 styles"
  )

  await click("Style library")
  await search.fill("WarmFilm")
  await expect(p.locator(".catalog article")).toHaveCount(1)
  await chooseNative(p.locator(".catalog article"), "move:Japan", {
    button: "right",
  })
  await expect(p.locator(".style-actions")).toContainText("Japan")
  await chooseNative(p.locator(".style-more"), "trash")
  await click("Move to Trash")
  await expect(p.locator(".catalog article")).toHaveCount(0)
  await p.reload()
  await entry.waitFor()
  await click("Style library")
  await expect(p.locator('[data-style="WarmFilm"]')).toHaveCount(0)
  await key("Escape")
  await key("Meta+n")
  await size(940, 620)
  await expect(p.getByLabel("Destination project")).toHaveText("No project")
  await chooseNative(p.getByLabel("Destination project"), "create")
  await p.getByLabel("Project name").fill("Ink studio")
  await key("Enter")
  await expect(p.getByLabel("Destination project")).toHaveText("Ink studio")
  const teachingUrl = "https://example.com/marker-study"
  await paste(teachingUrl, referenceLink)
  await p
    .locator(".refcard textarea")
    .fill("Match the caption layout and color")
  const chooseSample = p.waitForEvent("filechooser")
  await click("Choose reference files")
  await (
    await chooseSample
  ).setFiles({
    name: "Handwritten reference.mp4",
    mimeType: "video/mp4",
    buffer: bytes,
  })
  await p.locator(".refcard textarea").last().fill("Keep the marker texture")
  await mediaAdd.click({ trial: true })
  await p.locator("input[type=file]").setInputFiles({
    name: "A very long filename for footage that should be shortened inside the conversation.mp4",
    mimeType: "video/mp4",
    buffer: bytes,
  })
  await follow("Learn a style")
  await expect(replies).toHaveCount(1)
  await expect(p.locator(".sent-file")).toHaveCount(3)
  await expect(p.locator(".sent")).toContainText(
    "Match the caption layout and color"
  )
  await expect(p.locator(".ideas-trigger b")).toHaveText("1")
  const inlineIdeas = p.locator(".inline-ideas")
  const reuseLabel = "Save as a reusable style"
  const styleSummary = "Handwritten captions with a soft ink edge"
  await expect(inlineIdeas.locator(".idea-copy > span")).toHaveText([
    reuseLabel,
    "Marker Notes",
    styleSummary,
  ])
  expect(
    await inlineIdeas
      .locator(".idea-label")
      .evaluate((el) => el.scrollWidth <= el.clientWidth)
  ).toBe(true)
  await expect(inlineIdeas.locator(".idea")).toBeInViewport({ ratio: 1 })
  await expect(p.locator("#style-ideas")).toHaveCount(0)
  await shot("sent-attachments")
  await click("Open suggestion for Marker Notes")
  await expect(p.getByLabel("Style instructions")).toHaveValue(/marker bleed/)
  await key("Escape")
  await expect(inlineIdeas.locator(".idea")).toBeInViewport({ ratio: 1 })
  await entry.click()
  await type("  Please match @handw")
  await key("Enter")
  await expect(entry.locator(".ref-token")).toHaveCount(1)
  await type("more closely")
  await key("Enter")
  await expect(replies).toHaveCount(2)
  const mention = p
    .locator(".chat-mention")
    .filter({ hasText: "Handwritten reference.mp4" })
  await expect(mention).toBeVisible()
  await mention.click()
  await expect(p.locator(".sent-inspector video")).toBeVisible()
  await key("Escape")
  await shot("linked-mention")
  await p.reload()
  await click("Learn a style")
  await expect(mention).toBeVisible()
  await entry.click()
  await type("Keep my draft")
  const ideas = p.getByRole("region", { name: "Suggested styles", exact: true })
  const transcript = p.locator(".messages")
  await expect
    .poll(() => transcript.evaluate((el) => el.scrollHeight - el.clientHeight))
    .toBeGreaterThan(80)
  await expect(transcript).not.toHaveCSS("mask-image", "none")
  const endGap = () =>
    transcript.evaluate(
      (el) => el.scrollHeight - el.scrollTop - el.clientHeight
    )
  const chat = p.locator(".chat")
  async function checkScrollEdges() {
    // Measure all edges in one frame while the sidebar can be sliding.
    await expect
      .poll(() =>
        chat.evaluate((el) => {
          const pane = el.getBoundingClientRect()
          const messages = el.querySelector(".messages")
          const scroller = messages.getBoundingClientRect()
          const column = el
            .querySelector(".message-list")
            .getBoundingClientRect()
          const composer = el.querySelector(".composer").getBoundingClientRect()
          return Math.max(
            Math.abs(scroller.left - pane.left),
            Math.abs(scroller.right - pane.right),
            Math.abs(column.left - composer.left),
            Math.abs(column.right - composer.right),
            messages.scrollWidth - messages.clientWidth
          )
        })
      )
      .toBeLessThan(1)
  }
  await expect(inlineIdeas.locator(".idea")).toBeInViewport({ ratio: 1 })
  await expect.poll(endGap).toBeLessThanOrEqual(1)
  await checkScrollEdges()
  // Exercise the non-overlay scrollbar layout even on a trackpad Mac.
  const gutter = await p.addStyleTag({
    content:
      ".messages { scrollbar-width: auto; } .messages::-webkit-scrollbar { width: 11px; }",
  })
  await expect
    .poll(() => transcript.evaluate((el) => el.offsetWidth - el.clientWidth))
    .toBe(11)
  await checkScrollEdges()
  await click("Hide preview")
  await size(1360, 620)
  await expect(chat.locator(".composer")).toHaveCSS("width", "790px")
  await expect.poll(endGap).toBeLessThanOrEqual(1)
  await checkScrollEdges()
  await gutter.evaluate((el) => el.remove())
  await checkScrollEdges()
  // Wheel input in the margin outside the centered column should scroll chat.
  const wide = await chat.boundingBox()
  await p.mouse.move(wide.x + wide.width - 36, wide.y + 140)
  await p.mouse.wheel(0, -90)
  await expect.poll(endGap).toBeGreaterThan(20)
  await shot("chat-scroll-edge")
  await transcript.evaluate((el) => (el.scrollTop = el.scrollHeight))
  await size(940, 620)
  await expect.poll(endGap).toBeLessThanOrEqual(1)
  await click("Show preview")
  // Wait for the sidebar to finish collapsing. While it slides, the narrower
  // transcript wraps differently and the pinned end follows the last line.
  await expect(p.locator("aside")).toBeHidden()
  await expect(inlineIdeas.locator(".idea")).toBeInViewport({ ratio: 1 })
  await expect.poll(endGap).toBeLessThanOrEqual(1)
  const position = () =>
    transcript.evaluate((el) => [
      el.scrollTop,
      el.clientHeight,
      el.firstElementChild.getBoundingClientRect().top,
    ])
  for (const where of [1, 0.97, 0.42]) {
    await transcript.evaluate(
      (el, where) =>
        (el.scrollTop = (el.scrollHeight - el.clientHeight) * where),
      where
    )
    await p.waitForTimeout(100)
    const before = await position()
    await click("Style suggestions")
    await expect(ideas).toBeVisible()
    await expect(
      ideas.getByRole("button", { name: /Review conversation/ })
    ).toHaveCount(1)
    await expect(
      ideas.getByRole("button", { name: /Reviewing agent/ })
    ).toHaveCount(1)
    await expect(ideas.getByLabel("Refresh suggestions")).toHaveCount(0)
    expect(await position()).toEqual(before)
    await key("Escape")
    await expect(ideas).toHaveCount(0)
    expect(await position()).toEqual(before)
  }
  await shot("chat-fade")
  await click("Style suggestions")
  await expect(ideas.getByRole("heading")).toHaveText("Styles for future edits")
  await expect(ideas.locator(".idea-copy > span")).toHaveText([
    "Marker Notes",
    styleSummary,
  ])
  await expect(ideas.locator(".idea")).toHaveAccessibleDescription(reuseLabel)
  await expect
    .poll(() => ideas.locator("img").evaluate((el) => el.naturalWidth))
    .toBeGreaterThan(0)
  await shot("suggestions-dark")
  await key("Escape")
  await toggleTheme()
  await expect(ideas).toHaveCount(0)
  await transcript.evaluate((el) => (el.scrollTop = el.scrollHeight))
  await shot("inline-suggestion-light")
  await click("Style suggestions")
  await shot("suggestions-light")
  await click("Review Marker Notes")
  await expect(p.getByLabel("Style instructions")).toHaveValue(/marker bleed/)
  await expect(p.locator(".style-source .source-url")).toHaveText(teachingUrl)
  await p.getByLabel("Show in the # picker only in Ink studio").check()
  await shot("review-suggestion")
  await click("Save style")
  await expect(entry).toHaveText("Keep my draft")
  await expect(ideas.locator(".idea")).toHaveCount(0)
  const marker = async () =>
    p.evaluate(async () =>
      (await window.chop.styles()).find((s) => s.name === "Marker-Notes")
    )
  const first = await marker()
  expect(first.project).toBe("Ink studio")
  expect(first.links).toEqual([teachingUrl])
  expect(first.assets.map((a) => a.mime)).toEqual(["image/jpeg"])
  await click("Close suggestions")
  await entry.click()
  await clear()
  await follow("Refine a style")
  await expect(replies).toHaveCount(3)
  await click("Style suggestions")
  await expect(inlineIdeas).toContainText("Suggested update")
  await expect(ideas).toContainText("Update Marker Notes")
  await expect(ideas.getByRole("heading")).toHaveText("Suggested styles")
  await click("Review Marker Notes")
  await p.locator(".old-style summary").click()
  await expect(p.locator(".old-style")).toContainText(first.detail)
  await expect(p.getByLabel("Style instructions")).toHaveValue(
    /below eye level/
  )
  expect((await marker()).detail).toBe(first.detail)
  await shot("review-update")
  await click("Update style")
  await expect(ideas.locator(".idea")).toHaveCount(0)
  expect((await marker()).id).toBe(first.id)
  expect((await marker()).detail).toContain("below eye level")
  await key("Meta+n")
  await expect(p.getByLabel("Destination project")).toHaveText("No project")
  await follow("Move Marker Notes")
  await expect(replies).toHaveCount(1)
  await click("Style suggestions")
  await expect(inlineIdeas).toContainText("Suggested update")
  await expect(ideas).toContainText("Update Marker Notes")
  await click("Review Marker Notes")
  await expect(p.locator(".proposal-scope")).toContainText("Ink studio")
  await expect(p.locator(".proposal-scope")).toContainText("All projects")
  expect((await marker()).project).toBe("Ink studio")
  await shot("review-move")
  await click("Update style")
  await expect(ideas.locator(".idea")).toHaveCount(0)
  expect((await marker()).project).toBeFalsy()
  await key("Meta+n")
  await entry.click()
  await type("Use #Marker-Notes on a new cut")
  await key("Enter")
  await expect(replies).toHaveCount(1)
  const styledMessage = await p.evaluate(
    async () =>
      (await window.chop.open()).videos.find((v) =>
        v.title.startsWith("Use #Marker-Notes")
      ).messages[0]
  )
  expect(styledMessage.assets[0].styleLinks).toEqual([teachingUrl])
  expect(styledMessage.assets[0].instructions).toContain("below eye level")
  expect(styledMessage.assets[0].styleFiles).toHaveLength(1)
  await p.locator(".chat-mention").click()
  await expect(p.locator(".sent-inspector .chat-url")).toHaveAttribute(
    "href",
    teachingUrl
  )
  await expect(p.locator(".sent-inspector")).toContainText("below eye level")
  await key("Escape")
  await click("Style suggestions")
  await expect(ideas.locator(".ideas-empty")).toBeVisible()
  await expect(
    ideas.getByRole("button", { name: /Review conversation|Refresh/ })
  ).toHaveCount(1)
  await shot("ideas-empty")
  await ideas.locator(".ideas-empty .review-thread").click()
  await expect(ideas.locator(".idea-status")).toHaveCount(0)
  await key("Meta+n")
  await follow("Rename Marker Notes")
  await expect(replies).toHaveCount(1)
  await click("Style suggestions")
  await click("Review Brush Notes")
  await expect(p.locator(".proposal-scope")).toContainText("Marker Notes")
  await click("Update style")
  await expect(ideas.locator(".idea")).toHaveCount(0)
  const renamed = () =>
    p.evaluate(async () =>
      (await window.chop.styles()).find((s) => s.name === "Brush-Notes")
    )
  expect((await renamed()).id).toEqual(first.id)
  expect((await renamed()).links).toEqual(first.links)
  await follow("Remove Brush Notes")
  await expect(replies).toHaveCount(2)
  await expect(inlineIdeas).toContainText("Suggested removal")
  await click("Style suggestions")
  await expect(ideas.getByRole("heading")).toHaveText("Suggested styles")
  await click("Review Brush Notes")
  await shot("review-removal")
  await ideas.getByRole("button", { name: "Cancel" }).click()
  expect((await renamed()).id).toEqual(first.id)
  await click("Review Brush Notes")
  await ideas.getByRole("button", { name: "Move to Trash" }).click()
  await expect(ideas.locator(".idea-confirm")).toHaveCount(0)
  expect(await renamed()).toBeUndefined()
  const afterRemoval = await new Projects(join(profile, "Test Library")).open()
  const originalEdit = [...afterRemoval.records.values()].find((r) =>
    r.video.title.startsWith("Use #Marker-Notes")
  )
  const applied = originalEdit.video.messages[0].assets[0]
  expect(applied.styleLinks).toEqual([teachingUrl])
  expect(applied.instructions).toContain("below eye level")
  expect(
    readFileSync(join(originalEdit.dir, applied.styleFiles[0].file)).length
  ).toBeGreaterThan(0)
  await key("Meta+n")
  await follow("Earlier conversation without suggestions")
  await expect(replies).toHaveCount(1)
  await click("Style suggestions")
  await ideas.locator(".ideas-empty .review-thread").click()
  await expect(ideas.locator(".idea")).toHaveCount(1)
  // The next review returns no new ideas. Don't clear a pending proposal
  // during the request, on completion, or when hiding the inline card.
  await ideas.locator(".review-thread").click()
  await expect(ideas.locator(".idea-status")).toHaveCount(0)
  await expect(ideas.locator(".idea")).toHaveCount(1)
  await click("Close suggestions")
  await click("Hide suggestion for Marker Notes")
  await expect(inlineIdeas).toHaveCount(0)
  await click("Style suggestions")
  await expect(ideas.locator(".idea")).toHaveCount(1)
  await click("Dismiss Marker Notes")
  await expect(ideas.locator(".idea")).toHaveCount(0)
  await expect(inlineIdeas).toHaveCount(0)
  await key("Escape")
  await key("Meta+n")
  if (await p.locator("aside").isHidden()) await key("Meta+\\")
  await click("Earlier conversation without suggestions")
  await click("Style suggestions")
  await expect(ideas.locator(".ideas-empty")).toBeVisible()
  await expect(inlineIdeas).toHaveCount(0)
  console.log(
    "Passed linked messages, style review, update, reapplication and manual refresh"
  )
  // Keep a title and a subtitle near opposite edges of a vertical frame.
  await key("Meta+n")
  if (await p.locator("aside").isHidden()) await key("Meta+\\")
  await click("Style library")
  await click("New style")
  const portraitCover = await p.evaluate(() => {
    const canvas = document.createElement("canvas")
    canvas.width = 360
    canvas.height = 640
    const ctx = canvas.getContext("2d")
    ctx.fillStyle = "#254746"
    ctx.fillRect(0, 0, 360, 640)
    ctx.fillStyle = "#fce09d"
    ctx.font = "bold 36px system-ui"
    ctx.textAlign = "center"
    ctx.fillText("Word by word", 180, 62)
    ctx.fillStyle = "#fff"
    ctx.font = "bold 28px system-ui"
    ctx.fillText("Below the face", 180, 598)
    const title = canvas.toDataURL().split(",")[1]
    ctx.fillStyle = "#46283c"
    ctx.fillRect(0, 0, 360, 640)
    ctx.fillStyle = "#fff"
    ctx.fillText("Alternate frame", 180, 320)
    return [title, canvas.toDataURL().split(",")[1]]
  })
  const cleanName = "Marker captions + word-by-word titles"
  const handle = "Marker-captions-word-by-word-titles"
  await p
    .getByLabel("Style name")
    .fill("Marker captions  +   word-by-word titles")
  await p
    .getByLabel("Description", { exact: true })
    .fill(
      "Small white speech captions below the face, with tightly spaced white and yellow titles that build word by word."
    )
  await p
    .getByLabel("Style instructions")
    .fill("Use tight tracking and no shadow.")
  await p.locator(".stylebook input[type=file]").setInputFiles(
    portraitCover.map((data, i) => ({
      name: i ? "alternate.png" : "title.png",
      mimeType: "image/png",
      buffer: Buffer.from(data, "base64"),
    }))
  )
  const thumb = p.locator(".style-thumbnail img")
  await expect(thumb).toHaveCSS("object-fit", "contain")
  await expect(p.locator(".style-name-heading small")).toHaveText("#" + handle)
  const beforeEnlarge = await thumb.boundingBox()
  await click("Enlarge preview")
  await expect
    .poll(async () => (await thumb.boundingBox()).height)
    .toBeGreaterThan(beforeEnlarge.height * 1.7)
  await shot("portrait-editor")
  await click("Shrink preview")
  const previewChoice = p.getByLabel("Style preview", { exact: true })
  const otherSource = p.getByRole("button", { name: "View alternate.png" })
  const referenceViewer = p.getByRole("region", { name: "Style reference" })
  await otherSource.scrollIntoViewIfNeeded()
  const sourceScroll = () =>
    p.locator(".style-fields").evaluate((el) => el.scrollTop)
  const scrollBefore = await sourceScroll()
  await otherSource.locator("img").click()
  await expect(
    referenceViewer.getByRole("img", { name: "alternate.png" })
  ).toBeVisible()
  await expect(p.locator(".style-editor")).toBeHidden()
  await shot("reference-still")
  await key("Escape")
  await expect(otherSource).toBeFocused()
  expect(await sourceScroll()).toEqual(scrollBefore)
  await expect(previewChoice).toHaveText("title.png")
  await expect(thumb).toHaveAttribute("alt", "title.png")
  await expect(p.getByLabel("Style instructions")).toHaveValue(
    "Use tight tracking and no shadow."
  )
  await chooseNative(previewChoice, "asset:1")
  await click("View title.png")
  await click("Done")
  await expect(previewChoice).toHaveText("alternate.png")
  await chooseNative(previewChoice, "asset:0")
  await click("Save style")
  const card = p.locator('[data-style="' + handle + '"]')
  await expect(card.locator(".style-copy b")).toHaveText(cleanName)
  await expect(card.locator("img")).toHaveCSS("object-fit", "contain")
  await expect(card.locator(".style-copy > span")).toHaveCSS(
    "white-space",
    "normal"
  )
  await search.fill("Marker captions")
  await shot("portrait-gallery")
  await size(940, 620)
  await key("Meta+Shift+k")
  await search.fill("captions")
  const chips = p.locator(".project-list")
  const markerChip = chips.getByRole("button", {
    name: "#" + handle,
    exact: true,
  })
  await expect(markerChip).toBeVisible()
  await expect(chips.getByText("#PopCaptions", { exact: true })).toBeVisible()
  for (const theme of ["light", "dark"]) {
    if ((await p.locator("html").getAttribute("data-theme")) !== theme)
      await command(theme + " mode")
    await expect(p.locator("html")).toHaveAttribute("data-theme", theme)
    expect(
      await chips.evaluate((el) =>
        [el, ...el.children].every(
          (node) =>
            node.scrollWidth <= node.clientWidth &&
            node.scrollHeight <= node.clientHeight
        )
      )
    ).toBe(true)
    await shot("library-handles-" + theme)
  }
  await markerChip.press("Enter")
  await search.value(handle)
  await expect(card).toBeVisible()
  await p.reload()
  await entry.waitFor()
  await click("Style library")
  await click("Edit " + cleanName)
  await expect(p.getByLabel("Style name")).toHaveValue(cleanName)
  await expect(thumb).toHaveCSS("object-fit", "contain")
  await otherSource.press("Enter")
  await expect
    .poll(() =>
      referenceViewer.locator("img").evaluate((el) => el.naturalWidth)
    )
    .toBe(360)
  await click("Back")
  await expect(otherSource).toBeFocused()
  await expect(previewChoice).toHaveText("title.png")
  await click("Save and use")
  await expect(entry).toContainText("#" + handle)
  const portraitToken = entry
    .locator(".style-token")
    .filter({ hasText: handle })
  await portraitToken.hover()
  const previewTip = p.getByRole("tooltip")
  await expect(previewTip).toBeInViewport({ ratio: 1 })
  await expect(previewTip.locator("b")).toHaveText(cleanName)
  await expect(previewTip).toContainText("Small white speech captions")
  await expect(previewTip).not.toContainText("Use tight tracking")
  await expect(previewTip.locator("img")).toHaveCSS("object-fit", "contain")
  const previewEdges = await previewTip.evaluate((card) => {
    const image = card.querySelector(".style-cover")
    const outer = card.getBoundingClientRect()
    const inner = image.getBoundingClientRect()
    const radius = (el) => parseFloat(getComputedStyle(el).borderTopLeftRadius)
    return {
      gaps: [
        inner.left - outer.left,
        inner.top - outer.top,
        outer.bottom - inner.bottom,
      ],
      radiusDifference: radius(card) - radius(image),
      imageBorder: getComputedStyle(image, "::after").boxShadow,
      cardShadow: getComputedStyle(card).boxShadow,
    }
  })
  for (const gap of previewEdges.gaps)
    expect(gap).toBeCloseTo(previewEdges.radiusDifference)
  expect(previewEdges.cardShadow).toContain(previewEdges.imageBorder)
  await shot("style-hover")
  await p.mouse.move(10, 10)
  await expect(previewTip).toHaveCount(0)
  console.log(
    "Passed uncropped style covers, enlarged preview and saved display names"
  )
  // A completed reference edit should offer a style without a second prompt
  // or a background review, even when the provider didn't propose one.
  await entry.click()
  await clear()
  await size(940, 620)
  const firstReference = "https://example.org/first-cut"
  await add()
  await paste(firstReference, referenceLink)
  await p.locator(".refcard textarea").fill("The typography and captions")
  const firstCut = "Cut into a reel using my reference"
  await follow(firstCut)
  const firstIdea = inlineIdeas.getByRole("button", {
    name: "Open suggestion for Typography and captions",
  })
  await expect(firstIdea).toBeInViewport({ ratio: 1 })
  await expect(replies).toHaveCount(1)
  await expect(ideas).toHaveCount(0)
  await shot("first-cut-style")
  await p.reload()
  await click(firstCut)
  await firstIdea.click()
  await expect(p.getByLabel("Style instructions")).toHaveValue(
    /typography and captions/
  )
  await expect(p.locator(".source-url")).toHaveAttribute(
    "title",
    firstReference
  )
  await expect(p.getByLabel("Style preview")).toContainText(
    "Frame from this cut"
  )
  await key("Escape")
  await expect(firstIdea).toBeVisible()
  await firstIdea.click()
  await click("Save style")
  await expect(firstIdea).toHaveCount(0)
  const created = await p.evaluate(async () =>
    (await window.chop.styles()).find(
      (s) => s.name === "Typography-and-captions"
    )
  )
  expect(created.links).toEqual([firstReference])
  expect(created.assets[0].media).toBe(created.cover)
  await p.reload()
  await click(firstCut)
  await expect(replies).toHaveCount(1)
  await expect(inlineIdeas).toHaveCount(0)
  console.log(
    "Passed first-cut suggestion, reopen, review, save and suppression"
  )
  await key("Meta+n")
  await follow("Start blank")
  await expect(replies).toHaveCount(1)
  await timelineMenu()
  await expect(editor).toContainText("No clips yet")
  await expect(editor.getByTitle("Split at playhead (⌘B)")).toBeDisabled()
  await shot("timeline-empty")
  await chooseNative(editor.getByTitle("Add at playhead"), "title")
  await changeField("Text", "Hand-cut title")
  await key("Meta+BracketLeft")
  await expect(editor).toHaveCount(0)
  await expect(p.locator(".edit-caption")).toContainText("Hand-cut title")
  await p.reload()
  await click("Start blank")
  await expect(p.locator(".edit-caption")).toContainText("Hand-cut title")
  await follow("Report manual context")
  await expect(replies.last()).toContainText("Resumed with manual changes")
  await follow("Report manual context")
  await expect(replies.last()).toContainText("Resumed without changes")
  console.log(
    "Passed empty timeline, reuse on reload, and one-time agent context"
  )
  await threadSmoke({ p, toggleTheme, shot, size, chooseNative, sample })
  await librarySmoke({
    search,
    p,
    shot,
    size,
    chooseNative,
    sample,
    command,
  })
  expect(errors).toEqual([])
  console.log("Passed hidden Electron smoke test")
} catch (e) {
  await shot("failure")
  throw e
} finally {
  await app.close()
  rmSync(profile, { recursive: true, force: true })
}
