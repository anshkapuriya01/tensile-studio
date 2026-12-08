---
name: macos-swiftui-apps
description: Use when building a native macOS app in SwiftUI.
version: 1.0.0
author: Tensile (for Ansh Kapuriya)
license: MIT
metadata:
  tensile:
    tags: [swift, swiftui, macos, swiftpm, desktop-app]
    related_skills: [anti-slop-web-design, github, systematic-debugging]
---

# Native macOS apps in SwiftUI

## When to Use

Building, redesigning or debugging a native Mac app (SwiftPM + SwiftUI), including its git/GitHub
integration and visual verification.

Ansh wants some tools as real Mac software (Swift, not Electron). Example: Tensile Studio in
`~/ai-test/TensileStudio` (engine `StudioCore`, app `TensileStudio`, CLI `studioctl`).

## Look and feel (his rules)

- Theme for his own apps = the Tensile dashboard theme, measured live. See the "His own apps"
  section of the `anti-slop-web-design` skill's ansh-rules reference for the tokens and how to read them.
- Home screen like every coding tool: a threads sidebar (title, agent + model name, status, live orb) and the open
  thread or a centred new-thread composer (attach, project picker, agent picker), feature hints at ~40% opacity, no
  dashboard cards. No plan mode: Ansh had it removed (a model must never write the prompt another model executes).
- His app UIs follow the same AI-slop kill list as his websites (no sparkle icons, no dots between words,
  no arrows on every button...). Check new icons and labels against it.
- Product rules for his AI coding workspace (skills by job, model suggestions, run titles, attachments):
  `references/ai-coding-workspace.md`. Read it before changing Tensile Studio's agent features.
- No pink or purple. Smooth, purposeful motion (selection that slides, rows that move when staged),
  UI transitions under ~300 ms, reduced-motion respected.

## Procedure

1. **SwiftPM, three targets:** a library with all logic (models, process runner, adapters, git),
   the SwiftUI executable, and a small CLI over the same library. Use `swiftLanguageMode(.v5)` to keep
   concurrency friction low. Resources (fonts, scripts) go in the library with `.copy`.
2. **Verify the engine headlessly first:** unit tests (`swift test`) plus CLI subcommands that
   exercise each real integration (git status/diff, GitHub via `gh`, catalogue downloads) against
   real repos. Only then wire the UI. For every new engine feature add a CLI subcommand that runs the exact
   path the UI will call (e.g. `studioctl suggest "<prompt>"`, `studioctl ask <agent> <dir> "<prompt>" <files>`)
   and run it once for real with the cheapest model; it catches what unit fixtures can't (real hardware
   numbers, real model files, an agent actually following instructions). Test fixtures should mirror the
   user's real setup (his actual model list, RAM) so the expectations are the ones he will see.
3. **Build:** `swift build` must show 0 errors and 0 warnings. To see warnings after an
   incremental build, `touch Sources/**/*.swift` and rebuild (cached files print nothing).
4. **Look at the UI without screen-recording permission:** a `SnapshotDriver` gated on an env var
   that walks the store through every section/tab/sheet and writes PNGs of its own windows with
   `view.bitmapImageRepForCachingDisplay` + `cacheDisplay` (`templates/SnapshotDriver.swift`).
   `screencapture` and computer-use capture fail in this environment.
   Run: `APP_SNAPSHOT_DIR=... APP_SNAPSHOT_WS=<demo repo> .build/debug/<App>`; use a scratch git
   repo with a commit plus uncommitted edits (and a deliberately long line) so diff views have content,
   and a shallow clone of a public repo with PRs for GitHub screens.
   Add env hooks to the driver for state a screen needs (`*_SNAPSHOT_PROMPT` fills the composer,
   `*_SNAPSHOT_ATTACH` adds files, run detail picks the run with the most tool/API calls). To show the
   bottom edge of a long chart, temporarily move the big runs out of the demo workspace so a short one is shown.
   Copy real run/plan JSONs from one of his projects into the demo workspace for realistic data.
5. **Review screenshots** with `vis.py` from `anti-slop-web-design` (downscale to 1600 px, targeted
   questions: "transcribe X", "does A overlap B"). Vision answers about centring and alignment are unreliable:
   confirm or refute them with PIL pixel measurements on the full-size PNG (scan a row, compare left/right gaps)
   before changing layout. The snapshot run writes the demo workspace into the app's settings: back up
   `settings.json` before the run and copy it back afterwards.
6. **Package:** a `Scripts/build-app.sh` that builds release, assembles `dist/<App>.app` (binaries,
   resource bundle, Info.plist, icns) and signs ad hoc. Check the bundle contains the new resources.

## Pitfalls

- A chart drawn in a `GeometryReader` with a computed `.frame(height:)` overlaps the views below when the computed
  height assumes a smaller row height than the text actually needs. Give every row an explicit `.frame(height:)`,
  compute the outer height from the same constants, `.clipped()` it, and clamp bar offsets to the axis.
- "Free memory" for deciding whether a local model can load: use total minus Activity Monitor's "used"
  (`internal_page_count - purgeable_count + wire_count + compressor_page_count` from `host_statistics64`), and Metal's
  `recommendedMaxWorkingSetSize` as the model ceiling. free+inactive alone underestimates; `memory_pressure`'s "free %"
  overestimates on a Mac that is already compressing and swapping.
- `Process.waitUntilExit()` on a GCD thread can hang forever inside the XCTest host (the exit
  notification never arrives). Signal a semaphore from `process.terminationHandler` (set before
  `run()`) and wait on that instead. Run `swift test` in the background with a log and a sleep, so a
  hung test does not eat the whole terminal timeout; `sample <pid>` shows where it hangs.
- A `LazyVStack` inside `ScrollView([.vertical, .horizontal])` takes the viewport's width, not its
  rows'; rows wider than that overflow centred, so the start of long lines is cut off and cannot be
  scrolled to. Give rows AND the stack an explicit width (monospace: chars x size x ~0.62 + gutters,
  at least the viewport width from a `GeometryReader`). Test with one very long line. Reuse one
  proven code/diff renderer for every code view instead of a second implementation.
- SwiftUI centres content that overflows an explicit `.frame(width:)` even with leading alignment;
  an underestimated width clips the left side. Make width estimates generous.
- Custom fonts: register every bundled TTF with `CTFontManagerRegisterFontsForURL(.process)` at
  launch, and use the PostScript names (check with fontTools `name` ID 6), not file names.
- Keyframed entrances with `.keyframeAnimator(initialValue:trigger:)`: make the initial value the REST
  state and start the tracks with `MoveKeyframe(hidden)`, so the view is correct whether or not the
  animator keeps its last value. For a one-shot rotation sweep animate 0 -> 360 so the reset is invisible.
  Continuous glow orbit: `keyframeAnimator(initialValue: 0, repeating: true)` with a `LinearKeyframe(360)`;
  build the animated view inside the content closure from the value (call a `nonisolated static` helper,
  or Swift warns about main-actor calls).
- Particle effects: `TimelineView(.animation(paused: settled))` + `Canvas`, dots eased from seeded orbit
  positions to points sampled along a glyph polyline; set `settled` after ~1.6 s so idle glyphs stop
  redrawing (dozens of rows can show them).
- 40 % corners: an `InsettableShape` whose radius is `min(shorterSide * 0.4, cap)` over a continuous
  `RoundedRectangle`; swap it in for every background shape in one regex pass, then fix the matched-
  geometry highlights by hand.
- Generic view names (`Section`, `ToolsPane`) collide with SwiftUI or other files; grep the target
  before adding a new type name.
- A SwiftUI `Menu` on macOS renders through a native pop-up and drops custom label styling (background,
  padding, extra views). For a styled picker chip use a `Button` that toggles a `.popover` holding plain row buttons.
- New fields on a persisted `Codable` struct with a synthesized decoder must be Optional: synthesized
  `init(from:)` ignores default values, so older JSON files without the key fail to decode and silently vanish.
- Expensive lookups read from SwiftUI bodies (system memory stats, file sizes) belong in an
  `@ObservationIgnored` cache on the `@Observable` store with a short TTL; a computed property can't mutate
  state, and re-reading per render is wasteful.
- Multi-site edits: a Python script of exact replacements that asserts each old string occurs exactly once.
  When the assert fires because two call sites share lines (two adapters building the same message), widen
  the snippet with the neighbouring unique line instead of loosening the check.
- Bulk renames: BSD `sed` has no `\b`; use `perl -pi -e 's/\bOld\b/New/g'`.
- `@MainActor` store + work closures: pass `@MainActor (URL) async throws -> T` closures so they
  can touch store state; capture `[weak self]` in nested `onStdout` callbacks inside `Task.detached`
  (Swift 6 mode flags it otherwise).
- Headless agent CLIs have nobody to approve commands: Claude Code `-p` with `acceptEdits` silently denies every
  Bash call (even `ls`) and WebFetch unless pre-approved via `--allowedTools`; check a run's `permission_denials` /
  env "denied tools" when an agent "can't run" something. Codex's workspace-write sandbox also blocks the network
  (`-c sandbox_workspace_write.network_access=true`).
- Dev servers started by an agent die when its one-shot process exits: the app must run the project itself
  (detect script, install if `node_modules` missing, parse the URL from output with ANSI stripped, `PYTHONUNBUFFERED=1`
  for `http.server`, kill port listeners on stop because npm's child outlives the parent).
- Git from the app: run `/usr/bin/git -C <dir>` with `GIT_TERMINAL_PROMPT=0` (a credential prompt
  otherwise hangs the process); parse `status --porcelain=v1 -z -b` and `diff --numstat -z`. GitHub
  actions go through `gh` (PRs, clone, `repo create --source --push`, which needs a first commit).
- npm-installed helpers in the repo need `env -u NODE_ENV npm install` (shell exports
  NODE_ENV=production).
