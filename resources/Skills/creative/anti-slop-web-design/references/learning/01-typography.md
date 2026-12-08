# 01 — Web typography for marketing sites

Studied 23 Nov 2026 for Ansh, after he rejected Clash Grotesk 600 + Switzer + Commit Mono with a
96px, -0.03em hero ("learn typography properly and use it wisely in the whole site").
Sources are practitioners' own writing, free books and type-foundry docs; numbers in brackets
point to the list at the end. Lines with no number are my own synthesis. The CSS values in §3
were calculated with the Utopia formula, not guessed.

**The one idea:** set the body text first, then build every other size, space and voice from it
[1][2][3]. Type looks designed when each change (size, weight, face, case, colour) means
something and appears in only a few places. It looks like a template when the display face
shouts at the same pitch everywhere.

---

## 1. Choosing typefaces by role and voice

### Roles: give each family one job [4][13]
- **Text** (paragraphs, 15–20px): it must read well at length. Look for a large-ish x-height,
  open apertures, low-to-moderate contrast, real italics, and at least 4 styles (R, I, B, BI) [5][12].
- **Display** (≥32px): this is where the voice lives. It can be condensed, wide, high-contrast or
  quirky, because it is only read in short bursts. Never set paragraphs in it [12].
- **UI / labels** (11–14px): use a sturdy sans with clear shapes (I/l/1, 0/O), or the text face
  in caps with tracking. It must survive small sizes.
- **Mono**: use it only for data, code, prices or tiny labels where its rhythm *means* something.
  Butterick: avoid mono for body text [1].
- Two families is the norm. Add a third only if it has its own job, like mono for code or data
  [4][13]. One family is often enough: get contrast from size, weight, width and case [4].

### How to judge a typeface (test with real copy at real sizes, never "quick brown fox") [5][12]
- **x-height**: a big x-height looks larger and reads well at small sizes, but feels plainer. A
  small x-height feels elegant and needs 1–2px more size. When you pair faces, match their
  x-heights or adjust the size [5]. Satoshi's x-height is about 66% of cap height, on the
  low side [16].
- **Apertures**: open c, e, a, s read better small. Closed, round grotesques (Helvetica-likes)
  look tidy big but blur at 13px.
- **Width**: condensed fits big words on phones. Wide adds presence. If the family has several
  widths, you can use them as a "pairing" inside one family [5].
- **Optical sizes / `opsz` axis**: text cuts have lower contrast, looser spacing and bigger
  details; display cuts are tighter and finer [5][6]. Use `font-optical-sizing: auto` (the
  default) and let variable fonts with opsz adjust themselves [11].
- **Variable axes**: wght, wdth, opsz, ital/slnt, plus custom axes (Fraunces SOFT/WONK,
  Recursive CASL) [6]. One variable file often replaces 4–8 static files.
- **Completeness**: real italics (not slanted roman), tabular and oldstyle figures, case-sensitive
  forms, ₹ and other currency signs, Latin Extended, and any Indian scripts the client needs [5].
- **Rendering**: check 15–17px on a non-retina Windows screen and on a phone before you commit.

### Free fonts worth using in 2026, and what for (my picks, checked against [5][12][16][17])
| Font (source) | Role | Character / note |
|---|---|---|
| Newsreader (Google) | text + display serif | opsz 6–72, editorial, warm; good long-read face |
| Source Serif 4 (Google) | text serif | opsz, sober, very complete; Butterick rates Source Serif [17] |
| Literata (Google) | text serif | opsz, book-like, sturdy on screens |
| Fraunces (Google) | display serif | opsz + SOFT/WONK; use the soft, low-wonk settings or it reads as "quirky template" |
| Instrument Serif (Google) | display only | condensed, single weight + italic; the italic is great for one accent word |
| IBM Plex Sans/Serif/Mono (Google) | superfamily | engineered, neutral-corporate; safe three-in-one system [17] |
| Bricolage Grotesque (Google) | display sans | opsz + wdth; expressive at large sizes, calm at text sizes |
| Instrument Sans (Google) | text/UI sans | wdth axis; crisp, a little narrower than Inter |
| Schibsted Grotesk / Hanken Grotesk (Google) | text/UI sans | honest grotesques without the Inter look |
| Mona Sans (GitHub, OFL) | display + text sans | wdth 75–125 + wght; condensed heads and normal body from one file |
| Atkinson Hyperlegible Next (Google) | text/UI | legibility-first; for clinics, public services, older audiences |
| JetBrains Mono / Commit Mono | mono | for data and code only; do not use as a "tech vibe" body |
| General Sans (Fontshare) | text/UI sans | compact, rational; good body for a grotesque display [16] |
| Cabinet Grotesk (Fontshare) | display sans | variable, heavy weights hold well at 800; it worked for Ansh before |
| Gambetta / Erode / Sentient (Fontshare) | text + display serifs | contemporary serifs that work at both sizes [15] |
| Zodiak / Boska (Fontshare) | display serif | high-contrast; headlines ≥40px only |
| Supreme / Switzer / Satoshi (Fontshare) | text/UI sans | competent, but now very common (see below) |

**Reads as "AI template / 2023 startup" (avoid as the main voice unless the brief asks):**
Inter, Space Grotesk, Clash Display/Grotesk, Satoshi, Syne, Manrope, Plus Jakarta Sans,
DM Sans, Poppins, Montserrat, Geist (looks like a Vercel clone), Outfit, Unbounded. They are not
bad fonts; they are defaults. The default is the tell. Inter is still fine for dense app UI
that sits behind a marketing page.

### Pairings that work (with the reason)
- Newsreader (display, opsz high) + Instrument Sans (text): serif voice, neutral grotesk body.
- Instrument Serif italic (one accent word) + Schibsted Grotesk (everything else).
- Bricolage Grotesque 700 (heads, wdth ~85) + Bricolage at text opsz: one family, two voices.
- Mona Sans condensed 800 (heads) + Mona Sans normal 400 (body): width contrast, same skeleton.
- Cabinet Grotesk 800 (heads) + General Sans 400 (body) + tabular figures for numbers. This is
  the accepted sans-only system from Ansh's past work (some of his clients banned serifs).
- IBM Plex Serif (heads) + Plex Sans (body) + Plex Mono (data): superfamily, zero risk.
- Gambetta (heads + pull quotes) + Satoshi or Supreme (body), if serif is allowed.

## 2. Pairing rules

1. **Start from the anchor (the body face)**, then find a display face that differs on one main
   axis (structure, width or contrast) and agrees on the rest (x-height, era, proportions)
   [13][14].
2. **Contrast of structure, not just style.** Two sans faces that are only slightly different
   look like a bug, as if a fallback font had loaded [4][13]. A humanist sans with an old-style
   serif works because they share calligraphic roots. A geometric sans goes with a vertical
   rationalist serif [12].
3. **Make the difference obvious or don't pair at all**: use one family with weight and size
   contrast instead [4][13].
4. **Superfamilies or same designer** are the reliable shortcut (Plex, Source, Roboto Flex/Serif)
   [4][14].
5. **Fixed roles**: one face per role, used the same way everywhere. Don't mix two faces inside
   one paragraph [4][14].
6. **Balance**: one face expressive, the other quiet. If both are loud, they fight [13].
7. **When one family is enough**: product, SaaS, local business, or anything with dense UI.
   Choose a family with wght + wdth or opsz and build the hierarchy from weight (400/600/800),
   width and size.

## 3. Type scale

### Modular ratios [3][7]
1.125 major second · 1.2 minor third · 1.25 major third · 1.333 perfect fourth · 1.414 ·
1.5 perfect fifth · 1.618 golden. Multiply up from the body size for headings and divide down
for small text. Tim Brown's advice: start from the size where the body face looks crispest,
then pick a ratio that suits the content [3]. On phones use a low ratio (1.2), because big steps
overflow. On desktop use a higher one (1.25–1.333) for drama [2].

### Fluid scale, the Utopia method [2][8]
Define one scale at a min viewport and one at a max viewport, then interpolate. For each step:
```
size@min = baseMin × ratioMin^step        size@max = baseMax × ratioMax^step
slope    = (size@max − size@min) / (maxW − minW)
intercept = size@min − slope × minW
font-size: clamp(size@min/16 rem, intercept/16 rem + slope×100 vi, size@max/16 rem)
```
Always use rem in the clamp so browser zoom still works (WCAG 1.4.4). Utopia-core flags steps
that can't reach 200% zoom; keep max/min under about 2.5× [8][18].

**Default for Ansh's sites** (375→1440, body 17→19px, ratio 1.2→1.25), calculated:
```css
:root{
 --step--2: clamp(0.7378rem, 0.7300rem + 0.0333vi, 0.7600rem); /* 11.8→12.2 label */
 --step--1: clamp(0.8854rem, 0.8627rem + 0.0970vi, 0.9500rem); /* 14.2→15.2 small */
 --step-0:  clamp(1.0625rem, 1.0185rem + 0.1878vi, 1.1875rem); /* 17→19 body */
 --step-1:  clamp(1.2750rem, 1.2013rem + 0.3146vi, 1.4844rem); /* 20.4→23.8 lead/h4 */
 --step-2:  clamp(1.5300rem, 1.4154rem + 0.4890vi, 1.8555rem); /* 24.5→29.7 h3 */
 --step-3:  clamp(1.8360rem, 1.6658rem + 0.7261vi, 2.3193rem); /* 29.4→37.1 */
 --step-4:  clamp(2.2032rem, 1.9581rem + 1.0456vi, 2.8992rem); /* 35.3→46.4 h2 */
 --step-5:  clamp(2.6438rem, 2.2987rem + 1.4725vi, 3.6240rem); /* 42.3→58.0 big h2 */
 --step-6:  clamp(3.1726rem, 2.6947rem + 2.0392vi, 4.5300rem); /* 50.8→72.5 hero */
 /* optional steep display step, for a hero that is the whole idea: */
 --display: clamp(2.5rem, 1.4437rem + 4.507vi, 5.5rem);        /* 40→88 */
}
```

### Sizes by role (px at 375 / 1440)
| Role | 375 | 1440 | Weight / notes |
|---|---|---|---|
| Hero (h1) | 40–51 | 64–88 | ≤8 words. Go to 96+ only for 1–3 words that ARE the concept |
| h2 section | 32–35 | 44–58 | 1 per section |
| h3 card/sub | 22–25 | 26–30 | often just body face at 600 |
| Lead paragraph | 19–20 | 22–24 | 1 per page/section top |
| Body | 16–17 | 18–19 | Butterick: 15–25px on the web [1] |
| Small / caption | 14 | 15 | never below 14 for reading text |
| Label / eyebrow | 12 | 12–13 | caps + tracking, or mono |

Use **5–7 sizes in total** on a marketing site. Material uses 15 styles because it covers every
app surface [10]; a landing page needs fewer. Butterick: two or three heading levels, and make
the steps "the smallest increment necessary" [1]. A visible jump between body and h3 is enough;
the drama goes into h1 and h2 only.

## 4. Measure, leading, tracking, microtypography

**Measure.** Use 45–75 characters, about 66 ideal (Bringhurst via Rutter); Butterick allows 45–90
[1][9]. About 35–45 on phones. In CSS, `max-inline-size: 60ch–66ch` on p/li. The `ch` unit is
the width of "0", which is wider than an average letter, so 62ch ≈ 65–75 real characters.
Headings: 12–20ch (`max-inline-size: 16ch` on h1) so they wrap into deliberate lines.

**Line-height by size** (unitless) [1][10][19]:
| Size | line-height |
|---|---|
| ≥64px display | 0.95–1.02 (caps or no descenders can go to 0.9) |
| 40–64px | 1.02–1.1 |
| 24–40px | 1.1–1.25 |
| body 16–20px | 1.45–1.6 (Butterick 1.2–1.45 is the print-ish floor) [1] |
| small 13–15px | 1.45–1.55 |
| labels, buttons | 1.1–1.25 |
Longer lines need more leading; short lines (cards, tables) can use less [9].
Shortcut: `line-height: calc(1em + 0.5rem)` gives about 1.47 at 17px and about 1.1 at 72px.

**Tracking by size** [1][10]:
- Body 15–20px: 0. Text faces are already spaced for this size [1].
- Below 13px lowercase: +0.01 to +0.02em [1].
- All caps and small caps (labels, eyebrows, buttons): +0.05 to +0.12em; 0.06–0.08 is typical [1].
- 24–40px: 0 to −0.01em. 48–72px: −0.01 to −0.02em. 80px+: up to −0.025em, *only* if the face
  has no display optical size. Many display faces (Clash, Cabinet) are drawn tight already, so
  extra negative tracking crushes them. Check pairs like "rn", "li" and "Ty" by eye.
- Never put negative tracking on body, on caps, or on light weights.
- Tracking moves with size, so put it in the size token, not on the element.

**Optical adjustments.**
- Display type sits slightly in from the left edge because of side bearings. Pull a huge first
  letter back with a small negative margin (about −0.04em) so it aligns with the body edge.
- Big headings look as if they have extra space on top. Trim it with
  `text-box: trim-both cap alphabetic` (Chrome/Safari) where supported [11].
- Text set light on dark looks bolder. Drop one weight step (e.g. 400→350 on a variable font).

**Hanging punctuation and wrap** [11][19][20][26]:
```css
h1,h2,h3,blockquote,figcaption{ text-wrap: balance; }      /* ≤6 lines Chromium, ≤10 Firefox */
p,li,dd{ text-wrap: pretty; max-inline-size: 64ch; }        /* kills one-word last lines */
blockquote,p{ hanging-punctuation: first allow-end last; }  /* Safari only; harmless elsewhere */
blockquote p:first-child{ text-indent: -0.45em; }           /* manual hang for the opening quote */
```
Use curly quotes, apostrophes, en dashes for ranges (10–12) and em dashes, plus `&nbsp;` before
the last word of a headline and between a number and its unit [1].

**OpenType features.** Prefer `font-variant-*`, because `font-feature-settings` resets every
feature you don't list:
- Prices, stats, tables, counters: `font-variant-numeric: tabular-nums lining-nums;`
- Serif body text: `oldstyle-nums` if the face has them.
- Stylistic sets (`font-feature-settings: "ss01"`): read the specimen first. ss01 often swaps in
  a single-storey a, or a straighter l or 1.
- All-caps labels: `font-feature-settings: "case"` raises hyphens, brackets and @ to cap height.
- Always keep `font-kerning: normal` and standard ligatures on. Turn off `liga` only for mono code.

## 5. Hierarchy and placement

- **Plan the order on paper first** (what is read 1st, 2nd, 3rd), then give each level one
  difference, not three [2][12]. iA: sort text into functional and passive, order it,
  simplify, and leave colour and boxes for later [21].
- **Alignment.** Left-align with a ragged right on the web. Don't justify, because there is no
  good hyphenation control. Centre only short runs (≤3 lines: hero, quote, CTA). Never centre
  body paragraphs or lists [1].
- **The rag.** Avoid one-word last lines, stair-steps and lines ending on "a/the/of". Fix them with
  `balance`/`pretty`, `&nbsp;`, or by editing the copy.
- **Proximity.** A heading belongs to the text below it: space above ≥ 2× space below. Example:
  h2 `margin-block: 0 0.35em`, section padding 96–160px above. Eyebrow→h1 gap 12–20px;
  h1→lead 20–32px; lead→CTA 32–40px.
- **Vertical rhythm.** Base all spacing on the body line-height (17px × 1.5 ≈ 26px → spaces of
  13/26/39/52/78/104). An exact baseline grid is not worth chasing on the web; consistent
  multiples are [9][22].
- **Grid placement.** Put text on the grid's columns, not centred in boxes: body in 6–7 of 12
  columns, headline across 8–10, labels in a narrow left column (2 cols) as a margin system.
  Keep one strong left edge per section that everything aligns to.
- **Weight contrast, not size inflation.** A 2× size jump plus a 400↔700 weight jump is clearer
  than a 3× size jump in the same weight.

**How award-level sites place big type, and the limits:**
- *Full-bleed line*: 1–3 words sized to the viewport width
  (`font-size: calc((100vw - 2*var(--pad)) / <measured em-width>)`), caps or tight lowercase,
  line-height about 0.9. It works when the words are the brand or the concept, and only once
  per page.
- *Mixed voices in one headline*: one word in italic or serif (e.g. Instrument Serif italic)
  inside a grotesk line, or light + bold weights of one family. Change the voice for one word
  or phrase, not every other word. Match x-heights so the baseline doesn't wobble [5].
- *Small labels as counterpoint*: 12px caps with +0.08em tracking, or mono, placed next to an
  80px headline (index numbers "01 / 04", category, year). The size gap is what makes the big
  type feel big; without it, big type just looks loud.
- *Staggered lines*: hero lines indented on different grid columns. Only on ≥1024px; stack
  them flush-left on phones.
- **When not to:** local business, clinic or legal sites where people come for information;
  headlines over 8 words; Indian-language or long translated strings; phones, where 72px means
  one word per line; calm, premium brands, where restraint signals quality. Then cap h1 at
  `--step-5`/`--step-6` and let photography carry the drama.

## 6. Loading without shift [23][24][25]

1. **Self-host WOFF2 only.** It is about 30% smaller than WOFF and supported everywhere [23].
   Subset to the languages you need:
   `pyftsubset Font.ttf --unicodes="U+0000-00FF,U+0131,U+0152-0153,U+2000-206F,U+20B9,U+2212"
   --layout-features='*' --flavor=woff2`.
2. **Prefer one variable file per family** to 4+ static files. Most sites need about 2 files
   (roman + italic) per family.
3. **Preload only the 1–2 fonts used above the fold**:
   `<link rel="preload" href="/fonts/x.woff2" as="font" type="font/woff2" crossorigin>`. Preload
   ignores unicode-range and takes bandwidth from other files, so don't preload everything [23].
4. **font-display:** `swap` for the body and hero face *with* a metric-matched fallback;
   `optional` for decorative faces (100ms block, then it keeps the fallback for that page view);
   never `block`. Default browsers hide text for up to 3s, and Safari indefinitely [23].
5. **Match fallback metrics** so the swap doesn't move anything [24][25]:
```css
@font-face{ font-family:"Body Fallback"; src: local("Arial");
  size-adjust: 104%;            /* avgCharWidth(web) / avgCharWidth(fallback) */
  ascent-override: 92%;         /* ascent(web)  / (UPM × size-adjust) */
  descent-override: 24%;        /* descent(web) / (UPM × size-adjust) */
  line-gap-override: 0%; }
body{ font-family: "Body", "Body Fallback", system-ui, sans-serif; }
```
   Get real numbers from Fontaine, next/font, Capsize, or Katie Hempenius's dataset for every
   Google font [24]. `font-size-adjust: from-font` is a simpler alternative where supported [25].
6. Verify: throttle to Slow 4G, record a performance trace, CLS from fonts should be about 0,
   and the hero must not reflow when the font loads.

## 7. Twenty typographic mistakes and their fixes

1. Display face used for body or UI → display face for ≥32px only; text face below that.
2. Overused default (Inter, Space Grotesk, Clash, Satoshi) as the brand voice → pick from §1 for
   the brand's voice.
3. Two similar sans faces paired → one family, or a pair that differs in structure.
4. Hero 96px+ with an 8–12 word sentence → shorten the copy or cap at 64–72px; huge type is
   only for 1–3 words.
5. The same heavy weight for h1, h2 and h3 → vary weight and size by level (800 / 700 / 600).
6. Tight negative tracking on every size → track by size (§4); 0 at body, positive on caps.
7. Caps labels without tracking → +0.06–0.1em, plus `"case"`.
8. Line-height 1.5 on display or 1.2 on body → use the table in §4.
9. Paragraphs 100+ characters wide → `max-inline-size: 64ch`.
10. Centred multi-line body and lists → left-align; centre ≤3 lines.
11. One-word widows in headings → `text-wrap: balance`, `&nbsp;`, or rewrite.
12. Equal space above and below headings → above ≥ 2× below.
13. Too many sizes (10+ arbitrary px values) → 5–7 tokens from one scale.
14. Breakpoint jumps (h1 48→96 at 768px) → fluid clamp steps.
15. px-only or vw-only font sizes (breaks zoom) → rem + vi in clamp; max/min ≤ 2.5×.
16. Faux bold or faux italic (weight not loaded) → load the real styles; set
    `font-synthesis: none` to catch it.
17. Proportional figures in prices and stats (numbers jiggle when they count up) → `tabular-nums`.
18. Straight quotes, hyphens for ranges, double spaces → curly quotes, en/em dashes, single
    spaces [1].
19. Low-contrast grey body (#999 on white) or thin 300 weight for reading text → ≥4.5:1, weight
    ≥400 (350–400 on dark).
20. Font flash or layout shift on load → self-host WOFF2, preload 1–2, metric-matched fallback.

## What this changes in Ansh's work

- **Typography comes first in every build.** Choose the body face and size, check it at 375 and
  1440, then build the scale. Hero drama comes last.
- **Write a type brief before any CSS**: brand voice in 3 words → display face, text face, label
  treatment, and why. Name what was rejected (Clash 600 + Switzer, 96px, −0.03em) and how the new
  pick differs. Check `ansh-rules.md` for client bans (one client banned serifs).
- **Cap the hero at 64–88px desktop / 40–51px phone** unless it is 1–3 concept words. Get
  emphasis from weight, width, italic and the counterpoint of small labels, not from more size.
- **Paste in the default Utopia tokens (§3) and the tracking/leading tokens (§4)**; no
  ad-hoc font sizes.
- **Before handoff, run the 20-point checklist (§7) in the browser** (computed styles, measured
  characters per line, a CLS trace) and fix every miss.

---

## Sources (accessed 23 Nov 2026)
1. [Butterick's Practical Typography: Summary of key rules, Typography in ten minutes, Letterspacing, Headings — Matthew Butterick, web book, 2nd ed., ongoing](https://practicaltypography.com/summary-of-key-rules.html)
2. [Designing with fluid type scales — James Gilyead (Clearleft/Utopia), 1 Feb 2020](https://utopia.fyi/blog/designing-with-fluid-type-scales)
3. [More Meaningful Typography (modular scales) — Tim Brown, A List Apart, 3 May 2011](https://alistapart.com/article/more-meaningful-typography/)
4. [Mixing fonts — Matthew Butterick, Practical Typography, ongoing](https://practicaltypography.com/mixing-fonts.html)
5. [A checklist for choosing type — Google Fonts Knowledge, current](https://fonts.google.com/knowledge/choosing_type/a_checklist_for_choosing_type)
6. [Introducing variable fonts — Google Fonts Knowledge, current](https://fonts.google.com/knowledge/introducing_type/introducing_variable_fonts)
7. [CSS-only fluid modular type scales — Trys Mudford (Utopia), 2020](https://utopia.fyi/blog/css-modular-scales)
8. [Clamp — Trys Mudford (Utopia), 25 Sep 2020; utopia-core calculateTypeScale/WCAG check, GitHub, current](https://utopia.fyi/blog/clamp)
9. [Web Typography (book site) and "Web typography you should do now" talk — Richard Rutter, 2017 / SXSW 2013](http://book.webtypography.net/)
10. [Material Design 3 typography: type scale tokens and roles — Google, current](https://m3.material.io/styles/typography/applying-type)
11. [Taming Typography: Building a Modern CSS Reset — CSS-Tricks, 2026](https://css-tricks.com/taming-typography-modern-css-reset)
12. [Five Fresh Headline & Body Text Pairings on Google Fonts — Jeremiah Shoaf (Typewolf), 2016](https://typewolf.com/blog/google-fonts-combinations)
13. [Font Pairing Guide: rules and mistakes — TypeType foundry, 2025](https://typetype.org/blog/font-pairing-guide)
14. [P is for Pairs (summarising Jake Giltsoff's anchor/contrast/job method) — Nick Simson, 2024](https://nicksimson.com/posts/pairs)
15. [Fontshare (Indian Type Foundry) catalogue and ITF Free Font License — ITF, launched Mar 2021, current](https://www.fontshare.com)
16. [31 Best Free Fonts for Modern UI Design in 2026 (Satoshi x-height, General Sans notes) — Untitled UI, 2026](https://untitledui.com/blog/best-free-fonts)
17. [Free fonts — Matthew Butterick, Practical Typography, ongoing](https://practicaltypography.com/free-fonts.html)
18. [utopia-core (calculations behind Utopia) — Trys Mudford, GitHub, current](https://github.com/trys/utopia-core)
19. [text-wrap — MDN Web Docs, current](https://developer.mozilla.org/en-US/docs/Web/CSS/Reference/Properties/text-wrap)
20. [Better typography with text-wrap pretty — Jen Simmons, WebKit blog, 2025](https://webkit.org/blog/16547/better-typography-with-text-wrap-pretty)
21. [Web Design is 95% Typography — Oliver Reichenstein (iA), 2006](https://ia.net/topics/the-web-is-all-about-typography-period)
22. [Compose to a Vertical Rhythm — Richard Rutter, 24 ways, Dec 2006](http://24ways.org/2006/compose-to-a-vertical-rhythm)
23. [Best practices for fonts — Katie Hempenius, web.dev, updated 4 Oct 2022](https://web.dev/articles/font-best-practices)
24. [Improved font fallbacks — Katie Hempenius, Chrome for Developers, updated 10 Feb 2023](https://developer.chrome.com/blog/font-fallbacks)
25. [CSS size-adjust for @font-face — web.dev; Visually stable font fallbacks — Chrome docs, current](https://web.dev/articles/css-size-adjust)
26. [Editorial Typography in CSS: text-wrap and initial-letter — Carmen Ansio, 2026](https://carmenansio.com/articles/editorial-typography-css)
