import { useBindings } from "./keybindings"
import {
  type RefObject,
  useContext,
  useCallback,
  useRef,
  useState,
  useLayoutEffect,
  useId,
  useEffectEvent,
} from "react"
import { createPortal } from "react-dom"
import { motion } from "motion/react"

import { ManageStyles } from "./Styles"
import { Artwork } from "./Shortcuts"
import { StylePreview } from "./StylePreview"
import { ComposerChevron, Icon } from "./Icon"
import {
  Add01Icon,
  FileAddIcon,
  File01Icon,
  FileZipIcon,
  FolderAddIcon,
  AtSignIcon,
  CornerDownLeftIcon,
  Folder01Icon,
  ChatIcon,
  ArrowUp02Icon,
  HashtagIcon,
  Cancel01Icon,
  Link01Icon,
  MusicNote01Icon,
  ArrowDown01Icon,
  Search01Icon,
} from "@hugeicons/core-free-icons"
import {
  createPrompt,
  isAttachment,
  isMedia,
  assetType,
  samples,
  scopeIcons,
  scopeTitle,
  type Asset,
  type Suggestion,
  type Message,
} from "./prompt"
import { showQuote } from "./ChatSelection"
import { WebLink } from "./WebLink"
import { webLinks } from "./links"
import { saveDraft, drafts, restored as savedDrafts } from "./drafts"
import type { InputMode, Provider } from "./library"
import "prosemirror-view/style/prosemirror.css"
import "./composer.css"
export type { Message } from "./prompt"

// An unfiltered @ menu may cover the whole library. Only open decoders for
// the clips in view, and release them as the list scrolls.
function MentionArt({ asset }: { asset: Asset }) {
  const [visible, show] = useState(false)
  const tile = useRef<HTMLSpanElement>(null)
  useLayoutEffect(() => {
    if (asset.scope) return
    const observer = new IntersectionObserver(([entry]) =>
      show(entry.isIntersecting)
    )
    observer.observe(tile.current!)
    return () => observer.disconnect()
  }, [asset.scope])
  if (asset.scope)
    return (
      <span className="pick-scope">
        <Icon icon={scopeIcons[asset.scope.kind]} size={18} />
      </span>
    )
  return (
    <span className="thumb" ref={tile} aria-hidden>
      {visible && <Media asset={asset} />}
    </span>
  )
}
export function Media({
  asset: a,
  player = false,
}: {
  asset: Asset
  player?: boolean
}) {
  const attach = useCallback(
    (el: HTMLMediaElement | HTMLImageElement | null) => {
      if (!el || (!a.file && !a.src)) return
      const source = a.src ?? URL.createObjectURL(a.file!)
      el.src =
        source + (el instanceof HTMLVideoElement && !player ? "#t=0.05" : "")
      return () => {
        el.removeAttribute("src")
        if (el instanceof HTMLMediaElement) el.load()
        if (!a.src) URL.revokeObjectURL(source)
      }
    },
    [a.file, a.src, player]
  )
  const mime = a.mime || a.file?.type
  if (!isMedia(a) && (mime || a.file))
    return (
      <Icon
        icon={
          mime === "inode/directory"
            ? Folder01Icon
            : /\.zip$/i.test(a.name)
              ? FileZipIcon
              : File01Icon
        }
        size={20}
      />
    )
  if (mime) {
    if (mime.startsWith("video"))
      return (
        <video
          ref={attach}
          controls={player}
          muted={!player}
          preload={player ? "auto" : "metadata"}
        />
      )
    if (mime.startsWith("image")) return <img ref={attach} alt={a.name} />
    if (player) return <audio controls ref={attach} />
  }
  return <Icon icon={mime ? MusicNote01Icon : Link01Icon} size={20} />
}
import { WorkspacePage } from "./WorkspacePage"
export function ReferencePreview({
  asset,
  onChange,
  close,
}: {
  asset: Asset
  onChange: (note: string) => void
  close: () => void
}) {
  const view = useRef<HTMLDivElement>(null)
  const field = useRef<HTMLTextAreaElement>(null)
  function stamp() {
    const player = view.current!.querySelector<HTMLMediaElement>("video,audio")!
    player.pause()
    const tenths = Math.round(player.currentTime * 10)
    const time =
      String(Math.floor(tenths / 600)).padStart(2, "0") +
      ":" +
      String(Math.floor(tenths / 10) % 60).padStart(2, "0") +
      "." +
      (tenths % 10)
    field.current?.focus()
    onChange(
      (asset.note.trimEnd() ? asset.note.trimEnd() + "\n" : "") + time + " "
    )
  }
  return (
    <WorkspacePage close={close}>
      <div
        ref={view}
        role="region"
        aria-label={asset.reference ? "Reference preview" : "Media preview"}
        className="stylebook reference-view"
      >
        <div>
          <div className="row">
            <h2 title={asset.name}>{asset.name}</h2>
            <button className="pill" onClick={close}>
              Done
            </button>
          </div>
          <div className="reference-body scroll-fade">
            <div className="pool-player">
              <Media asset={asset} player />
            </div>
            {asset.reference && (
              <>
                <div className="row">
                  <label htmlFor={"note-" + asset.id}>
                    What should we borrow?
                  </label>
                  {!(asset.file?.type || asset.mime)?.startsWith("image") && (
                    <button className="pill" onClick={stamp}>
                      Add timestamp
                    </button>
                  )}
                </div>
                <textarea
                  ref={field}
                  id={"note-" + asset.id}
                  rows={3}
                  placeholder="I like how the captions follow the speaker…"
                  value={asset.note}
                  onChange={(e) => onChange(e.target.value)}
                  onKeyDown={(e) => {
                    if (e.metaKey && e.key === "Enter") close()
                  }}
                />
              </>
            )}
          </div>
        </div>
      </div>
    </WorkspacePage>
  )
}
function Card({
  asset: a,
  active,
  onEdit,
  onFocus,
  returnToPrompt,
  startDownload,
  onDownload,
}: {
  asset: Asset
  active: boolean
  onEdit: (patch?: Partial<Asset>) => void
  onFocus: (id: string) => void
  returnToPrompt: () => void
  startDownload: (id: string) => boolean
  onDownload: (id: string, busy: boolean) => void
}) {
  const [viewing, view] = useState(false)
  const [loading, setLoading] = useState(false)
  const [error, warn] = useState("")
  const manage = useContext(ManageStyles)
  const controller = useRef(false)
  useLayoutEffect(
    () => () => {
      if (controller.current) void window.chop.cancelDownload(a.id)
    },
    [a.id]
  )
  const downloadNewMedia = useEffectEvent(() => {
    if (startDownload(a.id)) void download()
  })
  useLayoutEffect(() => {
    if (a.reference || !a.url || a.mime) return
    // Skip transient mounts and never restart a cancelled or restored download.
    const timer = setTimeout(downloadNewMedia, 0)
    return () => clearTimeout(timer)
  }, [a.id, a.reference, a.url, a.mime])
  const previewable = isMedia(a) && (a.file || a.src)
  async function assetMenu() {
    if (loading) return
    const remote = a.reference && a.url && !a.mime
    const choice = await window.chop.menu([
      {
        id: "media",
        label: remote ? "Download as footage" : "Include in video",
        checked: !a.reference,
      },
      {
        id: "reference",
        label: "Use as reference",
        checked: a.reference,
      },
      ...(previewable ? [{ id: "preview", label: "Preview" }] : []),
      ...(a.folder
        ? [
            { label: "-" },
            {
              id: "link",
              label: "Link to Original",
              sublabel: "Uses the folder where it is",
              checked: !a.copy,
            },
            {
              id: "copy",
              label: "Copy into Tensile Studio",
              sublabel: "Keeps its own snapshot",
              checked: !!a.copy,
            },
          ]
        : []),
      { label: "-" },
      { id: "remove", label: "Remove from Prompt" },
    ])
    if (!choice) return
    if (choice === "preview") {
      view(true)
      return
    }
    if (choice === "remove") {
      onEdit()
      return
    }
    if (choice === "link" || choice === "copy") {
      onEdit({ copy: choice === "copy" })
      return
    }
    const reference = choice === "reference"
    if (reference === a.reference) return
    if (!reference && remote) await download(true)
    else onEdit({ reference })
  }
  async function download(include = false) {
    if (loading) {
      await window.chop.cancelDownload(a.id)
      return
    }
    controller.current = true
    onDownload(a.id, true)
    setLoading(true)
    warn("")
    try {
      const asset = await window.chop.download(a.id, a.url!)
      onEdit(include ? { ...asset, reference: false } : asset)
    } catch (e) {
      warn(String(e).split("Error: ").at(-1) ?? "Download failed.")
    } finally {
      controller.current = false
      onDownload(a.id, false)
      setLoading(false)
    }
  }
  return (
    <motion.div
      layout="position"
      initial={{ opacity: 0, x: 10 }}
      animate={{ opacity: 1, x: 0 }}
      transition={{
        type: "spring",
        stiffness: 500,
        damping: 38,
        opacity: { duration: 0.14 },
      }}
      className={"refcard" + (active ? " chosen" : "")}
      data-card={a.id}
      onContextMenu={(e) => {
        if ((e.target as HTMLElement).closest("textarea,input")) return
        e.preventDefault()
        void assetMenu()
      }}
      onMouseEnter={() => {
        if (!document.activeElement?.matches(".refcard textarea")) onFocus(a.id)
      }}
      onMouseLeave={() => {
        if (!document.activeElement?.matches(".refcard textarea")) onFocus("")
      }}
      onFocus={() => onFocus(a.id)}
      onBlur={(e) => {
        if (!e.currentTarget.contains(e.relatedTarget)) {
          if (!e.currentTarget.matches(":hover")) onFocus("")
        }
      }}
    >
      <div className="row">
        {previewable ? (
          <>
            <button
              className="thumb reference-thumb"
              aria-label={
                (a.reference ? "Preview reference " : "Preview ") + a.name
              }
              title={a.reference ? "Preview and annotate" : "Preview media"}
              onClick={() => view(true)}
            >
              <Media asset={a} />
            </button>
            {viewing && (
              <ReferencePreview
                asset={a}
                onChange={(note) => onEdit({ note })}
                close={() => view(false)}
              />
            )}
          </>
        ) : (
          <div className="thumb">
            <Media asset={a} />
          </div>
        )}
        <div className="label" title={a.url || a.name}>
          <strong>
            {a.url ? (
              <WebLink href={a.url}>
                <span>{a.name}</span>
              </WebLink>
            ) : (
              a.name
            )}
          </strong>
          <button aria-haspopup="menu" disabled={loading} onClick={assetMenu}>
            {a.reference
              ? a.folder && !a.copy
                ? "Linked reference"
                : "Reference"
              : assetType(a)}
            <Icon icon={ArrowDown01Icon} size={12} />
          </button>
        </div>
        <button
          className="remove"
          aria-label={"Remove " + a.name}
          onClick={() => onEdit()}
        >
          <Icon icon={Cancel01Icon} size={13} />
        </button>
      </div>
      {a.reference && (
        <textarea
          rows={1}
          onKeyDown={(e) => {
            if (
              (e.key === "Enter" &&
                !e.shiftKey &&
                !e.nativeEvent.isComposing) ||
              e.key === "Escape"
            ) {
              e.preventDefault()
              returnToPrompt()
            }
          }}
          aria-label={"What to reference from " + a.name}
          placeholder="What should we borrow?"
          value={a.note}
          onChange={(e) => onEdit({ note: e.target.value })}
        />
      )}
      {(a.url || (a.reference && a.note)) && (
        <div className="ref-actions">
          {a.url && (
            <small>
              {a.mime ? "Local file" : loading ? "Downloading…" : "Link only"}
            </small>
          )}
          {a.url && !a.mime && (
            <button onClick={() => download()}>
              {loading ? "Cancel download" : "Download"}
            </button>
          )}
          {a.reference && a.note.trim() && (
            <>
              <button onClick={() => manage({ asset: a })}>
                Save as style
              </button>
              <button
                className="note-done"
                title="Return to prompt"
                aria-label="Return to prompt"
                onClick={returnToPrompt}
              >
                <Icon icon={CornerDownLeftIcon} size={15} />
              </button>
            </>
          )}
        </div>
      )}
      {error && <small className="download-error">{error}</small>}
    </motion.div>
  )
}

function LinkEntry({
  field,
  count,
  compact,
  chooseFile,
  attach,
  dismiss,
}: {
  field: RefObject<HTMLInputElement | null>
  compact: boolean
  count: number
  chooseFile?: () => void
  attach: (text: string) => boolean
  dismiss: () => void
}) {
  const media = !chooseFile
  const [value, setValue] = useState("")
  const [invalid, setInvalid] = useState(false)
  const errorId = useId()
  function change(text: string) {
    setValue(text)
    setInvalid(false)
  }
  function submit(text: string) {
    if (!attach(text)) return false
    change("")
    return true
  }
  // Only handle an explicit paste gesture. Text fields and the prompt own their pastes.
  const pasteOverHeader = useEffectEvent((event: ClipboardEvent) => {
    if (
      event.defaultPrevented ||
      value ||
      document.querySelector(".task-page, :popover-open")
    )
      return
    if (
      event.target instanceof Element &&
      event.target.closest("input, textarea, [contenteditable]")
    )
      return
    if (!field.current?.closest(".bin-head")?.matches(":hover")) return
    const text = event.clipboardData?.getData("text/plain")
    if (text && submit(text)) event.preventDefault()
  })
  useLayoutEffect(() => {
    const paste = (event: ClipboardEvent) => pasteOverHeader(event)
    document.addEventListener("paste", paste)
    return () => document.removeEventListener("paste", paste)
  }, [])
  return (
    <form
      className="reference-entry"
      noValidate
      onSubmit={(e) => {
        e.preventDefault()
        if (!value.trim()) {
          dismiss()
          return
        }
        if (!submit(value)) {
          setInvalid(true)
          field.current?.focus()
          field.current?.select()
        }
      }}
      onKeyDown={(e) => {
        if (e.key === "Escape" && !e.nativeEvent.isComposing) {
          e.preventDefault()
          change("")
          dismiss()
        }
      }}
    >
      <label className="bin-add">
        <Artwork index={media ? 0 : 1} />
        <span>
          <b>
            {media ? "Media" : "References"}
            {count > 0 && <small>{count}</small>}
          </b>
          <input
            ref={field}
            autoFocus={media}
            aria-label={media ? "Media link" : "Reference link"}
            inputMode="url"
            autoComplete="off"
            placeholder={
              compact || media
                ? "Paste link…"
                : count
                  ? "Paste a link…"
                  : "Add a link for inspiration"
            }
            spellCheck={false}
            value={value}
            onChange={(e) => change(e.target.value)}
            aria-invalid={invalid}
            aria-describedby={invalid ? errorId : undefined}
            onPaste={(e) => {
              const input = e.currentTarget
              const text = e.clipboardData.getData("text/plain")
              if (
                text &&
                (!value ||
                  (input.selectionStart === 0 &&
                    input.selectionEnd === value.length)) &&
                submit(text)
              )
                e.preventDefault()
            }}
          />
        </span>
      </label>
      {value.trim() && (
        <button
          key="submit"
          className="ref-action confirm"
          type="submit"
          aria-label="Add link"
          title="Add link (Return)"
        >
          <Icon icon={ArrowUp02Icon} size={16} />
        </button>
      )}
      {chooseFile && !value.trim() && (
        <button
          key="file"
          className="ref-action"
          type="button"
          aria-label="Choose reference files"
          data-command="Add reference files"
          title="Choose reference files"
          onClick={chooseFile}
        >
          <Icon icon={FileAddIcon} size={16} />
        </button>
      )}
      {media && (
        <button
          type="button"
          className="ref-action"
          aria-label="Close media link"
          title="Close media link (Esc)"
          onClick={dismiss}
        >
          <Icon icon={Cancel01Icon} size={16} />
        </button>
      )}
      {invalid && (
        <small id={errorId} role="alert">
          Start the link with https:// or http://
        </small>
      )}
    </form>
  )
}

// Keep unfinished prompts in their own undo histories while switching videos.
function destination(target: EventTarget | null, files: boolean) {
  if (!files)
    return target instanceof Element && target.closest('[data-zone="media"]')
      ? "media"
      : "references"
  return target instanceof Element && target.closest('[data-zone="references"]')
    ? "references"
    : "media"
}

function StyleHover({ token, asset }: { token: HTMLElement; asset: Asset }) {
  const [visible, show] = useState(false)
  const id = useId()
  const card = useRef<HTMLDivElement>(null)
  useLayoutEffect(() => {
    const controller = new AbortController()
    const options = { capture: true, signal: controller.signal }
    const timer = window.setTimeout(() => {
      if (token.isConnected && token.matches(":hover")) show(true)
    }, 130)
    function dismiss(event?: Event) {
      if (
        event instanceof KeyboardEvent &&
        event.key === "Escape" &&
        card.current
      ) {
        event.preventDefault()
        event.stopPropagation()
      }
      clearTimeout(timer)
      controller.abort()
      show(false)
    }
    for (const type of ["pointerdown", "keydown", "scroll", "resize"])
      window.addEventListener(type, dismiss, options)
    window.addEventListener("blur", dismiss, { signal: controller.signal })
    return () => {
      clearTimeout(timer)
      controller.abort()
    }
  }, [token])
  useLayoutEffect(() => {
    const el = card.current
    if (!el) return
    const rect = token.getBoundingClientRect()
    const above = rect.top - el.offsetHeight - 8
    el.style.top = (above >= 10 ? above : rect.bottom + 8) + "px"
    el.style.left =
      Math.max(10, Math.min(rect.left, innerWidth - el.offsetWidth - 10)) + "px"
    token.setAttribute("aria-describedby", id)
    return () => token.removeAttribute("aria-describedby")
  }, [id, token, visible])
  if (!visible) return null
  const style = samples.find((s) =>
    asset.styleId ? s.id === asset.styleId : !s.id && s.name === asset.name
  ) ?? { name: asset.name, detail: asset.instructions || "" }
  const summary = style.summary?.trim() || style.detail.trim().split(/\n/, 1)[0]
  return createPortal(
    <div ref={card} role="tooltip" className="style-hover" id={id}>
      <StylePreview style={style} />
      <div>
        <b>{style.displayName || style.name}</b>
        {summary && (
          <span>
            {summary.length > 160
              ? summary.slice(0, 159).trimEnd() + "…"
              : summary}
          </span>
        )}
      </div>
    </div>,
    document.body
  )
}

export function Composer({
  send,
  known = [],
  compact = false,
  draftId = "new",
  insertRef,
  agent,
  pending,
  responding,
  restored,
  openMedia,
  replay,
  projectName,
}: {
  known?: Asset[]
  agent?: React.ReactNode
  pending?: boolean
  responding?: Provider
  insertRef?: React.RefObject<
    ((a: Asset["quote"] | Asset | Asset[] | Message) => void) | null
  >
  restored?: unknown
  replay?: (range: NonNullable<Asset["range"]>) => void
  openMedia?: () => void
  projectName?: string
  send: (m: Message, mode?: InputMode) => Promise<boolean>
  compact?: boolean
  draftId?: string
}) {
  const host = useRef<HTMLDivElement>(null),
    root = useRef<HTMLDivElement>(null),
    input = useRef<HTMLInputElement>(null)
  const bindings = useBindings()
  const editor = useRef<ReturnType<typeof createPrompt> | null>(null)
  const [message, update] = useState<Message>({ text: "", assets: [] }),
    [active, activate] = useState(""),
    [menu, suggest] = useState<Suggestion | null>(null),
    [drag, highlight] = useState("")
  const selected = menu?.options[menu.index]
  const { assets, text } = message
  const [hovered, hover] = useState<HTMLElement | null>(null)
  const hoveredStyle =
    hovered && assets.find((a) => a.style && a.id === hovered.dataset.id)
  const attachments = assets.filter(isAttachment)
  const referenceLink = [...webLinks(text)].find(
    ({ url }) => !attachments.some((a) => a.url === url.href)
  )
  const [showTargets, setShowTargets] = useState(false)
  const [draggingFiles, setDraggingFiles] = useState(false)
  const targetsVisible =
    !compact || showTargets || draggingFiles || !!drag || attachments.length > 0
  const listId = useId()
  const popup = useRef<HTMLDivElement>(null)
  const [mediaEntry, setMediaEntry] = useState(false)
  const mediaField = useRef<HTMLInputElement>(null)
  const newDownloads = useRef(new Set<string>())
  function addMediaLink(text: string) {
    const asset = editor.current?.link(text, false)
    if (!asset) return false
    newDownloads.current.add(asset.id)
    setMediaEntry(false)
    return true
  }
  const linkField = useRef<HTMLInputElement>(null)
  const manage = useContext(ManageStyles)
  const asReference = useRef(false)
  const addMedia = () => {
    asReference.current = false
    input.current?.click()
  }
  const [requestedNote, focusNote] = useState("")
  useLayoutEffect(() => {
    if (!requestedNote) return
    const note = root.current?.querySelector<HTMLTextAreaElement>(
      '[data-card="' + CSS.escape(requestedNote) + '"] textarea'
    )
    if (note) {
      note.focus()
      focusNote("")
    }
  }, [requestedNote, assets])
  function chooseReference() {
    asReference.current = true
    input.current?.click()
  }
  // Reveal the destinations before the pointer reaches the bottom of the chat.
  useLayoutEffect(() => {
    if (!compact) return
    let leave = 0
    function reset() {
      cancelAnimationFrame(leave)
      setDraggingFiles(false)
      highlight("")
    }
    function dragging(e: DragEvent) {
      const types = e.dataTransfer?.types
      if (!types?.includes("Files") && !types?.includes("text/uri-list")) return
      if (document.querySelector(".task-page")) return
      e.preventDefault()
      cancelAnimationFrame(leave)
      setDraggingFiles(true)
    }
    function leaving(e: DragEvent) {
      if (!e.relatedTarget) {
        cancelAnimationFrame(leave)
        leave = requestAnimationFrame(reset)
      }
    }
    function dismiss(e: Event) {
      if (e instanceof KeyboardEvent && e.key !== "Escape") return
      if (
        e instanceof PointerEvent &&
        (e.target as Element).closest(".bins,.toggle-targets")
      )
        return
      if (!linkField.current?.value && !mediaField.current?.value)
        setShowTargets(false)
    }
    window.addEventListener("dragenter", dragging)
    window.addEventListener("dragover", dragging)
    window.addEventListener("dragleave", leaving)
    window.addEventListener("drop", reset)
    window.addEventListener("dragend", reset)
    window.addEventListener("blur", reset)
    window.addEventListener("pointerdown", dismiss)
    window.addEventListener("keydown", dismiss)
    return () => {
      cancelAnimationFrame(leave)
      window.removeEventListener("dragenter", dragging)
      window.removeEventListener("dragover", dragging)
      window.removeEventListener("dragleave", leaving)
      window.removeEventListener("drop", reset)
      window.removeEventListener("dragend", reset)
      window.removeEventListener("blur", reset)
      window.removeEventListener("pointerdown", dismiss)
      window.removeEventListener("keydown", dismiss)
    }
  }, [compact])
  const [folderState, setFolderState] = useState<"pending" | "failed" | "">("")
  const knownAssets = useEffectEvent(() => known)
  const mediaLabel = projectName
    ? "Project media"
    : compact
      ? "Video media"
      : "Global media"
  const currentProject = useEffectEvent(() => projectName || "")
  const [draftError, setDraftError] = useState(false)
  const [downloads, downloading] = useState<Set<string>>(() => new Set())
  const missingMedia = attachments.some((a) => !a.reference && a.url && !a.mime)
  const waiting =
    folderState === "pending" ||
    missingMedia ||
    assets.some((a) => downloads.has(a.id))
  const [preference, setPreference] = useState<InputMode>(() =>
    localStorage.midTurnSend === "queue" ? "queue" : "steer"
  )
  const mode = responding ? preference : undefined
  const action =
    mode === "steer" ? "Steer" : mode === "queue" ? "Queue" : "Send"
  const onSend = useEffectEvent((m: Message, alternate: boolean) =>
    waiting || pending
      ? Promise.resolve(false)
      : send(
          m,
          mode && alternate ? (mode === "steer" ? "queue" : "steer") : mode
        )
  )
  async function chooseMode() {
    const choice = await window.chop.menu([
      {
        id: "steer",
        label: "Steer",
        sublabel:
          responding === "claude"
            ? "Claude reads it after the current step"
            : "Guide the current response",
        checked: mode === "steer",
      },
      {
        id: "queue",
        label: "Queue",
        sublabel: "Send after this response",
        checked: mode === "queue",
      },
    ])
    if (choice === "steer" || choice === "queue") {
      localStorage.midTurnSend = choice
      setPreference(choice)
    }
    editor.current?.view.focus()
  }
  const initialDraft = useRef(restored)
  useLayoutEffect(() => {
    const prompt = createPrompt(
      host.current!,
      {
        known: () => knownAssets(),
        project: () => currentProject(),
        folderState: setFolderState,
        change: (message) => {
          update(message)
          if (message.assets.some(isAttachment)) setShowTargets(false)
        },
        suggest,
        activate,
        focusNote,
        send: (m, alternate) => onSend(m, alternate),
        draft: (doc) => {
          saveDraft(draftId, doc).then(
            () => setDraftError(false),
            () => setDraftError(true)
          )
        },
      },
      drafts.get(draftId),
      initialDraft.current
    )
    editor.current = prompt
    // A successful drop can replace its own target (e.g. the empty tile hint).
    // Route it only once, based on the original event path.
    function drop(e: DragEvent) {
      const data = e.dataTransfer
      const inside = !!root.current && e.composedPath().includes(root.current)
      if (
        !data ||
        document.querySelector(".task-page") ||
        (!inside && (compact || !data.files.length))
      )
        return
      e.preventDefault()
      highlight("")
      if (data.files.length)
        prompt.files(
          data.files,
          inside && destination(e.target, true) === "references",
          data.items
        )
      else {
        const url = data.getData("text/uri-list") || data.getData("text/plain")
        if (destination(e.target, false) === "media") addMediaLink(url)
        else prompt.link(url)
      }
    }
    function allow(e: DragEvent) {
      if (!compact && e.dataTransfer?.types.includes("Files"))
        e.preventDefault()
    }
    window.addEventListener("drop", drop)
    window.addEventListener("dragover", allow)
    if (insertRef)
      insertRef.current = (a) => {
        if (!a) return
        if ("assets" in a) return prompt.load(a)
        if ("text" in a) return prompt.quote(a)
        const items = Array.isArray(a) ? a : [a]
        if (items.every((item) => !isAttachment(item))) prompt.insert(items)
        else prompt.attach(items)
      }
    if (!compact) prompt.view.focus()
    function dismiss(e: PointerEvent) {
      if (
        !popup.current?.contains(e.target as Node) &&
        !root.current?.querySelector(".tools")?.contains(e.target as Node)
      )
        prompt.close()
    }
    document.addEventListener("pointerdown", dismiss)
    return () => {
      if (
        savedDrafts.has(draftId) &&
        (prompt.view.state.doc.content.size ||
          prompt.view.state.doc.attrs.attachments.length)
      )
        drafts.set(draftId, prompt.view.state)
      else drafts.delete(draftId)
      document.removeEventListener("pointerdown", dismiss)
      window.removeEventListener("drop", drop)
      window.removeEventListener("dragover", allow)
      prompt.view.destroy()
      editor.current = null
      if (insertRef) insertRef.current = null
    }
  }, [compact, draftId, insertRef])
  useLayoutEffect(() => {
    const entry = editor.current!.view.dom
    entry.setAttribute("aria-expanded", String(!!menu))
    if (menu) {
      entry.setAttribute("aria-controls", listId)
      if (menu.options.length)
        entry.setAttribute("aria-activedescendant", listId + "-" + menu.index)
      else entry.removeAttribute("aria-activedescendant")
      popup.current
        ?.querySelector('[aria-selected="true"]')
        ?.scrollIntoView({ block: "nearest" })
      return
    }
    entry.removeAttribute("aria-controls")
    entry.removeAttribute("aria-activedescendant")
  }, [menu, listId])
  useLayoutEffect(() => {
    const el = root.current!
    if (!active) return
    const tags = el.querySelectorAll('[data-id="' + active + '"]')
    const card = el.querySelector<HTMLElement>('[data-card="' + active + '"]')
    if (!card) return
    tags.forEach((tag) => tag.classList.add("active"))
    if (!card.matches(":hover") || card.matches(":focus-within"))
      card.scrollIntoView({ block: "nearest" })
    return () => tags.forEach((tag) => tag.classList.remove("active"))
  }, [active, message])
  return (
    <div
      ref={root}
      className={
        "prompt-stack" + (compact ? " compact" : "") + (drag ? " dragging" : "")
      }
      onDragEnd={() => highlight("")}
      onDragOver={(e) => {
        e.preventDefault()
        highlight(destination(e.target, e.dataTransfer.types.includes("Files")))
      }}
      onDragLeave={(e) => {
        if (!e.currentTarget.contains(e.relatedTarget as Node)) highlight("")
      }}
    >
      <div className={"composer" + (compact ? " mini" : "")}>
        <div
          className="writing"
          onMouseLeave={() => {
            activate("")
            hover(null)
          }}
          onMouseDown={(e) => {
            const token = (e.target as HTMLElement).closest<HTMLElement>(
              ".ref-token,.time-token,.quote-token"
            )
            if (token && e.button === 0) {
              e.preventDefault()
              activate(token.dataset.id!)
              const asset = assets.find((a) => a.id === token.dataset.id)
              if (asset?.quote) showQuote(asset.quote)
              else if (asset?.range) replay?.(asset.range)
              else focusNote(token.dataset.id!)
            }
          }}
          onMouseOver={(e) => {
            const token = (e.target as HTMLElement).closest<HTMLElement>(
              "[data-id]"
            )
            activate(token?.dataset.id || "")
            hover(
              !e.buttons && token?.classList.contains("style-token")
                ? token
                : null
            )
          }}
        >
          {!text && !compact && (
            <Icon
              className="query-icon"
              icon={ChatIcon}
              size={17}
              strokeWidth={2}
            />
          )}
          {!text && (
            <div className="hint">
              {mode === "steer"
                ? "Guide this response…"
                : mode === "queue"
                  ? "Add a follow-up…"
                  : compact
                    ? "Message your agent…"
                    : "Describe your video or ask anything…"}
            </div>
          )}
          <div ref={host} />
          {hovered && hoveredStyle && !menu && (
            <StyleHover
              key={hoveredStyle.id}
              token={hovered}
              asset={hoveredStyle}
            />
          )}
        </div>
        {menu && (
          <div
            ref={popup}
            className="picker"
            onMouseDown={(e) => e.preventDefault()}
          >
            {menu.groups.length > 0 && (
              <div
                role="group"
                aria-label="Mention type"
                className="mention-filters"
              >
                {menu.groups.map((group) => (
                  <button
                    type="button"
                    key={group}
                    tabIndex={-1}
                    aria-pressed={group === menu.filter}
                    title={group + " · Switch with ⌥↑ or ⌥↓"}
                    onClick={() => editor.current!.filter(group)}
                  >
                    {group}
                  </button>
                ))}
              </div>
            )}
            <div
              className="scroll-fade"
              role="listbox"
              id={listId}
              aria-label={menu.trigger === "@" ? "Mentions" : "Styles"}
            >
              {menu.options.map((s, i) => (
                <button
                  type="button"
                  role="option"
                  tabIndex={-1}
                  id={listId + "-" + i}
                  title={
                    s.asset
                      ? [scopeTitle(s.asset), s.asset.note]
                          .filter(Boolean)
                          .join("\n")
                      : undefined
                  }
                  key={
                    s.asset
                      ? (s.asset.scope?.kind || "asset") + s.asset.id
                      : s.name
                  }
                  aria-selected={i === menu.index}
                  onMouseMove={() => {
                    if (menu.index !== i) editor.current!.hover(i)
                  }}
                  onClick={() => editor.current!.choose(i)}
                >
                  {s.asset ? (
                    <MentionArt asset={s.asset} />
                  ) : (
                    <StylePreview style={s} compact />
                  )}
                  <span className="pick-copy">
                    <span>{s.name}</span>
                    {(!s.asset || s.detail) && (
                      <span className="pick-detail">
                        {s.summary ||
                          s.detail ||
                          s.assets?.map((a) => a.name).join(" · ")}
                      </span>
                    )}
                  </span>
                  {s.kind && <small>{s.kind}</small>}
                </button>
              ))}
              {!menu.options.length && (
                <div role="status">
                  <Icon icon={Search01Icon} size={16} />
                  {menu.trigger === "@"
                    ? menu.query
                      ? "No matching " +
                        (menu.filter === "All"
                          ? "items"
                          : menu.filter.toLowerCase())
                      : "Attach media or save a video to mention it here"
                    : "No matching styles"}
                </div>
              )}
            </div>
            {selected?.hint &&
              (!!menu.groups.length || selected.asset?.scope) && (
                <div className="mention-hint">{selected.hint}</div>
              )}
          </div>
        )}
        {folderState === "failed" && (
          <small role="alert">
            Couldn’t attach the folder. Check that it’s accessible and try
            again.
            <button onClick={() => setFolderState("")}>Dismiss</button>
          </small>
        )}
        {draftError && (
          <small role="alert">
            Draft could not be saved. Check available storage.
          </small>
        )}
        <div
          className="tools"
          // Keep the toolbar in place until the click lands. Blurring the
          // editor on mouse-down collapses inline results and moves the target.
          onMouseDown={(e) => {
            if (menu) e.preventDefault()
          }}
          onClickCapture={(e) => {
            if (menu) (e.target as Element).closest("button")?.focus()
          }}
        >
          {agent}
          {compact && !attachments.length && (
            <button
              className="toggle-targets"
              title="Add media or references"
              aria-label="Add media or references"
              aria-expanded={targetsVisible}
              aria-controls={listId + "-bins"}
              onClick={() => setShowTargets(!showTargets)}
            >
              <Icon icon={Add01Icon} size={17} />
            </button>
          )}
          {openMedia && (
            <button
              className="media-pick"
              data-command={mediaLabel}
              data-shortcut={bindings.media}
              aria-label={mediaLabel}
              title={mediaLabel + " (" + bindings.media + ")"}
              onClick={openMedia}
            >
              <Icon icon={Folder01Icon} size={17} />
              <span>{mediaLabel}</span>
            </button>
          )}
          <input
            ref={input}
            hidden
            multiple
            type="file"
            onChange={(e) => {
              editor.current!.files(e.target.files!, asReference.current)
              asReference.current = false
              e.target.value = ""
            }}
          />
          {(attachments.length > 0 || known.length > 0) && (
            <button
              className="style-button mention-button"
              data-command="Mention attachment or library item"
              aria-label="Mention attachment or library item"
              title="Mention a video, thread, project or file (@)"
              aria-haspopup="menu"
              onClick={() => editor.current!.browse("@")}
            >
              <Icon icon={AtSignIcon} size={16} />
            </button>
          )}
          <button
            className="style-button"
            title="Choose a style (#)"
            aria-label="Styles"
            data-command="Choose a style"
            aria-haspopup="menu"
            onClick={async () => {
              if ((await editor.current!.browse("#")) === "manage") manage()
            }}
          >
            <Icon icon={HashtagIcon} size={16} />
            <span>Style</span>
          </button>
          <div className={"send-group" + (mode ? " choosing" : "")}>
            {mode && (
              <button
                className="send-mode"
                aria-label={"Send mode · " + action}
                aria-haspopup="menu"
                title={
                  "Change how you send during a response\n⌘↩ to " +
                  (mode === "steer" ? "queue" : "steer") +
                  " this message"
                }
                onClick={chooseMode}
              >
                {action}
                <ComposerChevron />
              </button>
            )}
            <button
              className="send"
              aria-label={action}
              disabled={pending || waiting || (!text.trim() && !assets.length)}
              title={
                folderState === "pending"
                  ? "Attaching folders…"
                  : missingMedia
                    ? "Download or remove linked media before sending"
                    : waiting
                      ? "Finishing download…"
                      : action + " (Return)"
              }
              onClick={() => editor.current!.submit()}
            >
              <Icon icon={ArrowUp02Icon} size={20} strokeWidth={2.2} />
            </button>
          </div>
        </div>
        {referenceLink && (
          <button
            className="inline-link"
            title={referenceLink.url.href}
            onClick={() => editor.current?.link(referenceLink.url.href)}
          >
            Use link as reference
          </button>
        )}
      </div>
      <div className="bins" id={listId + "-bins"} hidden={!targetsVisible}>
        {[false, true].map((reference) => {
          const zone = reference ? "references" : "media"
          const rows = attachments.filter((a) => a.reference === reference)
          const title = reference ? "References" : "Media"
          return (
            <section
              key={zone}
              aria-label={title}
              data-zone={zone}
              className={
                "bin" +
                (drag === zone ? " over" : "") +
                (rows.length ? " filled" : "")
              }
            >
              <div className="bin-head">
                {reference ? (
                  <LinkEntry
                    compact={compact}
                    field={linkField}
                    count={rows.length}
                    chooseFile={chooseReference}
                    attach={(text) => !!editor.current!.link(text)}
                    dismiss={() => {
                      setShowTargets(false)
                      editor.current?.view.focus()
                    }}
                  />
                ) : mediaEntry ? (
                  <LinkEntry
                    compact={compact}
                    field={mediaField}
                    count={rows.length}
                    attach={addMediaLink}
                    dismiss={() => {
                      setMediaEntry(false)
                      editor.current?.view.focus()
                    }}
                  />
                ) : (
                  <>
                    <button
                      className="bin-add"
                      aria-label="Add media"
                      title="Choose files"
                      data-command="Add media files"
                      onClick={addMedia}
                    >
                      <Artwork index={0} />
                      <span>
                        <b>
                          Media{rows.length > 0 && <small>{rows.length}</small>}
                        </b>
                        {!rows.length && <small>Add files or folders</small>}
                      </span>
                      <Icon icon={FileAddIcon} size={16} />
                    </button>
                    <button
                      className="ref-action"
                      aria-label="Add media from link"
                      data-command="Add media from link"
                      title="Add media from link"
                      onClick={() => {
                        setShowTargets(true)
                        setMediaEntry(true)
                      }}
                    >
                      <Icon icon={Link01Icon} size={16} />
                    </button>
                  </>
                )}
                {(reference || !mediaEntry) && (
                  <button
                    className="ref-action"
                    aria-label={
                      reference ? "Add reference folder" : "Add folder"
                    }
                    data-command={
                      reference ? "Add reference folder" : "Add folder"
                    }
                    title={reference ? "Add reference folder" : "Add folder"}
                    onClick={() => editor.current?.files(undefined, reference)}
                  >
                    <Icon icon={FolderAddIcon} size={16} />
                  </button>
                )}
                {rows.length > 1 && (
                  <button
                    className="bin-clear"
                    aria-label={"Clear " + zone}
                    title={"Clear " + zone + " (⌘Z to undo)"}
                    onClick={() => editor.current!.clearGroup(reference)}
                  >
                    Clear
                  </button>
                )}
              </div>
              {rows.length > 0 && (
                <div className="bin-list scroll-fade">
                  {rows.map((a) => (
                    <Card
                      key={a.id}
                      asset={a}
                      active={active === a.id}
                      onEdit={(patch) => {
                        editor.current?.edit(a.id, patch)
                        if (patch?.reference && !a.reference) focusNote(a.id)
                      }}
                      onFocus={activate}
                      startDownload={(id) => newDownloads.current.delete(id)}
                      onDownload={(id, busy) =>
                        downloading((old) => {
                          const next = new Set(old)
                          if (busy) next.add(id)
                          else next.delete(id)
                          return next
                        })
                      }
                      returnToPrompt={() => editor.current?.view.focus()}
                    />
                  ))}
                </div>
              )}
            </section>
          )
        })}
      </div>
    </div>
  )
}
