import { useContext, useState, type ReactNode } from "react"
import { Icon } from "./Icon"
import {
  ArrowRight01Icon,
  ArrowUp02Icon,
  Cancel01Icon,
  ChatIcon,
  Film01Icon,
  Link01Icon,
  PaintbrushIcon,
  PencilEdit02Icon,
  PlayIcon,
} from "@hugeicons/core-free-icons"
import { Media } from "./Composer"
import { showQuote } from "./ChatSelection"
import { ManageStyles } from "./Styles"
import { WorkspacePage } from "./WorkspacePage"
import { WebLink } from "./WebLink"
import type { QueueAction } from "./library"
import { webAddress, webLinks } from "./links"
import {
  isAttachment,
  assetType,
  label,
  isMedia,
  scopeIcons,
  scopeTitle,
  type Asset,
  type Message,
} from "./prompt"
import "./chat-message.css"

function linkedText(text: string) {
  const parts: ReactNode[] = []
  let at = 0
  for (const { label, start } of webLinks(text)) {
    parts.push(text.slice(at, start), <WebLink key={start} href={label} />)
    at = start + label.length
  }
  parts.push(text.slice(at))
  return parts
}

// Older transcripts only have expanded labels. Resolve exact names when
// unambiguous, giving the longest filename precedence over its prefix.
function legacyMentions(text: string, assets: Map<string, Asset>) {
  const names = new Map<string, string | null>()
  for (const a of assets.values()) {
    if (a.range || a.scope || a.quote) continue
    const name = (a.style ? "#" : "@") + a.name
    const previous = names.get(name)
    if (
      previous === undefined ||
      (previous &&
        assets.get(previous)?.media === a.media &&
        assets.get(previous)?.url === a.url)
    )
      names.set(name, a.id)
    else names.set(name, null)
  }
  const sorted = [...names.keys()].sort((a, b) => b.length - a.length)
  const result = []
  for (const match of text.matchAll(/(?<![\p{L}\p{N}_./])[@#]/gu)) {
    const start = match.index
    const label = sorted.find(
      (n) =>
        text.startsWith(n, start) &&
        !/[\p{L}\p{N}_-]/u.test(text[start + n.length] || "")
    )
    const id = label && names.get(label)
    if (id && label) result.push({ id, start, end: start + label.length })
  }
  return result
}

function attachmentTitle(asset: Asset) {
  const host = webAddress(asset.url)?.hostname.replace(/^www\./, "")
  const seconds = Math.round(asset.duration || 0)
  const duration = seconds
    ? Math.floor(seconds / 60) + ":" + String(seconds % 60).padStart(2, "0")
    : ""
  return [
    asset.reference ? "Reference" : assetType(asset),
    host !== asset.name || asset.note ? host : "",
    duration,
  ]
    .filter(Boolean)
    .join(" · ")
}

export function AttachmentDetails({
  asset,
  close,
}: {
  asset: Asset
  close: () => void
}) {
  const manage = useContext(ManageStyles)
  const [missing, setMissing] = useState(false)
  const local = asset.src?.match(
    /^chop:\/\/([^/]+)\/((?:assets|linked)\/[^/]+)$/
  )
  return (
    <WorkspacePage close={close}>
      <div
        className="stylebook reference-view sent-inspector"
        role="region"
        aria-label="Attachment details"
      >
        <div>
          <div className="row">
            <h2>{asset.style ? "#" + asset.name : asset.name}</h2>
            <button className="pill" onClick={close}>
              Done
            </button>
          </div>
          <div className="reference-body scroll-fade">
            {asset.src && isMedia(asset) && (
              <div className="pool-player">
                <Media asset={asset} player />
              </div>
            )}
            {!asset.style && <span>{attachmentTitle(asset)}</span>}
            {asset.linked && <small>{asset.linked}</small>}
            {local && !isMedia(asset) && (
              <button
                className="pill"
                onClick={async () => {
                  const found = await window.chop
                    .output(local[1], local[2])
                    .catch(() => false)
                  setMissing(!found)
                }}
              >
                Show in Finder
              </button>
            )}
            {missing && (
              <small role="status">
                {asset.linked
                  ? "This folder has moved or been deleted. Attach it again to use it."
                  : "File unavailable in this video folder."}
              </small>
            )}
            {asset.url && <WebLink href={asset.url} />}
            {asset.styleLinks?.map((url) => (
              <WebLink key={url} href={url} />
            ))}
            {(asset.note || asset.instructions) && (
              <p>{linkedText(asset.note || asset.instructions || "")}</p>
            )}
            {asset.reference && (
              <button
                className="pill"
                onClick={() => {
                  close()
                  manage({ asset })
                }}
              >
                <Icon icon={PaintbrushIcon} size={15} /> Save as style
              </button>
            )}
          </div>
        </div>
      </div>
    </WorkspacePage>
  )
}

function QueueActions({
  change,
}: {
  change: (action: QueueAction) => Promise<void>
}) {
  const [busy, setBusy] = useState(false)
  const run = (action: QueueAction) => async () => {
    setBusy(true)
    await change(action)
    setBusy(false)
  }
  return (
    <>
      <button
        disabled={busy}
        title="Send into the current response"
        onClick={run("steer")}
      >
        <Icon icon={ArrowUp02Icon} size={13} strokeWidth={2} /> Send now
      </button>
      <button
        disabled={busy}
        title="Move back to the message box"
        onClick={run("edit")}
      >
        <Icon icon={PencilEdit02Icon} size={13} strokeWidth={2} /> Edit
      </button>
      <button
        disabled={busy}
        title="Remove from the queue"
        aria-label="Remove queued message"
        onClick={run("remove")}
      >
        <Icon icon={Cancel01Icon} size={13} strokeWidth={2} />
      </button>
    </>
  )
}

export function ChatMessage({
  message: m,
  assets,
  replay,
  queue,
  onNavigate,
}: {
  message: Message
  assets: Map<string, Asset>
  replay: (range: NonNullable<Asset["range"]>) => void
  // Present while the message waits for its turn. Actions need a running one.
  queue?: { change?: (action: QueueAction) => Promise<void> }
  onNavigate?: (a: Asset) => void
}) {
  const manage = useContext(ManageStyles)
  const [selected, inspect] = useState<Asset>()
  const spans = Array.isArray(m.mentions)
    ? m.mentions
    : legacyMentions(m.text, assets)
  const text: ReactNode[] = []
  let at = 0
  for (const mark of spans) {
    const asset = assets.get(mark?.id)
    if (!asset || mark.start < at || mark.end > m.text.length) continue
    const name = m.text.slice(mark.start, mark.end)
    if (name !== label(asset)) continue
    text.push(linkedText(m.text.slice(at, mark.start)))
    text.push(
      <button
        key={mark.start}
        className="chat-mention"
        title={
          asset.scope ? "Open " + scopeTitle(asset) : asset.quote?.text || name
        }
        onClick={() => {
          if (asset.scope) onNavigate?.(asset)
          else if (asset.quote) showQuote(asset.quote)
          else if (asset.range) replay(asset.range)
          else inspect(asset)
        }}
      >
        <Icon
          icon={
            asset.scope
              ? scopeIcons[asset.scope.kind]
              : asset.quote
                ? ChatIcon
                : asset.style
                  ? PaintbrushIcon
                  : asset.range
                    ? PlayIcon
                    : asset.reference
                      ? Link01Icon
                      : Film01Icon
          }
          size={13}
        />
        <span>{name}</span>
      </button>
    )
    at = mark.end
  }
  text.push(linkedText(m.text.slice(at)))
  const files = m.assets.filter(isAttachment)
  const autoLabel =
    files.length && m.text === files.map((a) => a.name).join(", ")
  return (
    <div className="sent">
      <div className="sent-bubble">
        {files.length > 0 && (
          <div className="sent-files">
            {files.map((a) => (
              <div className="sent-file" key={a.id}>
                <button
                  className="sent-item"
                  title={[a.name, a.note, a.url].filter(Boolean).join("\n")}
                  aria-label={"View " + a.name}
                  onClick={() => inspect(a)}
                >
                  <span className="sent-art">
                    <Media asset={a} />
                  </span>
                  <span className="sent-label">
                    <span>{attachmentTitle(a)}</span>
                    <b className={a.note ? "has-note" : undefined}>
                      {a.note || a.name}
                    </b>
                  </span>
                </button>
                {a.reference && (
                  <button
                    className="sent-save"
                    title="Save as style"
                    aria-label={"Save " + a.name + " as style"}
                    onClick={() => manage({ asset: a })}
                  >
                    <Icon icon={PaintbrushIcon} size={15} />
                  </button>
                )}
              </div>
            ))}
          </div>
        )}
        {!autoLabel && <p>{text}</p>}
        {m.brief && (
          <details className="sent-notes">
            <summary>
              <Icon icon={ArrowRight01Icon} size={14} strokeWidth={2} />{" "}
              Included notes
            </summary>
            {m.brief}
          </details>
        )}
      </div>
      {queue && (
        <div className="queued">
          <small className="queued-note">Queued</small>
          {queue.change && <QueueActions change={queue.change} />}
        </div>
      )}
      {m.assets
        .filter((a) => a.range && !spans.some((s) => s?.id === a.id))
        .map((a) => (
          <button
            className="pill jump"
            key={a.id}
            onClick={() => replay(a.range!)}
          >
            <Icon icon={PlayIcon} size={13} /> {a.name}
          </button>
        ))}
      {selected && (
        <AttachmentDetails asset={selected} close={() => inspect(undefined)} />
      )}
    </div>
  )
}
