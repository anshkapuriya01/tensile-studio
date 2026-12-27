import { actionFor, useBindings } from "./keybindings"
import { useEffect, useRef, type RefObject } from "react"
import { Add01Icon } from "@hugeicons/core-free-icons"
import { Icon } from "./Icon"
import type { Asset } from "./prompt"

type Passage = NonNullable<Asset["quote"]>
export type Quote = Passage & { left: number; top: number }

// Scroll to a quoted passage and mark it briefly.
export function showQuote({ text, role }: Passage) {
  const target = text.replace(/\s/g, "")
  for (const el of document.querySelectorAll(
    role === "user" ? ".messages .sent-bubble" : ".messages .reply"
  )) {
    // A selection and the document space out blocks differently, so match
    // the visible characters and keep the place of each one.
    const places: [Node, number][] = []
    let content = ""
    const walker = document.createTreeWalker(el, NodeFilter.SHOW_TEXT)
    while (walker.nextNode())
      for (const [i, char] of walker.currentNode.nodeValue!.split("").entries())
        if (/\S/.test(char)) {
          content += char
          places.push([walker.currentNode, i])
        }
    const at = content.indexOf(target)
    if (at < 0) continue
    const range = document.createRange()
    range.setStart(...places[at]!)
    const [node, end] = places[at + target.length - 1]!
    range.setEnd(node, end + 1)
    range.startContainer.parentElement?.scrollIntoView({ block: "center" })
    const mark = new Highlight(range)
    CSS.highlights.set("quote", mark)
    setTimeout(() => {
      if (CSS.highlights.get("quote") === mark) CSS.highlights.delete("quote")
    }, 1800)
    return
  }
}

// Only offer a quote for a selection within one message. In particular, never
// reinterpret a selection in the draft as something to append to itself.
export function useChatSelection(
  thread: string,
  enabled: boolean,
  show: (quote?: Quote) => void
) {
  useEffect(() => {
    if (!enabled) return
    let dragging = false
    function update() {
      const selection = window.getSelection()
      if (!selection?.rangeCount || selection.isCollapsed || dragging)
        return show()
      const range = selection.getRangeAt(0)
      const node = range.commonAncestorContainer
      const element = node instanceof Element ? node : node.parentElement
      const message = element?.closest(".reply, .sent-bubble")
      const pane = message?.closest(".messages")
      const text = selection.toString().trim()
      if (!pane || !text || element?.closest("button, input, textarea"))
        return show()
      const rect = range.getBoundingClientRect()
      const bounds = pane.getBoundingClientRect()
      const top = rect.top - 42
      const below = rect.bottom + 8
      if (!rect.width || rect.bottom < bounds.top || rect.top > bounds.bottom)
        return show()
      show({
        text,
        role: message!.matches(".reply") ? "assistant" : "user",
        left: Math.min(
          bounds.right - 128,
          Math.max(bounds.left + 8, rect.left + rect.width / 2 - 60)
        ),
        top: top >= bounds.top + 34 ? top : Math.min(bounds.bottom - 38, below),
      })
    }
    function down(e: PointerEvent) {
      if ((e.target as Element).closest(".add-to-chat")) return
      dragging = true
      show()
    }
    function up() {
      if (!dragging) return
      dragging = false
      update()
    }
    function hide() {
      show()
    }
    document.addEventListener("selectionchange", update)
    document.addEventListener("pointerdown", down)
    document.addEventListener("pointerup", up)
    document.addEventListener("scroll", hide, true)
    window.addEventListener("resize", hide)
    return () => {
      document.removeEventListener("selectionchange", update)
      document.removeEventListener("pointerdown", down)
      document.removeEventListener("pointerup", up)
      document.removeEventListener("scroll", hide, true)
      window.removeEventListener("resize", hide)
      hide()
    }
  }, [enabled, thread, show])
}

export function AddToChat({
  quote,
  insert,
  close,
}: {
  quote: Quote
  insert: RefObject<((quote: Passage) => void) | null>
  close: () => void
}) {
  const bindings = useBindings()
  const button = useRef<HTMLButtonElement>(null)
  function add() {
    window.getSelection()?.removeAllRanges()
    insert.current?.({ text: quote.text, role: quote.role })
    close()
  }
  useEffect(() => {
    function keys(e: KeyboardEvent) {
      if (e.isComposing) return
      if (e.key === "Escape") close()
      else if (actionFor(e, bindings) === "quote") button.current?.click()
      else return
      e.preventDefault()
      e.stopPropagation()
    }
    window.addEventListener("keydown", keys, true)
    return () => window.removeEventListener("keydown", keys, true)
  }, [close, bindings])
  return (
    <button
      ref={button}
      className="add-to-chat"
      style={{ left: quote.left, top: quote.top }}
      title={"Add to chat (" + bindings.quote + ")"}
      aria-keyshortcuts={bindings.quote
        .replace("⌥", "Alt+")
        .replace("⌘", "Meta+")
        .replace("⇧", "Shift+")
        .replace("⌃", "Control+")
        .replace("Return", "Enter")}
      onMouseDown={(e) => e.preventDefault()}
      onClick={add}
    >
      <Icon icon={Add01Icon} size={15} strokeWidth={2} /> Add to chat
    </button>
  )
}
