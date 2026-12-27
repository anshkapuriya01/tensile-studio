import { _electron as electron, expect } from "@playwright/test"
import {
  cpSync,
  mkdirSync,
  mkdtempSync,
  readdirSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs"
import { dirname, join } from "node:path"
import { tmpdir } from "node:os"

// Agents can split a cut into local styles, scripts and SVGs. Exports load
// them, so the preview has to as well. CHOP_CUT checks a copy of a real cut.
delete process.env.ELECTRON_RUN_AS_NODE
const profile = mkdtempSync(join(tmpdir(), "chop-preview-"))
const app = await electron.launch({
  cwd: import.meta.dirname,
  executablePath: process.env.CHOP_APP || (await import("electron")).default,
  args: [
    ...(process.env.CHOP_APP ? [] : ["."]),
    "--chop-test",
    "--user-data-dir=" + profile,
  ],
})
try {
  const p = await app.firstWindow()
  p.setDefaultTimeout(8000)
  await p.getByRole("button", { name: "Open sample project" }).click()
  await expect(p.getByTitle("Composition preview")).toBeVisible()
  const page = readdirSync(profile, { recursive: true }).find(
    (file) =>
      file.endsWith("index.html") &&
      /\bdata-composition-id=/.test(readFileSync(join(profile, file), "utf8"))
  )
  const dir = dirname(join(profile, page))
  const real = process.env.CHOP_CUT
  if (real) {
    cpSync(join(real, "edit"), join(dir, "edit"), { recursive: true })
    cpSync(join(real, "index.html"), join(dir, "index.html"))
  } else {
    mkdirSync(join(dir, "edit"), { recursive: true })
    const write = (name, text) => writeFileSync(join(dir, name), text)
    write("edit/look.css", "#title{position:absolute;color:rgb(1, 2, 3)}")
    write("edit/motion.js", 'document.body.dataset.linked = "yes"')
    write(
      "edit/mark.svg",
      '<svg xmlns="http://www.w3.org/2000/svg" width="24" height="16"/>'
    )
    write("edit/secret.json", "{}")
    write(
      "index.html",
      `<!doctype html><html><head><link rel="stylesheet" href="edit/look.css"></head><body>
<div id="stage" data-composition-id="stage" data-start="0" data-width="1920" data-height="1080" data-duration="3">
<div id="title" class="clip" data-start="0" data-duration="3" data-track-index="0">Linked</div>
<img id="mark" src="edit/mark.svg"></div><script src="edit/motion.js"></script></body></html>`
    )
  }
  await p.reload()
  await p.locator("aside").getByText("Orbit · Sample").first().click()
  const find = () =>
    p.frames().find((f) => /^chop:.*\/index\.html/.test(f.url()))
  await expect.poll(() => Boolean(find())).toBe(true)
  const cut = find()
  await cut.waitForLoadState("load")
  const broken = () =>
    cut.evaluate(() => ({
      images: [...document.images]
        .filter((i) => !i.complete || !i.naturalWidth)
        .map((i) => i.src),
      sheets: [...document.querySelectorAll("link[rel=stylesheet]")]
        .filter((l) => !l.sheet)
        .map((l) => l.href),
    }))
  await expect.poll(broken).toEqual({ images: [], sheets: [] })
  await expect(p.getByText(/Couldn’t play/)).toHaveCount(0)
  if (!real) {
    await expect(cut.locator("#title")).toHaveCSS("color", "rgb(1, 2, 3)")
    await expect(cut.locator("body")).toHaveAttribute("data-linked", "yes")
    await expect(cut.locator("#mark")).toHaveJSProperty("naturalWidth", 24)
    // Other files stay private, and the cut still can't reach the network.
    const id = new URL(cut.url()).hostname
    const status = (name) =>
      app.evaluate(
        async ({ net }, url) => (await net.fetch(url)).status,
        `chop://${id}/${name}`
      )
    expect(await status("edit/look.css")).toBe(200)
    for (const name of ["edit/secret.json", "video.json", "conversation.jsonl"])
      expect(await status(name)).toBe(404)
    expect(
      await cut.evaluate(() =>
        fetch("https://example.com").then(
          () => "reached",
          () => "blocked"
        )
      )
    ).toBe("blocked")
  }
  if (process.env.CHOP_SHOTS) {
    if (real) {
      const box = await p.getByRole("slider").first().boundingBox()
      await p.mouse.click(box.x + box.width * 0.12, box.y + box.height / 2)
    }
    await p.waitForTimeout(800)
    await p.screenshot({
      path: join(process.env.CHOP_SHOTS, "linked-files.png"),
      scale: "css",
    })
  }
  console.log("Passed previews with linked styles, scripts and SVGs")
} finally {
  await app.close()
  rmSync(profile, { recursive: true, force: true })
}
