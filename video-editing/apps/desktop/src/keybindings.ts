import { createContext, useContext } from "react"

const actions = {
  sidebar: ["Toggle sidebar", "⌘S"],
  preview: ["Toggle preview", "⌘P"],
  video: ["New video", "⌘N"],
  thread: ["New thread in video", "⇧⌘N"],
  palette: ["Command palette", "⌘K"],
  library: ["Search library", "⇧⌘K"],
  media: ["Browse media", "⇧⌘M"],
  quote: ["Add selection to chat", "⌥Return"],
  timeline: ["Timeline editor", "⇧⌘E"],
  split: ["Split at playhead", "⌘B"],
  back: ["Go back", "⌘["],
  forward: ["Go forward", "⌘]"],
}
const playback = {
  play: ["Play or pause", "Space"],
  rewind: ["Back 1 second", "←"],
  advance: ["Forward 1 second", "→"],
  rewindFive: ["Back 5 seconds", "⇧←"],
  advanceFive: ["Forward 5 seconds", "⇧→"],
  comment: ["Comment on cut", "C"],
  markIn: ["Mark in", "I"],
  markOut: ["Mark out", "O"],
  zoomIn: ["Zoom in on preview", "="],
  zoomOut: ["Zoom out of preview", "-"],
  zoomFit: ["Fit preview", "⇧Z"],
}
const definitions = { ...actions, ...playback }
type Action = keyof typeof definitions
const ids = Object.keys(definitions) as Action[]
export type Bindings = Record<Action, string>
const original = Object.fromEntries(
  ids.map((id) => [id, definitions[id][1]])
) as Bindings
export const Keybindings = createContext(original)
export const useBindings = () => useContext(Keybindings)
export function loadKeys(): Bindings {
  return {
    ...original,
    ...JSON.parse(localStorage.getItem("shortcuts") || "{}"),
  }
}
export function shortcutList(keys: Bindings) {
  return ids.map((id) => ({
    id,
    label: definitions[id][0],
    standard: original[id],
    keys: keys[id],
    playback: id in playback,
  }))
}
export function saveKeys(keys: Bindings, id: string, value: string) {
  const next = { ...keys }
  if (id === "all") {
    localStorage.removeItem("shortcuts")
    return original
  }
  if (!ids.some((action) => action === id)) return keys
  const target = id as Action
  next[target] = value || original[target]
  if (new Set(Object.values(next)).size !== ids.length) return keys
  localStorage.setItem(
    "shortcuts",
    JSON.stringify(
      Object.fromEntries(
        ids
          .filter((key) => next[key] !== original[key])
          .map((key) => [key, next[key]])
      )
    )
  )
  return next
}

const names: Record<string, string> = {
  Space: "Space",
  Enter: "Return",
  ArrowLeft: "←",
  ArrowRight: "→",
  ArrowUp: "↑",
  ArrowDown: "↓",
  BracketLeft: "[",
  BracketRight: "]",
  Backslash: "\\",
  Slash: "/",
  Period: ".",
  Comma: ",",
  Minus: "-",
  Equal: "=",
  Semicolon: ";",
  Quote: "'",
  Backquote: "`",
}
export function chord(e: KeyboardEvent) {
  const key = names[e.code] ?? e.code.replace(/^(Key|Digit)/, "")
  return (
    (e.ctrlKey ? "⌃" : "") +
    (e.altKey ? "⌥" : "") +
    (e.shiftKey ? "⇧" : "") +
    (e.metaKey ? "⌘" : "") +
    key
  )
}
export function actionFor(e: KeyboardEvent, keys: Bindings) {
  if (e.isComposing) return
  const key = chord(e)
  const match = ids.find((id) => keys[id] === key)
  if (match) return match
  // Support the previous panel shortcuts until the user rebinds them.
  if (key === "⌘\\" && keys.sidebar === original.sidebar) return "sidebar"
  if (key === "⇧⌘\\" && keys.preview === original.preview) return "preview"
}
