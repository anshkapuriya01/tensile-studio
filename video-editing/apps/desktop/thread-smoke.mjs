import { expect } from "@playwright/test"
import { readFileSync } from "node:fs"
import { Projects } from "./projects.cjs"

export async function threadSmoke({
  p,
  toggleTheme,
  shot,
  size,
  chooseNative,
  sample,
}) {
  const file = readFileSync(sample)
  const { root, home, left, right } = await p.evaluate(async (bytes) => {
    localStorage.agent = "codex"
    localStorage.theme = "dark"
    localStorage.preview = "shown"
    const seed = async (title, project, name) => {
      const id = crypto.randomUUID(),
        media = crypto.randomUUID()
      const assets = name
        ? [{ id: media, name, reference: false, note: "", mime: "video/mp4" }]
        : []
      const files = name
        ? { [media]: new File([bytes], name, { type: "video/mp4" }) }
        : {}
      return window.chop.save(
        {
          id,
          title,
          project,
          time: Date.now() + 1000,
          messages: [
            {
              role: "user",
              text: "Original instructions for " + title,
              assets,
            },
            {
              role: "assistant",
              provider: "codex",
              text: "Original response",
              assets: [],
            },
          ],
        },
        files,
        false
      )
    }
    const archive = await seed("Opal", "Two takes")
    const key = (await window.chop.open()).root + ":archived"
    localStorage.setItem(
      key,
      JSON.stringify([
        ...JSON.parse(localStorage.getItem(key) || "[]"),
        archive.id,
      ])
    )
    const left = await seed("Citrine", "Two takes", "Golden shot.mp4")
    const right = await seed("Topaz", "Two takes")
    const home = await seed("Launch film", "Studio", "Source one.mp4")
    return { root: (await window.chop.open()).root, home, left, right }
  }, new Uint8Array(file))
  const entry = p.locator(".entry")
  const replies = p.locator(".answer .reply")
  const pick = p.getByRole("button", { name: "Switch thread" })
  const tab = p.locator(".thread-tab[aria-current]")
  const tabs = p.locator(".thread-tab")
  const type = (text) => p.keyboard.type(text)
  const key = (k) => p.keyboard.press(k)
  const click = (name) => p.getByRole("button", { name, exact: true }).click()
  const follow = async (text) => {
    await entry.click()
    await type(text)
    await key("Enter")
  }
  const clear = async () => {
    await entry.click()
    await key("Meta+a")
    await key("Backspace")
  }
  async function reload() {
    await p.reload()
    await p
      .locator("aside")
      .getByRole("button", { name: home.title, exact: true })
      .click()
    await expect(p.getByLabel("Video name")).toHaveValue(home.title)
  }
  const options = p.getByRole("listbox", { name: "Mentions" })
  const group = p.getByRole("group", { name: "Mention type" })
  async function mention(text, category = "Videos") {
    await type("@" + text)
    await group.getByRole("button", { name: category }).click()
    await expect(options.getByRole("option").first()).toContainText(text)
    await key("Enter")
  }
  await size(940, 620)
  await reload()
  await follow("Make a title")
  await expect(replies).toHaveCount(2)
  await entry.click()
  await type("Keep the original draft")
  await key("Meta+Shift+n")
  await expect(p.locator(".thread-empty")).toBeVisible()
  await expect(entry).toBeFocused()
  await expect(entry).toHaveText("")
  await expect(p.locator(".preview iframe")).toBeVisible()
  await expect(tabs).toHaveCount(2)
  await expect(tab).toHaveText("New thread")
  await shot("new-thread-dark")
  await key("Meta+Backslash")
  await toggleTheme()
  await key("Meta+Backslash")
  await shot("new-thread-light")
  await entry.click()
  await type("Fresh start check")
  await tabs.first().click()
  await expect(entry).toHaveText("Keep the original draft")
  await expect(replies).toHaveCount(2)
  await key("Meta+[")
  await expect(entry).toHaveText("Fresh start check")
  await reload()
  await expect(entry).toHaveText("Fresh start check")
  await entry.click()
  await key("Enter")
  await expect(replies).toHaveCount(1)
  await expect(replies).toContainText("Connected with codex")
  await expect(p.locator(".messages")).not.toContainText(
    "Original instructions"
  )
  const sibling = await p.evaluate(
    async (id) =>
      (await window.chop.open()).videos.find((v) => v.id === id).threads[0].id,
    home.id
  )
  const address = "thread/" + home.id + "/" + sibling
  await entry.click()
  await chooseNative(pick, "rename:" + sibling)
  const name = p.getByLabel("Thread name")
  await name.fill("Timing pass")
  await key("Enter")
  await expect(tab).toHaveText("Timing pass")
  await chooseNative(pick, "rename:" + sibling)
  await name.fill("Ignored")
  await key("Escape")
  await expect(tab).toHaveText("Timing pass")
  await tab.dblclick()
  await expect(name).toBeFocused()
  await key("Escape")
  await expect(tab).toHaveText("Timing pass")
  await entry.click()
  await type("@")
  await expect(group).toBeVisible()
  await shot("global-mentions-light")
  await key("Alt+ArrowDown")
  await key("Alt+ArrowDown")
  await expect(group.getByRole("button", { name: "Threads" })).toHaveAttribute(
    "aria-pressed",
    "true"
  )
  await type("Original instructions for Launch")
  await expect(options.getByRole("option")).toHaveCount(1)
  await key("Tab")
  await expect(entry.locator(".scope-token")).toHaveCount(1)
  await reload()
  await expect(entry.locator(".scope-token")).toHaveCount(1)
  await expect(tab).toHaveText("Timing pass")
  await entry.click()
  await key("Meta+ArrowRight")
  await type("Verify context")
  await key("Enter")
  await expect(replies).toHaveCount(2)
  await p.locator(".chat-mention").last().click()
  await expect(entry).toHaveText("Keep the original draft")
  await chooseNative(pick, address)
  await expect(entry).toHaveText("")
  await entry.click()
  await mention("Golden shot", "Media")
  await type("Use this source")
  await key("Enter")
  await expect(replies).toHaveCount(3)
  await expect(p.locator(".sent-file")).toContainText("Golden shot.mp4")
  await entry.click()
  await type("@invalid-xyz")
  await expect(options).toContainText("No matching items")
  await key("Escape")
  await clear()
  await mention("Citrine")
  await mention("Topaz")
  await type("Parallel batch")
  await expect(entry.locator(".scope-token")).toHaveCount(2)
  // Keep both mentions in the second thread while editing the shared cut.
  // Topaz also has a pending manual edit when it enters this batch.
  const assetId = await p.evaluate(
    async ({ owner, other }) => {
      const { revision } = await window.chop.timeline(other)
      await window.chop.timeline(other, { revision, add: { start: 0 } })
      const video = (await window.chop.open()).videos.find(
        (v) => v.id === owner
      )
      return video.threads[0].messages[4].assets[0].id
    },
    { owner: home.id, other: right.id }
  )
  await key("Meta+Shift+e")
  const editor = p.getByRole("region", { name: "Timeline editor" })
  await expect(editor.locator(".track-clip")).toHaveCount(1)
  await chooseNative(editor.getByTitle("Add at playhead"), assetId)
  await expect(editor.locator(".track-clip")).toHaveCount(2)
  await click("Done")
  await expect(tab).toHaveText("Timing pass")
  await expect(entry.locator(".scope-token")).toHaveCount(2)
  await expect(entry).toContainText("Parallel batch")
  await entry.click()
  await key("Enter")
  await expect(p.locator(".turn .subagents summary")).toContainText("2 running")
  await expect(p.locator(".batch-selection")).toContainText("3 videos")
  await shot("batch-live-light")
  await key("Meta+Backslash")
  await expect(
    p.locator("aside .video-row").filter({ hasText: "Citrine" })
  ).toHaveCount(0)
  await expect(p.locator("aside .video-row.current")).toContainText(
    "Needs approval"
  )
  await key("Meta+Backslash")
  await chooseNative(pick, home.id)
  await expect(p.locator(".job-handoff")).toBeVisible()
  await expect(p.locator(".mini .send")).toBeDisabled()
  await click("View thread")
  await expect(p.locator(".turn .subagents li")).toHaveCount(2)
  await p.locator(".chat-mention").filter({ hasText: "Citrine" }).click()
  await expect(p.locator(".window-title")).toHaveCount(1)
  await expect(p.getByLabel("Video name")).toHaveValue(left.title)
  await expect(p.locator(".job-handoff")).toContainText("Launch film")
  await expect(p.getByLabel("Video name")).toBeDisabled()
  await click("View thread")
  await expect(p.locator(".window-title")).toHaveCount(1)
  await expect(p.getByLabel("Video name")).toHaveValue(home.title)
  await reload()
  await expect(p.locator(".turn .subagents li")).toHaveCount(2)
  await key("Meta+Backslash")
  await toggleTheme()
  await key("Meta+Backslash")
  await shot("batch-live-dark")
  await click("Allow once")
  await expect(replies).toHaveCount(4)
  await expect(p.locator(".answer .subagents summary")).toContainText(
    "Completed"
  )
  await p.locator(".answer .subagents summary").click()
  await expect(
    p.locator(".answer .subagents li[data-state=completed]")
  ).toHaveCount(2)
  await shot("batch-completed")
  await chooseNative(p.locator(".batch-results button"), left.id)
  await expect(p.getByLabel("Video name")).toHaveValue(left.title)
  await expect(p.getByLabel("Video name")).toBeEnabled()
  await chooseNative(pick, address)
  await follow("Batch follow up")
  await expect(replies).toHaveCount(5)
  await chooseNative(p.locator(".batch-selection button"), "remove:" + right.id)
  await expect(p.locator(".batch-selection")).toContainText("2 videos")
  await reload()
  await expect(p.locator(".batch-selection")).toContainText("2 videos")
  await chooseNative(p.locator(".batch-selection button"), "reset")
  await follow("Reset batch")
  await expect(replies).toHaveCount(6)
  await expect(p.locator(".batch-selection")).toHaveCount(0)
  await chooseNative(
    p.locator("[data-control=agent]:visible, [data-control=combined]:visible"),
    "agent:claude"
  )
  await entry.click()
  await type("@Two")
  await shot("global-mentions-dark")
  await group.getByRole("button", { name: "Projects" }).click()
  await key("Enter")
  await type("Project batch")
  await key("Enter")
  await expect(replies).toHaveCount(7)
  await expect(replies.last().locator(".subagents summary")).toContainText(
    "2 subagents"
  )
  await follow("Broken batch")
  await expect(p.locator(".turn")).toContainText("incomplete")
  await expect(p.locator(".turn")).toContainText("Kept updates to")
  const disk = await new Projects(root).open()
  expect(disk.warnings).toEqual([])
  const saved = disk.records.get(home.id).video
  expect(saved.messages).toHaveLength(4)
  expect(saved.threads[0].threadTitle).toBe("Timing pass")
  expect(saved.threads[0].messages[4].assets[0].media).toBe(
    left.messages[0].assets[0].media
  )
  expect(saved.threads[0].messages[7].workers).toHaveLength(2)
  for (const id of [left.id, right.id]) {
    const { video } = disk.records.get(id)
    expect(video.messages).toHaveLength(2)
    expect(video.duration).toBeGreaterThanOrEqual(6)
  }
  await click("New thread")
  await follow("Request more videos")
  await expect(p.locator(".permission")).toContainText("New highlight")
  await expect(p.locator(".permission")).toContainText("Citrine")
  await shot("request-videos")
  await click("Decline")
  await expect(p.locator(".turn")).toContainText("declined")
  await p.locator(".turn button").click()
  await click("Include and continue")
  await expect(replies).toHaveCount(1)
  await expect(p.locator(".batch-selection")).toContainText("3 videos")
  const reopened = await new Projects(root).open()
  expect(reopened.warnings).toEqual([])
  expect(
    reopened.list().videos.find((v) => v.title === "New highlight").duration
  ).toBeGreaterThanOrEqual(6)
  await reload()
  await expect(p.locator(".batch-selection")).toContainText("3 videos")
  // Full access includes the extra videos without asking.
  await p.evaluate(() => (localStorage.permissions = "full"))
  await click("New thread")
  await follow("Request more videos")
  await expect(replies).toHaveCount(1)
  await expect(p.locator(".batch-selection")).toContainText("3 videos")
  await p.evaluate(() => (localStorage.permissions = "auto"))
  await chooseNative(pick, address)
  await expect(replies).toHaveCount(7)
  await chooseNative(pick, home.id)
  await expect(entry).toHaveText("Keep the original draft")
  await expect(p.locator(".batch-selection")).toHaveCount(0)
  await click("New thread")
  await follow("Parallel sections")
  await expect(replies).toHaveCount(1)
  await expect(replies.locator(".subagents summary")).toContainText(
    "2 subagents"
  )
  // More threads than fit scroll inside the header and stay in the menu.
  for (const text of ["Warmer grade", "Shorter hook", "Louder music"]) {
    await key("Meta+Shift+n")
    await expect(p.locator(".thread-empty")).toBeVisible()
    await follow(text)
    await expect(replies).toHaveCount(1)
  }
  await expect(tabs).toHaveCount(8)
  const inside = () =>
    p.locator(".thread-tabs").evaluate((strip) => {
      const pane = strip.getBoundingClientRect()
      const active = strip
        .querySelector("[aria-current]")
        .getBoundingClientRect()
      return [
        strip.scrollWidth > strip.clientWidth,
        active.left >= pane.left - 1 && active.right <= pane.right + 1,
      ]
    })
  await expect.poll(inside).toEqual([true, true])
  await expect(p.getByLabel("New thread")).toBeInViewport({ ratio: 1 })
  await expect(p.locator(".toggle-preview")).toBeInViewport({ ratio: 1 })
  await shot("thread-tabs-narrow-dark")
  await toggleTheme()
  await shot("thread-tabs-narrow-light")
  await size(1340, 860)
  await shot("thread-tabs-light")
  await toggleTheme()
  await shot("thread-tabs-dark")
  await size(940, 620)
  await chooseNative(pick, home.id)
  await expect.poll(inside).toEqual([true, true])
  // A greeting keeps its text. The first message with a subject names it.
  const nav = (text) => p.locator("aside .video-row").filter({ hasText: text })
  await key("Meta+n")
  await type("hey")
  await key("Enter")
  await expect(replies).toHaveCount(1)
  await expect(p.getByLabel("Video name")).toHaveValue("hey")
  await follow("Cut a launch teaser for the autumn collection")
  await expect(p.getByLabel("Video name")).toHaveValue("Autumn launch teaser")
  await expect(replies).toHaveCount(2)
  await expect(replies.last()).toContainText("Resumed with")
  // The folder keeps its path, so the next turn resumes the same session.
  await follow("Tighten it")
  await expect(replies).toHaveCount(3)
  await expect(replies.last()).toContainText("Resumed with")
  await expect(p.getByLabel("Video name")).toHaveValue("Autumn launch teaser")
  // A title the user chose is never replaced.
  await p.getByLabel("Video name").fill("My cut")
  await key("Enter")
  await expect(nav("My cut")).toHaveCount(1)
  await expect(p.getByLabel("Video name")).toBeEnabled()
  await key("Meta+Shift+n")
  await follow("Another launch teaser")
  await expect(tab).toHaveText("Autumn launch teaser")
  await expect(p.getByLabel("Video name")).toHaveValue("My cut")
  await expect(nav("My cut")).toHaveCount(1)
  const named = (await new Projects(root).open()).list().videos
  expect(named.find((v) => v.title === "My cut").threads[0].threadTitle).toBe(
    "Autumn launch teaser"
  )
  const final = await new Projects(root).open()
  expect(final.records.get(home.id).video.duration).toBe(8)
  expect(final.records.get(home.id).video.threads).toHaveLength(7)
  expect(final.list().videos.find((v) => v.title === "Opal").duration).toBe(0)
  console.log(
    "Passed independent threads, global mentions, cross-project batches, worker activity, recovery and video access requests"
  )
}
