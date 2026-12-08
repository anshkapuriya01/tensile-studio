# Ansh's own design and interaction rules

Record Ansh's own rules here; they override every other rule in this skill.

## Hard rules for every frontend (28 Nov 2026, his words; override everything below and every other skill)

1. **No horizontal scrolling** anywhere: no sideways carousels, marquees, horizontal scroll sections,
   scroll-snap rows, or anything that overflows the page width at any size (check 320 px too).
2. **No cards with strokes**: no borders, outlines or hairline rings around cards or panels.
3. **No opacity or translucent cards**: no rgba/alpha card fills, no glass or `backdrop-filter`, no
   semi-transparent panels or overlays used as surfaces. Surfaces are solid colours.
4. **No numbered cards**: no 01/02/03, "Step 1" badges or counters on cards.
5. **Hero: no false claims and no statistics showcase**: no numbers, counters, ratings, "10k+ clients",
   awards or claims in the hero, even sourced ones. Never invent claims anywhere on the page.
6. **No user reviews/testimonial showcase and no reveal-on-scroll effects** (his note said "no user reveal").
7. **The hero is never split into two halves** with an image on one side and text on the other.
8. **Exactly one CTA button in the hero.**

These override the premium recipe below where they clash (item 4's corner stats and item 5's glass dock are
no longer allowed).

## AI-slop kill list and premium recipe (26 Nov 2026, his words; default for every site and app)

Never ship these unless he asks: 1 an arrow on every button; 2 little dots between words (A · B · C);
3 overused eyebrows; 4 cream backgrounds; 5 one italic word in the headline; 6 sparkle icons; 7 everything
in a card; 8 the word "quiet"; 9 numbered sections; 10 pulsing green dots; 11 a blur/glow behind a hero split
into two halves; 12 Instrument Serif; 13 coloured left borders; 14 three icon cards in a row; 15 pills above
the headline; 16 the word "real" in copy; 17 made-up stats; 18 two-word sentences; 19 sections fading in on
scroll (overrides the older "reveal on scroll" default below); 20 dithered photos.

Premium recipe: 1 monumental type, one bold sans scaled edge to edge; 2 a background-free PNG cutout over the
text, breaking the Z-axis; 3 one studio light with one true cast shadow; 4 Swiss grid, ~60% empty space, only
sourced stats placed in the corners; 5 a liquid-glass control dock (CSS backdrop-filter only: he called WebGL
glass laggy on Chetna); 6 one living hero moment, minimal motion on the product, everything else still.

Extended ban list: purple/indigo accents, aurora blobs, Inter default, fixed SaaS section order, hype words,
placeholder identities, hover-lift on every card, count-ups, logo marquees. Sources for the extra tells:
claudiusararu/unslop-ui-skill TELLS.md (~100 tells), nyrthoughts/anti-slop-design.

## Mandatory for every website (23 Nov 2026, Amplfyd redesign)

- **Visit Awwwards references before designing any site, every time.** Pick 5-6 recent, relevant
  winners (Sites of the Day, the category list, e.g. /websites/artificial-intelligence/), open the live
  sites, and note their effects, typography and how the hero makes you feel. Copying any effect from
  any site is allowed; say which effect came from which site. The local browser gets
  ERR_CONNECTION_REFUSED on awwwards.com: read awwwards pages with web_extract, then open the live
  sites in the browser.
- **Emotional connection first.** A site that only lists products "doesn't connect". Lead with the
  visitor's feeling and the people behind the work, then the products.
- **The hero image must show what the company is** (an AI research lab shows a lab / research world),
  not a metaphor of the slogan. A slogan represents the company; it is not a picture brief (a mountain
  climber for "Always 1 step ahead" was rejected).
- **Keep approved product images** when he says so; change only what he names.
- **Tips / blog content goes on its own page**, not on the home page (Agent notes moved to /notes).
- **Typography must be learned and applied deliberately** (`learning/01-typography.md`); he rejected
  Clash Grotesk 600 + Switzer with huge tight headlines and their placement.

## Portfolio redesign feedback (24 Oct 2026, anshkapuriya.in)

Three rounds were rejected before the accepted direction. What he said:

- Round 1 (dark, Three.js "paper storm" + GSAP pinned scenes): liked the paper
  animation itself, but not paper as a background, not the UX; "not ready to get
  conversions", too much text, projects not shown properly, no storytelling.
- Round 2 (scroll-driven 3D story, flip wall): "still doesn't look good".
- His brief for the version he wanted, in his words: redesign from scratch, remove
  the AI slop, **light theme**, **not overcrowded**, **no 3D animations from
  three.js or GSAP, just simple gradients**, clean and balanced design, different
  background gradients and animations per section, **no horizontal scrolling and no
  presentation (pinned/scroll-jacked) scrolling**, optimised for desktop and **more
  optimised for mobile; focus on mobile view**.

Rules that follow from this for Ansh's own sites:

- Default to light, calm, mobile-first layouts with CSS-only motion (drifting
  radial washes, reveal on scroll, small hover lifts). Heavy WebGL or pinned
  scrollytelling is not his taste, even when he asks for "3D feel"; confirm with a
  quick hero mock before investing hours in it.
- Conversion first: real "Start a project" path, prices visible, a short brief
  form that opens WhatsApp or email, sticky mobile action bar.
- Show projects as large, tappable screenshots with one line and one result each.
- Keep copy short: one idea per line.

## Portfolio round 5 (25 Oct 2026): reference-led rebuild

He named four sites as his taste bar and said to copy their design sense, not invent:
jackandjill.ai, town.com, thefutureinblack.com, paulkalkbrenner.net (big tight grotesk,
hairline grids, flat colour blocks, stepped pixel edges, serif numbers, small pixel sparks,
one illustrated world carried through the page). "We sell experience, not the product."

- **Never GSAP or three.js.** Live pixel/particle effects are hand-written canvas 2D;
  Lenis is fine for smooth scrolling.
- **No card tilt.** He asked for it removed.
- **Hero: text only over a strong background picture.** No mascot or avatar in the hero.
- **Background photos must stay sharp.** Never show a hero/footer photo as a coarse
  mosaic or blurred: draw the full-resolution image and put the pixel effects on top
  (intro blocks, pointer trail, particles). He rejected the blurred pixel-mosaic version.
- **Light theme = light tints only for coloured sections.** No orange backgrounds, no
  mid grey (#c5c5c5) behind dark text, no neon blocks. Use pale tints (e.g. sky #e6eef8,
  grass #e2f4dc, dusk #ece6f7) and keep dark ink on them.
- **GPT Image budget:** he sets a cap per job (10 for this one). Count every call in a
  file; one base image + edits of it keeps a consistent world for fewer calls.

## Portfolio round 6 (25 Oct 2026): what he made me fix, and why

Each line is a mistake I made, the reason it was wrong, and the rule that prevents it.

- **Headings were far too big** (h2 up to 96px, hero 210px, tool names 136px, footer 168px).
  Giant type eats a phone screen, pushes content down and reads as shouting. Rule: one type
  scale with ~5 sizes; h1 max ~72px desktop / ~36px phone, h2 max ~44px / 28px. "Headlines
  should feel heavy" advice from generic skills does not apply to Ansh's sites.
- **Crowded with text.** A word-by-word statement section, a 6-card "sound familiar" flip grid
  and notes on every block. Rule: cut any section that only restates another; one short line
  under each heading at most; let screenshots and real things do the talking.
- **Tools shown as giant words.** Rule: show tools as their real logos, downloaded (never drawn
  by me), in small tiles grouped by job; and list more tools that fit his services (CRMs,
  payments, accounting, AI model providers). Sources that work: gilbarbara/logos via jsDelivr,
  svgl.app API, Simple Icons (one-colour: paint with a CSS mask in the brand hex).
- **Projects were just images.** He wants each project to open a detailed case study, told as a
  chat: the visitor's question is pre-typed in the composer, they press send, my reply arrives
  after a typing indicator. Make the content real and detailed (from READMEs, screenshots, live
  sites), and SEO/AI-overview friendly (own URL, static HTML, FAQPage JSON-LD).
- **The calculator looked like my invoice** ("Your time, a year: $9,360" in huge type). Visitors
  read the big money number as my price. Rule: never show a big money figure near a pricing
  section unless it is the price; lead with hours saved, label the client's own cost as "not a
  price", and show my real price separately.
- **Testimonials looked fake** (first names only, round results, no links). Rule: no testimonials
  without a full name, company and a link he can vouch for. Replace with verifiable proof
  (live sites, GitHub) and written promises (risk reversal) instead.
- **"The hero looks like the end of the site."** This was a phone problem. Rule: on phones the
  hero is shorter than the screen (~55-65svh), so the next section peeks in on the first view.
  **On desktop he wants the full-screen hero** (100svh), but round 7 said the 210px headline
  was still too big: now clamp(56px, 5.8vw, 108px), about 84px at 1440. Change one breakpoint
  only when he names one.
- **Hero text must be short and blend into the picture** (round 7). A 3-line slogan in pure
  black sat on top of the sky like a sticker. Rule: the quote sits on ONE line at every width (round 8: nowrap +
  font-size min(var(--fs-display), (100vw - 40px)/9) so it fits 320px phones), "“Automate your life.”" with no name credit under it (he removed the "Ansh
  Kapuriya" signature in round 9) + a tiny "written by a human" note), ink taken from the
  photo's darkest sky blue with `mix-blend-mode: multiply`, lead line under ~12 words.
- **Say "Ansh", not the full name, in chrome** (top bar, footer brand, chat header). Keep the
  full name in the h1 attribution, about text, alt text and structured data for search.
- **Section redesigns need a visual, not only new words.** The "What you can hold me to" receipt
  (monospace lines on a dark photo) looked bad to him. Replacement: titled "Six promises from
  Ansh", tinted section, promise tiles with a big serif word (Free / $0 / Fixed / Me / Video /
  Yours), a photo, then proof cards with real screenshots. Tiles: word left, text right on phones.
- **Logo tiles: test the longest name at 320px.** "WooCommerce" spilled out of its tile at every
  width; fixed with a soft hyphen (Woo\u00adCommerce) + overflow-wrap. Probe every label's
  scrollWidth vs its tile, don't eyeball one screenshot.
- **Favicon = his face**, not a monogram. `scripts/favicons.sh` crops `my-profile.jpeg` into round
  icons (16-512), apple-touch-icon and favicon.ico; rerun it after he swaps the photo.
- **SEO for name misspellings:** schema.org Person `alternateName` (Kapuria, Kapooriya, Kapurya…),
  `sameAs` profiles, one visible pronunciation line in the about text, a "Who is Ansh Kapuriya"
  FAQ, and a name note in llms.txt. Never hide keyword lists or misspelled text on the page.
- **His photo:** read it straight from the file he controls (`public/images/my-profile.jpeg`)
  with `object-fit: cover`, so he can swap it by replacing the file with the same name. Don't
  make derived copies he doesn't know about. When he says "I updated my image, update
  everywhere", the crops are what break: re-aim the about frame, the LinkedIn proof card
  (object-position), the chat avatars (`--face-pos/--face-origin/--face-zoom` in styles.css,
  a CSS zoom on the same file), rerun `scripts/favicons.sh <size:size:x:y>` and check the
  icons by eye (the first guess cut the chin), bump the favicon `?v=` query, update the img
  width/height and the alt text if it describes the old photo.
- Still true from earlier rounds: light theme, no GSAP/three.js, no horizontal or pinned
  scrolling, mobile first, push to `main` (he approved going live directly).

## His own apps and developer tools (native or web UIs he builds for himself)

- **Match the Tensile dashboard theme he uses** (he rejected a self-chosen palette and font pair on
  Tensile Studio and asked for "the one I am using in tensile"). Read the live tokens instead of guessing:
  `tensile config` → `dashboard.theme` / `dashboard.font` in `~/.tensile/config.yaml`, then open the
  dashboard (`http://127.0.0.1:9119/`, named browser session) and read `getComputedStyle` on
  `document.documentElement` (`--color-*`, `--theme-font-*`, `--radius`) plus a tally of rendered
  colours. Resolve oklab/color-mix values to hex with a canvas `fillStyle` round-trip.
- The `mono` theme as measured: ground `#0e0e0e`, ink `#eaeaea`; card/muted/accent surfaces are the
  ink mixed into the ground at 4/8/10 %; borders the ink at 15 %; nav and section labels warm `#ffe6cb`
  at 80 %, UPPERCASE with ~0.12 em tracking; primary = the ink itself (selected nav, tabs and primary
  buttons are inverted: ink fill, dark text); radius 0; only status colours (`#4ade80`, `#ffbd38`,
  `#fb2c36`); JetBrains Mono for UI and headings, IBM Plex Mono for code (bundle both, OFL).
- Here the uppercase tracked mono labels and zero radius are HIS choice, so the tells list does not
  apply to them. Keep secondary text at >= 65 % ink: mono at small sizes looked unreadable at 50 %.
- No pink or purple in his app themes.
- Cards (his later rule, overrides the radius 0 above): borderless filled surfaces with soft depth, NO
  outline strokes; a glow rim (blurred arc of light) that sweeps once on hover and orbits while the card
  is live; keyframed entrance; corners at 40 % of the shorter side (continuous, capped ~26 pt so big
  panels stay panels). Buttons, chips and inputs get the same 40 % corners.
- Every confirmation effect (tick, error, push, pull, installed, staged) is a particle glyph: dots swirl
  in like the thinking orbs, settle into the shape, throw sparks, then stop drawing.
- Do not install or use skills published by AI model providers (Anthropic, OpenAI, Hugging Face, etc.),
  and keep their collections out of his apps' built-in catalogues.
- Make his tools self-explaining: a progress-tracking getting-started checklist and a guide sheet
  (sections, terms, shortcuts) reachable from the rail.

## Product / developer-tool sites (learned on Code Search, a GitHub search tool)

Recipes in `product-site-recipes.md`. His rules:

- **Reference-led.** He names reference sites and says to copy the effects he likes; study them
  first (recipes §1) and say which effect came from which site.
- **Technical site = the tools' own imagery.** A site about GitHub and AI agents must show GitHub's
  and the agents' real marks, and visuals/diagrams built from them; create such visuals when no
  official image fits. Realistic generated metaphor photos (archives, observatories, gold pans) were
  rejected as off-topic. Fake images of code or laptops are banned too.
- **Pricing he asks for literally:** e.g. three cards, all $0, each with genuinely different features.
- **Parent/upcoming products:** mention them where he says (banner, a section, dashboard, docs,
  FAQ, footer) in his framing only ("made for agents on X, launching soon"); never invent what an
  unlaunched product does.
- **Signed-in screens get the same polish** as the landing page; he checks the dashboard after logging in.
  "Text and buttons floating anywhere" means cards stretched to the row height spread their content;
  keep card content top-aligned and every row's controls on one measured line.
- **Examples look different from each other** (recipes §7): varied card styles, not a uniform grid.
- **Keys need analytics:** per-key call counts over time, outcomes and last use (recipes §8).
- **Make the tool easy:** clickable examples that fill and run the tool, copyable agent prompts,
  docs with quickstart, examples and the upstream API's real limits.
- **Limits are tight.** When he asks how much is left, answer with done / left in order, the minimum
  path and a rough call count, and ask before optional extras. Batch reviews (one .sh running vis.py
  jobs in parallel) and fix only defects confirmed by DOM probes.

## Across all his client sites (rules confirmed on more than one site)

- **No camera-zoom transitions.** He rejected zoom/dive-into-an-object transitions on Aspen and again
  on Chetna (scroll push-in on pour footage into molten metal), even when he had asked for a zoom himself.
  Build transitions where the material or drawing itself moves instead (liquid filling the frame,
  an edge cut like the product, a line being drawn); if he names a zoom, show it as one quick test frame first.
- **Footer = the Aspen "curtain" reveal.** When he says "separate footer like Aspen": `main` gets
  `position: relative; z-index: 2`, its own background, rounded bottom corners (44px desktop / 28px phone)
  and `overflow: clip` (not hidden, so inner sticky stages keep working); the footer is `position: sticky;
  bottom: 0; z-index: 1; margin-top: -<radius>` in a dark brand-toned colour, logo in a light rounded
  frame, one line of copy + email/address, links on the right (2 columns on phones), small legal row
  (full-width copyright line on phones). Phone footer needs bottom padding clearing any fixed bottom bar;
  drop sticky under `max-height: 640px`. Reference: `~/Aspen-Website/assets/css/style.css` `.curtain/.foot`.
- **Never leave a blank screen between sections.** A transition that fades to a solid colour before the
  next section reads as an empty section to him. End the transition on real content (last caption over
  the image) and let it scroll straight into the next section; if the next section is a video, start it on
  a bright clip that continues the last caption (measure poster brightness with PIL `ImageStat`).
- **Small phones are a delivery gate.** He checks on small smartphones and calls a site "crowded / not
  fitting" when desktop patterns are only squeezed. Before reporting any client site, probe 320, 360 and
  375 px (no element past the viewport, no clipped labels: compare scrollWidth vs clientWidth on short
  text) and apply the phone pass (`max-width: 760px` + tighter `max-width: 380px`):
  - 3-column fact strips and title blocks become stacked label/value rows (long name on its own row).
  - Filter chips become ONE horizontally scrolling row (`flex-wrap: nowrap; overflow-x: auto`, bleed to
    the screen edge with negative margin + padding), so items show on the first screen.
  - One card size per grid (no full-width "featured" cards mixed into a 2-column grid).
  - Giant decorative numbers/part codes shrink to a small label above the title.
  - Step/feature grids become one row each with the picture left (96px).
  - Paired actions become equal-width buttons (stack under 380px); secondary button gets a visible fill.
  - Labels at least 13px in a darker grey; tap targets ~44px (chips, pager arrows, footer links).
  - Drop hover-only copy ("hover to see"); hide the sticky quote/CTA bar on the page that is the form.
  - Shorter scroll-driven stages on phones (e.g. 260vh -> 190vh), decorative gauges hidden.
- **Hand-off for hosting he uploads himself:** zip the built webroot ready to unzip over `public_html`
  (`zip -qr ../<client>-site-upload.zip . -x "videos/*" -x ".DS_Store" -x "api/data/*"`, excluding raw
  source footage and private data), give the absolute path and size, and say to replace everything (shared
  header/footer changes touch every page). Cache-bust asset URLs per build so phones pick up new CSS.
- **Videos must start by themselves on his devices** (he tests on Safari/phone). Use the robust
  playback recipe in SKILL.md pitfalls, and don't gate autoplay of muted ambient footage on
  `prefers-reduced-motion` (reduce only the scroll-driven motion).

## B2B manufacturer sites (learned on Chetna Industries, brass gas/LPG parts, Jamnagar)

- **Transitions must make sense for the trade** ("premium anti-AI"). What shipped for a brass-parts maker:
  navbar as a drafting rule (header bottom edge is a ruler that fills brass with scroll + live mm readout,
  a dimension line with red arrowheads slides under the hovered link); a dimension line drawn across a
  section top with the part count as its label; next section's top edge clipped to a lathe-turned profile
  with a brass stroke drawn in (`pathLength=1` + dashoffset); a plotter wipe (unrevealed part covered by
  drafting-grid paper, brass scan line); a 60° screw-thread edge that shifts with scroll; and the foundry
  pour: still real footage, molten brass rising from the bottom (JS `clip-path: polygon()` sine surface +
  drop-shadow glow, % fill gauge pinned to the surface), then cooling via filter (saturate/brightness down,
  sepia up), 3 captions (starts here / poured in our foundry / sets solid, then machined). Header goes dark
  while dark scenes pass under it. GPT image used only for the molten-metal macro texture, never products.


- He rejected two full builds: v1 (SVG-lens glass) and v2 (@ybouane/liquidglass WebGL + GPT-generated decorative
  backdrops/sprites). Reasons: "liquid glass makes the site laggy", and he disliked the generated images. Rule: no
  WebGL glass, no generated decoration on manufacturer sites; use real product cutouts, real factory video, and
  visuals derived from them (e.g. line drawings traced from the cutouts with OpenCV Canny + alpha contour,
  `~/.tensile/cache/scratch/chetna/lineart.py`).
- He wants the process in order: **ideate, create (concept + mock), then develop.** Bring a written concept
  (business goal, buyer checklist, 3-4 directions, chosen one) plus a homepage mock and wait for approval before
  rebuilding the whole site.
- Think like the business: the site's job is RFQs from overseas buyers. Put real specs (pressure, tolerance,
  material, approvals) and the quote route on the surface; a quote list that composes an email works without a backend.
- Gas & LPG parts are Chetna's prime focus everywhere. He said "no section headings, no extra texts" and "no cards
  with strokes or borders" in the original brief.
- A hostile vis.py critique of a first mock called rounded white cards + pills "generic SaaS"; a concept grounded in
  the buyer's own artefact (engineering drawing sheet, title block, part numbers) fixed that. He approved this
  "Drawing to part" concept (drafting grid, drag line-drawing vs photo, leader-line spec callouts, title block,
  quote list) and asked for products shown "more creatively and highlighted" -> alternating gas spotlights with
  sheets that sweep from drawing to part on scroll. Source: `~/chetnaindustries/site-src/build.mjs` (v3);
  concept + mock in `~/chetnaindustries/design/`.
- Crown Metal Alloys (CNC turned parts, Dared/Jamnagar; `~/Tensile Projects/Crown Metal Alloys`, generated by
  `tools/build.py` from `tools/content.py`): he asked to copy a competitor's copy + product images "with our name"
  AND "no false claims". Copy it, but hold back the competitor's own facts (years, ISO certs/certificates,
  capacities, floor area, "industry leader") and list them in the README for the client to confirm. Never reuse
  the competitor's factory photos. His coolant-spray video plays as the intro on every page load and page change
  (~3.2 s, clip cut where the spray whites out the window, so it dissolves into the site ground).
- Liquid drip edges between sections read as "cartoon goo/icicles" to reviewers even when thin; the turned-part
  shoulder profile with a scroll-drawn red line reads as deliberate. Keep liquid for the intro only.
- Crown round 3 (his words): products must sit on pure white so they blend (flatten cutouts on #fff, panels #fff,
  `mix-blend-mode: multiply`); no pinned/presentation or horizontal scrolling; no code-drawn visuals (an SVG dial was
  rejected); wants reactbits-style button/card/background effects on the light theme, gradient text, real lighting,
  and GPT-generated visuals turned into VFX ("we deliver experience, not the product"). Phone intro must frame the
  machined part (find it with per-column frame-difference motion, not vision models). Constant floating decoration
  (swarf confetti) reads gimmicky; tie generated sprites to an event (chips fall off when the photo changes).
- Directional wipes between product photos must use opaque frames (white background) or both products show at once.
- Auto-traced line drawings fail on multi-part group photos and ornate swing fittings; drop those files so the
  sheet falls back to photo-only (JS checks `has-ln`). On phones show 2 callouts, not 3 (labels collide).

## Client sites (learned on Aspen Cleaners, a dry cleaner in Ahmedabad)

The site lives in `~/<Client>-Website/` (static HTML/CSS/JS, served with `python3 -m http.server`).
The working scripts from that build (image generation, edit scripts, shared page parts) are in
`~/.tensile/cache/scratch/aspen/` and are good templates for the next client.

### Look
- He gives the palette as hex codes and wants it used strictly; tints only from those colours.
- The client's logo always keeps its original colours (he rejected a recoloured light variant).
  On a dark ground, put it on an ivory frame; open the phone menu BELOW the header so the header
  logo always sits on ivory. Use the full horizontal logo (mark + name) when the client has one.
- Before using a client SVG logo anywhere, check for fake letter counters: shapes painted
  white/#F7F7F7 over the letters instead of real holes, which look like filled A/P/R on any
  non-white ground. Make a clean copy that moves those paths into a `<mask>` (white rect + the
  counter paths in black) wrapped around the ink paths, and use that copy everywhere.
- No logo badges on photos or image corners (added on request once, then removed).
- **Sans-serif only** (he banned serif fonts). Headings bold and heavy (Cabinet Grotesk 800 worked),
  body General Sans, numbers in a distinct display face (Clash Display, gold).
- No card borders or strokes, few words, visuals first. No glow or drop-shadow on cutout images:
  clothes/products sit directly on the background.
- No straight decorative rule next to text (gold line before a heading line was rejected).
- Generated images must show the client's real services and city (Indian garments, Ahmedabad
  jaali, apartment doors), never generic stock scenes; no text or logos in images.
- Images and logos must not be selectable, draggable or long-press saved:
  `img, svg, canvas, .brand { user-select: none; -webkit-user-drag: none; -webkit-touch-callout: none }`
  plus `draggable="false"` on every `<img>`.

### Hero
- No CTA buttons in the hero. His exact tagline wording, each line where he says.
- When he asks for both lines "the same size and in center": one font-size for both, sized so the
  longer line fits on one line (measure its em width in the browser, then
  `min((100vw - 2*pad) / (emWidth + 0.5), cap)`).
- Hero text is still: no first-load letter animation, no hover/tap movement on the letters.
- A hero that loops on its own from generated images works for him (moving garment rail of
  transparent PNG cutouts in slow-drifting jaali sunlight, clothes swing when brushed). No
  transition out of the hero; the next section simply scrolls up.

### Motion and transitions (what survived several rejected rounds)
- "Animated" means rich motion on desktop AND phone, including things that run by themselves
  on phones (idle emitters, loops). Cursor effect: steam only, no custom cursor dot.
- Rejected: zoom/iris/door/unzip/stacking-card transitions, a different zoom-into-an-object
  dive at every section, the hero "cover" slide, the hero photo flying into a card, door gimmicks.
- Liked: masked word-by-word text rise, the footer curtain reveal, and the fly-through the I of a
  huge "FABRIC" word into a fabric photo. Linking devices that landed: each coloured section rises
  with a different cut-cloth top edge (hem, pinking zigzag, scallop, pleats), giant faint words
  drifting across sections, an FAQ panel that unfolds, the closing photo darkening into night
  behind the story.
- Story with characters: playable by button or Space, autoplays once started (~2-3.5 s a
  line; he found faster too quick), page scroll paused while it plays, problem first then the brand. Dim the non-speaking
  character with filter/scale, never opacity (a backdrop shows through a transparent PNG).

### Chrome and conversion
- Header and footer show the logo only, no brand word. Everywhere else use the full brand name
  ("Aspen Cleaners", not "Aspen").
- A nav on every screen size: phones/tablets get a "Menu" button that opens a full-screen menu.
- Plain words over fancy ones ("shop", not "atelier").
- Sticky WhatsApp button bottom-right; all booking buttons open its panel. The panel shows the
  editable message FIRST; suggestions (intent chips, then a few options) stay hidden behind
  "Help me write it", because chips up front crowded and confused him. Send opens
  `wa.me/<num>?text=`. On touch screens don't auto-focus the textarea (keyboard pops up).
- Floating chrome (WhatsApp button, section counter) hides once the footer comes into view.
- Map: when he sends the client's Google Maps embed `<iframe>`, use its `src` as-is inside the
  site's own styled frame (keep `loading="lazy"`, drop his width/height/style). Point "Get
  directions" at the same listing: `https://maps.google.com/?cid=<decimal>` where decimal is
  `int(hex, 16)` of the second hex in the `!1s0x...:0x<hex>` part of the embed URL.

### Content
- Deep sites: services, comparison (competitor harm first, the client's answer beside it, big
  and clear; the client's bullets use its logo mark), fabric picker, care stories, FAQ,
  care-at-home tips.
- Services follow the client's own grouping (e.g. Home Essentials / Men / Women / Other
  Services), each tile opening its own pricing page; until prices arrive, list the items with
  "Coming soon" in a `<span class="price">` per row and a booking button, generated from the same
  service data as the tiles.
- FAQ and care content: question headings with direct paragraph answers (quotable by search and
  AI overviews), no number bullets; generate the visible HTML and the FAQPage JSON-LD from one
  data list so they never drift.
- Privacy policy + terms pages linked from the footer. Both must state that all site content is
  the company's responsibility and published with its approval. Privacy follows India's DPDP Act
  2023 (fiduciary, purposes, sharing incl. WhatsApp/Google Maps, retention, rights, grievance
  officer, Data Protection Board). Terms list every damage risk the company isn't liable for
  (pockets, colour bleed, shrinkage, weak/old fabric, embellishments and zari, set stains,
  leather/shoes/curtains, delays and force majeure, after delivery), plus a liability cap and
  claim windows. Flag every number you chose (cap, hours, days) for the client and a lawyer.
- Never invent facts about the business; list unconfirmed answers in the README for the client.
- Never claim free pickup/delivery or mention pickup charges unless the client confirms them.
- Price lists from Ansh arrive unsorted in changing formats: keep one prices data file, generate
  every page and "From" figure from it, and verify by parsing prices back out of the built HTML
  against a verbatim copy of his message. "From" figures say "a piece"; per-sq-ft rates stay labelled.
- Phone sticky/pinned stages sized from a load-time --vh leave a strip when the address bar hides;
  use max(var(--vh), 100lvh) on phones for full-screen pinned stages.
- Moving a section next to a [data-edge] section: the next section overlaps its last ~72px, so
  protect controls (bottom padding while playing) but keep flush cut-out images flush.
- Hanger PNG hooks: rest the rail/string's top on the hook's inner edge (measure alpha rows),
  not at a fixed px guess; check hook contact in 3x screenshots, not vis.py alone.
- Client change sheets (Ansh forwards a handwritten note): transcribe it (vis.py), map each line to
  his list, point out lines he missed, ask the open questions, and only build after he approves.
- Content that "changes itself" (e.g. three jobs per month): keep every set in one JS data file,
  render the current set into the static HTML from that same file with node, and swap client-side
  before main.js splits headings (the word-splitter breaks tags inside headings, so set the heading
  as plain text).

### Techniques that worked
- Garment rail: transparent cutouts from one prompt set share the hook position; measure the
  hook's hollow in the alpha channel, put the rail bar there and use it as the rotate pivot;
  step-and-pause conveyor + pendulum physics (rail acceleration and pointer velocity as torque);
  uneven gaps so it doesn't read as a catalogue grid.
- Letter fly-through: draw the word on a `<canvas>` (ivory sheet, letters cut with
  destination-out, zoom the canvas transform toward the letter's ink centre). Scaling live CSS
  text ~70x failed for him; canvas renders the same everywhere.
- Character sheets with GPT Image: one 3x2 expression sheet per character (transparent PNG) keeps
  the face consistent in one call; cut cells with PIL, drop alpha < 40, align poses by the head
  centre, check which way each faces before mirroring.
- One template (`site_parts.py`) generates header, menu and footer for every page so index and
  legal pages never drift.
- Logo on a character's clothes: composite in code rather than regenerating (his preference;
  regenerate only if it reads as a sticker). Get clean alpha by rendering the SVG on black and on
  white (alpha = 1 - (white - black)/255), recolour dark parts to ivory for a dark garment, clip to
  the garment-colour mask so hands still cover it, shade by the fabric's luminance, add a light blur
  and grain. Have vis.py judge "printed or sticker" on full-size crops.
- Optical centring of an asymmetric logo in a frame: compute its alpha-weighted centroid (render
  on black and white for alpha), then shift the frame padding by that offset as a fraction of the
  logo height (`calc(var(--py) + var(--lh) * k)`), nudging a little further toward the empty side.
  Report the measured gaps; vision models keep calling it "slightly left", so stop once balanced.
- Delivery to GitHub: `git init -b main` in the site folder, `.gitignore` with `.DS_Store`, commit
  under his git identity only (no co-author trailer), add the repo he names as origin and push;
  verify with `gh api repos/<owner>/<repo>/commits` and `/contributors` before reporting it pushed.
  Push only when he asks. When he asks for a new private repo: `gh repo create <owner>/<name> --private
  --source=. --remote=origin --push` (gh is logged in as anshkapuriya01), keep `.tensile/` and raw source
  footage out via `.gitignore`, and confirm `.private == true` with `gh api repos/<owner>/<name>`.
  Later fixes: commit + `git push` and report the commit message.
- Hosting a static client site on his Cloudflare zone (anshkapuriya.in): Workers & Pages > Create >
  Pages > Connect to Git > the repo; production branch `main`, framework None, build command
  empty, output directory `/`; then Custom domains > `<sub>.anshkapuriya.in` (Cloudflare adds the
  CNAME itself because the zone is on Cloudflare). Pushes to `main` redeploy.
- Other models (Kimi) sometimes take over mid-task in his sessions; when he asks to revert their
  attempt, diff against the backup made right before it and restore those files only.
