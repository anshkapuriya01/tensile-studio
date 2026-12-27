// The editor's backend without Electron: Tensile Studio starts this under Node and shows the page in a view inside its
// own window. Requests of that view, dialogs and events all go over stdin and stdout (pipe.cjs); nothing listens on
// the network.
const { join, resolve, sep } = require("node:path")
const fs = require("node:fs")
const net = require("node:net")
const Module = require("node:module")
const { randomBytes } = require("node:crypto")
const { encode, decoder } = require("./pipe.cjs")
const shim = require("./electron.cjs")

// stdout carries frames only.
console.log = console.info = console.debug = console.error
const testing = process.argv.includes("--chop-test")
const data = process.env.TENSILE_VIDEO_DATA
if (!data) throw Error("TENSILE_VIDEO_DATA is not set")
fs.mkdirSync(data, { recursive: true, mode: 0o700 })

const send = (head, body) => process.stdout.write(encode(head, body))
const waiting = new Map()
let asked = 0
function ask(kind, options) {
  const n = ++asked
  send({ t: "ask", n, kind, options })
  return new Promise((done) => waiting.set(n, done))
}
const emit = (channel, args) => send({ t: "event", channel, args })
const electron = shim.electron({
  ask,
  emit,
  data,
  packaged: !fs.existsSync(join(__dirname, "../src")),
})
const load = Module._load
Module._load = function (name, ...rest) {
  return name === "electron" ? electron : load.call(this, name, ...rest)
}
globalThis.tensile = { ask }

// Known to the page only. A cut runs its own scripts in a frame; without this it can't call the backend.
const secret = randomBytes(24).toString("base64url")
const dist = resolve(__dirname, "../dist")

async function page(pathname) {
  const path = resolve(dist, "." + decodeURIComponent(pathname))
  if (path !== dist && !path.startsWith(dist + sep)) return missing()
  if (pathname !== "/" && pathname !== "/index.html")
    return shim.file(path).catch(missing)
  const html = await fs.promises.readFile(join(dist, "index.html"), "utf8")
  const bridge = await fs.promises.readFile(
    join(__dirname, "bridge.js"),
    "utf8"
  )
  return new Response(
    html.replace(
      "<head>",
      () =>
        `<head><script>(${bridge.trim()})(${JSON.stringify(secret)})</script>`
    ),
    {
      headers: {
        "Content-Type": "text/html;charset=utf-8",
        "Cache-Control": "no-store",
      },
    }
  )
}
const missing = () => new Response(null, { status: 404 })

async function call(channel, headers, body) {
  if (headers["x-tensile"] !== secret)
    return new Response(null, { status: 403 })
  const args = headers["x-args"]
    ? [
        ...JSON.parse(decodeURIComponent(headers["x-args"])),
        new Uint8Array(body),
      ]
    : JSON.parse(body.toString())
  const fn = electron.calls.get(channel)
  try {
    if (!fn) throw Error(`No handler registered for '${channel}'`)
    const value = await fn(electron.event, ...args)
    if (value instanceof ArrayBuffer || ArrayBuffer.isView(value))
      return new Response(value, {
        headers: { "Content-Type": "application/octet-stream" },
      })
    return Response.json({ value })
  } catch (error) {
    // The page already knows how to read Electron's wording.
    return Response.json({
      error: `Error invoking remote method '${channel}': ${error}`,
    })
  }
}

const running = new Map()
async function serve({ n, method, url, headers }, body) {
  const stop = new AbortController()
  running.set(n, stop)
  let response
  try {
    const { protocol, host, pathname } = new URL(url)
    if (protocol === "chop:")
      response = await electron.schemes.get("chop")({
        url,
        method,
        headers: new Headers(headers),
      })
    else if (host !== "app") response = missing()
    else if (pathname.startsWith("/call/") && method === "POST")
      response = await call(
        decodeURIComponent(pathname.slice(6)),
        headers,
        body
      )
    else response = await page(pathname)
  } catch (error) {
    console.error(error)
    response = new Response(null, { status: 500 })
  }
  const reader = response.body?.getReader()
  try {
    if (stop.signal.aborted) return
    stop.signal.addEventListener(
      "abort",
      () => void reader?.cancel().catch(() => {})
    )
    send({
      t: "head",
      n,
      status: response.status,
      headers: Object.fromEntries(response.headers),
    })
    while (reader) {
      const { done, value } = await reader.read()
      if (done || stop.signal.aborted) break
      // Wait for the pipe, or a long video would pile up in memory.
      if (
        !send(
          { t: "data", n },
          Buffer.from(value.buffer, value.byteOffset, value.byteLength)
        )
      )
        await new Promise((go) => process.stdout.once("drain", go))
    }
    if (!stop.signal.aborted) send({ t: "end", n })
  } catch (error) {
    console.error(error)
    if (!stop.signal.aborted) send({ t: "fail", n })
  } finally {
    running.delete(n)
  }
}

let quitting = false
function quit() {
  if (quitting) return
  quitting = true
  // Agents, exports and downloads end with the editor.
  electron.dialog.showMessageBoxSync = () => 1
  electron.app.emit("before-quit", { preventDefault() {} })
  electron.app.emit("will-quit", {})
  setTimeout(() => process.exit(0), 300)
}
process.stdout.on("error", quit)
process.on("SIGTERM", quit)
process.on("unhandledRejection", (error) => console.error(error))

const read = decoder((head, body) => {
  if (head.t === "request") void serve(head, Buffer.from(body))
  else if (head.t === "stop") running.get(head.n)?.abort()
  else if (head.t === "answer") {
    waiting.get(head.n)?.(head.value)
    waiting.delete(head.n)
  } else if (head.t === "quit") quit()
})
process.stdin.on("data", (chunk) => {
  try {
    read(chunk)
  } catch (error) {
    console.error(error)
    quit()
  }
})
process.stdin.on("end", quit)

// Two windows of Tensile must not write one library. The socket goes away with its process, so a crash leaves no lock.
const lock = join(data, "lock")
// An editor that was just closed needs a moment to go, so ask for up to three seconds.
function claim(tries) {
  const server = net.createServer((peer) => peer.destroy())
  server.once("error", (error) => {
    if (error.code !== "EADDRINUSE" || !tries) return start(error)
    const peer = net.connect(lock)
    peer.once("connect", () => {
      peer.destroy()
      if (tries > 1) return setTimeout(claim, 200, tries - 1)
      send({
        t: "refused",
        reason:
          "Video Editing is already open in another copy of Tensile Studio. Close it there first.",
      })
      quit()
    })
    peer.once("error", () => {
      fs.rmSync(lock, { force: true })
      claim(0)
    })
  })
  server.listen(lock, () => start())
  server.unref()
}
function start(error) {
  if (error) console.error("No lock:", error.message)
  require("../media-tools.cjs").configureMedia(electron.app, testing)
  require("../library.cjs").register(testing)
  send({ t: "ready" })
  // library.cjs asks on before-quit when work is running. Answering "Keep working" changes nothing, so the same
  // question also tells Tensile whether to ask before it quits.
  let working = false
  setInterval(() => {
    let busy = false
    electron.app.emit("before-quit", { preventDefault: () => (busy = true) })
    if (busy !== working && !quitting)
      send({ t: "busy", value: (working = busy) })
  }, 1000).unref()
}
claim(15)
