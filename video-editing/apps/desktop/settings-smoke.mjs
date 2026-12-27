import { expect } from "@playwright/test"

// Drives the settings as a person would, and reads what the page published.
export function settingsControl(app, page) {
  const box = page.locator(".settings")
  const report = async () => {
    if (!(await box.count())) return null
    const small = box.locator(".setting small[role=status]")
    return {
      page: await box.locator("nav [aria-current]").innerText(),
      state: await app.evaluate(() => globalThis.testState),
      recording: await box.getByText("Press keys…").count(),
      warning: (await small.count()) ? await small.innerText() : "",
    }
  }
  return async (action, ...args) => {
    if (action === "open" && !(await box.count()))
      await page.getByTitle("Settings", { exact: true }).click()
    else if (action === "close")
      await box.getByRole("button", { name: "Close settings" }).click()
    else if (action === "visit") {
      await box.getByRole("button", { name: args[0], exact: true }).click()
      await expect(box.getByRole("heading", { level: 2 })).toHaveText(args[0])
    } else if (action === "set")
      await page.evaluate(
        (detail) =>
          window.dispatchEvent(new CustomEvent("tensile:setting", { detail })),
        args
      )
    else if (action === "record")
      await box.getByRole("button", { name: "Change " + args[0] }).click()
    else if (action === "reset")
      await box.getByRole("button", { name: "Reset " + args[0] }).click()
    else if (action === "press") await page.keyboard.press(args[0])
    return report()
  }
}
