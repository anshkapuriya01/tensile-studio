const { createReadStream } = require("node:fs")
const { stat } = require("node:fs/promises")
const { extname } = require("node:path")
const { Readable } = require("node:stream")
const types = {
  mp4: "video/mp4",
  m4v: "video/mp4",
  mov: "video/quicktime",
  webm: "video/webm",
  mkv: "video/x-matroska",
  mp3: "audio/mpeg",
  wav: "audio/wav",
  aac: "audio/aac",
  flac: "audio/flac",
  ogg: "audio/ogg",
  m4a: "audio/mp4",
  opus: "audio/ogg",
}
function mediaType(path) {
  const ext = extname(path).slice(1).toLowerCase()
  return Object.hasOwn(types, ext) ? types[ext] : undefined
}
// Chromium seeks by requesting byte ranges. A full file response to every
// request makes larger sources behave like a non-seekable live stream.
async function streamMedia(path, request) {
  const file = await stat(path)
  if (!file.isFile()) return new Response(null, { status: 404 })
  const size = file.size
  const headers = new Headers({
    "Content-Type": mediaType(path),
    "Accept-Ranges": "bytes",
    "Access-Control-Allow-Origin": "*",
    "Cache-Control": "no-store",
  })
  let start = 0,
    end = size - 1
  const range = request.headers.get("range")
  if (range) {
    const match = /^bytes=(\d*)-(\d*)$/i.exec(range)
    if (match) {
      start = match[1] ? Number(match[1]) : Math.max(0, size - Number(match[2]))
      if (match[1] && match[2]) end = Math.min(end, Number(match[2]))
    }
    if (!match || start > end) {
      headers.set("Content-Range", "bytes */" + size)
      return new Response(null, { headers, status: 416 })
    }
    // WebKit keeps every byte it is sent, wanted or not. Hand it a piece; it
    // asks for the next one as it plays.
    if (globalThis.tensile) end = Math.min(end, start + 8 * 1024 * 1024 - 1)
    headers.set("Content-Range", `bytes ${start}-${end}/${size}`)
  }
  headers.set("Content-Length", String(end - start + 1))
  const body =
    request.method === "HEAD" || !size
      ? null
      : Readable.toWeb(createReadStream(path, { start, end }), {
          strategy: { highWaterMark: 2 },
        })
  return new Response(body, { headers, status: range ? 206 : 200 })
}
module.exports = { mediaType, streamMedia }
