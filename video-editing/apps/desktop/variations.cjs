const fs = require("node:fs/promises")
const { join } = require("node:path")
const { randomUUID } = require("node:crypto")
const { freeze } = require("./history.cjs")
const {
  clone,
  atomic,
  inspectComposition,
  videoAssets,
} = require("./projects.cjs")

async function variation(library, id) {
  const source = library.records.get(id)
  if (!source?.video.duration) throw Error("Open a cut first.")
  const html = await freeze(
    source.dir,
    await fs.readFile(join(source.dir, "index.html"), "utf8")
  )
  const { title, project, messages } = source.video
  const next = randomUUID()
  const parent = join(await library.ensureProject(project), "Videos")
  const dir = join(parent, "." + next)
  const target = join(parent, "Variation - " + next)
  await fs.mkdir(dir)
  try {
    for (const sub of ["assets", "Versions/Media"]) {
      const src = join(source.dir, sub)
      const dest = join(dir, sub)
      await fs.mkdir(dest, { recursive: true })
      if (
        (await fs.realpath(src).catch(() => null)) !==
        join(await fs.realpath(source.dir), sub)
      )
        continue
      for (const file of await fs.readdir(src, { withFileTypes: true })) {
        if (
          (file.isFile() ||
            (sub === "assets" &&
              file.isDirectory() &&
              file.name.endsWith(".folder"))) &&
          /^[a-f0-9]{64}\.[a-z0-9]+$/.test(file.name) &&
          (sub === "assets" || html.includes("Versions/Media/" + file.name))
        )
          await clone(join(src, file.name), join(dest, file.name))
      }
    }
    const assets = videoAssets(source.video).filter(
      (a) => !a.range && !a.scope && !a.quote
    )
    const meta = {
      id: next,
      title: title + " · Variation",
      version: 1,
      time: Date.now(),
      sourceReel: false,
      generated: "",
    }
    const preview = await inspectComposition({ dir, video: meta }, html)
    if (!preview) throw Error("The cut is incomplete.")
    Object.assign(meta, preview)
    const seed = {
      role: "assistant",
      text:
        "Independent copy of “" + title + "”. What would you like to change?",
      assets,
      provider: messages.at(-1)?.provider,
    }
    await atomic(join(dir, "index.html"), html)
    await atomic(join(dir, "video.json"), meta)
    await atomic(join(dir, "conversation.jsonl"), JSON.stringify(seed) + "\n")
    await fs.rename(dir, target)
    const video = { ...meta, project, messages: [seed] }
    library.records.set(next, { dir: target, video })
    return video
  } finally {
    await fs.rm(dir, { recursive: true, force: true })
  }
}
module.exports = { variation }
