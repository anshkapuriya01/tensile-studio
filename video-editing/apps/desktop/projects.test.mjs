import { createRequire } from "node:module"
const require = createRequire(import.meta.url)
const test = require("node:test")
const assert = require("node:assert/strict")
const fs = require("node:fs/promises")
const { tmpdir } = require("node:os")
const { join } = require("node:path")
const { randomUUID } = require("node:crypto")
const { Projects, atomic, conversationPath } = require("./projects.cjs")
const { hash } = require("./history.cjs")

test("reopening a restored assembly uses its timing and keeps it generated", async (t) => {
  const root = await fs.mkdtemp(join(tmpdir(), "chop-restore-"))
  t.after(() => fs.rm(root, { recursive: true, force: true }))
  const project = join(root, "Projects", "Example")
  const dir = join(project, "Videos", "Cut")
  await fs.mkdir(dir, { recursive: true })
  const html =
    '<div data-composition-id="stage" data-duration="5" data-width="1280" data-height="720"></div>'
  const id = randomUUID()
  await atomic(join(project, "project.json"), { name: "Example" })
  await atomic(join(dir, "video.json"), {
    id,
    title: "Cut",
    generated: hash(html),
    duration: 3,
  })
  await atomic(
    join(dir, "conversation.jsonl"),
    JSON.stringify({ text: "Trim", assets: [] })
  )
  await atomic(join(dir, "index.html"), html)
  const library = new Projects(root)
  await library.open()
  const { video } = library.records.get(id)
  assert.equal(video.duration, 5)
  assert.equal(video.revision, undefined)
})

test("threads share the cut but keep independent history across moves and stale saves", async (t) => {
  const root = await fs.mkdtemp(join(tmpdir(), "chop-threads-"))
  t.after(() => fs.rm(root, { recursive: true, force: true }))
  const library = await new Projects(root).open()
  const id = randomUUID(),
    threadId = randomUUID()
  const video = await library.save({
    id,
    title: "Episode",
    project: "Series",
    time: 1,
    messages: [{ role: "user", text: "Original brief", assets: [] }],
  })
  const { dir } = library.records.get(id)
  const cut =
    '<div data-composition-id="stage" data-duration="5" data-width="1280" data-height="720"></div>'
  await atomic(join(dir, "index.html"), cut)
  const scope = { kind: "thread", id, videoId: id }
  const targets = [randomUUID()]
  const workers = [{ id: "worker-1", label: "Titles", status: "completed" }]
  const separate = {
    id: threadId,
    time: 2,
    messages: [
      { role: "user", text: "Alternate titles", assets: [], targets },
      { role: "assistant", text: "Options", assets: [], targets, workers },
    ],
  }
  const saved = await library.save({
    ...video,
    time: 2,
    threadId,
    threads: [separate],
  })
  assert.equal(saved.threadId, undefined)
  assert.equal(saved.messages.length, 1)
  assert.doesNotMatch(
    await fs.readFile(join(dir, "conversation.jsonl"), "utf8"),
    /Alternate titles/
  )
  assert.doesNotMatch(
    await fs.readFile(conversationPath(dir, id, threadId), "utf8"),
    /Original brief/
  )
  const followUp = {
    role: "user",
    text: "Use @Original",
    assets: [{ id: randomUUID(), name: "Original", scope }],
  }
  await library.save({
    ...saved,
    time: 3,
    threadId,
    threads: [{ ...separate, messages: [...separate.messages, followUp] }],
  })
  await assert.rejects(
    library.save({ ...saved, threadId }),
    /Conversation changed/
  )
  // A primary-thread append from an older view must leave the sibling intact.
  const moved = await library.save({
    ...video,
    title: "Renamed",
    project: "Finals",
    time: 4,
    messages: [...video.messages, { role: "user", text: "Next", assets: [] }],
  })
  assert.equal(moved.threads[0].messages.length, 3)
  const reopened = await new Projects(root).open()
  assert.deepEqual(reopened.warnings, [])
  const record = reopened.records.get(id)
  assert.equal(record.video.duration, 5)
  assert.equal(await fs.readFile(join(record.dir, "index.html"), "utf8"), cut)
  assert.deepEqual(
    record.video.messages.map((m) => m.text),
    ["Original brief", "Next"]
  )
  const [thread] = record.video.threads
  assert.equal(thread.time, 3)
  assert.equal(thread.id, threadId)
  assert.deepEqual(thread.messages[0].targets, targets)
  assert.deepEqual(thread.messages[1].workers, workers)
  assert.deepEqual(thread.messages[1].targets, targets)
  assert.deepEqual(thread.messages[2].assets[0].scope, scope)
  assert.throws(() => conversationPath(dir, id, "../outside"), /Invalid thread/)
  const manifest = join(record.dir, "video.json")
  const metadata = JSON.parse(await fs.readFile(manifest, "utf8"))
  assert.deepEqual(metadata.threads, [{ id: threadId, time: 3 }])
  delete metadata.threads
  await atomic(manifest, metadata)
  const restored = await new Projects(root).open()
  assert.deepEqual(
    restored.records.get(id).video.threads[0].messages,
    thread.messages
  )
  const path = conversationPath(record.dir, id, threadId)
  const imported = {
    ...followUp,
    assets: [{ ...followUp.assets[0], origin: { invalid: true } }],
    workers: [null, ...workers],
    targets: [false, ...targets],
  }
  await atomic(path, JSON.stringify(imported))
  const loaded = (await new Projects(root).open()).records.get(id).video
    .threads[0].messages[0]
  assert.equal(loaded.assets[0].origin, undefined)
  assert.deepEqual(loaded.workers, workers)
  assert.deepEqual(loaded.targets, targets)
  await atomic(
    path,
    JSON.stringify({
      ...imported,
      assets: [{ ...imported.assets[0], scope: { kind: "bad", id } }],
    })
  )
  const damaged = await new Projects(root).open()
  assert.equal(damaged.warnings.length, 1)
  assert.equal(damaged.records.get(id).video.messages.length, 2)
  assert.equal(damaged.records.get(id).video.threads.length, 0)
})

test("media from any thread can travel from unfiled to another project independently", async (t) => {
  const root = await fs.mkdtemp(join(tmpdir(), "chop-mention-"))
  t.after(() => fs.rm(root, { recursive: true, force: true }))
  let library = await new Projects(root).open()
  const video = await library.save({
    id: randomUUID(),
    title: "Reel",
    project: "",
    time: 1,
    messages: [{ text: "Start", assets: [] }],
  })
  const threadId = randomUUID()
  const originals = {}
  const assets = []
  for (const name of ["Clip.png", "Example.png"]) {
    const asset = {
      id: randomUUID(),
      name,
      mime: "image/png",
      reference: name === "Example.png",
    }
    const path = join(root, name)
    await fs.writeFile(path, name)
    originals[asset.id] = { path }
    assets.push(asset)
  }
  const source = await library.save(
    {
      ...video,
      time: 2,
      threadId,
      threads: [
        { id: threadId, time: 2, messages: [{ text: "Sources", assets }] },
      ],
    },
    originals
  )
  const copies = source.threads[0].messages[0].assets.map((a) => ({
    ...a,
    id: randomUUID(),
    sourceVideo: source.id,
  }))
  const destination = {
    id: randomUUID(),
    title: "Other",
    project: "Campaign",
    time: 3,
    messages: [{ text: "Copy", assets: copies }],
  }
  await assert.rejects(
    library.save({
      ...destination,
      messages: [
        {
          text: "Missing",
          assets: [{ ...copies[0], sourceVideo: randomUUID() }],
        },
      ],
    }),
    /Unavailable project asset/
  )
  await assert.rejects(
    library.save({
      ...destination,
      messages: [
        {
          text: "Unknown",
          assets: [{ ...copies[0], media: "0".repeat(64) + ".mp4" }],
        },
      ],
    }),
    /Unavailable project asset/
  )
  await library.save(destination)
  await library.save({ ...source, project: "Moved" })
  library = await new Projects(root).open()
  assert.deepEqual(library.warnings, [])
  for (const project of ["Moved", "Campaign"]) {
    const pool = library.pools.get(project)
    assert.deepEqual([...pool.items.keys()], [copies[0].media])
    assert.equal(
      await fs.readFile(join(pool.dir, "References", copies[1].media), "utf8"),
      "Example.png"
    )
  }
  await library.trashVideo(source.id, (dir) =>
    fs.rename(dir, join(root, "trash"))
  )
  const copy = library.records.get(destination.id)
  for (const a of copy.video.messages[0].assets) {
    assert.equal(a.sourceVideo, undefined)
    assert.equal(
      await fs.readFile(join(copy.dir, "assets", a.media), "utf8"),
      a.name
    )
  }
})

test("preview streams only the requested bytes, including reverse and tail seeks", async (t) => {
  const { streamMedia } = require("./media.cjs")
  const root = await fs.mkdtemp(join(tmpdir(), "chop-range-"))
  t.after(() => fs.rm(root, { recursive: true, force: true }))
  const path = join(root, "video.mp4")
  await fs.writeFile(path, "0123456789")
  const read = (range, method = "GET") =>
    streamMedia(
      path,
      new Request("chop://test/video.mp4", {
        method,
        headers: range ? { range } : {},
      })
    )
  for (const [range, start, end] of [
    ["bytes=7-", 7, 9],
    ["bytes=1-4", 1, 4],
    ["bytes=-2", 8, 9],
    ["bytes=0-100", 0, 9],
  ]) {
    const res = await read(range)
    assert.equal(res.status, 206)
    assert.equal(res.headers.get("Content-Range"), `bytes ${start}-${end}/10`)
    assert.equal(res.headers.get("Content-Length"), String(end - start + 1))
    assert.equal(await res.text(), "0123456789".slice(start, end + 1))
  }
  for (const range of ["bytes=15-", "bytes=9-3", "bytes=-0", "bytes=0-2,4-5"]) {
    const res = await read(range)
    assert.equal(res.status, 416)
    assert.equal(res.headers.get("Content-Range"), "bytes */10")
  }
  const head = await read(null, "HEAD")
  assert.equal(head.headers.get("Accept-Ranges"), "bytes")
  assert.equal(head.headers.get("Content-Length"), "10")
  assert.equal(head.body, null)
  assert.equal(await (await read()).text(), "0123456789")
})

test("project media stays separate from reference files and survives moves", async (t) => {
  const root = await fs.mkdtemp(join(tmpdir(), "chop-pool-"))
  t.after(() => fs.rm(root, { recursive: true, force: true }))
  const library = await new Projects(root).open()
  const id = randomUUID()
  const clip = {
    id: randomUUID(),
    name: "Bumper.png",
    mime: "image/png",
    reference: false,
    note: "",
  }
  const ref = {
    ...clip,
    id: randomUUID(),
    name: "Reference.png",
    reference: true,
    note: "Borrow this palette",
  }
  const sources = {}
  for (const asset of [clip, ref]) {
    const path = join(root, asset.name)
    await fs.writeFile(path, asset.name)
    sources[asset.id] = { path }
  }
  const saved = await library.save(
    {
      id,
      title: "First",
      project: "Series",
      time: 1,
      messages: [{ text: "Use the reference", assets: [clip, ref] }],
    },
    sources
  )
  assert.equal(saved.duration, 0)
  const [pool] = library.mediaList()
  assert.deepEqual(
    pool.items.map((a) => a.name),
    ["Bumper.png"]
  )
  const original = pool.items[0]
  await library.save({ ...saved, project: "Other" })
  const reopened = await new Projects(root).open()
  assert.deepEqual(reopened.warnings, [])
  assert.equal(reopened.mediaList().length, 2)
  for (const pool of reopened.mediaList())
    assert.deepEqual(
      pool.items.map((a) => a.media),
      [original.media]
    )
  const next = await reopened.save({
    id: randomUUID(),
    project: "Series",
    title: "Second",
    time: 2,
    messages: [{ text: "Reuse", assets: [original] }],
  })
  assert.equal(next.duration, 0)
  const media = original.media
  await reopened.addMedia("New", [], {})
  await assert.rejects(
    reopened.changeMedia("Series", [media, "../x"], { to: "New" })
  )
  await assert.rejects(
    reopened.changeMedia("Series", [media], { to: "Missing" })
  )
  await reopened.changeMedia("Series", [media], {
    to: "New",
    title: "Intro.png",
  })
  await reopened.save({ ...next, title: "Still works" })
  const moved = await new Projects(root).open()
  assert.equal(moved.pools.get("Series").items.size, 0)
  assert.equal(moved.pools.get("New").items.get(media).name, "Intro.png")
  assert.equal(
    await fs.readFile(
      join(moved.records.get(next.id).dir, "assets", media),
      "utf8"
    ),
    clip.name
  )
  await moved.changeMedia("New", [media], { to: null })
  const deleted = await new Projects(root).open()
  assert.equal(deleted.pools.get("New").items.size, 0)
  await deleted.changeMedia("New", [media], { restore: true })
  assert.equal(deleted.pools.get("New").items.get(media).name, "Intro.png")
  await deleted.addMedia("Series", [clip], sources)
  assert.equal(deleted.pools.get("Series").items.size, 1)
  await assert.rejects(
    deleted.trashMedia("New", media, async () => {
      throw Error("Trash unavailable")
    }),
    /Trash unavailable/
  )
  assert.equal(deleted.pools.get("New").items.size, 1)
  await deleted.trashMedia("New", media, (path) =>
    fs.rename(path, join(root, "trashed"))
  )
  assert.equal(await fs.readFile(join(root, "trashed"), "utf8"), clip.name)
  assert.equal(await fs.readFile(sources[clip.id].path, "utf8"), clip.name)
  assert.equal((await new Projects(root).open()).pools.get("New").items.size, 0)
  const refMedia = saved.messages[0].assets[1].media
  await assert.rejects(
    reopened.save({
      id: randomUUID(),
      title: "Third",
      project: "Series",
      time: 3,
      messages: [
        { text: "not in pool", assets: [{ ...original, media: refMedia }] },
      ],
    }),
    /Unavailable project asset/
  )
})

test("model labels use profile, cache and Claude preferences without exposing other settings", async (t) => {
  const { modelSettings } = require("./model-settings.cjs")
  const root = await fs.mkdtemp(join(tmpdir(), "chop-models-"))
  t.after(() => fs.rm(root, { recursive: true, force: true }))
  const env = { CODEX_HOME: root, CLAUDE_CONFIG_DIR: root }
  await fs.writeFile(
    join(root, "config.toml"),
    'model="first"\nprofile="video"\n[profiles.video]\nmodel="cut"\nmodel_reasoning_effort="high"'
  )
  await fs.writeFile(
    join(root, "settings.json"),
    JSON.stringify({
      model: "sonnet",
      env: { CLAUDE_CODE_EFFORT_LEVEL: "low", other: "private" },
    })
  )
  await fs.writeFile(
    join(root, "models_cache.json"),
    JSON.stringify({
      models: [
        {
          visibility: "list",
          slug: "cut",
          default_reasoning_level: "medium",
          supported_reasoning_levels: [{ effort: "high" }],
        },
      ],
    })
  )
  assert.deepEqual(await modelSettings(root, env), {
    codex: { model: "cut", effort: "high" },
    claude: { model: "sonnet", effort: "low" },
    models: [{ slug: "cut", levels: ["high"], defaultEffort: "medium" }],
  })
  await fs.writeFile(join(root, "config.toml"), "invalid")
  const missing = await modelSettings(root, { ...env, ANTHROPIC_MODEL: "opus" })
  assert.deepEqual(missing.codex, { model: "", effort: "" })
  assert.equal(missing.claude.model, "opus")
})

test("Claude aliases resolve to the versions the CLI reports", async (t) => {
  const { claudeModels } = require("./model-settings.cjs")
  const { modelName } = await import("./src/modelChoices.ts")
  const root = await fs.mkdtemp(join(tmpdir(), "chop-claude-"))
  t.after(() => fs.rm(root, { recursive: true, force: true }))
  const reply = JSON.stringify({
    type: "control_response",
    response: {
      response: {
        models: [
          { value: "opus", resolvedModel: "claude-opus-5-6" },
          {
            value: "claude-opus-4-6",
            resolvedModel: "claude-opus-4-6",
            overflow: true,
            supportedEffortLevels: ["low"],
          },
        ],
      },
    },
  })
  await fs.writeFile(
    join(root, "claude"),
    "#!/bin/sh\nread request\necho '" + reply + "'\n",
    { mode: 0o755 }
  )
  assert.deepEqual(await claudeModels(root, { PATH: root + ":/bin" }), [
    { slug: "opus", resolved: "claude-opus-5-6", older: false, levels: [] },
    {
      slug: "claude-opus-4-6",
      resolved: "claude-opus-4-6",
      older: true,
      levels: ["low"],
    },
  ])
  assert.deepEqual(
    [
      "claude-opus-5-6",
      "claude-haiku-4-5-20251001",
      "claude-sonnet-5",
      "claude-opus-5-6[1m]",
      "opus",
      "gpt-6-luna",
      "gpt-5.10",
      "vendor/custom",
    ].map(modelName),
    [
      "Opus 5.6",
      "Haiku 4.5",
      "Sonnet 5",
      "Opus 5.6 · 1M",
      "Opus",
      "GPT-6 Luna",
      "GPT-5.10",
      "vendor/custom",
    ]
  )
})

test("generated titles keep the folder and never replace a chosen name", async (t) => {
  const { titleFrom, fastModel } = require("./titles.cjs")
  const root = await fs.mkdtemp(join(tmpdir(), "chop-titles-"))
  t.after(() => fs.rm(root, { recursive: true, force: true }))
  const library = await new Projects(root).open()
  const id = randomUUID()
  const threadId = randomUUID()
  const message = { role: "user", text: "hey", assets: [] }
  const video = await library.save({
    id,
    title: "hey",
    project: "",
    time: 1,
    messages: [message],
  })
  await library.save({
    ...video,
    time: 2,
    threadId,
    threads: [{ id: threadId, time: 2, messages: [message] }],
  })
  const { dir } = library.records.get(id)
  const both = { video: true, thread: true }
  assert.deepEqual(
    await library.retitle(id, id, "Launch teaser", { title: "hey" }, both),
    { title: "Launch teaser", threadTitle: "Launch teaser" }
  )
  assert.deepEqual(
    await library.retitle(id, threadId, "Colour pass", { title: "hey" }, both),
    { title: undefined, threadTitle: "Colour pass" }
  )
  // The name changed after this request was sent.
  assert.equal(
    await library.retitle(id, id, "Late", { title: "hey" }, both),
    null
  )
  const current = library.records.get(id)
  const next = await library.save({
    ...current.video,
    time: 3,
    messages: [...current.video.messages, { ...message, text: "Go on" }],
  })
  assert.equal(library.records.get(id).dir, dir)
  const reopened = (await new Projects(root).open()).records.get(id)
  assert.equal(reopened.dir, dir)
  assert.equal(reopened.video.title, "Launch teaser")
  assert.equal(reopened.video.threadTitle, "Launch teaser")
  assert.equal(reopened.video.threads[0].threadTitle, "Colour pass")
  await library.save({ ...next, title: "My cut" })
  assert.match(library.records.get(id).dir, /My cut - /)
  assert.equal(
    titleFrom('"Autumn launch teaser."\nMore'),
    "Autumn launch teaser"
  )
  assert.equal(titleFrom("**Title: Beach day**"), "Beach day")
  assert.equal(titleFrom("NONE"), "")
  assert.equal(titleFrom("I can help with that. ".repeat(6)), "")
  assert.equal(fastModel("claude", []), "haiku")
  assert.equal(
    fastModel(
      "codex",
      ["gpt-5.6-luna", "gpt-6-luna", "gpt-6"].map((slug) => ({ slug }))
    ),
    "gpt-6-luna"
  )
})

test("derived footage survives replacement, variation, and reopening", async (t) => {
  const { snapshot, history, readVersion, freeze } = require("./history.cjs")
  const { variation } = require("./variations.cjs")
  const root = await fs.mkdtemp(join(tmpdir(), "chop-history-"))
  t.after(() => fs.rm(root, { recursive: true, force: true }))
  const library = await new Projects(root).open()
  const id = randomUUID()
  const parent = await library.ensureProject("Weekly")
  const dir = join(parent, "Videos", "Original")
  await fs.mkdir(join(dir, "edit"), { recursive: true })
  const file = join(dir, "edit", "Hero shot.mp4")
  const html =
    '<div data-composition-id="stage" data-duration="3" data-width="720" data-height="1280"><video src="edit/Hero%20shot.mp4"></video></div>'
  await fs.writeFile(file, "take one")
  await fs.writeFile(join(dir, "index.html"), html)
  const video = {
    id,
    project: "Weekly",
    title: "Original",
    duration: 3,
    messages: [{ text: "Private brief", assets: [], role: "user" }],
  }
  await atomic(join(dir, "video.json"), { id, title: video.title })
  await atomic(
    join(dir, "conversation.jsonl"),
    JSON.stringify(video.messages[0]) + "\n"
  )
  library.records.set(id, { dir, video })
  const earlier = await freeze(dir, html)
  const copy = await variation(library, id)
  assert.notEqual(copy.id, id)
  assert.doesNotMatch(JSON.stringify(copy.messages), /Private brief/)
  await fs.writeFile(file, "take two")
  await snapshot(dir, "agent", earlier)
  const [saved] = await history(dir)
  const target = "Versions/Media/" + hash("take one") + ".mp4"
  assert.ok((await readVersion(dir, saved)).includes(target))
  assert.equal(await fs.readFile(join(dir, target), "utf8"), "take one")
  assert.notEqual(await freeze(dir, html, false), earlier)
  assert.equal(
    await fs.readFile(join(library.records.get(copy.id).dir, target), "utf8"),
    "take one"
  )
  assert.equal(await fs.readFile(file, "utf8"), "take two")
  const reopened = await new Projects(root).open()
  assert.equal(reopened.records.get(copy.id).video.duration, 3)
  await fs.unlink(file)
  await assert.rejects(freeze(dir, html), /Missing media/)
  await fs.symlink(join(dir, target), file)
  await assert.rejects(freeze(dir, html), /Missing media/)
  await assert.rejects(readVersion(dir, "../index.html"), /Unknown version/)
})

test("styles combine freely and load old metadata without requiring a category", async (t) => {
  const { styles, storeStyle } = require("./resources.cjs")
  const root = await fs.mkdtemp(join(tmpdir(), "chop-open-styles-"))
  t.after(() => fs.rm(root, { recursive: true, force: true }))
  const library = await new Projects(root).open()
  const input = {
    name: "OneLook",
    detail: "Keep breaths. Match the supplied terms. Fade to #aa2200.",
    assets: [],
  }
  const look = await storeStyle(library, input, {})
  const meta = join(root, "Styles", look.id, "style.json")
  const json = JSON.parse(await fs.readFile(meta, "utf8"))
  assert.equal(Object.hasOwn(json, "category"), false)
  await atomic(meta, { ...json, category: "Legacy", displayName: "One   Look" })
  const asset = { id: randomUUID(), name: "Terms.md", mime: "text/markdown" }
  const path = join(root, asset.name)
  await fs.writeFile(path, "Spell the product name as Tensile Studio.")
  const files = await storeStyle(
    library,
    { name: "OurWords", assets: [asset], detail: "" },
    { [asset.id]: { path } }
  )
  const loaded = await styles(root)
  assert.equal(loaded.length, 2)
  assert.equal(loaded.find((s) => s.id === look.id).displayName, "One Look")
  assert.equal(
    JSON.parse(await fs.readFile(meta, "utf8")).displayName,
    "One   Look"
  )
  const video = await library.save({
    id: randomUUID(),
    project: "First",
    title: "Both",
    time: 1,
    messages: [
      {
        text: "#OneLook #OurWords",
        assets: [look, files].map((s) => ({
          id: randomUUID(),
          style: true,
          styleId: s.id,
          name: s.name,
          reference: false,
          note: "",
        })),
      },
    ],
  })
  const [notes, words] = video.messages[0].assets
  assert.equal(notes.instructions, input.detail)
  assert.equal(words.styleFiles[0].name, "Terms.md")
  assert.equal(words.instructions, "")
  await assert.rejects(
    storeStyle(library, { name: "Empty", assets: [], detail: "" }, {}),
    /instructions or attach/
  )
})

test("a local community copy keeps its credit when renamed and used offline", async (t) => {
  const { styles, storeStyle } = require("./resources.cjs")
  const root = await fs.mkdtemp(join(tmpdir(), "chop-community-copy-"))
  t.after(() => fs.rm(root, { recursive: true, force: true }))
  const library = await new Projects(root).open()
  const community = { id: "public-post", author: "creator" }
  const original = await storeStyle(
    library,
    {
      name: "Warm",
      detail: "Keep the sky blue.",
      assets: [],
      community,
    },
    {}
  )
  await storeStyle(
    library,
    {
      id: original.id,
      name: "LateLight",
      detail: "Warm highlights. Keep the sky blue.",
      assets: [],
    },
    {}
  )
  const [edited] = await styles(root)
  assert.equal(edited.id, original.id)
  assert.deepEqual(edited.community, community)
  const video = await library.save({
    id: randomUUID(),
    project: "First",
    title: "Offline",
    time: 1,
    messages: [
      {
        text: "#LateLight",
        assets: [
          {
            id: randomUUID(),
            style: true,
            name: edited.name,
            styleId: edited.id,
            reference: false,
            note: "",
          },
        ],
      },
    ],
  })
  assert.equal(video.messages[0].assets[0].instructions, edited.detail)
})

test("project rename keeps pool URLs, styles, edits and reused names separate", async (t) => {
  const root = await fs.mkdtemp(join(tmpdir(), "chop-project-"))
  t.after(() => fs.rm(root, { recursive: true, force: true }))
  let library = await new Projects(root).open()
  const id = randomUUID(),
    asset = {
      id: randomUUID(),
      name: "Title.png",
      mime: "image/png",
      reference: false,
      note: "",
    }
  const path = join(root, asset.name)
  await fs.writeFile(path, "test asset")
  await library.save(
    {
      id,
      title: "One",
      project: "A",
      time: 1,
      messages: [{ text: "Use this", assets: [asset] }],
    },
    { [asset.id]: { path } }
  )
  const { styles, storeStyle, changeStyle } = require("./resources.cjs")
  const style = await storeStyle(
    library,
    { name: "Punchy", detail: "High contrast", assets: [], project: "A" },
    {}
  )
  const { src, media } = library.mediaList()[0].items[0]
  const key = new URL(src).pathname.split("/")[1]
  await library.ensureProject("Taken")
  await assert.rejects(library.changeProject("A", "Taken"))
  const renamed = await library.changeProject("A", "B")
  assert.deepEqual(
    renamed.map((p) => p.project),
    ["B", "Taken"]
  )
  await library.ensureProject("A")
  library = await new Projects(root).open()
  assert.equal(library.records.get(id).video.project, "B")
  assert.equal(library.pools.get("A").items.size, 0)
  assert.equal(library.pools.get("B").items.get(media).src, src)
  assert.equal(
    await fs.readFile(library.poolPath(key, media), "utf8"),
    "test asset"
  )
  assert.equal((await styles(root))[0].project, "B")
  const trash = (file) => fs.rename(file, join(root, "trash-" + randomUUID()))
  await assert.rejects(
    library.changeProject("B", null, () => Promise.reject(Error("locked")))
  )
  assert.equal((await styles(root))[0].project, "B")
  const moved = await library.save(
    {
      id: randomUUID(),
      title: "From B",
      project: "Taken",
      time: 2,
      messages: [
        { text: "Move draft", assets: [{ ...asset, media, poolKey: key }] },
      ],
    },
    {}
  )
  assert.equal(moved.messages[0].assets[0].media, media)
  assert.equal(library.pools.get("Taken").items.size, 1)
  await library.trashVideo(id, trash)
  assert.equal(library.records.has(id), false)
  assert.equal(library.pools.get("B").items.size, 1)
  await library.changeProject("B", null, trash)
  library = await new Projects(root).open()
  assert.equal(library.pools.has("B"), false)
  assert.equal(library.pools.has("A"), true)
  assert.equal((await styles(root))[0].project, undefined)
  await changeStyle(library, style.id, "Taken", trash)
  assert.equal((await styles(root))[0].project, "Taken")
  await assert.rejects(changeStyle(library, "../bad", null, trash))
  await changeStyle(library, style.id, null, trash)
  assert.deepEqual(await styles(root), [])
  assert.equal(await fs.readFile(path, "utf8"), "test asset")
})

test("Codex can wait six minutes for a retry and finish the same turn", async (t) => {
  const { launch } = require("./providers.cjs")
  t.mock.timers.enable({ apis: ["setTimeout"] })
  const statuses = []
  let advanced = false
  const job = launch({
    testing: true,
    provider: "codex",
    prompt: "Retry then finish",
    update(patch) {
      if ("retryStatus" in patch) statuses.push(patch.retryStatus)
      if (patch.retryStatus)
        queueMicrotask(() => {
          t.mock.timers.tick(360_000)
          advanced = true
        })
    },
  })
  t.after(() => job.stop())
  const result = await job.result
  assert.ok(advanced)
  assert.match(result.text, /Connected with \*\*codex\*\*/)
  assert.deepEqual(statuses, [
    "Codex is busy · Retrying automatically",
    undefined,
  ])
})

test(
  "a running tool can go quiet for longer than the agent idle timeout",
  { timeout: 5000 },
  async (t) => {
    const { launch } = require("./providers.cjs")
    t.mock.timers.enable({ apis: ["setTimeout"] })
    const labels = []
    const job = launch({
      testing: true,
      provider: "codex",
      prompt: "Quiet export",
      update(patch) {
        if (patch.steps) labels.push(patch.activity)
        if (patch.activity === "Rendering video")
          queueMicrotask(() => t.mock.timers.tick(600_000))
      },
    })
    t.after(() => job.stop())
    assert.match((await job.result).text, /Connected with \*\*codex\*\*/)
    assert.deepEqual(labels, ["Rendering video", "Reviewing results"])
  }
)

test(
  "Codex idle detection resumes after retry progress",
  { timeout: 5000 },
  async (t) => {
    const { launch } = require("./providers.cjs")
    t.mock.timers.enable({ apis: ["setTimeout"] })
    const job = launch({
      testing: true,
      provider: "codex",
      prompt: "Retry then stall",
      update(patch) {
        if (patch.activity === "Thinking")
          queueMicrotask(() => t.mock.timers.tick(180_000))
      },
    })
    t.after(() => job.stop())
    assert.match((await job.result).error, /stopped responding/)
  }
)

test("a reference note offers a style on the first cut, even with an empty agent response", async (t) => {
  const { prepareStyles, suggestions, dismiss } = require("./suggestions.cjs")
  const { styles, storeStyle } = require("./resources.cjs")
  const root = await fs.mkdtemp(join(tmpdir(), "chop-first-cut-"))
  t.after(() => fs.rm(root, { recursive: true, force: true }))
  const library = await new Projects(root).open()
  const id = randomUUID()
  const url = "https://example.org/demo"
  const note = "The typography and captions"
  const ref = {
    id: randomUUID(),
    reference: true,
    name: "example.org",
    url,
    note,
  }
  const input = {
    id,
    title: "First cut",
    project: "",
    time: 1,
    messages: [
      { role: "user", text: "Make a reel", assets: [ref] },
      { role: "assistant", text: "The first cut is ready.", assets: [] },
    ],
  }
  await library.save(input)
  const record = library.records.get(id)
  const turn = await prepareStyles(library, record)
  assert.match(turn.prompt, /on the first pass/)
  const scratch = turn.prompt.match(/\.chop-analysis-\w+/)[0]
  await atomic(join(record.dir, scratch, "styles.json"), { suggestions: [] })
  await turn.finish(true)
  assert.deepEqual(await suggestions(library, id), [])
  await atomic(
    join(record.dir, "index.html"),
    '<div data-composition-id="cut" data-duration="10" data-width="1080" data-height="1920"></div>'
  )
  const reopened = await new Projects(root).open()
  const video = reopened.records.get(id).video
  const list = () => suggestions(reopened, id)
  const [draft] = await list()
  assert.equal(draft.displayName, "Typography and captions")
  assert.equal(draft.operation, "create")
  assert.deepEqual(draft.links, [url])
  assert.ok(draft.detail.includes(note))
  assert.deepEqual(await styles(root), [])
  const first = video.messages[0].assets[0]
  first.note = ""
  assert.deepEqual(await list(), [])
  first.note = note
  const reply = video.messages.pop()
  assert.deepEqual(await list(), [])
  video.messages.push(reply)
  video.messages[0].assets.push({ style: true, name: "WarmFilm" })
  assert.deepEqual(await list(), [])
  video.messages[0].assets.pop()
  await dismiss(reopened, id, draft.key)
  assert.deepEqual(await suggestions(await new Projects(root).open(), id), [])
  first.note = "The opening titles"
  assert.equal((await list()).length, 1)
  await storeStyle(
    reopened,
    { name: "Existing", detail: "Opening titles", links: [url], assets: [] },
    {}
  )
  assert.deepEqual(await list(), [])
})

test("thread suggestions retain linked references and stills, and update only on approval", async (t) => {
  const { storeStyle, styles } = require("./resources.cjs")
  const { prepareStyles, suggestions, dismiss } = require("./suggestions.cjs")
  const root = await fs.mkdtemp(join(tmpdir(), "chop-style-thread-"))
  t.after(() => fs.rm(root, { recursive: true, force: true }))
  const library = await new Projects(root).open()
  const url = "https://example.org/reel?t=3"
  const original = join(root, "original.mp4")
  require("node:child_process").execFileSync("ffmpeg", [
    "-v",
    "error",
    "-f",
    "lavfi",
    "-i",
    "testsrc2=size=320x240:duration=1",
    "-c:v",
    "libx264",
    original,
  ])
  const ref = {
    id: randomUUID(),
    name: "demo.mp4",
    mime: "video/mp4",
    reference: true,
    url,
    note: "Use the ink texture.",
  }
  const video = await library.save(
    {
      id: randomUUID(),
      title: "Learning",
      project: "Example",
      time: 1,
      messages: [{ text: "Learn a style", role: "user", assets: [ref] }],
    },
    { [ref.id]: { path: original } }
  )
  const record = library.records.get(video.id)
  const stored = (await new Projects(root).open()).records.get(video.id).video
    .messages[0].assets[0]
  assert.equal(stored.url, url)
  const manual = await storeStyle(
    library,
    { name: "Ink", detail: "Soft ink", assets: [stored], cover: stored.id },
    {}
  )
  assert.deepEqual(manual.links, [url])
  assert.equal(manual.assets.length, 1)
  assert.equal(manual.assets[0].mime, "image/jpeg")
  assert.equal(manual.cover, manual.assets[0].media)
  const ask = async (items) => {
    const task = await prepareStyles(library, record)
    const scratch = task.prompt.match(/\.chop-analysis-\w+/)[0]
    const dir = join(record.dir, scratch)
    await fs.writeFile(join(dir, "temporary.mp4"), "expendable media")
    await atomic(join(dir, "styles.json"), { suggestions: items })
    await task.finish(true)
    await assert.rejects(fs.stat(dir), { code: "ENOENT" })
    return suggestions(library, video.id)
  }
  const lesson = {
    name: "Ink",
    styleId: manual.id,
    detail: "Keep the bleed, omit shadows.",
    reason: "Three iterations refined the edge.",
  }
  const [proposal] = await ask([lesson])
  assert.equal(proposal.id, manual.id)
  assert.deepEqual(proposal.links, [url])
  assert.equal((await styles(root))[0].detail, manual.detail)
  const revised = await storeStyle(
    library,
    { ...proposal, assets: [], cover: proposal.assets[0].id },
    {}
  )
  assert.equal(revised.id, manual.id)
  assert.equal(revised.detail, lesson.detail)
  assert.equal(revised.assets.length, 1)
  assert.deepEqual(await suggestions(library, video.id), [])
  await assert.rejects(
    storeStyle(library, { ...proposal, assets: [] }, {}),
    /changed/
  )
  const later = await library.save({
    id: randomUUID(),
    title: "Another edit",
    project: "Elsewhere",
    time: 2,
    messages: [
      {
        text: "Reuse",
        assets: [
          { name: "Ink", id: randomUUID(), style: true, styleId: manual.id },
        ],
      },
    ],
  })
  const reusable = later.messages[0].assets[0]
  assert.equal(reusable.instructions, lesson.detail)
  assert.deepEqual(reusable.styleLinks, [url])
  assert.equal(reusable.styleFiles.length, 1)
  assert.match(reusable.styleFiles[0].file, /\.jpg$/)
  const edit = join(record.dir, "edit")
  await fs.mkdir(edit)
  await fs.copyFile(
    join(root, "Styles", manual.id, "Assets", manual.cover),
    join(edit, "contact-sheet.jpg")
  )
  await fs.symlink(original, join(edit, "unsafe.jpg"))
  const [visual, other] = await ask([
    {
      name: "  Marker captions  +   word-by-word titles ",
      detail: "Match the grain",
      images: [
        "edit/contact-sheet.jpg",
        "edit/unsafe.jpg",
        "edit/../video.json",
      ],
    },
    { name: "Timing", detail: "Cut on stressed words", visual: false },
  ])
  assert.deepEqual(
    visual.assets.map((a) => a.name),
    ["contact-sheet.jpg"]
  )
  assert.equal(visual.displayName, "Marker captions + word-by-word titles")
  assert.equal(visual.name, "Marker-captions-word-by-word-titles")
  assert.equal(other.cover, "none")
  assert.deepEqual(other.assets, [])
  assert.deepEqual(
    (await ask([])).map((s) => s.key),
    [visual.key, other.key]
  )
  await dismiss(library, video.id, other.key)
  const saved = await storeStyle(
    library,
    { ...visual, assets: [], cover: visual.assets[0].id },
    {}
  )
  assert.equal(saved.assets[0].name, "contact-sheet.jpg")
  const reopened = await new Projects(root).open()
  const marker = (await styles(root)).find((s) => s.id === saved.id)
  assert.equal(marker.displayName, visual.displayName)
  assert.equal(marker.name, visual.name)
  assert.deepEqual(await suggestions(reopened, video.id), [])
  assert.ok((await fs.stat(original)).size > 0)
})

test("abandoned analysis recovery removes only recorded, unchanged folders from dead sessions", async (t) => {
  const { analysisWork, recoverAnalysis } = require("./analysis-work.cjs")
  const root = await fs.mkdtemp(join(tmpdir(), "chop-analysis-"))
  t.after(() => fs.rm(root, { recursive: true, force: true }))
  const library = await new Projects(root).open()
  const { id } = await library.save({
    id: randomUUID(),
    title: "Edit",
    project: "",
    time: 1,
    messages: [{ text: "hello", assets: [] }],
  })
  const record = library.records.get(id)
  await recoverAnalysis(library, root)
  const a = await analysisWork(library, record)
  const b = await analysisWork(library, record)
  const temp = join(record.dir, a.folder)
  const replaced = join(record.dir, b.folder)
  await fs.writeFile(join(temp, "analysis.mp4"), "generated")
  await recoverAnalysis(library, root)
  await fs.stat(temp)
  await fs.rename(replaced, replaced + "-former")
  await fs.mkdir(replaced)
  await fs.writeFile(join(replaced, "original.mp4"), "keep")
  const unknown = join(record.dir, ".chop-analysis-ABC123")
  await fs.mkdir(unknown)
  for (const name of await fs.readdir(library.analysisJournal)) {
    const file = join(library.analysisJournal, name)
    const lease = JSON.parse(await fs.readFile(file, "utf8"))
    await atomic(file, { ...lease, pid: 2000000000 })
  }
  await recoverAnalysis(library, root)
  await assert.rejects(fs.stat(temp), { code: "ENOENT" })
  assert.equal(
    await fs.readFile(join(replaced, "original.mp4"), "utf8"),
    "keep"
  )
  await fs.stat(unknown)
})

test("agent catalog spans projects and stale or unapproved changes cannot alter a style", async (t) => {
  const {
    storeStyle,
    styles,
    changeStyle,
    removeSuggestedStyle,
  } = require("./resources.cjs")
  const { prepareStyles, suggestions } = require("./suggestions.cjs")
  const root = await fs.mkdtemp(join(tmpdir(), "chop-style-catalog-"))
  t.after(() => fs.rm(root, { recursive: true, force: true }))
  const library = await new Projects(root).open()
  await library.ensureProject("Original")
  const id = randomUUID()
  await library.save({
    id,
    project: "Elsewhere",
    title: "Another video",
    time: 1,
    messages: [{ text: "Review", assets: [] }],
  })
  const asset = { id: randomUUID(), name: "Transcript.txt", mime: "text/plain" }
  const path = join(root, asset.name)
  await fs.writeFile(path, "Keep this source")
  const original = await storeStyle(
    library,
    {
      name: "Notes",
      project: "Original",
      detail: "Use the same rhythm",
      assets: [asset],
    },
    { [asset.id]: { path } }
  )
  const record = library.records.get(id)
  async function suggest(change) {
    const turn = await prepareStyles(library, record)
    const folder = join(record.dir, turn.prompt.match(/\.chop-analysis-\w+/)[0])
    const index = JSON.parse(
      await fs.readFile(join(folder, "catalog.json"), "utf8")
    )
    assert.equal(index.styles[0].id, original.id)
    const entry = JSON.parse(
      await fs.readFile(join(folder, "details.jsonl"), "utf8")
    )
    assert.equal(entry.detail, original.detail)
    assert.equal(
      await fs.readFile(entry.assets[0].path, "utf8"),
      "Keep this source"
    )
    await atomic(join(folder, "styles.json"), {
      suggestions: [
        { styleId: original.id, version: entry.version, ...change },
      ],
    })
    await turn.finish(true)
    return suggestions(library, id)
  }
  assert.deepEqual(await suggest({ project: "Missing" }), [])
  const [rename] = await suggest({ rename: "Brush Notes" })
  assert.equal(rename.project, "Original")
  assert.equal(rename.name, "Brush-Notes")
  await assert.rejects(
    storeStyle(library, { ...rename, project: undefined, assets: [] }, {}),
    /project/
  )
  const renamed = await storeStyle(library, { ...rename, assets: [] }, {})
  assert.equal(renamed.id, original.id)
  assert.equal(renamed.project, "Original")
  const [move] = await suggest({ project: "" })
  assert.equal(move.requestedProject, "")
  assert.equal(move.project, undefined)
  assert.equal((await styles(root))[0].project, "Original")
  await storeStyle(library, { ...move, assets: [] }, {})
  const [removal] = await suggest({ operation: "remove" })
  await assert.rejects(
    storeStyle(library, { ...removal, assets: [] }, {}),
    /changed/
  )
  const trash = (dir) => fs.rename(dir, join(root, "Test-trash"))
  await changeStyle(library, original.id, "Original", trash)
  await assert.rejects(
    removeSuggestedStyle(library, id, removal.key, trash),
    /changed/
  )
  assert.equal((await styles(root))[0].id, original.id)
  const [fresh] = await suggest({ operation: "remove" })
  await removeSuggestedStyle(library, id, fresh.key, trash)
  assert.deepEqual(await styles(root), [])
  assert.equal(await fs.readFile(path, "utf8"), "Keep this source")
})

test("the timeline edits the actual cut, protects sources and reports only outstanding manual edits", async (t) => {
  const { timeline, manualContext } = require("./timeline.cjs")
  const dir = await fs.mkdtemp(join(tmpdir(), "chop-timeline-"))
  t.after(() => fs.rm(dir, { recursive: true, force: true }))
  const index = join(dir, "index.html")
  const media = hash("original") + ".mp4"
  await fs.mkdir(join(dir, "assets"))
  await fs.writeFile(join(dir, "assets", media), "original")
  const stage =
    '<div data-composition-id="stage" data-duration="0" data-width="640" data-height="360"></div>'
  const source = {
    id: randomUUID(),
    media,
    name: "Kyoto.mp4",
    mime: "video/mp4",
    duration: 8,
  }
  const record = {
    dir,
    video: {
      generated: hash(stage),
      duration: 0,
      messages: [{ assets: [source] }],
    },
  }
  await fs.writeFile(index, stage)
  const read = () => fs.readFile(index, "utf8")
  const current = () => timeline(record)
  const act = async (op) =>
    timeline(record, { revision: (await current()).revision, ...op })
  const context = async () => manualContext(record, await read())
  assert.equal(await context(), null)
  const original = await current()
  assert.deepEqual(original.clips, [])
  await assert.rejects(act({ add: { assetId: "unknown", start: 0 } }))
  await act({ add: { assetId: source.id, start: 0 } })
  const [clip] = (await current()).clips
  await assert.rejects(act({ ...clip, start: NaN }), /timing/)
  await assert.rejects(act({ ...clip, track: -1 }), /track/)
  await assert.rejects(act({ ...clip, offset: 1 }), /source length/)
  await assert.rejects(act({ action: "split", id: clip.id, at: 8 }), /inside/)
  await assert.rejects(
    timeline(record, { ...clip, revision: original.revision }),
    /changed/
  )
  await act({ action: "undo" })
  assert.equal(await read(), stage)
  assert.equal(await context(), null)
  await act({ action: "redo" })
  await act({ action: "split", id: clip.id, at: 2.375 })
  const [left, right] = (await current()).clips
  assert.equal(left.duration, 2.375)
  assert.equal(right.offset, 2.375)
  assert.equal(right.duration, 5.625)
  assert.notEqual(left.id, right.id)
  assert.notEqual(left.domId, right.domId)
  await act({ ...right, track: 3, start: 4.25 })
  assert.equal(record.video.duration, 9.875)
  const note = await context()
  assert.match(note.prompt, /manually edited/)
  assert.match(note.prompt, /"track":3,"start":4.25/)
  assert.match(note.prompt, /"sourceIn":2.375/)
  assert.equal((await context()).prompt, note.prompt)
  await note.acknowledge()
  assert.equal(await context(), null)
  await act({ action: "undo" })
  assert.equal((await current()).canRedo, true)
  await act({ action: "delete", id: right.id })
  assert.equal((await current()).canRedo, false)
  assert.equal((await current()).clips.length, 1)
  assert.equal(record.video.duration, 2.375)
  assert.equal(
    await fs.readFile(join(dir, "assets", media), "utf8"),
    "original"
  )
  await fs.writeFile(index, stage.replace('duration="0"', 'duration="12"'))
  assert.equal((await current()).canUndo, false)
  assert.equal(await context(), null)
})

test("manual caption fixes and range removals use the same guarded timeline history", async (t) => {
  const { timeline, manualContext } = require("./timeline.cjs")
  const dir = await fs.mkdtemp(join(tmpdir(), "chop-layered-"))
  t.after(() => fs.rm(dir, { recursive: true, force: true }))
  const index = join(dir, "index.html")
  const stage =
    '<div data-composition-id="stage" data-duration="6" data-width="800" data-height="450">'
  const html =
    stage +
    '<video id="v" data-start="0" data-track-index="0" data-duration="5" data-media-start="2"></video>' +
    '<p id="a" data-start="0" data-track-index="1" data-duration="2">First</p>' +
    '<p id="b" data-start="3" data-track-index="1" data-duration="2">First</p></div>'
  const record = { dir, video: { duration: 6, messages: [] } }
  await fs.writeFile(index, html)
  const read = () => fs.readFile(index, "utf8")
  const initial = await timeline(record)
  const change = (op) => timeline(record, { revision: initial.revision, ...op })
  await assert.rejects(change({ remove: { start: 1, end: 2 } }), /layered/)
  await assert.rejects(
    change({
      action: "reorder",
      id: initial.clips[0].id,
      otherId: initial.clips[1].id,
    }),
    /same track/
  )
  assert.equal(await read(), html)
  assert.equal(await manualContext(record, html), null)
  await change({
    ...initial.clips[1],
    text: "Meet <Kyoto> & friends",
    all: true,
  })
  assert.doesNotMatch(await read(), /<Kyoto>/)
  const fixed = await timeline(record)
  assert.deepEqual(
    fixed.clips.slice(1).map((c) => c.text),
    ["Meet <Kyoto> & friends", "Meet <Kyoto> & friends"]
  )
  assert.equal(record.video.duration, 6)
  const note = await manualContext(record, await read())
  assert.match(note.prompt, /Meet <Kyoto> & friends/)
  await timeline(record, { revision: fixed.revision, action: "undo" })
  assert.equal(await read(), html)
  assert.equal(await manualContext(record, html), null)
})

test("global media is opt-in, survives reopening and leaves independent copies in edits", async (t) => {
  const root = await fs.mkdtemp(join(tmpdir(), "chop-global-"))
  t.after(() => fs.rm(root, { recursive: true, force: true }))
  const library = await new Projects(root).open()
  const source = { id: randomUUID(), name: "Theme.wav", mime: "audio/wav" }
  const path = join(root, source.name)
  await fs.writeFile(path, "theme music")
  await library.addMedia("First", [source], { [source.id]: { path } })
  const [item] = library.mediaList()[0].items
  await library.changeMedia("First", [item.media], { to: "", copy: true })
  await library.changeMedia("", [item.media], { to: "", title: "Shared.wav" })
  assert.equal(
    library.pools.get("First").items.get(item.media).name,
    source.name
  )
  await library.changeProject("First", null, (dir) =>
    fs.rename(dir, join(root, "trash"))
  )
  const reopened = await new Projects(root).open()
  assert.equal(reopened.pools.size, 0)
  const [global] = reopened.mediaList()
  assert.equal(global.project, "")
  assert.equal(global.items[0].name, "Shared.wav")
  const id = randomUUID()
  await reopened.save({
    id,
    title: "Second cut",
    project: "Second",
    time: 1,
    messages: [
      {
        text: "Use theme",
        assets: [{ ...global.items[0], poolKey: global.key }],
      },
    ],
  })
  await reopened.trashMedia("", item.media, (file) => fs.unlink(file))
  const restored = await new Projects(root).open()
  assert.deepEqual(restored.warnings, [])
  assert.equal(restored.mediaList().length, 1)
  assert.equal(restored.pools.get("Second").items.size, 1)
  assert.equal(
    await fs.readFile(
      join(restored.records.get(id).dir, "assets", item.media),
      "utf8"
    ),
    "theme music"
  )
  assert.equal(await fs.readFile(path, "utf8"), "theme music")
  await restored.changeMedia("", [item.media], {
    to: "",
    copy: true,
    sourceVideo: id,
  })
  assert.equal(restored.globalMedia.items.get(item.media).name, "Shared.wav")
})

test("folder imports preserve nested inputs across pools and videos without following links", async (t) => {
  const root = await fs.mkdtemp(join(tmpdir(), "chop-folders-"))
  t.after(() => fs.rm(root, { recursive: true, force: true }))
  const path = join(root, "Kit")
  await fs.mkdir(join(path, "Logos"), { recursive: true })
  await fs.writeFile(join(path, "Logos", "mark.svg"), "<svg/>")
  await fs.writeFile(join(path, "empty"), "")
  await fs.symlink(root, join(path, "Outside"))
  const id = randomUUID()
  const app = await new Projects(root).open()
  await app.addMedia("", [{ id, name: "Kit", mime: "" }], { [id]: { path } })
  const [asset] = app.globalMedia.items.values()
  assert.equal(asset.mime, "inode/directory")
  assert.equal(asset.duration, undefined)
  await fs.rm(path, { recursive: true })
  await app.ensureProject("Series")
  await app.changeMedia("", [asset.media], { to: "Series", copy: true })
  const library = await new Projects(root).open()
  const video = await library.save({
    id: randomUUID(),
    title: "Kit",
    project: "Series",
    time: 1,
    messages: [{ text: "Use these", assets: [{ ...asset, src: undefined }] }],
  })
  await library.trashMedia("Series", asset.media, (dir) =>
    fs.rm(dir, { recursive: true })
  )
  const folder = join(library.records.get(video.id).dir, "assets", asset.media)
  assert.deepEqual((await fs.readdir(folder)).sort(), ["Logos", "empty"])
  assert.equal(
    await fs.readFile(join(folder, "Logos", "mark.svg"), "utf8"),
    "<svg/>"
  )
  assert.equal((await fs.stat(join(folder, "empty"))).size, 0)
})

test("sent folders link in place unless a copy is asked for", async (t) => {
  const root = await fs.mkdtemp(join(tmpdir(), "chop-links-"))
  t.after(() => fs.rm(root, { recursive: true, force: true }))
  const path = join(await fs.realpath(root), "Source")
  await fs.mkdir(path)
  await fs.writeFile(join(path, "logo.svg"), "<svg/>")
  const library = await new Projects(join(root, "Library")).open()
  const send = (asset, source) => {
    const id = randomUUID()
    return library.save(
      {
        id: randomUUID(),
        title: "Kit",
        project: "Series",
        time: 1,
        messages: [
          {
            text: "Use this",
            assets: [
              {
                id,
                name: "Source",
                mime: "inode/directory",
                note: "",
                ...asset,
              },
            ],
          },
        ],
      },
      source ? { [id]: { path } } : {}
    )
  }
  const files = async (video) =>
    fs.readdir(join(library.records.get(video.id).dir, "assets"))
  // Only a native grant can name a location on disk.
  await assert.rejects(send({ linked: root }), /Missing media/)
  const linked = await send({ linked: root }, true)
  const [asset] = linked.messages[0].assets
  assert.equal(asset.linked, path)
  assert.equal(asset.media, undefined)
  assert.deepEqual(await files(linked), [])
  assert.equal(library.pools.get("Series").items.size, 0)
  // A queued message can return to the message box and be sent again.
  const again = await send({ linked: path })
  assert.equal(again.messages[0].assets[0].linked, path)
  const copied = await send({ copy: true }, true)
  const [copy] = copied.messages[0].assets
  assert.equal(copy.linked, undefined)
  assert.equal(copy.copy, undefined)
  assert.deepEqual(await files(copied), [copy.media])
  const reopened = await new Projects(join(root, "Library")).open()
  assert.equal(
    reopened.records.get(linked.id).video.messages[0].assets[0].linked,
    path
  )
})

test("word selections map to source time, ripple and grouped deletion", async (t) => {
  const { timeline, subtitles } = require("./timeline.cjs")
  const dir = await fs.mkdtemp(join(tmpdir(), "chop-word-"))
  t.after(() => fs.rm(dir, { recursive: true, force: true }))
  const media = hash("audio") + ".wav"
  await fs.mkdir(join(dir, "assets"))
  await fs.writeFile(join(dir, "assets", media), "sample")
  const record = {
    dir,
    video: {
      duration: 0,
      messages: [
        {
          assets: [
            {
              id: randomUUID(),
              media,
              duration: 20,
              mime: "audio/wav",
              name: "Sound",
            },
          ],
        },
      ],
    },
  }
  await fs.writeFile(
    join(dir, "index.html"),
    '<div data-composition-id="stage" data-duration="0" data-width="960" data-height="540"></div>'
  )
  const apply = async (op) =>
    timeline(record, { revision: (await timeline(record)).revision, ...op })
  const words = (start, end, mode = "insert") =>
    apply({ transcript: { media, start, end, mode } })
  await words(2, 6)
  await words(9, 12)
  await words(3, 4, "remove")
  const { clips } = await timeline(record)
  assert.deepEqual(
    clips.map((c) => [c.start, c.offset, c.duration]),
    [
      [0, 2, 1],
      [1, 4, 2],
      [3, 9, 3],
    ]
  )
  await assert.rejects(words(3, 4, "remove"), /once/)
  await apply({
    action: "selection",
    ids: clips.slice(0, 2).map((c) => c.id),
    ripple: true,
  })
  assert.equal((await timeline(record)).clips[0].start, 0)
  await apply({ action: "undo" })
  assert.equal((await timeline(record)).clips.length, 3)
  const cue = { text: "You & me", track: 1, start: 1.2, duration: 2 }
  assert.match(
    subtitles([cue], 1, "vtt"),
    /^WEBVTT\n\n1\n00:00:01.200 --> 00:00:03.200\nYou &amp; me/
  )
})

test("download expiry protects active work, drafts, offline files and untracked data", async (t) => {
  const { Downloads } = require("./downloads.cjs")
  const root = await fs.mkdtemp(join(tmpdir(), "chop-downloads-"))
  t.after(() => fs.rm(root, { recursive: true, force: true }))
  const folder = join(root, "Downloads")
  await fs.mkdir(folder)
  const cache = new Downloads(root, root)
  const library = { records: new Map() }
  const asset = (i) => ({
    download: i.repeat(64) + ".mp4",
    url: "https://example.org/" + i,
    name: "Shot " + i,
    mime: "video/mp4",
  })
  const old = new Date(Date.now() - 31 * 86400000)
  const path = (i) => join(folder, asset(i).download)
  for (const i of "abcdef") {
    await fs.writeFile(path(i), "sample")
    await fs.utimes(path(i), old, old)
    if (i !== "f") await cache.remember(asset(i))
  }
  const removed = []
  let locked = false
  const update = (action, ids = [], days = 30) =>
    cache.update(
      library,
      { root, drafts: [asset("b")], action, ids, days },
      async (file) => {
        removed.push(file)
        await fs.rename(file, file + ".trashed")
      },
      () => locked
    )
  await update("keep", [asset("c").download])
  const items = await cache.read()
  for (const item of items.values()) item.used = Number(old)
  await cache.write(items)
  // A saved video with a missing local asset may still need its download.
  library.records.set("test", {
    dir: root,
    video: {
      messages: [{ assets: [{ ...asset("e"), media: asset("e").download }] }],
    },
  })
  await update("sweep", [], 0)
  await update("sweep", [], 90)
  locked = true
  await update("sweep")
  await update("clear", [asset("a").download])
  assert.deepEqual(removed, [])
  locked = false
  assert.equal((await cache.offline(asset("d").url)).name, "Shot d")
  await update("sweep")
  assert.deepEqual(removed, [path("a")])
  const rows = await update(
    "clear",
    ["b", "c", "e", "f"].map((i) => asset(i).download)
  )
  assert.deepEqual(removed, [path("a")])
  assert.equal(
    rows.find((r) => r.id === asset("a").download).url,
    asset("a").url
  )
  assert.equal(rows.find((r) => r.id === asset("c").download).keep, true)
  assert.equal(await fs.readFile(path("f"), "utf8"), "sample")
  await update("release", [asset("c").download])
  await update("sweep")
  assert.deepEqual(removed, [path("a")])
  await update("clear", [asset("c").download])
  assert.deepEqual(removed, [path("a"), path("c")])
})

test("download cleanup ignores symlinks and refuses a substituted downloads folder", async (t) => {
  const { Downloads } = require("./downloads.cjs")
  const root = await fs.mkdtemp(join(tmpdir(), "chop-cache-"))
  t.after(() => fs.rm(root, { recursive: true, force: true }))
  const cache = new Downloads(root, root)
  await fs.mkdir(cache.folder)
  const id = "a".repeat(64) + ".mov"
  const original = join(root, "original.mov")
  await fs.writeFile(original, "protected")
  await fs.symlink(original, join(cache.folder, id))
  await cache.remember({
    name: "Reference",
    url: "https://example.com/demo",
    download: id,
    mime: "video/quicktime",
  })
  const clear = () =>
    cache.update(
      { records: new Map() },
      { root, drafts: [], action: "clear", ids: [id] },
      () => assert.fail("unexpected removal"),
      () => false
    )
  assert.equal((await clear())[0].present, false)
  await fs.rename(cache.folder, join(root, "saved"))
  await fs.symlink(join(root, "saved"), cache.folder)
  await assert.rejects(clear, /Invalid downloads folder/)
  assert.equal(await fs.readFile(original, "utf8"), "protected")
})
