import { actionFor, useBindings } from "./keybindings"
import { useEffectEvent, useLayoutEffect, useRef, useState } from "react"
import { CommandIcon, Search01Icon } from "@hugeicons/core-free-icons"
import type { IconSvgElement } from "@hugeicons/react"
import { Icon } from "./Icon"
import "./commands.css"

export type Command = {
  label: string
  icon: IconSvgElement
  run: () => void
  detail?: string
  shortcut?: string
  keywords?: string
}

function results(items: Command[], query: string) {
  const term = query.trim().toLowerCase()
  if (!term) return items
  const words = term.split(/\s+/)
  return items
    .flatMap((item) => {
      const label = item.label.toLowerCase()
      const text = [label, item.detail, item.keywords].join(" ").toLowerCase()
      if (!words.every((word) => text.includes(word))) return []
      const rank =
        label === term
          ? 0
          : label.startsWith(term)
            ? 1
            : words.every((word) => label.includes(word))
              ? 2
              : 3
      return [{ item, rank }]
    })
    .sort((a, b) => a.rank - b.rank)
    .map(({ item }) => item)
}

export function CommandMenu({
  items,
  direction,
  close,
}: {
  items: Command[]
  direction: number
  close: () => void
}) {
  const bindings = useBindings()
  const switching = direction !== 0
  const dialog = useRef<HTMLDialogElement>(null)
  const [query, search] = useState("")
  const options = results(items, query)
  const [cursor, select] = useState(
    direction < 0 ? items.length - 1 : direction
  )
  const index = Math.min(cursor, options.length - 1)
  const label = switching ? "Recent tabs" : "Command palette"
  const selected = index >= 0 ? "command-" + index : undefined

  function finish(item?: Command) {
    // Return focus to the previous editor before a command sets its own focus.
    dialog.current?.close()
    close()
    item?.run()
  }

  const handleKey = useEffectEvent((e: KeyboardEvent) => {
    if (e.type === "keyup") {
      if (switching && e.key === "Control") finish(options[index])
      return
    }
    if (e.isComposing) return
    const tab = e.key === "Tab"
    if (e.key === "Escape" || actionFor(e, bindings) === "palette") finish()
    else if (e.key === "Enter") {
      if (options[index]) finish(options[index])
    } else if (
      tab ||
      e.key === "ArrowDown" ||
      e.key === "ArrowUp" ||
      (switching && ["ArrowRight", "ArrowLeft"].includes(e.key))
    ) {
      const back = tab ? e.shiftKey : ["ArrowUp", "ArrowLeft"].includes(e.key)
      if (options.length)
        select((index + (back ? -1 : 1) + options.length) % options.length)
    } else if (!switching) return
    e.preventDefault()
    e.stopImmediatePropagation()
  })
  const cancel = useEffectEvent(() => finish())
  useLayoutEffect(() => {
    const element = dialog.current!
    element.showModal()
    const key = (e: KeyboardEvent) => handleKey(e)
    const blur = () => cancel()
    window.addEventListener("keydown", key, true)
    window.addEventListener("keyup", key, true)
    window.addEventListener("blur", blur)
    return () => {
      window.removeEventListener("keydown", key, true)
      window.removeEventListener("keyup", key, true)
      window.removeEventListener("blur", blur)
      element.close()
    }
  }, [])
  useLayoutEffect(() => {
    if (selected)
      document.getElementById(selected)?.scrollIntoView({ block: "nearest" })
  }, [selected, query])

  return (
    <dialog
      ref={dialog}
      aria-label={label}
      className={"command-menu" + (switching ? " switching" : "")}
      onKeyDown={(e) => e.stopPropagation()}
      onPointerDown={(e) => {
        if (e.target === e.currentTarget) finish()
      }}
    >
      {!switching && (
        <div className="command-search">
          <Icon icon={Search01Icon} size={20} />
          <input
            role="combobox"
            aria-label="Search commands"
            aria-expanded="true"
            aria-autocomplete="list"
            aria-controls="commands"
            aria-activedescendant={selected}
            placeholder="Search commands, videos and projects…"
            value={query}
            onChange={(e) => {
              search(e.target.value)
              select(0)
            }}
          />
          <kbd>esc</kbd>
        </div>
      )}
      <div
        className="scroll-fade"
        role="listbox"
        id="commands"
        aria-label={label}
        tabIndex={switching ? 0 : undefined}
        aria-activedescendant={switching ? selected : undefined}
      >
        {options.map((item, i) => (
          <div
            role="option"
            key={i}
            id={"command-" + i}
            aria-selected={i === index}
            onMouseMove={(e) => {
              if (e.movementX || e.movementY) select(i)
            }}
            onMouseDown={(e) => e.preventDefault()}
            onClick={() => finish(item)}
          >
            <Icon icon={item.icon} size={18} />
            <span>{item.label}</span>
            {item.detail && <small>{item.detail}</small>}
            {item.shortcut && <kbd>{item.shortcut}</kbd>}
          </div>
        ))}
      </div>
      {!options.length && (
        <div role="status">No matching commands or destinations</div>
      )}
      {!switching && (
        <div className="command-hints">
          <Icon icon={CommandIcon} size={14} /> Command palette <kbd>↑ ↓</kbd>{" "}
          Navigate <kbd>↵</kbd> Run
        </div>
      )}
    </dialog>
  )
}
