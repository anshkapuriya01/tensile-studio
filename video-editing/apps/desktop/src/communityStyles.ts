import type { FunctionReturnType } from "convex/server"
import type { api } from "../convex/_generated/api"
import { maxBytes, maxSide } from "../community-limits"
import { styleHandle, styleTitle } from "../style-name.mjs"
import { samples, type Asset, type Style } from "./prompt"

export type Post = FunctionReturnType<typeof api.community.feed>["page"][number]

export function stills(style: Style) {
  const files = (style.assets ?? []).flatMap((a) =>
    a.media && a.mime?.startsWith("image/") ? [a.media] : []
  )
  if (style.cover && !style.assets?.some((a) => a.media === style.cover))
    files.unshift(style.cover)
  return [...new Set(files)]
    .filter((file) => /\.(png|jpe?g|webp|avif|gif)$/i.test(file))
    .sort((a, b) => Number(b === style.cover) - Number(a === style.cover))
}

// Only selected stills cross the network. Decoding into a fresh canvas also
// prevents EXIF, original names and extra frames from leaving the Mac.
export async function compress(id: string, media: string) {
  const bytes = await window.chop.styleImage(id, media)
  const image = await createImageBitmap(new Blob([bytes]))
  try {
    const canvas = document.createElement("canvas")
    for (const side of [maxSide, 960, 720, 480]) {
      const scale = Math.min(1, side / Math.max(image.width, image.height))
      canvas.width = Math.max(1, Math.round(image.width * scale))
      canvas.height = Math.max(1, Math.round(image.height * scale))
      canvas
        .getContext("2d")!
        .drawImage(image, 0, 0, canvas.width, canvas.height)
      const blob = await new Promise<Blob | null>((resolve) =>
        canvas.toBlob(resolve, "image/webp", 0.86)
      )
      if (blob && blob.size <= maxBytes) return blob.arrayBuffer()
    }
    throw Error("Image too large")
  } finally {
    image.close()
  }
}

// Keep the link on this Mac. A single original can be published under
// several names, and might itself be an import with a different author.
function sourceKey(id: Post["id"]) {
  return "chop.published." + import.meta.env.VITE_CONVEX_URL + "." + id
}

export function rememberSource(id: Post["id"], style?: Style) {
  if (style?.id) localStorage.setItem(sourceKey(id), style.id)
  else localStorage.removeItem(sourceKey(id))
}

export function savedCopy(post: Post) {
  const imported = samples.find((s) => s.community?.id === post.id)
  if (imported) return imported
  const original = localStorage.getItem(sourceKey(post.id))
  if (original) return samples.find((s) => s.id === original)
  // Older releases didn't record the original. Only infer a match for
  // the signed-in author, and never from a title alone.
  if (!post.mine || (!post.detail && !post.summary)) return
  return samples.find(
    (s) =>
      styleTitle(s.displayName || s.name) === post.title &&
      (s.summary ?? "").trim() === post.summary &&
      s.detail.trim() === post.detail
  )
}

// A community post never supplies a local ID, filename or project. The copy
// can be renamed and edited like any other style, even after unpublishing.
export async function saveCopy(post: Post) {
  const saved = savedCopy(post)
  if (saved) return saved
  const files: Record<string, File> = {}
  const assets = await Promise.all(
    post.images.map(async (src, index): Promise<Asset> => {
      const response = await fetch(src, {
        credentials: "omit",
        signal: AbortSignal.timeout(15000),
      })
      const blob = await response.blob()
      if (
        !response.ok ||
        blob.type !== "image/webp" ||
        !blob.size ||
        blob.size > maxBytes
      )
        throw Error("Missing reference")
      const id = crypto.randomUUID()
      const name = "Reference " + (index + 1) + ".webp"
      files[id] = new File([blob], name, { type: blob.type })
      return { id, name, reference: true, mime: blob.type, note: "" }
    })
  )
  const names = new Set(samples.map((s) => s.name.toLowerCase()))
  let displayName = post.title
  let name = styleHandle(displayName)
  for (let i = 2; names.has(name.toLowerCase()); i++) {
    const suffix = " " + i
    displayName =
      post.title
        .slice(0, 48 - suffix.length)
        .replace(/[\uD800-\uDBFF]$/, "")
        .trimEnd() + suffix
    name = styleHandle(displayName)
  }
  const style = await window.chop.saveStyle(
    {
      displayName,
      name,
      summary: post.summary,
      detail: post.detail,
      links: post.links,
      sample: post.caption?.sample,
      look: post.caption?.look,
      community: { id: post.id, author: post.author },
      assets,
      cover: assets[0]?.id ?? "none",
    },
    files
  )
  samples.push(style)
  return style
}
