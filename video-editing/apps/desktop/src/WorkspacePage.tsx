import { actionFor, useBindings } from "./keybindings"
import {
  createContext,
  useContext,
  useLayoutEffect,
  useEffectEvent,
  type ReactNode,
} from "react"
import { createPortal } from "react-dom"

export const TaskBack = createContext<(action: (() => void) | null) => void>(
  () => {}
)
// Keep the draft, scroll position and player mounted while inspecting an asset.
export function WorkspacePage({
  children,
  close,
  localEscape,
  inline,
}: {
  children: ReactNode
  close: () => void
  localEscape?: boolean
  inline?: boolean
}) {
  const bindings = useBindings()
  const register = useContext(TaskBack)
  const finish = useEffectEvent(close)
  useLayoutEffect(() => {
    const pane = document.querySelector(".preview")
    pane
      ?.querySelectorAll<HTMLMediaElement>("video,audio")
      .forEach((el) => el.pause())
    pane
      ?.querySelector("iframe")
      ?.contentWindow?.postMessage({ type: "pause" }, "*")
    register(() => finish())
    const exit = (e: Event) => {
      e.preventDefault()
      e.stopPropagation()
      finish()
    }
    const keys = (e: KeyboardEvent) => {
      if (
        e.isComposing ||
        document.fullscreenElement ||
        document.querySelector(":popover-open,dialog:modal")
      )
        return
      if (
        (!localEscape && e.key === "Escape") ||
        actionFor(e, bindings) === "back"
      )
        exit(e)
    }
    window.addEventListener("keydown", keys, true)

    return () => {
      window.removeEventListener("keydown", keys, true)
      register(null)
    }
  }, [register, localEscape, bindings])
  const page = <section className="surface task-page">{children}</section>
  return inline ? page : createPortal(page, document.querySelector("main")!)
}
