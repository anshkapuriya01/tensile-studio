const { join } = require("node:path")
const { existsSync } = require("node:fs")

// Built for one processor. On the other, the tools installed on the Mac are used.
const media = join(__dirname, "media", process.arch)
const bin = join(media, "bin")
const python = join(media, "downloader/bin/python3.13")

// Only change Tensile Studio's own process and its children. Agents can use the same
// tools by name. HyperFrames also supports explicit binary paths.
function configureMedia(app, testing) {
  if (existsSync(bin)) {
    process.env.PATH = bin + ":" + process.env.PATH
    process.env.HYPERFRAMES_FFMPEG_PATH = join(bin, "ffmpeg")
    process.env.HYPERFRAMES_FFPROBE_PATH = join(bin, "ffprobe")
    process.env.HYPERFRAMES_WHISPER_PATH = join(bin, "whisper-cli")
    process.env.HYPERFRAMES_CACHE_DIR ||= join(
      app.getPath("userData"),
      "Media Cache"
    )
  }
  // Leave this unset on a clean Mac. HyperFrames downloads its pinned
  // headless browser on first export and reuses its private cache.
  const chrome = "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"
  if (testing && process.env.CHOP_TEST_MANAGED_BROWSER) {
    delete process.env.HYPERFRAMES_BROWSER_PATH
  } else if (existsSync(chrome)) {
    process.env.HYPERFRAMES_BROWSER_PATH ||= chrome
  }
}
module.exports = { configureMedia, python, bin }
