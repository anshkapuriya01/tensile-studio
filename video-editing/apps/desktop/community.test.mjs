import { setTheme } from "./theme-smoke.mjs"
import { searchControl } from "./search-smoke.mjs"
import { test } from "node:test"
import assert from "node:assert/strict"
import { _electron as electron, expect } from "@playwright/test"
import { execFileSync } from "node:child_process"
import { mkdtempSync, readFileSync, rmSync, readdirSync } from "node:fs"
import { tmpdir } from "node:os"
import { dirname, join } from "node:path"
import { parseEnv } from "node:util"
import { ConvexHttpClient } from "convex/browser"
import { api } from "./convex/_generated/api.js"

// Explicit opt-in. Exercise real Convex Auth, image processing and live updates
// on a dev deployment only. Use a new library and synthetic media every time.
test(
  "Community publishing, discovery and local reuse",
  { skip: !process.env.CHOP_COMMUNITY_TEST },
  async () => {
    const cwd = import.meta.dirname
    const env = parseEnv(readFileSync(join(cwd, ".env.local"), "utf8"))
    const url = env.VITE_CONVEX_URL
    assert.equal(
      env.CONVEX_DEPLOYMENT,
      "dev:" + new URL(url).hostname.split(".")[0]
    )
    const executablePath = process.env.CHOP_APP
    const assets = executablePath
      ? join(dirname(executablePath), "../Resources/app/dist/assets")
      : join(cwd, "dist/assets")
    assert(
      readdirSync(assets).some(
        (file) =>
          /^Community-.*\.js$/.test(file) &&
          readFileSync(join(assets, file), "utf8").includes(url)
      )
    )
    const profile = mkdtempSync(join(tmpdir(), "chop-community-"))
    const video = join(profile, "private.mp4")
    const images = [1, 2, 3, 4].map((n) =>
      join(profile, "private" + n + ".jpg")
    )
    execFileSync("ffmpeg", [
      "-loglevel",
      "error",
      "-f",
      "lavfi",
      "-i",
      "testsrc2=size=640x360:duration=1",
      "-c:v",
      "libx264",
      video,
      "-frames:v",
      "4",
      join(profile, "private%d.jpg"),
    ])
    delete process.env.ELECTRON_RUN_AS_NODE
    const app = await electron.launch({
      cwd,
      executablePath,
      args: [
        ...(executablePath ? [] : ["."]),
        "--chop-test",
        "--user-data-dir=" + profile,
      ],
    })
    const p = await app.firstWindow()
    const search = searchControl(p)
    await app.evaluate(({ Menu, BrowserWindow }) => {
      const w = BrowserWindow.getAllWindows()[0]
      if (w.isVisible()) throw Error("Visible test window")
      w.setSize(940, 620)
      w.webContents.focus()
      Menu.prototype.popup = function ({ callback }) {
        const item = this.items.find(
          (item) => item.id === globalThis.selectItem
        )
        if (item?.enabled) item.click()
        callback?.()
      }
    })
    p.setDefaultTimeout(15000)
    const pick = async (locator, id) => {
      await app.evaluate((_, id) => {
        globalThis.selectItem = id
      }, id)
      await locator.click()
    }
    const shot = async (name) => {
      if (!process.env.CHOP_SHOTS) return
      await p.waitForTimeout(350)
      await p.screenshot({
        path: join(process.env.CHOP_SHOTS, "community-" + name + ".png"),
        scale: "css",
      })
    }
    const errors = []
    p.on("pageerror", (error) => errors.push(error))
    p.on("console", (msg) => {
      if (msg.type() === "error") console.error(msg.text().slice(0, 300))
    })
    const click = (name) => p.getByRole("button", { name, exact: true }).click()
    const key = (k) => p.keyboard.press(k)
    const theme = async (value) => {
      await setTheme(app, p, value)
      await expect(p.locator("html")).toHaveAttribute("data-theme", value)
    }
    const token = crypto.randomUUID().replaceAll("-", "").slice(0, 12)
    const username = "choptest" + token
    const password = crypto.randomUUID()
    const title = "Golden Hour"
    const detail =
      "Give highlights a soft roll-off and preserve natural skin tones."
    const entry = p.locator(".entry")
    const task = p.locator(".community-task")
    const login = async (signup, account = username) => {
      if (signup) await click("Create account")
      await p.getByLabel("Username", { exact: true }).fill(account)
      await key("Tab")
      await p.keyboard.type(password)
      await key("Enter")
    }
    const remote = new ConvexHttpClient(url, { logger: false })
    const page = async (order = "popular", search = username) =>
      (
        await remote.query(api.community.feed, {
          order,
          search,
          paginationOpts: { cursor: null, numItems: 18 },
        })
      ).page
    const posted = []
    const credentials = { username, password }
    try {
      await click("Skip setup")
      await entry.waitFor()
      await p.evaluate(async () => {
        await window.chop.saveStyle(
          {
            name: "WarmLettering",
            detail: "Use warm gold subtitles.",
            sample: "Title card",
            look: { color: "#fa3", fontWeight: "700" },
            assets: [],
          },
          {}
        )
      })
      await p.reload()
      await entry.fill("Keep my draft. ")
      await click("Style library")
      await click("New style")
      await p.locator('[name="name"]').fill(title)
      await p.getByLabel("Style instructions").fill(detail)
      const reference = "https://example.org/reference"
      await p.getByLabel("Style reference link").fill(reference)
      await key("Enter")
      await p
        .getByLabel("Style reference link")
        .fill("https://example.org/private")
      await p
        .locator(".stylebook input[type=file]")
        .setInputFiles([video, ...images])
      await pick(p.getByLabel("Style preview"), "asset:3")
      await click("Save style")
      await click("Community")
      await expect(p.getByRole("button", { name: "Share style" })).toBeEnabled({
        timeout: 15000,
      })
      await shot("empty")
      await search.fill(token, "Search Community")
      await expect(p.getByText("No matching styles")).toBeVisible()
      await key("Escape")
      await search.value("", "Search Community")
      await click("My styles")
      await pick(p.locator('[data-style="Golden-Hour"] .style-more'), "share")
      await expect(task).toContainText("Community account")
      await shot("signin")
      await login(true)
      await expect(task).toContainText("Share to Community", { timeout: 15000 })
      const choices = task.getByRole("button", { name: /Include image/ })
      await expect(choices).toHaveCount(4)
      await expect(choices.first()).toHaveText("Cover")
      const original = await p.evaluate(async () =>
        (await window.chop.styles()).find((s) => s.name === "Golden-Hour")
      )
      await expect(choices.first().locator("img")).toHaveAttribute(
        "src",
        "chop://styles/" + original.id + "/" + original.cover
      )
      await expect(task.locator("[aria-pressed=true]")).toHaveCount(3)
      await expect(choices.last()).toBeDisabled()
      await expect(task.getByLabel(reference)).toBeChecked()
      await expect(task.getByLabel("https://example.org/private")).toBeChecked()
      await task.getByLabel("https://example.org/private").uncheck()
      await click("Include image 2")
      await expect(choices.last()).toBeEnabled()
      await click("Include image 3")
      await choices.first().scrollIntoViewIfNeeded()
      await shot("share-dark")
      await theme("light")
      await shot("share-light")
      await expect(
        p.getByRole("button", { name: "Publish style" })
      ).toBeInViewport({ ratio: 1 })
      await click("Publish style")
      await expect(p.getByText("Published to Community")).toBeVisible({
        timeout: 30000,
      })
      const [item] = await page()
      posted.push(item.id)
      assert.equal(item.images.length, 1)
      assert.equal(item.detail, detail)
      assert.equal(item.author, username)
      assert.deepEqual(item.links, [reference])
      await click("View " + title)
      await expect(task.getByText("Save to My styles")).toHaveCount(0)
      await expect(task.getByText("Save and use")).toHaveCount(0)
      await expect(task).toContainText("#Golden-Hour")
      await shot("original")
      await key("Escape")
      assert(!JSON.stringify(item).includes("private"))
      const photo = await fetch(item.images[0])
      assert.equal(photo.headers.get("content-type"), "image/webp")
      assert((await photo.arrayBuffer()).byteLength <= 256 * 1024)
      await click("Share style")
      await search.fill("WarmLettering", "Search My styles")
      await expect(task.locator(".community-choices button")).toHaveCount(1)
      await search.press("tab")
      await expect(task.getByLabel("Clear query")).toBeFocused()
      await key("Tab")
      await expect(
        task.getByRole("button", { name: /WarmLettering/ })
      ).toBeFocused()
      await key("Enter")
      await expect(task).toContainText("Share to Community")
      await expect(
        task.getByRole("checkbox", { name: /Caption sample/ })
      ).toBeChecked()
      await p.locator('input[name="title"]').fill("Soft Grain")
      await click("Publish style")
      await expect(
        p.getByRole("button", { name: "View Soft Grain" })
      ).toBeVisible({ timeout: 15000 })
      const newest = (await page("newest", "")).find(
        (s) => s.author === username
      )
      posted.push(newest.id)
      assert.equal(newest.author, username)
      assert.equal(newest.title, "Soft Grain")
      assert.equal(newest.caption.sample, "Title card")
      assert.equal(newest.caption.look.color, "#fa3")
      await shot("feed-light")
      await theme("dark")
      await shot("feed-dark")
      await app.evaluate(({ BrowserWindow }) =>
        BrowserWindow.getAllWindows()[0].setSize(1340, 860)
      )
      await theme("light")
      await shot("wide")
      await theme("dark")
      await app.evaluate(({ BrowserWindow }) =>
        BrowserWindow.getAllWindows()[0].setSize(940, 620)
      )
      // Simulate a post made before Tensile Studio recorded the original on this Mac.
      await p.evaluate(
        (key) => localStorage.removeItem(key),
        "chop.published." + url + "." + item.id
      )
      await p.reload()
      await click("Style library")
      await click("Community")
      const user = p.locator(".community-user")
      await expect(user).toContainText(username, { timeout: 15000 })
      await click("View " + title)
      await expect(task).toContainText("Original in My styles")
      await expect(task.getByText("Save and use")).toHaveCount(0)
      await key("Escape")
      await click("View Soft Grain")
      await expect(task).toContainText("#WarmLettering")
      await click("Use style")
      await expect(entry).toContainText("#WarmLettering")
      await expect(entry).toContainText("Keep my draft.")
      // Simulate a library without the original, but with a conflicting name.
      await p.evaluate(async (id) => {
        const styles = await window.chop.styles()
        if (styles.some((s) => s.community))
          throw Error("Duplicated a published style")
        await window.chop.changeStyle(id, null)
        await window.chop.saveStyle(
          { name: "Golden-Hour", detail: "Different instructions", assets: [] },
          {}
        )
      }, original.id)
      await p.reload()
      await click("Style library")
      await click("Community")
      await expect(user).toContainText(username)
      await click("View " + title)
      await expect(task.getByText("Save to My styles")).toBeVisible()
      await key("Escape")
      await pick(user, "out")
      await expect(user).toHaveCount(0)
      const post = { title, detail, summary: "", images: [] }
      await assert.rejects(remote.action(api.publish.share, post), /Sign in/)
      await assert.rejects(
        remote.mutation(api.community.setLike, { id: item.id, liked: true }),
        /Sign in/
      )
      const other = await remote.mutation(api.auth.signUpWithUsernamePassword, {
        username: "reader" + token,
        password,
      })
      assert.equal(other.status, "complete")
      remote.setAuth(other.tokens.accessToken)
      await assert.rejects(
        remote.mutation(api.community.unpublish, { id: item.id }),
        /Only the author/
      )
      await assert.rejects(
        remote.action(api.publish.share, {
          ...post,
          images: [new Uint8Array(readFileSync(video)).buffer],
        }),
        /still image/
      )
      await assert.rejects(
        remote.action(api.publish.share, {
          ...post,
          images: [new ArrayBuffer(256 * 1024 + 1)],
        }),
        /still image/
      )
      await assert.rejects(
        remote.action(api.publish.share, {
          ...post,
          links: ["file:///private"],
        }),
        /reference links/
      )
      await Promise.all(
        [true, true].map((liked) =>
          remote.mutation(api.community.setLike, { id: item.id, liked })
        )
      )
      assert.equal((await page()).find((row) => row.id === item.id).likes, 1)
      await expect(
        p.getByLabel("Like Golden Hour, 1 like", { exact: true })
      ).toBeVisible()
      await pick(p.getByLabel("Community view"), "popular")
      await expect(
        p.locator(".community article").filter({ hasText: username }).first()
      ).toContainText(title)
      await search.fill(username, "Search Community")
      await click("View " + title)
      await shot("review")
      await expect(
        p.getByRole("button", { name: "Save to My styles" })
      ).toBeInViewport({ ratio: 1 })
      await click("Save to My styles")
      await expect(task).toContainText("Saved to My styles as #Golden-Hour-2", {
        timeout: 15000,
      })
      await key("Escape")
      await search.value(username, "Search Community")
      await click("View " + title)
      await click("Use style")
      await expect(entry).toContainText("Keep my draft.")
      await expect(entry).toContainText("#Golden-Hour-2")
      await p.reload()
      await expect(entry).toContainText("#Golden-Hour-2")
      const local = await p.evaluate(async () =>
        (await window.chop.styles()).find((s) => s.community)
      )
      assert.equal(local.detail, detail)
      assert.equal(local.assets.length, 1)
      assert.equal(local.assets[0].mime, "image/webp")
      assert.deepEqual(local.links, [reference])
      await click("Style library")
      await click("Community")
      await search.fill(username, "Search Community")
      await click("Like Soft Grain, 0 likes")
      await login(false, "reader" + token)
      await expect(
        p.getByLabel("Unlike Soft Grain, 1 like", { exact: true })
      ).toBeVisible({ timeout: 10000 })
      await click("Unlike Soft Grain, 1 like")
      await expect(
        p.getByLabel("Like Soft Grain, 0 likes", { exact: true })
      ).toBeVisible()
      await pick(user, "out")
      await p.locator(".community-tools").getByText("Sign in").click()
      await login(false)
      await expect(user).toContainText(username, { timeout: 15000 })
      await pick(user, "mine")
      await expect(p.locator(".community article")).toHaveCount(2)
      for (const name of [title, "Soft Grain"]) {
        await click("View " + name)
        await click("Unpublish…")
        await key("Escape")
        await click("Unpublish…")
        await click("Unpublish style")
        await expect(task).toHaveCount(0)
      }
      assert.deepEqual(await page(), [])
      posted.length = 0
      await click("My styles")
      await click("Edit Golden Hour 2")
      await expect(p.getByLabel("Style instructions")).toHaveValue(detail)
      await expect(p.locator(".style-thumbnail img")).toBeVisible()
      await p.getByLabel("Style instructions").fill("My edited directions")
      await click("Save style")
      const edited = await p.evaluate(async () =>
        (await window.chop.styles()).find((s) => s.community)
      )
      assert.equal(edited.id, local.id)
      assert.equal(edited.detail, "My edited directions")
      assert.deepEqual(errors, [])
    } catch (error) {
      await shot("failure")
      console.error((await p.locator("main").innerText()).slice(-900))
      throw error
    } finally {
      await app.close()
      rmSync(profile, { recursive: true, force: true })
      // Keep the dev feed clean even if a UI assertion failed mid-flow.
      if (posted.length || (await page()).length) {
        const login = await remote.mutation(
          api.auth.signInWithUsernamePassword,
          credentials
        )
        if (login.status === "complete") {
          remote.setAuth(login.tokens.accessToken)
          for (const row of await page("mine", ""))
            await remote.mutation(api.community.unpublish, { id: row.id })
        }
      }
    }
  }
)
