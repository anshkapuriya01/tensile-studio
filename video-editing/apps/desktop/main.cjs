const { app, BrowserWindow, Menu, nativeTheme, ipcMain } = require("electron")
const { join } = require("node:path")
// The tests' own shell. In the app, Tensile Studio shows the page itself (tensile/host.cjs).
app.setName("Tensile Video Editing Tests")
// Tensile Studio has no asar archive of its own. Treat one inside a folder someone
// attaches as the plain file it is, or copying that folder fails.
process.noAsar = true
const mac = process.platform === "darwin"
const testing = process.argv.includes("--chop-test")
if (testing && mac) app.setActivationPolicy("prohibited")

// Different builds can share one Chromium profile. Only its owner can
// restore drafts and settings, even when the library itself is readable.
if (!app.requestSingleInstanceLock()) {
  app.quit()
  return
}

ipcMain.on("chop:appearance", (event, theme) => {
  if (event.senderFrame !== event.sender.mainFrame) return
  if (["dark", "light", "system"].includes(theme))
    nativeTheme.themeSource = theme
})
let owner, state
app.on("second-instance", () => {
  if (testing || !owner || owner.isDestroyed()) return
  if (mac && app.isHidden()) app.show()
  if (owner.isMinimized()) owner.restore()
  owner.show()
  owner.focus()
})
ipcMain.on("chop:restart", (event) => {
  if (event.senderFrame !== owner?.webContents.mainFrame || state) return
  app.relaunch()
  app.quit()
})
ipcMain.on("chop:preferences", (event, key, value) => {
  if (event.senderFrame !== owner?.webContents.mainFrame || key !== "state")
    return
  state = JSON.parse(value)
  if (testing) globalThis.testState = state
  const guide = Menu.getApplicationMenu()?.getMenuItemById("welcome")
  if (guide) guide.enabled = state.canShowGuide
})
function openWindow() {
  const window = new BrowserWindow({
    show: false,
    width: 1340,
    height: 860,
    minWidth: 940,
    minHeight: 620,
    titleBarStyle: "hidden",
    trafficLightPosition: { x: 18, y: 19 },
    backgroundColor: mac ? "#00000000" : "#2b2b2b",
    // The renderer dims the tints on blur. Keep the material live behind them.
    ...(mac && { vibrancy: "sidebar", visualEffectState: "active" }),
    webPreferences: {
      preload: join(__dirname, "preload.cjs"),
      backgroundThrottling: !testing,
      sandbox: true,
      contextIsolation: true,
      nodeIntegration: false,
    },
  })
  window.webContents.setWindowOpenHandler(() => ({ action: "deny" }))
  window.webContents.on("will-navigate", (event) => {
    // Try again and switching libraries reload this document.
    if (event.url !== window.webContents.getURL()) event.preventDefault()
  })
  if (!testing) window.once("ready-to-show", () => window.show())
  owner = window
  window.webContents.on("did-start-navigation", (event) => {
    // The player loads its own frames without remounting the workspace
    // that publishes preferences.
    if (event.isMainFrame && !event.isSameDocument) state = undefined
  })
  window.once("closed", () => {
    owner = undefined
    state = undefined
  })
  const url = process.argv[2]
  if (!app.isPackaged && /^http:\/\/127\.0\.0\.1:\d+\/$/.test(url))
    window.loadURL(url)
  else window.loadFile("dist/index.html")
  return window
}
const { register } = require("./library.cjs")
app.whenReady().then(() => {
  require("./media-tools.cjs").configureMedia(app, testing)
  register(testing)
  if (mac)
    Menu.setApplicationMenu(
      Menu.buildFromTemplate([
        {
          label: "Tensile Studio",
          submenu: [
            { role: "about" },
            { type: "separator" },
            {
              label: "Settings…",
              accelerator: "Cmd+,",
              click: () =>
                owner?.webContents.send("chop:preferences", "settings"),
            },
            { type: "separator" },
            { role: "hide" },
            { role: "hideOthers" },
            { role: "unhide" },
            { type: "separator" },
            { role: "quit" },
          ],
        },
        { role: "fileMenu" },
        { role: "editMenu" },
        { role: "viewMenu" },
        { role: "windowMenu" },
        {
          role: "help",
          submenu: [
            {
              id: "welcome",
              label: "Welcome to Tensile Studio",
              enabled: false,
              click: () => owner?.webContents.send("chop:preferences", "guide"),
            },
          ],
        },
      ])
    )
  openWindow()
  app.on("activate", () => {
    if (!BrowserWindow.getAllWindows().length) openWindow()
    else if (!testing) owner?.show()
  })
})
app.on("window-all-closed", () => app.quit())
