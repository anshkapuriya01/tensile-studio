---
name: client-site-edits
description: "Use when editing a client website and pushing it."
version: 1.0.0
author: Tensile
license: MIT
metadata:
  tensile:
    tags: [web, client, static-site, git]
    related_skills: [dogfood, github]
---

# Client site edits (copy, section order, small UI changes) → push

For small requested changes on Ansh's client sites (remove a tag, reorder sections, swap copy) that end with "push to GitHub". Per-site notes live in `references/` (`references/aspen-site.md` for Aspen Cleaners).

## When to Use
Ansh asks for a content, copy, layout-order or small UI change on a client site (Aspen Cleaners, Chetna Industries, etc.), usually with "make changes and push". Not for full redesigns; for those, use redesign-existing-projects.

## Procedure
1. `git status --short; git log --oneline -1` — confirm clean tree on main before editing.
2. Locate the target text with grep across the repo root (static sites may have no `src/`; exclude `node_modules`, `dist`, `.git`). Check JS/CSS too: a string can live in a JS-driven component and the class may be styled/animated elsewhere.
3. Section moves: cut the whole block from its leading `<!-- N. ... -->` comment to the next section's comment, and paste it before the target anchor comment, in one scripted edit (assert each anchor occurs exactly once). Renumber the moved comment.
   - Before choosing the slot, read the neighbours for coupled scroll effects (e.g. a pinned photo that a following "curtain" rises over). Never insert between coupled wrappers; place the section before the pair and tell the user why in one line, offering the literal position.
   - Anchor links (`href="#id"`) keep working after a move; no nav edits needed unless order is shown.
4. Build: `env -u NODE_ENV npm run build` (shell exports NODE_ENV=production). Grep `dist/` to confirm the removed string is gone.
5. Verify in a browser: serve `dist/` with `python3 -m http.server <port>` as a **background** terminal process (foreground server commands are refused), then use a named `browser_exec` session to list section order (`main > section, main > div`) and screenshot the changed areas. Kill the server afterwards.
   - `capture_screenshot()` reuses one path; `shutil.copy` each shot to the scratch dir before taking the next.
   - Wait ~4 s after `scrollIntoView` on smooth-scroll (Lenis) sites before screenshotting; reveal animations otherwise look like clipping bugs.
6. If a visual bug shows up, check whether it is pre-existing before fixing: `git stash`, rebuild, screenshot the same spot, `git stash pop`, rebuild. Report pre-existing bugs to the user with an offer; don't fix unrequested.
7. Commit only the touched files with a short imperative message, authored by Ansh — no Co-authored-by trailer. `git push origin main`, then confirm `git status -sb` shows no ahead count.
8. Report: what changed, final section order if reordered, any placement judgment call, any pre-existing issue found.
