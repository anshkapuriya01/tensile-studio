// Stands in for the "electron" module, so the editor's backend runs unchanged under Node inside Tensile Studio.
// Only what the *.cjs files here use. Anything that needs the screen is asked of Tensile through `ask`.
const { EventEmitter } = require("node:events")
const { createReadStream } = require("node:fs")
const { stat } = require("node:fs/promises")
const { spawn } = require("node:child_process")
const { homedir, tmpdir } = require("node:os")
const { extname, join } = require("node:path")
const { Readable } = require("node:stream")
const { fileURLToPath } = require("node:url")
const { mediaType } = require("../media.cjs")

const types = {
  html: "text/html",
  js: "text/javascript",
  mjs: "text/javascript",
  css: "text/css",
  json: "application/json",
  svg: "image/svg+xml",
  png: "image/png",
  jpg: "image/jpeg",
  jpeg: "image/jpeg",
  webp: "image/webp",
  avif: "image/avif",
  gif: "image/gif",
  woff: "font/woff",
  woff2: "font/woff2",
  ttf: "font/ttf",
  otf: "font/otf",
  vtt: "text/vtt",
}
/** A file as a Response, with its type: Node's own fetch refuses file URLs. */
async function file(path) {
  const info = await stat(path)
  if (!info.isFile()) throw Error("Not a file")
  const ext = extname(path).slice(1).toLowerCase()
  const type = types[ext] ?? mediaType(path) ?? "application/octet-stream"
  return new Response(
    info.size ? Readable.toWeb(createReadStream(path)) : null,
    {
      headers: {
        "Content-Type": /^text|json/.test(type)
          ? type + ";charset=utf-8"
          : type,
        "Content-Length": String(info.size),
      },
    }
  )
}

function open(args) {
  return new Promise((resolve) => {
    const child = spawn("/usr/bin/open", args, { stdio: "ignore" })
    child.once("error", (e) => resolve(e.message))
    child.once("close", (code) => resolve(code ? "Could not open" : ""))
  })
}

function electron({ ask, emit, data, packaged }) {
  const app = Object.assign(new EventEmitter(), {
    isPackaged: packaged,
    getPath(name) {
      if (name === "userData") return data
      if (name === "temp") return tmpdir()
      if (name === "home") return homedir()
      if (name === "videos") return join(homedir(), "Movies")
      throw Error("Unknown path: " + name)
    },
  })
  // The one page. Calls from the cuts' frames never get this far (see host.cjs).
  const frame = {}
  const sender = {
    mainFrame: frame,
    isDestroyed: () => false,
    send: (channel, ...args) => emit(channel, args),
  }
  const window = { isDestroyed: () => false, webContents: sender }
  const calls = new Map()
  const schemes = new Map()
  const menus = new WeakMap()
  return {
    app,
    event: { sender, senderFrame: frame },
    calls,
    schemes,
    ipcMain: { handle: (name, fn) => void calls.set(name, fn) },
    protocol: {
      registerSchemesAsPrivileged() {},
      handle: (name, fn) => void schemes.set(name, fn),
    },
    net: { fetch: (url) => file(fileURLToPath(url)) },
    shell: {
      openPath: (path) => open(["--", path]),
      openExternal: (url) => open(["-u", url]),
      showItemInFolder: (path) => void open(["-R", "--", path]),
      trashItem: async (path) => {
        const error = await ask("trash", { path })
        if (error) throw Error(error)
      },
    },
    dialog: {
      async showOpenDialog(options) {
        const filePaths = (await ask("open", options)) ?? []
        return { filePaths, canceled: !filePaths.length }
      },
      async showSaveDialog(options) {
        const filePath = (await ask("save", options)) ?? undefined
        return { filePath, canceled: !filePath }
      },
      // Only asked on quitting with work running: "Keep working", until host.cjs does quit.
      showMessageBoxSync: () => 0,
    },
    BrowserWindow: {
      getAllWindows: () => [window],
      fromWebContents: (contents) => (contents === sender ? window : null),
    },
    Menu: {
      buildFromTemplate(template) {
        // Tensile shows the menu and answers with the picked item's number.
        const actions = []
        const plain = (items) =>
          items.map(({ click, submenu, ...item }) => ({
            ...item,
            ...(click && { pick: actions.push(click) - 1 }),
            ...(submenu && { submenu: plain(submenu) }),
          }))
        const items = plain(template)
        const menu = {
          popup({ x, y, callback }) {
            void ask("menu", { items, x, y }).then((pick) => {
              actions[pick]?.()
              callback?.()
            })
          },
        }
        menus.set(menu, items)
        return menu
      },
    },
  }
}
module.exports = { electron, file }
