import { useState, useEffect, useEffectEvent, useRef } from "react"
import { downloadsInDrafts } from "./drafts"
import type { DownloadItem } from "./library"

export function useDownloadStorage(root: string) {
  const [days, setDays] = useState(localStorage.downloadRetention ?? "30")
  const [items, setItems] = useState<DownloadItem[]>([])
  const [message, report] = useState("")
  const [pending, setPending] = useState("")
  const transfer = useRef("")
  async function manageDownloads(action: string, value = "") {
    if (action === "open") {
      const item = items.find((i) => i.id === value)
      if (item) await window.chop.openLink(item.url)
      return
    }
    if (action === "days") {
      localStorage.downloadRetention = value
      setDays(value)
      return
    }
    if (action === "cancel") {
      if (transfer.current) await window.chop.cancelDownload(transfer.current)
      return
    }
    if (action === "download") {
      const item = items.find((i) => i.id === value && !i.present)
      if (!item || transfer.current) return
      const token = crypto.randomUUID()
      transfer.current = token
      setPending(item.id)
      report("")
      try {
        await window.chop.download(token, item.url)
      } catch {
        report("Download didn’t finish. Check the original link or try again.")
        return
      } finally {
        transfer.current = ""
        setPending("")
      }
      action = "refresh"
    }
    const ids = value ? value.split(",") : []
    try {
      const drafts = await downloadsInDrafts(root)
      const rows = await window.chop.downloadStorage({
        root,
        drafts,
        days: Number(days),
        action,
        ids,
      })
      setItems(rows)
      if (action === "clear") {
        const moved = rows.filter(
          (i) => ids.includes(i.id) && !i.present
        ).length
        report(
          moved === ids.length
            ? "Moved to Trash. Empty Trash to reclaim space."
            : "Some downloads are in use. Try again when work finishes."
        )
      } else report("")
    } catch {
      report(
        "Couldn’t update downloads. Check access to the library and try again."
      )
    }
  }
  const sync = useEffectEvent(manageDownloads)
  useEffect(() => {
    const sweep = () => void sync("sweep")
    const refresh = () => void sync("refresh")
    sweep()
    const timer = setInterval(sweep, 86400000)
    window.addEventListener("draft-downloads", refresh)
    return () => {
      clearInterval(timer)
      window.removeEventListener("draft-downloads", refresh)
    }
  }, [])
  return { storage: { items, days, message, pending }, manageDownloads }
}
