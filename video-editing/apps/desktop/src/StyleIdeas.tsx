import {
  useContext,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
  type ReactNode,
} from "react"
import { Icon } from "./Icon"
import {
  ArrowDown01Icon,
  ArrowRight01Icon,
  Cancel01Icon,
  PaintbrushIcon,
} from "@hugeicons/core-free-icons"
import type { PreviewAgent, Provider, StyleSuggestion } from "./library"
import { names } from "./Agent"
import { samples } from "./prompt"
import { ManageStyles } from "./Styles"
import { StylePreview } from "./StylePreview"
import "./ideas.css"

// Navigating away doesn't cancel an explicit review or start another paid turn.
const reviews = new Map<
  string,
  { request: Promise<StyleSuggestion[]>; provider: Provider }
>()

export function StyleIdeas({
  id,
  threadId,
  agent,
  tools,
  active,
  turn,
  editing,
  sending,
  controls,
  children,
}: {
  id: string
  threadId: string
  agent: PreviewAgent
  tools: Record<string, boolean>
  active: boolean
  turn: number
  editing: boolean
  sending: boolean
  controls: ReactNode
  children: ReactNode
}) {
  const [open, expand] = useState(false)
  const [items, setItems] = useState<StyleSuggestion[]>([])
  // A library read started before dismissal can finish after it. Keys identify
  // exact proposals, so a later revision can still surface in this thread.
  const dismissed = useRef(new Set<string>())
  const [error, warn] = useState("")
  const [confirm, setConfirm] = useState("")
  const [removing, setRemoving] = useState(false)
  const [reviewNumber, setReviewNumber] = useState(0)
  const [pending, setPending] = useState(() => reviews.has(threadId))
  const [hidden, hide] = useState<string[]>([])
  const inlineItems = items.filter((item) => !hidden.includes(item.key))
  const [reviewedTurn, reviewed] = useState<number>()
  const manage = useContext(ManageStyles)
  const trigger = useRef<HTMLButtonElement>(null)
  const panel = useRef<HTMLElement>(null)
  const messages = useRef<HTMLDivElement>(null)
  // A resize can clamp scrollTop before ResizeObserver runs. Track the
  // scroll range so that layout changes don't look like the reader scrolling up.
  const pinnedEnd = useRef<number | null>(0)
  const sentTurn = useRef(turn)
  function scrollToEnd() {
    const pane = messages.current
    if (!pane?.clientHeight) return
    pane.scrollTop = pane.scrollHeight
    pinnedEnd.current = pane.scrollHeight - pane.clientHeight
  }
  useLayoutEffect(() => {
    const pane = messages.current!
    const observer = new ResizeObserver(() => {
      if (pinnedEnd.current !== null) scrollToEnd()
    })
    observer.observe(pane)
    observer.observe(pane.firstElementChild!)
    scrollToEnd()
    return () => observer.disconnect()
  }, [])
  useLayoutEffect(() => {
    if (sending && sentTurn.current !== turn) scrollToEnd()
    sentTurn.current = turn
  }, [turn, sending])
  useEffect(() => {
    if (!open || editing) return
    function away(e: PointerEvent) {
      if (
        e.composedPath().includes(trigger.current!) ||
        e.composedPath().includes(panel.current!)
      )
        return
      setConfirm("")
      expand(false)
    }
    function escape(e: KeyboardEvent) {
      if (
        e.key !== "Escape" ||
        e.isComposing ||
        document.querySelector(":popover-open, .task-page")
      )
        return
      e.stopPropagation()
      e.preventDefault()
      if (confirm) setConfirm("")
      else close()
    }
    document.addEventListener("pointerdown", away, true)
    document.addEventListener("keydown", escape, true)
    return () => {
      document.removeEventListener("pointerdown", away, true)
      document.removeEventListener("keydown", escape, true)
    }
  }, [open, editing, confirm])
  // Any installed agent can review the thread, whichever one did the edit.
  const [picked, pick] = useState<Provider>()
  const reviewer = picked ?? agent.provider
  const reviewing = names[reviews.get(threadId)?.provider ?? reviewer]
  useEffect(() => {
    // Keep the last settled list while a turn writes its manifest. A manual
    // review already returns the authoritative list, so don't reread on finish.
    const review = reviews.get(threadId)?.request
    if (!review && (active || editing)) return
    let live = true
    const request =
      review ?? window.chop.styleSuggestions(id, undefined, threadId)
    request
      .then(
        (list) => {
          if (!live) return
          setItems(list.filter((item) => !dismissed.current.has(item.key)))
          if (review) reviewed(turn)
          warn("")
        },
        (e) => {
          if (live && !String(e).endsWith("Stopped"))
            warn(
              String(e).split("Error: ").at(-1) || "Couldn't load suggestions."
            )
        }
      )
      .finally(() => {
        if (live) setPending(false)
      })
    return () => {
      live = false
    }
  }, [id, threadId, active, turn, editing, reviewNumber])

  function refresh() {
    if (active || reviews.has(threadId)) return
    warn("")
    const request = window.chop.styleSuggestions(
      id,
      reviewer === agent.provider
        ? agent
        : { provider: reviewer, model: "", effort: "" },
      threadId
    )
    const done = () => reviews.delete(threadId)
    void request.then(done, done)
    reviews.set(threadId, { request, provider: reviewer })
    setPending(true)
    setReviewNumber((n) => n + 1)
  }
  async function dismiss(s: StyleSuggestion) {
    try {
      await window.chop.dismissStyleSuggestion(id, s.key)
      dismissed.current.add(s.key)
      setItems((old) => old.filter((item) => item.key !== s.key))
    } catch {
      warn("Couldn’t dismiss this suggestion. Try again.")
    }
  }
  async function remove(s: StyleSuggestion) {
    if (!s.id || s.operation !== "remove" || removing) return
    setRemoving(true)
    try {
      await window.chop.removeSuggestedStyle(id, s.key)
      const index = samples.findIndex((item) => item.id === s.id)
      if (index >= 0) samples.splice(index, 1)
      setItems((old) => old.filter((item) => item.id !== s.id))
      setConfirm("")
    } catch {
      warn("Couldn’t remove the style. Refresh the suggestions and try again.")
    } finally {
      setRemoving(false)
    }
  }
  function close() {
    setConfirm("")
    expand(false)
    trigger.current?.focus({ preventScroll: true })
  }

  const onlyNewStyles =
    items.length > 0 && items.every((s) => s.operation === "create")

  function suggestion(s: StyleSuggestion, inline: boolean) {
    const title = s.displayName || s.name
    const removeStyle = s.operation === "remove"
    const action = removeStyle ? "Remove" : s.id ? "Update" : "Create"
    const label = removeStyle
      ? "Suggested removal"
      : s.id
        ? "Suggested update"
        : "Save as a reusable style"
    return (
      <article key={s.key}>
        {confirm === s.key && inline !== open ? (
          <div
            className="idea-confirm"
            onKeyDown={(e) => {
              if (e.key === "Escape") setConfirm("")
            }}
          >
            <span>
              Move <b>{title}</b> to Trash? Saved edits will keep their copies.
            </span>
            <div className="row">
              <button
                autoFocus
                disabled={removing}
                onClick={() => setConfirm("")}
              >
                Cancel
              </button>
              <button
                className="danger"
                disabled={removing}
                onClick={() => remove(s)}
              >
                Move to Trash
              </button>
            </div>
          </div>
        ) : (
          <>
            <button
              className="idea"
              aria-label={
                inline ? "Open suggestion for " + title : "Review " + title
              }
              aria-description={label}
              onClick={() =>
                removeStyle ? setConfirm(s.key) : manage({ suggestion: s })
              }
            >
              <StylePreview style={s} />
              <span className="idea-copy">
                {inline && (
                  <span className="idea-label">
                    <Icon icon={PaintbrushIcon} size={13} />
                    {label}
                  </span>
                )}
                <span className="idea-name">
                  {!inline && !onlyNewStyles && action + " "}
                  <b>{title}</b>
                </span>
                <span className="idea-details">
                  {s.project && <b>{s.project} · </b>}
                  {(s.id && s.reason) || s.summary || s.detail}
                </span>
              </span>
              <Icon icon={ArrowRight01Icon} size={15} />
            </button>
            <button
              className="dismiss-idea"
              aria-label={
                inline ? "Hide suggestion for " + title : "Dismiss " + title
              }
              title={
                inline
                  ? "Hide in chat · Still available in Styles"
                  : "Dismiss suggestion"
              }
              onClick={() =>
                inline ? hide((keys) => [...keys, s.key]) : dismiss(s)
              }
            >
              <Icon icon={Cancel01Icon} size={14} />
            </button>
          </>
        )}
      </article>
    )
  }

  return (
    <>
      <div className="thread-tools">
        <div className="chat-context">
          {controls}
          <button
            ref={trigger}
            className="ideas-trigger"
            title="Style suggestions"
            aria-label="Style suggestions"
            aria-expanded={open}
            aria-controls={open ? "style-ideas" : undefined}
            onClick={() => {
              if (open) close()
              else {
                setConfirm("")
                expand(true)
              }
            }}
          >
            {pending ? (
              <i className="spinner" />
            ) : (
              <Icon icon={PaintbrushIcon} size={15} />
            )}
            <span>Styles</span>
            {items.length > 0 && <b>{items.length}</b>}
          </button>
        </div>
        {open && (
          <section
            ref={panel}
            className="ideas"
            id="style-ideas"
            aria-label="Suggested styles"
          >
            <div className="ideas-heading">
              <h2>
                {onlyNewStyles ? "Styles for future edits" : "Suggested styles"}
              </h2>
              <button aria-label="Close suggestions" onClick={close}>
                <Icon icon={Cancel01Icon} size={16} />
              </button>
            </div>
            {pending && (
              <div className="idea-status" role="status">
                {reviewing} is reviewing this conversation…
                <button
                  className="stop-review"
                  onClick={() => window.chop.cancelStyleSuggestions(id)}
                >
                  Stop
                </button>
              </div>
            )}
            {error && (
              <div className="idea-status" role="alert">
                {error}
              </div>
            )}
            {!!items.length && (
              <div className="idea-list scroll-fade">
                {items.map((s) => suggestion(s, false))}
              </div>
            )}
            {!pending && (
              <div className={items.length ? "review-again" : "ideas-empty"}>
                {!items.length && (
                  <span>
                    {active
                      ? "Suggestions update when this edit is finished."
                      : reviewedTurn === turn
                        ? "No new suggestions from this conversation yet."
                        : "As you refine an edit, reusable techniques will appear here for your review."}
                  </span>
                )}
                {!active && (
                  <div className="review-actions-row">
                    <button
                      disabled={!turn}
                      className="review-thread"
                      onClick={refresh}
                    >
                      Review conversation
                    </button>
                    <button
                      className="pick-reviewer"
                      aria-haspopup="menu"
                      aria-label={"Reviewing agent · " + names[reviewer]}
                      title="Choose which agent reviews"
                      onClick={async () => {
                        const choice = await window.chop.menu(
                          (["codex", "claude"] as const).map((p) => ({
                            id: p,
                            label: names[p],
                            checked: p === reviewer,
                            enabled: tools[names[p]] !== false,
                          }))
                        )
                        if (choice === "codex" || choice === "claude")
                          pick(choice)
                      }}
                    >
                      with {names[reviewer]}
                      <Icon icon={ArrowDown01Icon} size={12} strokeWidth={2} />
                    </button>
                  </div>
                )}
              </div>
            )}
          </section>
        )}
      </div>
      <div
        className="messages"
        ref={messages}
        onScroll={(e) => {
          const el = e.currentTarget
          if (!el.clientHeight) return
          const end = el.scrollHeight - el.clientHeight
          if (pinnedEnd.current !== null && pinnedEnd.current !== end) return
          pinnedEnd.current = end - el.scrollTop <= 1 ? end : null
        }}
      >
        <div className="message-list">
          {children}
          {!!turn && !!inlineItems.length && (
            <section
              className="inline-ideas"
              aria-label="Style suggestions in this conversation"
              aria-live="polite"
            >
              {inlineItems.map((s) => suggestion(s, true))}
            </section>
          )}
          {!open && error && (
            <div className="idea-status" role="alert">
              {error}
            </div>
          )}
        </div>
      </div>
    </>
  )
}
