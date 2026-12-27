// Puts the built editor where Tensile Studio's app looks for it. crates/tensile-app/bundle.sh runs this:
//   node tensile/package.mjs <Contents/Resources/video> <arm64|x64>…
//     app/   the backend, the page and their packages
//     node   the Node.js this runs with, for every processor asked for
import { execFileSync } from "node:child_process"
import {
  chmod,
  cp,
  mkdir,
  mkdtemp,
  readdir,
  rm,
  writeFile,
} from "node:fs/promises"
import { createRequire } from "node:module"
import { tmpdir } from "node:os"
import { join, resolve } from "node:path"
import { packageMedia } from "../media-package.mjs"

const [out, ...archs] = process.argv.slice(2)
if (!out || !archs.length)
  throw Error("Usage: node tensile/package.mjs <folder> <arm64|x64>…")
const root = resolve(import.meta.dirname, "..")
const app = join(out, "app")
const run = (cmd, args, options) =>
  execFileSync(cmd, args, { stdio: "inherit", ...options })
const require = createRequire(join(root, "package.json"))
const env = { ...process.env }
delete env.NODE_ENV

await rm(out, { recursive: true, force: true })
await mkdir(join(app, "tensile"), { recursive: true })
const tmp = await mkdtemp(join(tmpdir(), "tensile-video-"))
try {
  // The tests' shell and its fixtures stay out.
  const tests = new Set(["main.cjs", "preload.cjs", "fixture.cjs"])
  for (const file of await readdir(root))
    if (
      (file.endsWith(".cjs") && !tests.has(file)) ||
      file === "style-name.mjs" ||
      file === "dist"
    )
      await cp(join(root, file), join(app, file), { recursive: true })
  for (const file of ["host.cjs", "electron.cjs", "pipe.cjs", "bridge.js"])
    await cp(join(root, "tensile", file), join(app, "tensile", file))
  // The licence asks for these and for the source, which the README links to.
  for (const file of ["LICENSE", "README.md", "TRADEMARK.md"])
    await cp(resolve(root, "../..", file), join(app, file))
  const names = [
    "@hyperframes/sdk",
    "@hyperframes/player",
    "hyperframes",
    "parse5",
    "smol-toml",
  ]
  await writeFile(
    join(app, "package.json"),
    JSON.stringify({
      name: "tensile-video-editing",
      private: true,
      license: "AGPL-3.0-only",
      dependencies: Object.fromEntries(
        names.map((name) => [
          name,
          require("./node_modules/" + name + "/package.json").version,
        ])
      ),
    })
  )
  const install = (cwd, arch) =>
    run(
      "npm",
      [
        "install",
        "--omit=dev",
        "--ignore-scripts",
        "--no-audit",
        "--no-fund",
        "--os=darwin",
        "--cpu=" + arch,
      ],
      { cwd, env }
    )
  install(app, archs[0])
  // Two packages come with a program per processor.
  for (const arch of archs.slice(1)) {
    const other = join(tmp, arch)
    await mkdir(other)
    await cp(join(app, "package.json"), join(other, "package.json"))
    install(other, arch)
    for (const scope of ["@esbuild", "@img"])
      for (const name of await readdir(join(other, "node_modules", scope)))
        if (name.endsWith("-darwin-" + arch) || name === "darwin-" + arch)
          await cp(
            join(other, "node_modules", scope, name),
            join(app, "node_modules", scope, name),
            { recursive: true }
          )
  }
  await rm(join(app, "node_modules/.bin"), { recursive: true, force: true })

  const node = join(out, "node")
  const slices = { arm64: "arm64", x64: "x86_64" }
  const has = execFileSync("lipo", ["-archs", process.execPath], {
    encoding: "utf8",
  })
    .trim()
    .split(" ")
  if (archs.some((a) => !has.includes(slices[a])))
    throw Error(
      `This Node.js runs on ${has}. Use the installer from nodejs.org, which covers every Mac, or set TENSILE_ARCHS.`
    )
  if (
    /^\t(?!\/usr\/lib\/|\/System\/)/m.test(
      execFileSync("otool", ["-L", process.execPath], { encoding: "utf8" })
    )
  )
    throw Error(
      "This Node.js needs libraries from this Mac. Use the installer from nodejs.org."
    )
  if (has.length > archs.length)
    run("lipo", [
      process.execPath,
      ...archs.flatMap((a) => ["-extract", slices[a]]),
      "-output",
      node,
    ])
  else await cp(process.execPath, node)
  await chmod(node, 0o755)
  // Local symbols only: 50 MB nobody needs. bundle.sh signs it again.
  execFileSync("strip", ["-x", node], { stdio: "ignore" })

  // shortcut: media tools are built for this Mac's processor only. The other one uses the tools it finds installed.
  await packageMedia(app, tmp)
} finally {
  await rm(tmp, { recursive: true, force: true })
}
