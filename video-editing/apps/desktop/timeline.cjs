const fs = require("node:fs/promises")
const { join } = require("node:path")
const { randomUUID } = require("node:crypto")
const {
  history,
  readVersion,
  snapshot,
  hash,
  freeze,
} = require("./history.cjs")
const {
  atomic,
  inspectComposition,
  mediaName,
  videoAssets,
} = require("./projects.cjs")

const { settings, processClip } = require("./processing.cjs")
const seconds = (value) => Number(value.toFixed(6))
const end = (clip) => seconds(clip.start + clip.duration)
const length = (clips) => Math.max(0, ...clips.map(end))
const validTime = (n) => Number.isFinite(n) && n >= 0 && n < 86400
const stateFile = (dir) => join(dir, "Versions", "timeline.json")

// History is a stack of immutable version names, scoped to the exact cut.
// An agent rewrite or an external save starts a new branch.
async function readState(dir, revision, legacy = false) {
  const folder = await fs.lstat(join(dir, "Versions")).catch(() => null)
  const state = folder?.isDirectory()
    ? await fs
        .readFile(stateFile(dir), "utf8")
        .then(JSON.parse)
        .catch(() => null)
    : null
  if (
    state?.revision === revision &&
    Array.isArray(state.undo) &&
    Array.isArray(state.redo)
  )
    return state
  const latest = legacy && !state ? (await history(dir))[0] : null
  return {
    revision,
    undo: latest?.includes("-manual-") ? [latest] : [],
    redo: [],
  }
}

async function composition(html) {
  const { openComposition } = await import("@hyperframes/sdk")
  const { parse, serialize } = await import("parse5")
  return openComposition(serialize(parse(html)))
}

function describe(comp, assets) {
  const elements = comp.getElements()
  const root = elements.find((el) => el.attributes["data-composition-id"])
  if (!root) throw Error("Missing HyperFrames stage")
  const clips = elements
    .filter((el) => el !== root && el.duration > 0 && el.start != null)
    .map((el) => {
      const { attributes: attrs, tag, inlineStyles } = el
      const source = attrs.src?.replace(/^\.\//, "")
      const original = attrs["data-chop-original"]
      const asset = assets.find(
        (a) =>
          a.media &&
          !a.reference &&
          (original ? original === a.media : "assets/" + a.media === source)
      )
      const timed = tag === "video" || tag === "audio"
      const offset = Number(
        attrs["data-playback-start"] || attrs["data-media-start"] || 0
      )
      const rate = Number(attrs["data-playback-rate"] || 1)
      const effects = settings(attrs)
      if (!original) {
        effects.speed = rate
        effects.gain = 100 * Number(attrs["data-volume"] ?? 1)
      }
      effects.muted = "muted" in attrs
      const text =
        !el.children.length && !timed && tag !== "img" ? el.text : null
      const kind = timed
        ? tag
        : tag === "img"
          ? "image"
          : text != null
            ? "text"
            : "layer"
      const translation = (inlineStyles.translate || "0px 0px").match(
        /^(-?[\d.]+)px(?:\s+(-?[\d.]+)px)?$/
      )
      const scale = Number(inlineStyles.scale ?? 1)
      const position =
        kind !== "audio" && translation && Number.isFinite(scale)
          ? { x: +translation[1], y: +(translation[2] || 0), scale }
          : null
      return {
        id: el.scopedId,
        domId: attrs.id,
        kind,
        name:
          asset?.name ||
          text?.slice(0, 60) ||
          attrs.id ||
          source?.split("/").pop() ||
          tag,
        media: asset?.media,
        hasAudio: asset?.hasAudio || kind === "audio",
        sourceLength: asset?.duration,
        sourceIn: original
          ? Number(attrs["data-chop-in"] || 0) + offset * effects.speed
          : offset,
        effects: timed && asset && !("loop" in attrs) ? effects : undefined,
        typography:
          text != null
            ? {
                size:
                  parseFloat(
                    inlineStyles.fontSize ||
                      inlineStyles.font?.match(/([\d.]+)px/)?.[1]
                  ) || 0,
                color: inlineStyles.color || "",
                font: inlineStyles.fontFamily || "",
                weight: inlineStyles.fontWeight || "",
              }
            : undefined,
        text,
        track: el.trackIndex ?? 0,
        start: el.start,
        duration: el.duration,
        offset,
        rate,
        position,
        limit:
          timed && !("loop" in attrs)
            ? original
              ? offset + el.duration * rate
              : asset?.duration || offset + el.duration * rate
            : 0,
        canSplit:
          kind !== "layer" &&
          el.scopedId === el.id &&
          !el.children.length &&
          !el.animationIds.length &&
          !attrs["data-link"] &&
          !attrs["data-sync-origin"] &&
          !attrs["data-hold-start"] &&
          rate > 0,
      }
    })
  return { root, clips }
}

function setOffset(comp, id, offset) {
  const attrs = comp.getElement(id).attributes
  comp.setAttribute(
    id,
    "data-playback-start" in attrs ? "data-playback-start" : "data-media-start",
    String(offset)
  )
}

// Clone only a simple leaf, preserving inline styling and media attributes.
// Let the SDK mint the second half's identity instead of duplicating either ID.
async function split(comp, clip, at) {
  const left = seconds(at - clip.start)
  const right = seconds(end(clip) - at)
  if (!clip.canSplit || !validTime(at) || left < 0.01 || right < 0.01)
    throw Error("Place the playhead inside a simple clip to split it.")
  const { parse, serializeOuter } = await import("parse5")
  const find = (node) => {
    if (node.attrs?.some((a) => a.name === "data-hf-id" && a.value === clip.id))
      return node
    for (const child of node.childNodes ?? []) {
      const match = find(child)
      if (match) return match
    }
  }
  const node = find(parse(comp.serialize()))
  const parent = node?.parentNode
  const parentId = parent?.attrs?.find((a) => a.name === "data-hf-id")?.value
  if (!parentId) throw Error("This clip can’t be split independently.")
  const index = parent.childNodes.filter((n) => n.tagName).indexOf(node)
  node.attrs = node.attrs.filter((a) => !["id", "data-hf-id"].includes(a.name))
  node.attrs.push({ name: "id", value: "split-" + randomUUID() })
  const id = comp.addElement(parentId, index + 1, serializeOuter(node))
  comp.setTiming(clip.id, { duration: left })
  comp.setTiming(id, { start: at, duration: right })
  if (["video", "audio"].includes(clip.kind))
    setOffset(comp, id, seconds(clip.offset + left * clip.rate))
  return id
}

async function ripple(comp, clips, duration, html, { start, end: until }) {
  if (
    !validTime(start) ||
    !validTime(until) ||
    until - start < 0.05 ||
    until > duration
  )
    throw Error("Select an interval inside the cut.")
  const list = clips.toSorted((a, b) => a.start - b.start)
  const target = list.find(
    (c) => c.start <= start && end(c) >= until && c.limit
  )
  if (
    !target?.canSplit ||
    until - start >= duration ||
    /<script/i.test(html) ||
    list.some(
      (c, i) =>
        !c.domId ||
        c.track !== target.track ||
        (i && c.start < end(list[i - 1]) - 0.001)
    )
  )
    throw Error(
      "For layered or animated cuts, use Comment on range to request this trim."
    )
  const before = seconds(start - target.start)
  const after = seconds(end(target) - until)
  if (after >= 0.01) {
    const id = before >= 0.01 ? await split(comp, target, start) : target.id
    comp.setTiming(id, { start, duration: after })
    setOffset(
      comp,
      id,
      seconds(target.offset + (until - target.start) * target.rate)
    )
  } else if (before >= 0.01) comp.setTiming(target.id, { duration: before })
  else comp.removeElement(target.id)
  for (const c of list)
    if (c.start >= until)
      comp.setTiming(c.id, { start: seconds(c.start - (until - start)) })
}

function addClip(comp, root, assets, clips, { assetId, start }) {
  if (!validTime(start)) throw Error("Invalid insertion time.")
  const track = Math.max(-1, ...clips.map((c) => c.track)) + 1
  let tag = "div",
    duration = 3,
    content = "Title"
  let attrs =
    'style="position:absolute;inset:40% 5% auto;color:white;text-align:center;font:bold ' +
    Math.round(+root.attributes["data-width"] / 16) +
    'px system-ui;text-shadow:0 2px 8px #0009"'
  if (assetId != null) {
    const asset = assets.find(
      (a) => a.id === assetId && !a.reference && mediaName.test(a.media)
    )
    const kind = asset?.mime?.split("/")[0]
    if (!["image", "video", "audio"].includes(kind))
      throw Error("Choose footage attached to this video.")
    tag = kind === "image" ? "img" : kind
    if (tag !== "img") duration = asset.duration
    if (!validTime(duration) || duration < 0.01)
      throw Error("This source has no known duration.")
    content = ""
    attrs = 'src="assets/' + asset.media + '"'
    if (tag === "video") attrs += " playsinline"
    if (tag !== "audio")
      attrs +=
        ' style="position:absolute;inset:0;width:100%;height:100%;object-fit:contain"'
  }
  return comp.addElement(
    root.id,
    root.children.length,
    `<${tag} class="clip" id="clip-${randomUUID()}" data-start="${start}" data-duration="${duration}" data-track-index="${track}" ${attrs}>${content}${tag === "img" ? "" : "</" + tag + ">"}`
  )
}

// Exchange neighbouring shots as a single edit, preserving any gap and the
// overall length even when the shots are different lengths.
function reorder(comp, clips, clip, otherId) {
  const sequence = clips
    .filter((c) => c.track === clip.track)
    .sort((a, b) => a.start - b.start)
  const i = sequence.indexOf(clip)
  const j = sequence.findIndex((c) => c.id === otherId)
  if (j < 0 || Math.abs(i - j) !== 1)
    throw Error("Choose adjacent clips on the same track.")
  const [first, second] = sequence.slice(Math.min(i, j), Math.min(i, j) + 2)
  if (end(first) > second.start + 0.000001)
    throw Error("Move the clips apart before swapping them.")
  comp.setTiming(first.id, { start: seconds(end(second) - first.duration) })
  comp.setTiming(second.id, { start: first.start })
}

function adjust(comp, clips, clip, change) {
  const { id, start, duration, offset, track, text, position } = change
  if (
    ![start, duration, offset].every(validTime) ||
    duration < 0.01 ||
    !Number.isSafeInteger(track) ||
    track < 0 ||
    track > 9999
  )
    throw Error("Check the timing and track values.")
  if (clip.limit && offset + duration * clip.rate > clip.limit + 0.001)
    throw Error("Trim exceeds the source length.")
  if (
    start !== clip.start ||
    duration !== clip.duration ||
    track !== clip.track
  )
    comp.setTiming(id, { start, duration, trackIndex: track })
  if (offset !== clip.offset && ["audio", "video"].includes(clip.kind))
    setOffset(comp, id, offset)
  if (clip.text != null && typeof text === "string" && text !== clip.text) {
    if (!text.trim()) throw Error("Enter some text or remove the clip.")
    comp.setText(id, text)
    if (change.all)
      for (const other of clips)
        if (other.id !== id && other.text === clip.text)
          comp.setText(other.id, text)
  }
  if (clip.position && position) {
    const { x, y, scale } = position
    if (![x, y, scale].every(Number.isFinite) || scale <= 0 || scale > 100)
      throw Error("Check the clip position and scale.")
    if (x !== clip.position.x || y !== clip.position.y)
      comp.setStyle(id, { translate: x + "px " + y + "px" })
    if (scale !== clip.position.scale)
      comp.setStyle(id, { scale: String(scale) })
  }
}

function deleteSelection(comp, clips, change, html) {
  const selected = clips.filter((c) => change.ids.includes(c.id))
  if (!selected.length || selected.length !== change.ids.length)
    throw Error("Select clips in the current cut.")
  if (change.ripple) {
    const track = selected[0].track
    const row = clips
      .filter((c) => c.track === track)
      .sort((a, b) => a.start - b.start)
    if (
      /<script/i.test(html) ||
      selected.some((c) => c.track !== track) ||
      row.some(
        (c, i) => !c.canSplit || (i && end(row[i - 1]) > c.start + 0.001)
      )
    )
      throw Error(
        "Ripple delete needs one track with simple, non-overlapping clips."
      )
    let shift = 0
    for (const clip of row) {
      if (selected.includes(clip)) shift += clip.duration
      else if (shift)
        comp.setTiming(clip.id, { start: seconds(clip.start - shift) })
    }
  }
  for (const c of selected) comp.removeElement(c.id)
}

async function edit(comp, assets, html, duration, change, record, signal) {
  const { root, clips } = describe(comp, assets)
  let selectedId
  if (change.transcript) {
    const { media, start, end: until, mode } = change.transcript
    const asset = assets.find((a) => a.media === media && !a.reference)
    if (
      !asset ||
      !validTime(start) ||
      !validTime(until) ||
      until - start < 0.05 ||
      until > asset.duration + 0.01
    )
      throw Error("Choose a spoken range inside the source.")
    if (mode === "insert") {
      const at = length(clips)
      selectedId = addClip(comp, root, assets, clips, {
        assetId: asset.id,
        start: at,
      })
      comp.setTiming(selectedId, {
        duration: seconds(until - start),
        trackIndex: 0,
      })
      setOffset(comp, selectedId, start)
      duration = Math.max(duration, seconds(at + until - start))
    } else {
      const matches = clips.filter(
        (c) =>
          c.media === media &&
          c.effects &&
          c.sourceIn <= start &&
          c.sourceIn + c.duration * c.effects.speed >= until - 0.000001
      )
      if (matches.length !== 1)
        throw Error(
          "Select words used once in a single clip, or append them instead."
        )
      const c = matches[0]
      const from = seconds(c.start + (start - c.sourceIn) / c.effects.speed)
      const to = Math.min(
        end(c),
        seconds(c.start + (until - c.sourceIn) / c.effects.speed)
      )
      await ripple(comp, clips, duration, html, { start: from, end: to })
      duration = seconds(duration - to + from)
    }
  } else if (change.remove) {
    await ripple(comp, clips, duration, html, change.remove)
    duration = seconds(duration - (change.remove.end - change.remove.start))
  } else {
    if (change.action === "moveGroup") {
      const group = clips.filter((c) => change.ids.includes(c.id))
      if (
        !group.length ||
        group.length !== change.ids.length ||
        group.some((c) => !validTime(seconds(c.start + change.delta)))
      )
        throw Error("Keep the group inside the timeline.")
      for (const c of group)
        comp.setTiming(c.id, { start: seconds(c.start + change.delta) })
    } else if (change.action === "selection")
      deleteSelection(comp, clips, change, html)
    else if (change.add)
      selectedId = addClip(comp, root, assets, clips, change.add)
    else {
      const clip = clips.find((c) => c.id === change.id)
      if (!clip) throw Error("Select a clip in the current cut.")
      if (change.action === "effects") {
        if (!clip.effects)
          throw Error("Choose an imported audio or video clip.")
        await processClip(record, comp, clip, change.values, signal)
      } else if (change.action === "type") {
        const { size, color, font, weight } = change.values
        if (
          clip.text == null ||
          !Number.isFinite(size) ||
          size < 1 ||
          size > 1000 ||
          !/^#[0-9a-f]{6}$/i.test(color) ||
          !["system-ui", "Georgia", "Helvetica", "Menlo", "Arial"].includes(
            font
          ) ||
          ![400, 600, 700, 900].includes(weight)
        )
          throw Error("Check the caption formatting.")
        for (const c of clips)
          if (
            c.id === clip.id ||
            (change.track && c.track === clip.track && c.text != null)
          )
            comp.setStyle(c.id, {
              fontSize: size + "px",
              fontFamily: font,
              fontWeight: String(weight),
              color,
            })
      } else if (change.action === "delete") comp.removeElement(clip.id)
      else if (change.action === "reorder")
        reorder(comp, clips, clip, change.otherId)
      else if (change.action === "split")
        selectedId = await split(comp, clip, change.at)
      else adjust(comp, clips, clip, change)
    }
    const nextEnd = length(describe(comp, assets).clips)
    // Respect intentional trailing space, including stages with untimed graphics.
    const previousEnd = length(clips)
    if (nextEnd !== previousEnd)
      duration =
        !nextEnd || duration > previousEnd + 0.001
          ? Math.max(duration, nextEnd)
          : nextEnd
  }
  comp.setAttribute(root.id, "data-duration", String(duration))
  return { next: comp.serialize(), selectedId }
}

async function timeline(record, change, signal) {
  const { dir, video } = record
  const index = join(dir, "index.html")
  const html = await fs.readFile(index, "utf8")
  const revision = hash(html)
  if (change && change.revision !== revision)
    throw Error("The cut changed. Reopen the video.")
  const state = await readState(dir, revision, true)
  const assets = videoAssets(video)
  let next, selectedId
  const restore = change?.action === "undo" || change?.action === "redo"
  if (restore) {
    const file = state[change.action].pop()
    if (!file) throw Error("No more edits to restore.")
    next = await readVersion(dir, file)
  } else {
    const comp = await composition(html)
    try {
      if (!change)
        return {
          revision,
          clips: describe(comp, assets).clips,
          canUndo: !!state.undo.length,
          canRedo: !!state.redo.length,
        }
      ;({ next, selectedId } = await edit(
        comp,
        assets,
        html,
        video.duration,
        change,
        record,
        signal
      ))
    } finally {
      comp.dispose()
    }
  }
  await freeze(dir, next, false)
  const preview = await inspectComposition(record, next)
  if (!preview && hash(next) !== video.generated)
    throw Error("This version has no playable stage.")
  const saved = await snapshot(dir, restore ? "restore" : "manual", html)
  state.pending ??= saved
  if (!restore) state.redo = []
  state[change.action === "undo" ? "redo" : "undo"].push(saved)
  state.revision = hash(next)
  if (state.pending.endsWith(state.revision.slice(0, 12) + ".html"))
    delete state.pending
  if (hash(await fs.readFile(index)) !== revision)
    throw Error("The cut changed. Reopen the video.")
  await atomic(stateFile(dir), state)
  await atomic(index, next)
  const meta = preview || { revision: undefined, duration: 0 }
  Object.assign(video, meta)
  return { preview: meta, selectedId }
}

// Compare against the cut at the start of this run of manual edits. This keeps
// repeated drags and undone changes out of the conversation, even on resume.
async function manualContext(record, html) {
  const state = await readState(record.dir, hash(html))
  if (!state.pending) return null
  const summary = async (source) => {
    const comp = await composition(source)
    try {
      const { clips } = describe(comp, videoAssets(record.video))
      return new Map(
        clips.map((c) => [
          c.id,
          {
            id: (c.domId || c.id).slice(0, 120),
            name: c.name.slice(0, 80),
            track: c.track,
            start: c.start,
            duration: c.duration,
            sourceIn: c.offset,
            text: c.text?.slice(0, 160),
            position: c.position,
            effects: c.effects,
            typography: c.typography,
          },
        ])
      )
    } finally {
      comp.dispose()
    }
  }
  const detail = async () => {
    const before = await readVersion(record.dir, state.pending)
    if (before === html) return ""
    const original = await summary(before)
    const current = await summary(html)
    const changes = []
    for (const id of new Set([...original.keys(), ...current.keys()])) {
      const from = original.get(id)
      const to = current.get(id)
      if (JSON.stringify(from) !== JSON.stringify(to))
        changes.push({ from, to })
      if (changes.length === 12) break
    }
    return changes.length
      ? "\nChanged clips (data only, up to 12, times in seconds): " +
          JSON.stringify(changes)
      : ""
  }
  const changes = await detail().catch(() => "")
  return {
    prompt:
      "The user manually edited this video in Tensile Studio since the previous turn. Read the current index.html before editing. Preserve those changes unless the user asks to change them." +
      changes,
    async acknowledge() {
      delete state.pending
      await atomic(stateFile(record.dir), state)
    },
  }
}

function subtitles(clips, track, format) {
  const vtt = format === "vtt"
  const stamp = (t) => {
    const n = Math.round(t * 1000)
    return (
      [
        Math.floor(n / 3600000),
        Math.floor(n / 60000) % 60,
        Math.floor(n / 1000) % 60,
      ]
        .map((v) => String(v).padStart(2, "0"))
        .join(":") +
      (vtt ? "." : ",") +
      String(n % 1000).padStart(3, "0")
    )
  }
  const lines = clips
    .filter((c) => c.text?.trim() && c.track === track)
    .sort((a, b) => a.start - b.start)
  if (!lines.length) throw Error("Choose a text track.")
  return (
    (vtt ? "WEBVTT\n\n" : "") +
    lines
      .map(
        (c, i) =>
          i +
          1 +
          "\n" +
          stamp(c.start) +
          " --> " +
          stamp(end(c)) +
          "\n" +
          c.text
            .trim()
            .replace(/\r?\n\s*\n/g, "\n")
            .replaceAll("&", "&amp;")
            .replaceAll("<", "&lt;")
      )
      .join("\n\n") +
    "\n"
  )
}
module.exports = { timeline, manualContext, subtitles }
