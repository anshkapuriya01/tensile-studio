import { execFileSync } from "node:child_process"
import { cp, mkdir, readFile, rm, symlink, writeFile } from "node:fs/promises"
import { join, basename } from "node:path"
import { existsSync } from "node:fs"

const root = import.meta.dirname
const run = (cmd, args, options) =>
  execFileSync(cmd, args, { stdio: "inherit", ...options })

// The binaries stay separate programs. Keep the exact source archives,
// licenses and build recipe with every copy.
export async function packageMedia(dir, tmp) {
  const media = join(dir, "media", process.arch)
  const cache = join(root, "node_modules/.cache/media")
  const recipe = join(root, "build-media.sh")
  const previous = await readFile(join(cache, "sources/build-media.sh")).catch(
    () => null
  )
  const required = [
    "bin/ffmpeg",
    "bin/ffprobe",
    "bin/whisper-cli",
    "sources/ffmpeg.tar.xz",
    "sources/x264.tar.gz",
    "sources/whisper.tar.gz",
    "sources/FFmpeg-GPLv2.txt",
    "sources/x264-COPYING.txt",
    "sources/whisper.cpp-LICENSE.txt",
  ]
  if (
    !previous?.equals(await readFile(recipe)) ||
    required.some((name) => !existsSync(join(cache, name)))
  ) {
    await rm(cache, { force: true, recursive: true })
    // CMake and pkg-config, without installing them on this Mac.
    const tools = join(tmp, "tools")
    run("uv", ["venv", "-q", tools])
    run("uv", [
      "pip",
      "install",
      "-q",
      "--python",
      join(tools, "bin/python"),
      "cmake==4.5.1",
      "pkgconf",
    ])
    await symlink("pkgconf", join(tools, "bin/pkg-config")).catch(() => {})
    run("/bin/bash", [recipe, cache], {
      env: {
        ...process.env,
        PATH: join(tools, "bin") + ":" + process.env.PATH,
      },
    })
  }
  for (const name of [...required, "sources/build-media.sh"]) {
    await cp(join(cache, name), join(media, name))
  }
  await writeFile(
    join(media, "README.txt"),
    `Tensile Studio runs FFmpeg and FFprobe as separate executables. These builds include
x264 and are distributed under the GNU GPL version 2 or later. See sources/
for the licenses, corresponding source archives and build-media.sh. Rebuild
with bash build-media.sh /path/to/output on a Mac with Xcode, CMake and pkg-config.
whisper.cpp is distributed under its MIT license in the same folder.
The private CPython runtime includes LICENSE.txt in downloader/lib/python3.13.
yt-dlp and its JS helpers include license information under site-packages.
`
  )

  // uv supplies a relocatable interpreter. Isolate it from both the user's
  // Python installation and scripts in the working directory.
  const version = "3.13.17"
  const pythonDir = join(tmp, "python")
  run("uv", [
    "python",
    "install",
    version,
    "--install-dir",
    pythonDir,
    "--no-bin",
  ])
  const architecture = process.arch === "arm64" ? "aarch64" : "x86_64"
  const runtime = join(
    pythonDir,
    "cpython-" + version + "-macos-" + architecture + "-none"
  )
  const python = join(media, "downloader/bin/python3.13")
  const lib = join(media, "downloader/lib/python3.13")
  await mkdir(join(media, "downloader/bin"), { recursive: true })
  await cp(join(runtime, "bin/python3.13"), python)
  const omit = new Set([
    "__pycache__",
    "site-packages",
    "ensurepip",
    "idlelib",
    "tkinter",
    "turtledemo",
    "lib-dynload",
  ])
  await cp(join(runtime, "lib/python3.13"), lib, {
    recursive: true,
    filter: (path) => !omit.has(basename(path)),
  })
  await mkdir(join(lib, "lib-dynload"), { recursive: true })
  run("uv", [
    "pip",
    "install",
    "--python",
    python,
    "--target",
    join(lib, "site-packages"),
    "--only-binary",
    ":all:",
    "yt-dlp==2026.12.12",
    "yt-dlp-ejs==0.9.0",
  ])
  // uv’s console script hardcodes the temporary staging directory.
  await rm(join(lib, "site-packages/bin"), { recursive: true, force: true })
  run(python, ["-I", "-B", "-m", "yt_dlp", "--version"])
  run(join(media, "bin/ffmpeg"), ["-version"])
  run(join(media, "bin/ffprobe"), ["-version"])
  execFileSync(join(media, "bin/whisper-cli"), ["--help"], { stdio: "ignore" })
}
