# Aspen Cleaners site

- Repo: ~/Aspen-Website (static HTML + vanilla JS, `node build.mjs` → `dist/`). Live preview aspen-site.anshkapuriya.in.
- Pages: index.html plus pricing-*.html, privacy.html, terms.html.
- index.html sections are marked by numbered comments (`<!-- 4. SAKSHI'S EVENING ... -->`). Sections with `data-edge` get cloth-edge tops and z-index by DOM order (assets/js/links.js), so reordering is safe.
- `.dusk` (pinned finale photo + finale CTA) is followed by `.curtain` (Visit + footer) that rises over it. Keep them adjacent; the "last before footer" slot is just before `.dusk`.
- Sakshi's evening story (`#story`, assets/js/story.js) sits after the FAQ. The hero price tag (`.ptag`) was removed; its CSS is still in style.css.
- Known pre-existing issue: on short viewports (~577px tall) the fixed bottom-left chapter chip (from `data-chip`) covers the story's "Play the story" button.
