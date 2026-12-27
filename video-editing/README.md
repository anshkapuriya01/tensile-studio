# Video Editing in Tensile Studio

The video editor behind **Video Editing** in Tensile Studio's sidebar: describe a cut to Claude Code or Codex, then
change it by hand on a timeline. Projects, footage and drafts stay in folders on your Mac.

It is a modified version of [Chop](https://github.com/ReedG20/chop) by Reed Grenager, changed for Tensile Studio in
December 2026. It is licensed under the [GNU Affero General Public License v3.0](LICENSE), like the original; the rest
of Tensile Studio has its own licence. The Chop name and logo are not covered by that licence and are not used here
([TRADEMARK.md](TRADEMARK.md)). If you share a modified version, offer its source under the same licence.

## What was changed

- It runs inside Tensile Studio's own window. The page is a web view (`crates/tensile-app/src/video/web.rs`) and the
  backend (`apps/desktop/*.cjs`) runs under plain Node, with no window and no network port. They talk over the
  backend's stdin and stdout: see `apps/desktop/tensile/`.
- Tensile's name, mark, colours, fonts and larger icons (`src/tensile.css`, `src/chop.css`, `src/Icon.tsx`).
- Settings and media details are part of the page (`src/TensileHost.tsx`), not separate Mac windows.
- Removed: the separate app's packaging, updater, installer and export counts.

## Work on it

Needs Bun, Node.js 22.19 or later and FFmpeg.

```sh
bun install
bun run build        # then start Tensile Studio with cargo run -p tensile-app
bun run test:desktop # hidden test windows with a temporary profile
```

`CHOP_RENDER_TEST=1 CHOP_DOWNLOAD_TEST=1` also renders an MP4 and downloads a clip. Set `CHOP_SHOTS` to an existing
folder to keep pictures.

`crates/tensile-app/bundle.sh` puts the editor in the Mac app through `apps/desktop/tensile/package.mjs`.

**Styles → Community** needs a Convex deployment of your own: run `bunx convex dev` in `apps/desktop` and build with its
`VITE_CONVEX_URL`. Without one the page says it isn't connected. Everything else works without it.
