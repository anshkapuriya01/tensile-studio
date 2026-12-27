import {
  useEffect,
  useEffectEvent,
  useRef,
  useState,
  type ReactNode,
} from "react"
import {
  AiBrain01Icon,
  ArrowLeft01Icon,
  Cancel01Icon,
  CommandIcon,
  HardDriveIcon,
  LibraryBigIcon,
  Settings01Icon,
  WrenchIcon,
} from "@hugeicons/core-free-icons"
import type { useAgentSettings } from "./useAgentSettings"
import { chord, type shortcutList } from "./keybindings"
import type { DownloadItem, MediaChange } from "./library"
import { Icon } from "./Icon"

// What Tensile Studio adds around the editor: the way back, and the settings
// and media details inside the page instead of in windows of their own.
declare global {
  interface Window {
    tensile?: {
      back(): void
    }
  }
}

export function BackToTensile() {
  const [waiting, setWaiting] = useState("")
  useEffect(() => {
    const change = (e: Event) => setWaiting((e as CustomEvent<string>).detail)
    window.addEventListener("tensile:attention", change)
    return () => window.removeEventListener("tensile:attention", change)
  }, [])
  return (
    <button
      className="back-to-tensile"
      title={waiting || "Back to Tensile Studio"}
      aria-label={"Back to Tensile Studio" + (waiting ? ". " + waiting : "")}
      onClick={() => window.tensile?.back()}
    >
      <Icon icon={ArrowLeft01Icon} size={16} strokeWidth={2} />
      <span className="tensile-mark" aria-hidden />
      Tensile
      {waiting && <i aria-hidden />}
    </button>
  )
}

export type SettingsState = {
  theme: string
  root: string
  tools: Record<string, boolean>
  permissions: string
  folderError: string
  storage: {
    days: string
    message: string
    pending: string
    items: DownloadItem[]
  }
  shortcuts: ReturnType<typeof shortcutList>
} & ReturnType<typeof useAgentSettings>["defaults"]
type Send = (key: string, value: string) => void
type Details = {
  name: string
  project: string
  projects: string[]
  done(change: MediaChange | null): void
}

export const changeSetting: Send = (key, value) =>
  window.dispatchEvent(
    new CustomEvent("tensile:setting", { detail: [key, value] })
  )
export const openSettings = () =>
  window.dispatchEvent(new Event("tensile:settings"))
export const mediaDetails = (
  name: string,
  project: string,
  projects: string[]
) =>
  new Promise<MediaChange | null>((done) =>
    window.dispatchEvent(
      new CustomEvent<Details>("tensile:details", {
        detail: { name, project, projects, done },
      })
    )
  )

export function TensileDialogs({
  state,
  send,
}: {
  state: SettingsState
  send: Send
}) {
  const [settings, setSettings] = useState(false)
  const [details, setDetails] = useState<Details>()
  useEffect(() => {
    const show = () => setSettings(true)
    const edit = (e: Event) => setDetails((e as CustomEvent<Details>).detail)
    window.addEventListener("tensile:settings", show)
    window.addEventListener("tensile:details", edit)
    return () => {
      window.removeEventListener("tensile:settings", show)
      window.removeEventListener("tensile:details", edit)
    }
  }, [])
  return (
    <>
      {settings && (
        <Settings state={state} send={send} close={() => setSettings(false)} />
      )}
      {details && (
        <MediaDetails
          {...details}
          done={(change) => {
            setDetails(undefined)
            details.done(change)
          }}
        />
      )}
    </>
  )
}

function Modal({
  label,
  className,
  close,
  children,
}: {
  label: string
  className: string
  close(): void
  children: ReactNode
}) {
  const box = useRef<HTMLDialogElement>(null)
  useEffect(() => box.current?.showModal(), [])
  return (
    <dialog
      ref={box}
      aria-label={label}
      className={className}
      onCancel={(e) => {
        e.preventDefault()
        close()
      }}
      onMouseDown={(e) => {
        if (e.target === box.current) close()
      }}
    >
      {children}
    </dialog>
  )
}

function MediaDetails({ name, project, projects, done }: Details) {
  const [title, setTitle] = useState(name)
  const [to, setTo] = useState(project)
  const clean = title.trim()
  const valid = clean && !/[/\\]/.test(clean) && clean.length <= 255
  return (
    <Modal
      label="Media details"
      className="tensile-dialog media-details"
      close={() => done(null)}
    >
      <form
        onSubmit={(e) => {
          e.preventDefault()
          if (valid) done({ title: clean, to })
        }}
      >
        <h2>Media details</h2>
        <label>
          Name
          <input
            autoFocus
            aria-invalid={!valid}
            value={title}
            onFocus={(e) => e.target.select()}
            onChange={(e) => setTitle(e.target.value)}
          />
        </label>
        <label>
          Project
          <select value={to} onChange={(e) => setTo(e.target.value)}>
            {projects.map((p) => (
              <option key={p} value={p}>
                {p || "Global media"}
              </option>
            ))}
          </select>
        </label>
        <div className="dialog-actions">
          <button type="button" onClick={() => done({ to: null })}>
            Remove
          </button>
          <button className="primary" disabled={!valid}>
            Done
          </button>
        </div>
      </form>
    </Modal>
  )
}

const pages = [
  ["General", Settings01Icon],
  ["Agents", AiBrain01Icon],
  ["Library", LibraryBigIcon],
  ["Storage", HardDriveIcon],
  ["Tools", WrenchIcon],
  ["Shortcuts", CommandIcon],
] as const
type Page = (typeof pages)[number][0]

function Settings({
  state,
  send,
  close,
}: {
  state: SettingsState
  send: Send
  close(): void
}) {
  const [page, setPage] = useState<Page>("General")
  function visit(next: Page) {
    setPage(next)
    if (next === "Storage") send("storage.refresh", "")
  }
  const step = useEffectEvent((e: KeyboardEvent) => {
    const by = { "⌘[": -1, "⌘]": 1 }[chord(e)]
    const next = by && pages[pages.findIndex(([p]) => p === page) + by]
    if (!by) return
    e.preventDefault()
    if (next) visit(next[0])
  })
  useEffect(() => {
    const keys = (e: KeyboardEvent) => step(e)
    window.addEventListener("keydown", keys)
    return () => window.removeEventListener("keydown", keys)
  }, [])
  return (
    <Modal label="Settings" className="tensile-dialog settings" close={close}>
      <nav aria-label="Settings">
        {pages.map(([name, icon]) => (
          <button
            key={name}
            aria-current={name === page ? "page" : undefined}
            onClick={() => visit(name)}
          >
            <Icon icon={icon} size={17} /> {name}
          </button>
        ))}
      </nav>
      <section aria-label={page} key={page}>
        <div className="settings-title">
          <h2>{page}</h2>
          <button aria-label="Close settings" onClick={close}>
            <Icon icon={Cancel01Icon} size={16} strokeWidth={2} />
          </button>
        </div>
        <div className="settings-body">
          {page === "General" && (
            <Row label="Appearance">
              <Choice
                label="Appearance"
                value={state.theme}
                pick={(v) => send("theme", v)}
                options={[
                  ["system", "System"],
                  ["dark", "Dark"],
                  ["light", "Light"],
                ]}
              />
            </Row>
          )}
          {page === "Agents" && <Agents state={state} send={send} />}
          {page === "Library" && (
            <>
              <h3>Library folder</h3>
              <p className="path">{state.root}</p>
              <div className="dialog-actions">
                <button onClick={() => send("reveal", "")}>
                  Show in Finder
                </button>
                <button onClick={() => send("choose", "")}>
                  Switch folder…
                </button>
              </div>
              <p>
                Switching leaves projects and saved styles in their current
                folder.
              </p>
              {state.folderError && <p role="alert">{state.folderError}</p>}
            </>
          )}
          {page === "Storage" && <Storage state={state.storage} send={send} />}
          {page === "Tools" && (
            <>
              {Object.keys(state.tools)
                .sort()
                .map((name) => (
                  <Row key={name} label={name}>
                    <span>{state.tools[name] ? "Found" : "Not found"}</span>
                  </Row>
                ))}
              <div className="dialog-actions">
                <button onClick={() => send("tools", "")}>Check again</button>
              </div>
              <p>
                MP4 export uses Chrome, or downloads a private renderer the
                first time. Local transcription downloads an English speech
                model on first use. Agent detection doesn’t check sign-in.
              </p>
            </>
          )}
          {page === "Shortcuts" && (
            <Shortcuts items={state.shortcuts} send={send} />
          )}
        </div>
      </section>
    </Modal>
  )
}

function Row({ label, children }: { label: ReactNode; children: ReactNode }) {
  return (
    <div className="setting">
      <div>{label}</div>
      {children}
    </div>
  )
}
function Choice({
  label,
  value,
  options,
  pick,
}: {
  label: string
  value: string
  options: (readonly [string, string])[]
  pick(value: string): void
}) {
  return (
    <select
      aria-label={label}
      value={value}
      onChange={(e) => pick(e.target.value)}
    >
      {options.map(([id, name]) => (
        <option key={id} value={id}>
          {name}
        </option>
      ))}
    </select>
  )
}

const permissionModes: Record<string, [string, string]> = {
  ask: [
    "Ask first",
    "The agent asks before running commands or writing files.",
  ],
  edit: [
    "Auto-accept edits",
    "The agent edits videos in the thread and asks before most commands.",
  ],
  auto: [
    "Auto",
    "Your agent reviews its own commands, runs routine ones and asks about risky ones.",
  ],
  full: [
    "Full access",
    "The agent runs any command and changes any file on this Mac without asking.",
  ],
  quiet: [
    "Edits only, deny the rest",
    "The agent edits videos in the thread. Every other request is denied.",
  ],
}
function Agents({ state, send }: { state: SettingsState; send: Send }) {
  const { reasoning } = state
  const [custom, setCustom] = useState<string>()
  const id = custom?.trim() ?? ""
  const valid = /^[a-zA-Z0-9][a-zA-Z0-9._:/-]{0,119}$/.test(id)
  const level = (v: string) =>
    v === "xhigh" ? "Extra high" : v[0].toUpperCase() + v.slice(1)
  const known = [...state.choices, ...state.older]
  const inherited = reasoning.defaultModel
    ? "Automatic, " + reasoning.defaultModel
    : reasoning.automatic
  return (
    <>
      <h3>New threads</h3>
      <Row label="Default agent">
        <Choice
          label="Default agent"
          value={state.provider}
          pick={(v) => {
            setCustom(undefined)
            send("provider", v)
          }}
          options={[
            ["codex", "Codex"],
            ["claude", "Claude Code"],
          ]}
        />
      </Row>
      <Row label="Default model">
        <select
          aria-label="Default model"
          value={custom === undefined ? state.model : "other…"}
          onChange={(e) => {
            if (e.target.value === "other…") return setCustom("")
            setCustom(undefined)
            send("model", e.target.value)
          }}
        >
          <option value="">{inherited}</option>
          {state.model && !known.includes(state.model) && (
            <option value={state.model}>{state.model}</option>
          )}
          {state.choices.map((m) => (
            <option key={m} value={m}>
              {state.labels[m] ?? m}
            </option>
          ))}
          {state.older.length > 0 && (
            <optgroup label="Older models">
              {state.older.map((m) => (
                <option key={m} value={m}>
                  {state.labels[m] ?? m}
                </option>
              ))}
            </optgroup>
          )}
          <option value="other…">Other model…</option>
        </select>
      </Row>
      {custom !== undefined && (
        <form
          className="setting"
          onSubmit={(e) => {
            e.preventDefault()
            if (!valid) return
            send("model", id)
            setCustom(undefined)
          }}
        >
          <input
            autoFocus
            aria-label="Custom model ID"
            placeholder="CLI model ID"
            value={custom}
            onChange={(e) => setCustom(e.target.value)}
          />
          <button type="button" onClick={() => setCustom(undefined)}>
            Cancel
          </button>
          <button disabled={!valid}>Use model</button>
        </form>
      )}
      <Row label="Default reasoning">
        <Choice
          label="Default reasoning"
          value={reasoning.effort}
          pick={(v) => send("effort", v)}
          options={[
            [
              "",
              reasoning.defaultEffort
                ? "Automatic, " + level(reasoning.defaultEffort).toLowerCase()
                : reasoning.automatic,
            ],
            ...reasoning.options.map((o) => [o, level(o)] as const),
          ]}
        />
      </Row>
      <p>Use the picker in chat to change the model for just that thread.</p>
      <h3>Permissions</h3>
      <Row label="Permission mode">
        <Choice
          label="Permission mode"
          value={state.permissions}
          pick={(v) => send("permissions", v)}
          options={Object.entries(permissionModes)
            // Kept for anyone who chose it before the modes above.
            .filter(([k]) => k !== "quiet" || state.permissions === "quiet")
            .map(([k, [name]]) => [k, name] as const)}
        />
      </Row>
      <p>{(permissionModes[state.permissions] ?? permissionModes.auto)[1]}</p>
      <p>
        Changes apply on the next message. Your agent can read local files in
        every mode. Only open trusted projects.
      </p>
    </>
  )
}

function bytes(n: number) {
  if (!n) return "0 bytes"
  const step = Math.min(4, Math.floor(Math.log10(n) / 3))
  const unit = ["bytes", "KB", "MB", "GB", "TB"][step]
  return +(n / 1000 ** step).toFixed(step > 1 ? 1 : 0) + " " + unit
}
function Storage({
  state,
  send,
}: {
  state: SettingsState["storage"]
  send: Send
}) {
  const local = state.items.filter((i) => i.present)
  const cleared = state.items.filter((i) => !i.present)
  const unused = local.filter((i) => !i.keep && !i.inUse)
  const ids = unused.map((i) => i.id).join(",")
  const [confirming, confirm] = useState("")
  const total = (items: DownloadItem[]) =>
    bytes(items.reduce((sum, i) => sum + i.size, 0))
  const row = (i: DownloadItem) => (
    <Row
      key={i.id}
      label={
        <>
          <strong title={i.name}>{i.name}</strong>
          <small>
            <button
              className="link"
              title={i.url}
              onClick={() => send("storage.open", i.id)}
            >
              {URL.parse(i.url)?.hostname ?? "Open link"}
            </button>
            {i.present && <span>{bytes(i.size)}</span>}
            {i.inUse && <span>In use</span>}
          </small>
        </>
      }
    >
      {i.present ? (
        <label className="switch">
          Keep offline
          <input
            type="checkbox"
            role="switch"
            checked={i.keep}
            onChange={(e) =>
              send(e.target.checked ? "storage.keep" : "storage.release", i.id)
            }
          />
        </label>
      ) : state.pending === i.id ? (
        <>
          <span className="spinner" role="status" aria-label="Downloading" />
          <button onClick={() => send("storage.cancel", i.id)}>Cancel</button>
        </>
      ) : (
        <>
          {!i.inUse && (
            <button
              title="Remove this link from download history"
              onClick={() => send("storage.forget", i.id)}
            >
              Forget
            </button>
          )}
          <button
            disabled={!!state.pending}
            onClick={() => send("storage.download", i.id)}
          >
            Download again
          </button>
        </>
      )}
    </Row>
  )
  return (
    <>
      <h3>Downloads</h3>
      <Row label="Move unused downloads to Trash">
        <Choice
          label="Move unused downloads to Trash"
          value={state.days}
          pick={(v) => send("storage.days", v)}
          options={[
            ["7", "After 7 days"],
            ["30", "After 30 days"],
            ["90", "After 90 days"],
            ["0", "Never"],
          ]}
        />
      </Row>
      <Row label="Downloaded files">
        <span>{total(local)}</span>
      </Row>
      <Row label={total(unused) + " unused"}>
        {ids && confirming === ids ? (
          <>
            <button onClick={() => confirm("")}>Cancel</button>
            <button
              className="danger"
              onClick={() => {
                confirm("")
                send("storage.clear", ids)
              }}
            >
              Move to Trash
            </button>
          </>
        ) : (
          <button
            disabled={!ids || !!state.pending}
            onClick={() => confirm(ids)}
          >
            Clear unused downloads…
          </button>
        )}
      </Row>
      <p>
        Cleanup skips drafts and files kept offline. Project media, saved styles
        and originals stay in place. Shared files may free less space than
        shown.
      </p>
      {state.message && <p role="status">{state.message}</p>}
      <h3>In this library</h3>
      {local.length ? local.map(row) : <p>No downloaded files yet.</p>}
      {cleared.length > 0 && (
        <>
          <h3>Previous downloads</h3>
          {cleared.map(row)}
          <p>
            Links are saved on this Mac. A download may become unavailable if
            the original is removed.
          </p>
        </>
      )}
    </>
  )
}

const reserved = new Set(
  "⌘Q ⌘W ⌘H ⌥⌘H ⌘M ⌘, ⌘` ⌘A ⌘C ⌘V ⌘X ⌘Z ⇧⌘Z ⌥⇧⌘V ⌘R ⇧⌘R ⌥⌘I ⌃⌘F ⌘0 ⌘= ⇧⌘= ⌘- ⌘Space ⌘Return ⌘← ⌘→ ⌘↑ ⌘↓".split(
    " "
  )
)
/** What is wrong with keys chosen for a shortcut; empty when they can be used. */
export function refusal(
  e: KeyboardEvent,
  item: SettingsState["shortcuts"][number],
  all: SettingsState["shortcuts"]
) {
  const value = chord(e)
  const key = value.replace(/^[⌃⌥⇧⌘]+/, "")
  if (!/^(?:[A-Z0-9]|Space|Return|[←→↑↓[\]\\/.,=;'`-])$/.test(key))
    return "Choose a letter, number, arrow or punctuation key."
  if (reserved.has(value))
    return "That shortcut is reserved for macOS or editing."
  if (
    !e.metaKey &&
    !(item.id === "quote" && value === "⌥Return") &&
    !(item.playback && !e.altKey && !e.ctrlKey && key !== "Return")
  )
    return "Include Command (⌘) in this shortcut."
  const other = all.find((s) => s.id !== item.id && s.keys === value)
  return other ? `Already assigned to “${other.label}”.` : ""
}
function Shortcuts({
  items,
  send,
}: {
  items: SettingsState["shortcuts"]
  send: Send
}) {
  const [recording, record] = useState("")
  const [warning, warn] = useState("")
  function start(id: string) {
    warn("")
    record(id)
  }
  useEffect(() => {
    const item = items.find((i) => i.id === recording)
    if (!item) return
    function take(e: KeyboardEvent) {
      e.preventDefault()
      e.stopImmediatePropagation()
      if (e.repeat || /^(?:Meta|Shift|Control|Alt|CapsLock)/.test(e.key)) return
      if (e.key === "Escape") return record("")
      const problem = refusal(e, item!, items)
      if (problem) return warn(problem)
      record("")
      send("shortcut." + item!.id, chord(e))
    }
    window.addEventListener("keydown", take, true)
    return () => window.removeEventListener("keydown", take, true)
  }, [recording, items, send])
  function reset(item: (typeof items)[number]) {
    const other = items.find(
      (i) => i.id !== item.id && i.keys === item.standard
    )
    if (!other) {
      record("")
      return send("shortcut." + item.id, "")
    }
    record(item.id)
    warn(`Change “${other.label}” first to free up ${item.standard}.`)
  }
  const list = (playback: boolean) =>
    items
      .filter((i) => i.playback === playback)
      .map((i) => (
        <Row
          key={i.id}
          label={
            <>
              {i.label}
              {recording === i.id && (
                <small role="status">
                  {warning || "Press Escape to cancel."}
                </small>
              )}
            </>
          }
        >
          {i.keys !== i.standard && recording !== i.id && (
            <button
              className="link"
              aria-label={"Reset " + i.label}
              title={"Restore " + i.standard}
              onClick={() => reset(i)}
            >
              Reset
            </button>
          )}
          <button
            className="keys"
            aria-label={"Change " + i.label}
            onBlur={() => record((id) => (id === i.id ? "" : id))}
            onClick={() => start(recording === i.id ? "" : i.id)}
          >
            {recording === i.id ? "Press keys…" : i.keys}
          </button>
        </Row>
      ))
  return (
    <>
      <Row label="Select a shortcut, then press new keys.">
        <button
          disabled={items.every((i) => i.keys === i.standard)}
          onClick={() => {
            start("")
            send("shortcut.all", "")
          }}
        >
          Reset all
        </button>
      </Row>
      <h3>Workspace</h3>
      {list(false)}
      <h3>Playback</h3>
      {list(true)}
      <h3>Other controls</h3>
      {[
        ["Settings", "⌘,"],
        ["Recent tabs", "⌃Tab"],
        ["Reverse tab order", "⌃⇧Tab"],
        ["Line break", "⇧Return"],
        ["Select a range", "⇧Drag"],
      ].map(([label, keys]) => (
        <Row key={label} label={label}>
          <span>{keys}</span>
        </Row>
      ))}
    </>
  )
}
