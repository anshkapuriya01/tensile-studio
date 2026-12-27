import { expect } from "@playwright/test"

// Use the Settings event without opening a panel over the workflow under test.
export async function setTheme(app, page, value) {
  const win = await app.browserWindow(page)
  await win.evaluate((win, value) => {
    win.webContents.send("chop:preferences", "theme", value)
  }, value)
  await win.dispose()
  await expect(page.locator("html")).toHaveAttribute("data-theme", value)
}
