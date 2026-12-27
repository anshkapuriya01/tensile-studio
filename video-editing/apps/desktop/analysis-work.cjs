// Each turn has one disposable folder. Keep the identity of directories we
// created outside the project. A matching filename in an imported project is
// never enough to authorize removal.
const fs = require("node:fs/promises")
const { join, basename } = require("node:path")
const { randomUUID } = require("node:crypto")
const { directory, atomic } = require("./projects.cjs")

async function remove(record, lease) {
  if (!/^\.chop-analysis-[a-z0-9]{6}$/i.test(lease.folder)) return
  const work = join(record.dir, lease.folder)
  const stat = await fs.lstat(work).catch(() => null)
  if (
    stat?.isDirectory() &&
    stat.ino === lease.ino &&
    stat.dev === lease.dev &&
    stat.birthtimeMs === lease.birthtimeMs
  )
    await fs.rm(work, { force: true, recursive: true })
}

async function analysisWork(library, record) {
  const work = await fs.mkdtemp(join(record.dir, ".chop-analysis-"))
  const { ino, dev, birthtimeMs } = await fs.lstat(work)
  const lease = {
    folder: basename(work),
    ino,
    dev,
    birthtimeMs,
    videoId: record.video.id,
    pid: process.pid,
    root: library.root,
  }
  let file
  if (library.analysisJournal) {
    file = join(library.analysisJournal, randomUUID() + ".json")
    await atomic(file, lease).catch(() => {})
  }
  return {
    folder: lease.folder,
    async dispose() {
      await remove(record, lease)
      if (file) await fs.rm(file, { force: true })
    },
  }
}

async function recoverAnalysis(library, profile) {
  const dir = (library.analysisJournal = await directory(
    join(profile, "analysis-journal")
  ))
  for (const entry of await fs.readdir(dir, { withFileTypes: true })) {
    if (!entry.isFile() || !/^[a-f0-9-]{36}\.json$/.test(entry.name)) continue
    try {
      const file = join(dir, entry.name)
      const lease = JSON.parse(await fs.readFile(file, "utf8"))
      if (lease.root !== library.root) continue
      try {
        process.kill(lease.pid, 0)
        continue
      } catch (e) {
        if (e.code !== "ESRCH") continue
      }
      const record = library.records.get(lease.videoId)
      if (record) await remove(record, lease)
      await fs.rm(file, { force: true })
    } catch {
      /* Keep unreadable leases for later recovery. */
    }
  }
}

module.exports = { analysisWork, recoverAnalysis }
