import { useLayoutEffect, useState, useRef } from "react"
import { isMedia, type Asset, type LocalInput } from "./prompt"
import { Media } from "./Composer"
import { mediaDetails } from "./TensileHost"
import { Icon } from "./Icon"
import { SearchField } from "./SearchField"
import {
  Add01Icon,
  ArrowLeft01Icon,
  ArrowRight01Icon,
  MoreHorizontalIcon,
  Folder01Icon,
  FolderAddIcon,
} from "@hugeicons/core-free-icons"
import "./pool.css"

import { WorkspacePage } from "./WorkspacePage"
import type { MediaChange } from "./library"

export function ProjectName({
  original,
  projects,
  save,
  close,
}: {
  original?: string
  projects: string[]
  save: (name: string) => Promise<void>
  close: () => void
}) {
  let initial = "New project"
  for (let i = 2; projects.includes(initial); i++) initial = "New project " + i
  if (original) initial = original
  const input = useRef<HTMLInputElement>(null)
  const [error, warn] = useState("")
  const done = useRef(false)
  useLayoutEffect(() => input.current?.select(), [])
  async function finish() {
    if (done.current) return
    done.current = true
    try {
      await save(input.current!.value.trim() || initial)
      close()
    } catch (e) {
      done.current = false
      warn(
        e instanceof Error && e.message === "duplicate"
          ? "Name in use"
          : original
            ? "Rename failed"
            : "Couldn’t create project"
      )
      input.current?.select()
    }
  }
  const field = (
    <>
      <input
        ref={input}
        className="inline-name"
        onContextMenu={(e) => e.stopPropagation()}
        aria-invalid={!!error}
        aria-label="Project name"
        maxLength={80}
        defaultValue={initial}
        onBlur={finish}
        onChange={() => warn("")}
        onKeyDown={(e) => {
          if (e.nativeEvent.isComposing) return
          if (e.key === "Enter") {
            e.preventDefault()
            void finish()
          }
          if (e.key === "Escape") {
            e.preventDefault()
            e.stopPropagation()
            done.current = true
            close()
          }
        }}
      />
      {error && (
        <small role="alert" className="name-error">
          {error}
        </small>
      )}
    </>
  )
  return original ? (
    field
  ) : (
    <div className="project-name">
      <Icon icon={Folder01Icon} size={15} />
      {field}
    </div>
  )
}

export function ProjectMedia({
  name,
  items,
  globalMedia,
  videoId,
  videoMedia,
  add,
  close,
  onSelection,
  projects,
  change,
  trash,
  library,
}: {
  name: string
  items: Asset[]
  globalMedia: Asset[]
  videoId?: string
  videoMedia?: Asset[]
  add: (name: string, files: LocalInput[]) => Promise<void>
  close: () => void
  onSelection: (assets: Asset[]) => void
  projects: string[]
  trash: (pool: string, asset: Asset) => Promise<void>
  change: (pool: string, items: Asset[], action: MediaChange) => Promise<void>
  library: boolean
}) {
  const [undo, setUndo] = useState<Asset[]>([])
  const input = useRef<HTMLInputElement>(null)
  const [filter, search] = useState("")
  const [tab, setTab] = useState(
    name ? "project" : videoMedia?.length ? "video" : "global"
  )
  const local = tab === "video"
  const pool = tab === "project" ? name : ""
  const collection = pool ? "project" : "global"
  const [notice, notify] = useState("")
  function switchTab(next: string) {
    setTab(next)
    pick([])
    setUndo([])
    confirmTrash(undefined)
    warn("")
    notify("")
    search("")
  }
  const [chosen, pick] = useState<Asset[]>([])
  const [busy, setBusy] = useState(false)
  const [error, warn] = useState("")
  const [drag, setDrag] = useState(false)

  const [inspect, preview] = useState<Asset>()
  const [discard, confirmTrash] = useState<Asset>()
  async function trashCopy(a: Asset) {
    if (busy) return
    setBusy(true)
    warn("")
    try {
      await trash(pool, a)
      pick(chosen.filter((item) => item.media !== a.media))
      setUndo([])
    } catch (e) {
      warn(
        e instanceof Error && e.message === "draft"
          ? "Remove this file from unsent drafts before moving this copy to Trash."
          : "Couldn’t move this copy to Trash. Check the library folder."
      )
    } finally {
      confirmTrash(undefined)
      setBusy(false)
    }
  }
  const targets = projects.filter((p) => p !== pool)
  async function apply(assets: Asset[], action: MediaChange | null) {
    if (!action || busy) return
    setBusy(true)
    warn("")
    try {
      await change(pool, assets, action)
      notify(action.copy ? "Saved to Global media" : "")
      setUndo(action.to === null && !action.restore ? assets : [])
      pick(chosen.filter((a) => !assets.some((b) => a.media === b.media)))
    } catch {
      warn("Couldn’t update media. Check the name and library folder.")
    } finally {
      setBusy(false)
    }
  }
  function copyToGlobal(assets: Asset[]) {
    return apply(assets, {
      to: "",
      copy: true,
      sourceVideo: local ? videoId : undefined,
    })
  }
  async function move() {
    const id = await window.chop.menu(targets.map((p) => ({ id: p, label: p })))
    if (id) await apply(chosen, { to: id })
  }
  async function details(a: Asset) {
    try {
      const result = await mediaDetails(a.name, pool, ["", ...projects])
      if (result?.title === a.name && result.to === pool) return
      await apply([a], result)
    } catch {
      warn(
        "Couldn’t open media details. Right-click the file for more actions."
      )
    }
  }
  async function upload(selection?: File[]) {
    if (busy || local) return
    try {
      setBusy(true)
      warn("")
      const files = selection ?? (await window.chop.folders())
      if (!files.length) return
      await add(pool, files)
      search("")
      setUndo([])
      notify("")
    } catch {
      warn("Couldn’t import media. Check the files and library folder.")
    } finally {
      setBusy(false)
    }
  }
  const source = local ? (videoMedia ?? []) : pool ? items : globalMedia
  const visible = source.filter((a) =>
    a.name.toLowerCase().includes(filter.trim().toLowerCase())
  )
  return (
    <WorkspacePage
      close={() =>
        discard
          ? confirmTrash(undefined)
          : inspect
            ? preview(undefined)
            : !busy && close()
      }
    >
      <div
        className={"stylebook pool" + (drag ? " dropping" : "")}
        role="region"
        aria-label="Media pool"
        onDragOver={(e) => {
          e.preventDefault()
          if (!local) setDrag(true)
        }}
        onDragLeave={(e) => {
          if (!e.currentTarget.contains(e.relatedTarget as Node)) setDrag(false)
        }}
        onDrop={(e) => {
          e.preventDefault()
          e.stopPropagation()
          setDrag(false)
          if (!local && e.dataTransfer.files.length)
            void upload([...e.dataTransfer.files])
        }}
      >
        <div>
          <div className="row">
            <button
              disabled={busy}
              className="pool-crumb"
              aria-label="Close media"
              onClick={close}
              title="Back"
            >
              {name ||
                (videoMedia ? "This video" : library ? "Library" : "New video")}
            </button>
            <Icon icon={ArrowRight01Icon} size={17} strokeWidth={2.5} />
            <h2>{inspect ? inspect.name : "Media"}</h2>
          </div>
          {inspect ? (
            <>
              <div className="pool-player">
                <Media asset={inspect} player />
              </div>
              <div className="row">
                <button onClick={() => preview(undefined)}>
                  <Icon icon={ArrowLeft01Icon} size={15} /> Back
                </button>
              </div>
            </>
          ) : (
            <>
              <div className="row pool-tabs">
                {[
                  ...(name
                    ? ([["project", "Project media", items.length]] as const)
                    : []),
                  ...(videoMedia
                    ? ([["video", "This video", videoMedia.length]] as const)
                    : []),
                  ["global", "Global media", globalMedia.length] as const,
                ].map(([id, label, count]) => (
                  <button
                    key={id}
                    disabled={busy}
                    aria-pressed={tab === id}
                    onClick={() => {
                      if (id !== tab) switchTab(id)
                    }}
                  >
                    {label} · {count}
                  </button>
                ))}
                {!local && (
                  <>
                    <input
                      hidden
                      ref={input}
                      type="file"
                      multiple
                      onChange={(e) => {
                        void upload(Array.from(e.target.files ?? []))
                        e.target.value = ""
                      }}
                    />
                    <button
                      className="pill"
                      disabled={busy}
                      onClick={() => input.current?.click()}
                      data-command={
                        pool ? "Import project media" : "Import global media"
                      }
                    >
                      <Icon icon={Add01Icon} strokeWidth={2.3} size={14} />
                      {busy ? "Importing…" : "Import"}
                    </button>
                    <button
                      className="pill"
                      aria-label="Import folder"
                      title="Import folder"
                      disabled={busy}
                      onClick={() => upload()}
                    >
                      <Icon icon={FolderAddIcon} size={15} />
                    </button>
                  </>
                )}
              </div>
              <SearchField
                autoFocus
                placeholder="Search media"
                command="Search media"
                value={filter}
                onChange={search}
              />
              <div className="pool-grid scroll-fade">
                {visible.map((a) => {
                  async function mediaMenu(anchor: HTMLButtonElement | null) {
                    if (busy) return
                    if (local) {
                      const id = await window.chop.menu([
                        ...(isMedia(a)
                          ? [{ id: "preview", label: "Preview" }]
                          : []),
                        { id: "select", label: i >= 0 ? "Deselect" : "Select" },
                        { id: "global", label: "Copy to Global Media" },
                      ])
                      if (id === "preview") preview(a)
                      if (id === "global") await copyToGlobal([a])
                      if (id === "select")
                        pick(
                          i >= 0
                            ? chosen.filter((c) => c !== chosen[i])
                            : [...chosen, a]
                        )
                      return
                    }
                    const id = await window.chop.menu([
                      ...(isMedia(a)
                        ? [{ id: "preview", label: "Preview" }]
                        : []),
                      { id: "edit", label: "Edit Details…" },
                      ...(targets.length
                        ? [
                            {
                              label: "Move to Project",
                              children: targets.map((p) => ({
                                id: "move:" + p,
                                label: p,
                              })),
                            },
                          ]
                        : []),
                      { label: "-" },
                      ...(pool
                        ? [{ label: "Copy to Global Media", id: "global" }]
                        : []),
                      {
                        label: pool
                          ? "Remove from Project"
                          : "Remove from Global Media",
                        id: "remove",
                      },
                      {
                        label: pool
                          ? "Move Project Copy to Trash…"
                          : "Move Global Copy to Trash…",
                        id: "trash",
                      },
                    ])
                    if (id === "global") await copyToGlobal([a])
                    if (id === "trash") confirmTrash(a)
                    if (id === "preview") preview(a)
                    if (id === "edit") {
                      anchor?.focus()
                      await details(a)
                    }
                    if (id === "remove") await apply([a], { to: null })
                    if (id?.startsWith("move:"))
                      await apply([a], { to: id.slice(5) })
                  }
                  const i = chosen.findIndex((c) => c.media === a.media)
                  return (
                    <div
                      key={a.media}
                      className="pool-cell"
                      onContextMenu={(e) => {
                        e.preventDefault()
                        void mediaMenu(
                          e.currentTarget.querySelector<HTMLButtonElement>(
                            ".media-details"
                          )
                        )
                      }}
                    >
                      <button
                        title={a.name}
                        aria-label={a.name}
                        aria-pressed={i >= 0}
                        onClick={() =>
                          pick(
                            i >= 0
                              ? chosen.filter((c) => c !== chosen[i])
                              : [...chosen, a]
                          )
                        }
                      >
                        <span className="thumb">
                          <Media asset={a} />
                        </span>
                        <span className="filename">{a.name}</span>
                        {i >= 0 && <b>{i + 1}</b>}
                      </button>
                      <button
                        className="media-details"
                        disabled={busy}
                        aria-label={"Actions for " + a.name}
                        aria-haspopup="menu"
                        title="Media actions"
                        onClick={(e) => mediaMenu(e.currentTarget)}
                      >
                        <Icon icon={MoreHorizontalIcon} size={16} />
                      </button>
                      {isMedia(a) && (
                        <button
                          className="inspect"
                          aria-label={"Preview " + a.name}
                          onClick={() => preview(a)}
                        >
                          {a.duration
                            ? Math.floor(a.duration / 60) +
                              ":" +
                              String(Math.floor(a.duration % 60)).padStart(
                                2,
                                "0"
                              )
                            : "Preview"}
                        </button>
                      )}
                    </div>
                  )
                })}
                {!visible.length && (
                  <div className="pool-empty">
                    <Icon icon={Folder01Icon} size={26} />
                    {filter
                      ? "No matching media"
                      : local
                        ? "No files in this video yet"
                        : pool
                          ? "Drop files or folders here to reuse them across videos"
                          : "Drop files or folders here to use in any project"}
                  </div>
                )}
              </div>
              <div className="row pool-footer">
                {discard ? (
                  <>
                    <small>
                      Move the {collection} copy of{" "}
                      <strong>{discard.name}</strong> to Trash? Original files
                      and saved videos stay intact.
                    </small>
                    <button
                      disabled={busy}
                      onClick={() => confirmTrash(undefined)}
                    >
                      Cancel
                    </button>
                    <button
                      disabled={busy}
                      className="trash-copy"
                      onClick={() => trashCopy(discard)}
                    >
                      Move to Trash
                    </button>
                  </>
                ) : (
                  <>
                    <small>
                      {chosen.length
                        ? chosen.length + " selected"
                        : notice ||
                          (local
                            ? "Files attached to this edit"
                            : pool
                              ? "Shared across videos in this project"
                              : "Available in every project in this library")}
                    </small>
                    {(local || pool) && !!chosen.length && (
                      <button
                        disabled={busy}
                        onClick={() => copyToGlobal(chosen)}
                      >
                        Copy to Global media
                      </button>
                    )}
                    {!local && !!chosen.length && (
                      <>
                        {targets.length > 0 && (
                          <button disabled={busy} onClick={move}>
                            Move to…
                          </button>
                        )}
                        <button
                          title="Remove from this collection. Existing videos and originals are kept."
                          disabled={busy}
                          onClick={() => apply(chosen, { to: null })}
                        >
                          Remove
                        </button>
                      </>
                    )}
                    {!local && !chosen.length && !!undo.length && (
                      <button
                        onClick={() => apply(undo, { to: pool, restore: true })}
                      >
                        Undo removal
                      </button>
                    )}
                    {chosen.length > 0 && (
                      <button onClick={() => pick([])}>Clear</button>
                    )}
                    <button
                      className="solid"
                      disabled={busy || (!library && !chosen.length)}
                      onClick={() => {
                        close()
                        onSelection(
                          chosen.map((a) => ({
                            ...a,
                            id: crypto.randomUUID(),
                            reference: false,
                            note: "",
                          }))
                        )
                      }}
                    >
                      {library ? "New video" : "Add to Media"}
                    </button>
                  </>
                )}
              </div>
            </>
          )}
          {error && <p role="status">{error}</p>}
        </div>
      </div>
    </WorkspacePage>
  )
}
