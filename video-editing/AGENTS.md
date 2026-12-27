# Video Editing development

Keep automated checks offscreen: `bun run test:desktop` uses hidden windows with a temporary profile. Set `CHOP_SHOTS`
to an existing absolute folder for pictures. Try UI changes inside Tensile Studio too: the page runs in WebKit there and
in Chromium in the tests.

Exercise the affected workflow end to end, including keyboard input, empty states and restoration. Look at UI changes in
both appearances and at Tensile's minimum window size (1180 × 740). Keep regression coverage in the desktop tests.

Use Hugeicons through `src/Icon.tsx`. Prefer inline actions and pages for multi-step tasks, and keep drafts intact.
Nothing may open a window of its own: menus and file panels are asked of Tensile through `tensile/host.cjs`.
