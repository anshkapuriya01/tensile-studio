import { expect } from "@playwright/test"

export function searchControl(page) {
  const field = page.locator(".search-field:visible")
  const input = field.getByRole("searchbox")
  async function ready(label) {
    await expect(field).toBeVisible()
    if (label) await expect(input).toHaveAccessibleName(label)
  }
  return {
    async press(key) {
      await ready()
      await input.press(
        { tab: "Tab", palette: "Meta+k", type: "x", escape: "Escape" }[key]
      )
    },
    async placeholder(text) {
      await ready()
      await expect(input).toHaveAttribute("placeholder", text)
    },
    async focused() {
      await ready()
      await expect(input).toBeFocused()
    },
    async fill(text, label) {
      await ready(label)
      await input.fill(text)
    },
    async clear() {
      await ready()
      await field.getByRole("button", { name: "Clear query" }).click()
    },
    async value(text, label) {
      await ready(label)
      await expect(input).toHaveValue(text)
    },
  }
}
