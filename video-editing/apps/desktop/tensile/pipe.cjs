// Frames over stdin and stdout, shared with crates/tensile-app/src/video/pipe.rs:
// u32 length of the rest, u32 length of the JSON head, the head, then raw bytes. Both numbers are big-endian.
const MAX = 64 * 1024 * 1024

function encode(head, body = Buffer.alloc(0)) {
  const json = Buffer.from(JSON.stringify(head))
  const start = Buffer.alloc(8)
  start.writeUInt32BE(4 + json.length + body.length, 0)
  start.writeUInt32BE(json.length, 4)
  return Buffer.concat([start, json, body])
}

/** Calls `take(head, body)` for each whole frame, however the bytes are cut up. */
function decoder(take) {
  let parts = [],
    size = 0
  return (chunk) => {
    parts.push(chunk)
    size += chunk.length
    while (size >= 4) {
      if (parts[0].length < 4) parts = [Buffer.concat(parts)]
      const length = parts[0].readUInt32BE(0)
      if (length < 4 || length > MAX) throw Error("Invalid frame")
      if (size < 4 + length) return
      const all = parts.length > 1 ? Buffer.concat(parts) : parts[0]
      const json = all.readUInt32BE(4)
      if (json > length - 4) throw Error("Invalid frame")
      const rest = all.subarray(4 + length)
      parts = rest.length ? [rest] : []
      size = rest.length
      take(
        JSON.parse(all.toString("utf8", 8, 8 + json)),
        all.subarray(8 + json, 4 + length)
      )
    }
  }
}
module.exports = { encode, decoder }
