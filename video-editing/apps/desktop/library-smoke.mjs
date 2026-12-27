import { expect } from "@playwright/test"
import { readFileSync } from "node:fs"

export async function librarySmoke({
  p,
  shot,
  size,
  chooseNative,
  sample,
  search,
  command,
}) {
  const key = (shortcut) => p.keyboard.press(shortcut)
  const click = (name) => p.getByRole("button", { name, exact: true }).click()
  const entry = p.locator(".entry")
  const results = p.locator(".library .page-results")
  const heading = p.locator(".library-heading")
  const field = p.locator(".library .search-field")
  const cell = p.locator(".pool-cell").filter({ hasText: "Theme.mp4" })
  const pool = p.locator(".pool")
  const globalTab = pool.getByRole("button", { name: /Global media/ })
  // Use the same profile as the rest of the suite. Indexed media must survive
  // renderer restarts without turning unfiled footage into global imports.
  await size(940, 620)
  await key("Meta+Shift+k")
  await expect(heading).toBeVisible()
  await click("Global media")
  await expect(pool.locator(".pool-empty")).toContainText("any project")
  await pool.locator("input[type=file]").setInputFiles({
    name: "Theme.mp4",
    mimeType: "video/mp4",
    buffer: readFileSync(sample),
  })
  await expect(cell).toBeVisible()
  await key("Escape")
  await click("New project")
  await p.getByLabel("Project name").fill("Evergreen")
  await key("Enter")
  await expect(heading).toContainText("Evergreen")
  await p.locator("header .window-action").click()
  await entry.fill("Shared music")
  await key("Meta+Shift+m")
  await expect(pool.locator(".pool-empty")).toBeVisible()
  await globalTab.press("Enter")
  await expect(cell).toBeVisible()
  await search.fill("no match")
  await expect(pool.locator(".pool-empty")).toContainText("No matching media")
  await search.clear()
  await cell.locator("button").first().press("Space")
  await shot("global-media")
  await click("Add to Media")
  await expect(entry).toHaveText("Shared music")
  await expect(p.locator(".bins")).toContainText("Theme.mp4")
  await entry.press("Enter")
  const reply = p.locator(".messages .reply p").first()
  await expect(reply).toBeVisible()
  await entry.fill("Keep this note")
  const add = p.getByRole("button", { name: "Add to chat", exact: true })
  const chip = entry.locator(".quote-token")
  for (const theme of ["dark", "light"]) {
    if ((await p.locator("html").getAttribute("data-theme")) !== theme)
      await command(theme + " mode")
    await reply.evaluate((el) => {
      const range = document.createRange()
      range.selectNodeContents(el)
      const selection = getSelection()
      selection.removeAllRanges()
      selection.addRange(range)
    })
    await expect(add).toBeInViewport({ ratio: 1 })
    await shot("add-to-chat-" + theme)
    if (theme === "dark") await key("Alt+Enter")
    else await add.click()
    await expect(add).toHaveCount(0)
    await expect(entry).toBeFocused()
    // The passage becomes a chip, never loose text in the prompt.
    const full = await reply.innerText()
    await expect(chip).toHaveCount(1)
    await expect(chip).toHaveAttribute("title", full)
    await expect(entry).toHaveText(/^Keep this note “.{8,45}” ?$/)
    await shot("quote-chip-" + theme)
    await key("Meta+z")
    await expect(entry).toHaveText("Keep this note")
  }
  const quoted = await reply.innerText()
  await reply.selectText()
  await add.click()
  await expect(chip).toHaveCount(1)
  // The draft, chip included, survives a restart.
  await p.waitForTimeout(400)
  await p.reload()
  await click("Shared music")
  await expect(chip).toHaveAttribute("title", quoted)
  const marked = () => p.evaluate(() => CSS.highlights.has("quote"))
  await chip.click()
  await expect.poll(marked).toBe(true)
  await shot("quote-source")
  await expect.poll(marked).toBe(false)
  await entry.press("Meta+ArrowDown")
  await p.keyboard.type("Repeat the quote")
  await key("Enter")
  await expect(p.locator(".messages .reply").last()).toContainText(
    "You quoted: " + quoted
  )
  const sent = p.locator(".sent-bubble .chat-mention").last()
  await expect(sent).toHaveAttribute("title", quoted)
  await shot("quote-sent")
  await sent.click()
  await expect.poll(marked).toBe(true)
  await entry.fill("Keep this note")
  await key("Meta+Shift+m")
  await expect(cell).toBeVisible()
  await chooseNative(cell, "global", { button: "right" })
  await expect(pool).toContainText("Saved to Global media")
  await pool.getByRole("button", { name: /This video/ }).click()
  await cell.locator("button").first().click()
  await click("Copy to Global media")
  await expect(pool).toContainText("Saved to Global media")
  await globalTab.click()
  await expect(cell).toHaveCount(1)
  await cell.locator("button").first().click()
  await pool.getByText("Remove", { exact: true }).click()
  await expect(cell).toHaveCount(0)
  await click("Undo removal")
  await expect(cell).toHaveCount(1)
  await key("Escape")
  await key("Meta+Shift+k")
  await chooseNative(
    p
      .locator("aside .project-row")
      .filter({ hasText: "Evergreen" })
      .locator(".project-more"),
    "archive"
  )
  await expect(p.locator("aside")).not.toContainText("Evergreen")
  await expect(results).not.toContainText("Shared music")
  await p.reload()
  await entry.waitFor()
  await key("Meta+Shift+k")
  await expect(results).not.toContainText("Evergreen")
  const archive = p.locator(".archive-toggle")
  await expect(archive).toHaveAttribute("aria-expanded", "false")
  await archive.press("Enter")
  const archivedProject = p
    .locator(".sidebar-archive .project-row")
    .filter({ hasText: "Evergreen" })
  await expect(archivedProject).toBeVisible()
  for (const theme of ["dark", "light"]) {
    if ((await p.locator("html").getAttribute("data-theme")) !== theme)
      await command(theme + " mode")
    await shot("archived-project-" + theme)
  }
  await archive.press("Enter")
  await click("Archive")
  const card = results
    .locator(".folders .project-row")
    .filter({ hasText: "Evergreen" })
  await expect(card).toBeVisible()
  await card.locator("button").first().press("Enter")
  await expect(results).toContainText("Shared music")
  await click("Restore project")
  await expect(p.locator("aside")).toContainText("Evergreen")
  await results.locator(".item button").first().click()
  await expect(entry).toHaveText("Keep this note")
  await key("Meta+Shift+k")
  await click("Global media")
  await expect(cell).toBeVisible()
  await key("Escape")
  for (const theme of ["dark", "light"]) {
    if ((await p.locator("html").getAttribute("data-theme")) !== theme)
      await command(theme + " mode")
    await expect(p.locator("html")).toHaveAttribute("data-theme", theme)
    await expect(p.locator(".library")).toHaveCSS("transform", "none")
    const before = await heading.boundingBox()
    await results.evaluate((el) => el.scrollTo(0, el.scrollHeight))
    await expect
      .poll(() => results.evaluate((el) => el.scrollTop))
      .toBeGreaterThan(0)
    expect(await heading.boundingBox()).toEqual(before)
    await expect(field).toBeInViewport({ ratio: 1 })
    await shot("library-scrolled-" + theme)
  }
  console.log(
    "Passed global imports, reuse and undo, message quotes, project archive restoration and fixed library controls"
  )
}
