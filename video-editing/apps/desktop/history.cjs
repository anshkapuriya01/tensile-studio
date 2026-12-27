const fs = require("node:fs/promises")
const { join } = require("node:path")
const { createHash } = require("node:crypto")
const hash = (html) => createHash("sha256").update(html).digest("hex")
const pattern = /^\d{13}-(agent|manual|assembly|restore)-[a-f0-9]{12}\.html$/
async function versions(dir) {
  const path = join(dir, "Versions")
  await fs.mkdir(path, { recursive: true })
  if (!(await fs.lstat(path)).isDirectory())
    throw Error("Invalid version folder")
  return path
}
async function history(dir) {
  const path = await versions(dir)
  return (await fs.readdir(path, { withFileTypes: true }))
    .filter((e) => e.isFile() && pattern.test(e.name))
    .map((e) => e.name)
    .sort()
    .reverse()
}
async function snapshot(dir, kind, html) {
  if (!html) return
  html = await freeze(dir, html)
  const key = hash(html).slice(0, 12)
  const latest = (await history(dir))[0]
  if (latest?.endsWith(key + ".html")) return latest
  const file = Date.now() + "-" + kind + "-" + key + ".html"
  await fs.writeFile(join(await versions(dir), file), html, { flag: "wx" })
  return file
}
module.exports = { history, snapshot, hash }

// Freeze derived files before an agent can replace them. The original imported
// assets already have immutable, content-addressed names. Store frozen paths
// directly in snapshot HTML so restoration never overwrites a newer clip.
const { createReadStream } = require("node:fs")
const { extname } = require("node:path")
async function freeze(dir, html, copy = true) {
  const { clone, directory, mediaName } = require("./projects.cjs")
  const root = await fs.realpath(dir)
  const refs = new Map()
  const matches = html.matchAll(
    /(?:\b(?:src|poster)\s*=\s*["']|url\(\s*["']?)([^"')\r\n?#]+?\.(?:mp4|m4v|mov|webm|mkv|mp3|aac|flac|ogg|m4a|wav|opus|png|jpe?g|webp|avif|gif|svg|woff2?|ttf|otf|vtt))(?=["')?#])/gi
  )
  const changes = []
  for (const m of matches) {
    const raw = m[1]
    if (/^(?:\w+:|\/)/.test(raw)) continue
    const rel = decodeURIComponent(raw).replace(/^\.\//, "")
    if (rel.split("/").some((x) => !x || x.startsWith(".") || x.includes("\\")))
      throw Error("Invalid media path")
    const file = join(root, rel)
    if (!refs.has(rel)) {
      if (
        (await fs.realpath(file).catch(() => null)) !== file ||
        !(await fs.lstat(file)).isFile()
      )
        throw Error("Missing media · " + rel)
      let dest = rel
      if (
        !(/^assets\//.test(rel) && mediaName.test(rel.slice(7))) &&
        !/^Versions\/Media\/[a-f0-9]{64}\.\w+$/.test(rel)
      ) {
        const digest = createHash("sha256")
        for await (const chunk of createReadStream(file)) digest.update(chunk)
        const name = digest.digest("hex") + extname(file).toLowerCase()
        if (copy)
          await clone(
            file,
            join(await directory(join(await versions(dir), "Media")), name)
          )
        dest = "Versions/Media/" + name
      }
      refs.set(rel, dest)
    }
    if (refs.get(rel) !== rel)
      changes.push([
        m.index + m[0].length - raw.length,
        raw.length,
        refs.get(rel),
      ])
  }
  for (const [i, n, dest] of changes.reverse())
    html = html.slice(0, i) + dest + html.slice(i + n)
  return html
}
async function readVersion(dir, name) {
  if (!(await history(dir)).includes(name)) throw Error("Unknown version")
  return fs.readFile(join(dir, "Versions", name), "utf8")
}
module.exports.freeze = freeze
module.exports.readVersion = readVersion
