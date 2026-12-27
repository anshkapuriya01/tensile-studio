import { createStore, get, getMany, keys, setMany, delMany } from "idb-keyval"
import type { Asset } from "./prompt"
import type { Node } from "prosemirror-model"

import type { EditorState } from "prosemirror-state"

export const drafts = new Map<string, EditorState>()
const store = createStore("chop-drafts", "drafts")
type Draft = {
  type: "doc"
  attrs?: { attachments: Asset[] }
  content?: { type: string; text?: string; attrs?: { item: Asset } }[]
}
export const restored = new Map<string, Draft | undefined>()
const stored = new Map<string, Set<string>>()
// A reload can cancel the tail of a queue of IndexedDB writes. Keep only
// the latest uncommitted document here. File bytes stay in IndexedDB.
const recoveryKey = (id: string) => "pendingDraft:" + id
const writes = new Map<string, Draft>()
function downloads(doc?: Draft) {
  return [
    ...(doc?.attrs?.attachments ?? []),
    ...(doc?.content ?? []).map((n) => n.attrs?.item),
  ].filter((a): a is Asset => !!a?.download && !a.media)
}

// Include drafts outside the current navigation stack and pending recovery
// records. Never send file bytes or the user's prompt to Settings.
export async function downloadsInDrafts(root: string) {
  const prefix = root + ":"
  const result = new Map<
    string,
    Pick<Asset, "download" | "name" | "url" | "mime">
  >()
  function add(doc?: Draft) {
    for (const { download, name, url, mime } of downloads(doc))
      result.set(download!, { download, name, url, mime })
  }
  const ids = (await keys<string>(store)).filter(
    (key) =>
      key.startsWith(prefix) &&
      !/:([0-9a-f-]{36})$/i.test(key.slice(prefix.length))
  )
  for (const doc of await getMany<Draft>(ids, store)) add(doc)
  for (const key of Object.keys(localStorage))
    if (key.startsWith(recoveryKey(prefix)))
      add(JSON.parse(localStorage.getItem(key)!))
  for (const [key, doc] of restored) if (key.startsWith(prefix)) add(doc)
  return [...result.values()]
}
function notifyDownloads() {
  window.dispatchEvent(new Event("draft-downloads"))
}
export async function restoreDraft(id: string) {
  let doc = await get<Draft>(id, store)
  try {
    const key = recoveryKey(id)
    const saved = localStorage.getItem(key)
    if (saved) {
      doc = JSON.parse(saved) as Draft
      await setMany([[id, doc]], store)
      if (localStorage.getItem(key) === saved) localStorage.removeItem(key)
    }
  } catch {
    // IndexedDB remains the primary store if Web Storage is unavailable.
  }
  const files = new Set<string>()
  const attachments =
    doc?.attrs?.attachments ?? doc?.content?.map((n) => n.attrs?.item) ?? []
  for (const a of attachments) {
    if (a?.mime && !a.media && !a.download && !a.folder) {
      a.file = await get<File>(id + ":" + a.id, store)
      if (a.file) files.add(a.id)
    }
  }
  stored.set(id, files)
  restored.set(id, doc)
  return doc
}
export async function saveDraft(id: string, node: Node) {
  const doc: Draft = node.toJSON()
  const changed =
    downloads(restored.get(id))
      .map((a) => a.download)
      .join() !==
    downloads(doc)
      .map((a) => a.download)
      .join()
  restored.set(id, node.toJSON())
  const before = stored.get(id) ?? new Set<string>()
  const files = new Set<string>()
  const entries: [string, Draft | File][] = [[id, doc]]
  doc.attrs = {
    attachments: (doc.attrs?.attachments ?? []).map((item) => {
      const { file, ...a } = item
      if (!file) return item
      files.add(a.id)
      if (!before.has(a.id)) entries.push([id + ":" + a.id, file])
      return { ...a, mime: a.mime || file.type || "application/octet-stream" }
    }),
  }
  stored.set(id, files)
  const key = recoveryKey(id)
  writes.set(id, doc)
  try {
    localStorage.setItem(key, JSON.stringify(doc))
  } catch {
    // Discard a stale recovery record if this document exceeded the quota.
    try {
      localStorage.removeItem(key)
    } catch {
      /* storage disabled */
    }
  }
  const removed = [...before]
    .filter((k) => !files.has(k))
    .map((k) => id + ":" + k)
  try {
    await Promise.all([
      setMany(entries, store),
      removed.length && delMany(removed, store),
    ])
    if (writes.get(id) === doc) {
      writes.delete(id)
      try {
        localStorage.removeItem(key)
      } catch {
        /* storage disabled */
      }
    }
  } catch (e) {
    stored.delete(id)
    throw e
  } finally {
    if (changed) notifyDownloads()
  }
}

export async function discardDraft(id: string) {
  const files = [...(stored.get(id) ?? [])].map((key) => id + ":" + key)
  await delMany([id, ...files], store)
  stored.delete(id)
  drafts.delete(id)
  if (downloads(restored.get(id)).length) notifyDownloads()
  restored.delete(id)
  writes.delete(id)
  localStorage.removeItem(recoveryKey(id))
}
