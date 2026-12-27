import { actionFor, useBindings } from "./keybindings"
import { useEffect, useEffectEvent } from "react"

// Space belongs to the visible player even if the last click left focus on
// a pane toggle, a sidebar row or a player control. Enter still clicks it.
export function usePlaybackShortcut<T extends Element>(
  player: () => T | null | undefined,
  toggle: (element: T) => void
) {
  const bindings = useBindings()
  const play = useEffectEvent((repeat: boolean) => {
    const element = player()
    if (!element?.getClientRects().length) return false
    const task = document.querySelector(".task-page")
    if (task && !task.contains(element)) return false
    if (!repeat) toggle(element)
    return true
  })
  useEffect(() => {
    function keydown(event: KeyboardEvent) {
      if (
        actionFor(event, bindings) !== "play" ||
        event.defaultPrevented ||
        (event.target instanceof Element &&
          event.target.closest(
            'input,textarea,select,[contenteditable],[role="textbox"]'
          )) ||
        document.querySelector(":popover-open,.remove-confirmation")
      )
        return
      if (play(event.repeat)) {
        event.preventDefault()
        event.stopPropagation()
      }
    }
    window.addEventListener("keydown", keydown, true)
    return () => window.removeEventListener("keydown", keydown, true)
  }, [bindings])
}
