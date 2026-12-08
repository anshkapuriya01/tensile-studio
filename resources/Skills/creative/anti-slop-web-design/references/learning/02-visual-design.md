# 02 — Visual design fundamentals for UI

Notes for Ansh: layout, hierarchy, spacing, colour, contrast, grids, imagery.
Studied 15 Oct 2026. These come from practitioners' own writing, research groups (NN/g, W3C),
and design-system docs that explain their reasoning. I skipped listicles and agency blogs.
Numbers in brackets point to the source list at the end. Lines with no number are my own
synthesis or suggestions. All contrast ratios in section 8 were calculated with the WCAG formula,
not guessed.

**The one idea behind all of this:** a page looks designed when each visual difference
(size, weight, colour, space, depth) means something, and when there are only a few
differences, used the same way every time. Most amateur and AI-made pages fail because
they add differences that mean nothing.

---

## 1. Hierarchy

Visual hierarchy is arranging elements "so that the eye is guided to consume each design
element in the order of intended importance" [9]. Decide the order on paper first:
what the visitor must see first, second and third. Then style to match that order [9].

### Tools, from strongest to subtlest

- **Size.** Bigger gets noticed first. NN/g suggests no more than 3 sizes (small, medium,
  large), for example 14–16px body, 18–22px subheads, up to about 32px for the main heading,
  and no more than 2 large elements per view [9][10].
- **Weight.** Two weights are usually enough: 400 or 500 for normal text, 600 or 700 for
  emphasis. Avoid weights below 400 in UI text; they only work for big headings [1].
- **Colour and contrast.** Hierarchy comes from the contrast in lightness and saturation
  between an element and its surroundings, not from the hue itself [9]. Use 2–3 text colours:
  dark (not black) for main content, grey for secondary, lighter grey for minor content such
  as footer small print [1].
- **Position.** In left-to-right languages, people look at the top-left first. NN/g's
  Southwest Airlines case shows the cost of pushing the main task (flight search) below a
  big image [32].
- **Space.** An element with more space around it reads as its own group and gets more
  attention [9].

### Rules that work

1. **Try colour or weight before size.** "Is this important? Make it bolder. Is this
   secondary? Use a lighter colour" [1]. Size-only hierarchy gives huge headings and tiny
   footnotes.
2. **De-emphasise to emphasise.** When something will not stand out, turn down its
   neighbours instead of turning it up. Kennedy calls this "up-pop" and "down-pop".
   Only page titles get all-out up-pop. Everything else mixes the two, with slightly more
   up-pop when it needs emphasis: large but lighter numbers, small but bold uppercase labels
   [6].
3. **Size steps must be easy to tell apart.** 10px vs 12px is a visible jump; 50px vs 52px
   is not. Small text moves a pixel or two; big text moves many steps. Keep sizes consistent
   across pages [8].
4. **Labels are a last resort.** Show "12 left in stock", not "In stock: 12"; "3 bedrooms",
   not "Bedrooms: 3". Formats like phone numbers, emails and prices explain themselves. When
   a label is needed, make it smaller, lower contrast or lighter than the value [3].
5. **Buttons follow a pyramid.** One primary action per view (solid, high contrast), a few
   secondary (outline or low-contrast fill), tertiary styled as links. A destructive action
   only gets big red styling when it IS the primary action, as in a confirm dialog [1].
6. **Headlines:** at most two type treatments in one headline. Use the same treatment for
   the same purpose on every page [12].
7. **Don't rely on colour alone** to show hierarchy or meaning, because of colour blindness
   [9]. Lowering text contrast to de-emphasise is risky for legibility, so check it [10].
8. **Keep related actions together.** People with "tunnel vision" miss controls placed far
   from where they are working. "Skip" links in a far corner get missed [11].

**Check it with the squint test.** Blur the page about 5–10px. What stands out should match
your intended order. A loud photo can win by accident, so test with real content, not just
the template [9].

---

## 2. Spacing systems and rhythm

### Use a scale, not random numbers

- **Pick a base of 16px.** It is the default font size, it divides common screen widths,
  and its multiples are easy to remember [26].
- **Make the scale non-linear**, for example 4, 8, 16, 32, 64. A linear scale (4, 8, 12, 16,
  20, 24…) has steps too close together, so nobody knows when to use 24 or 28. Give the
  steps T-shirt names (XS–XL) so people can talk about them [26].
- **A modular scale** multiplies by a fixed ratio. Every Layout starts from the line height:
  1rem text at 1.5 line height gives 1.5rem, then multiplies by 1.5 again. Harmony comes
  from sticking to whichever ratio you choose, not from the ratio being "golden" [24].
- NN/g: make all spacing the base unit or a multiple of it [12].

### Space types (Nathan Curtis's vocabulary)

Inset (padding on all sides, like a picture mount), squish inset (half the top and bottom
padding, for buttons and table cells), stretch inset (taller, for form fields), stack
(vertical gaps), inline (gaps between items in a row) and grid (gutters and margins). A grid
is one component that uses space; it is not the whole spacing system [26].

### Whitespace builds structure

- **Proximity beats colour and shape** in telling people what belongs together. A heading
  must sit closer to the text it introduces than to the section above it. A form label sits
  close to its own field, with a bigger gap before the next pair [11].
- **Spacing can replace borders.** Before adding a line, try more space or a slightly
  different background colour [1].
- **Most people start with too little space.** Kennedy's example menu has gaps twice the
  text height: 12px text with as much padding above and below. "Put space between your
  lines… between your elements… between your groups of elements" [5].
- **Responsive layouts break groups.** Two side-by-side links can end up a screen apart once
  the columns stack. Check every group at phone width [11][33].

My working ratio: gap inside a group : gap between groups : gap between sections ≈
1 : 2–3 : 4–6 (for example 8 / 24 / 64–96px). Every gap between groups should be clearly
bigger than every gap inside a group.

### Text rhythm

- Body text 15–25px on the web; line spacing 120–145% of the font size; 45–90 characters per
  line [38]. Every Layout's rule of thumb is a maximum width of `60ch` on text elements (`max-inline-size`),
  inside the 45–75 range from Bringhurst [25].
- Line height goes up as lines get longer and down as text gets bigger: about 1.5 for narrow
  columns, up to 2 for wide ones, and about 1 for large headlines [4].
- Use either paragraph spacing or first-line indents, not both [38].
- In CSS: put margins on one side only (for example `.x + .x { margin-top }`), use `gap` in
  grid and flex layouts, and use `min()` or `clamp()` for spacing that grows with the
  viewport, e.g. `gap: min(2vmax, 32px)` [39].

---

## 3. Layout and grids

### What a grid is for

Müller-Brockmann describes the grid as a way to reduce "the pictorial elements … to a few
formats of the same size", where "the size of the pictures is determined according to their
importance". That order "lends added credibility to the information and induces
confidence" [23]. His most useful rule for small-business sites: **"The fewer the differences
in the size of the illustrations, the quieter the impression created by the design"** [23].
A grid should also give the page "its own rhythm" and "a high degree of tension" [23], so
it is not meant to be dull.

Mark Boulton: a grid is "an instrument for ordering graphical elements". Build it from
ratios: the page's own proportion, or 1:2, 2:3, 3:4, 1:1.618, 1:1.414. Add "hanging lines",
horizontal lines that content hangs from in the same place on every page [21][22]. Asking
"how many columns?" is not grid design [21]. Ratios work on the web because they do not
depend on units; his golden-section layout is just 61.8% / 38.2% columns [21].

### The counter-argument (worth keeping)

Kennedy argues that fixed column grids fight screens that change size. For him, the real
skill is **alignment**: content sets its own width and the layout follows. On mobile he uses
just three guides: 16px from the left, the centre, and 16px from the right [8]. Every
Layout says the same in CSS terms: set limits (`max-inline-size`, `ch` units) and let the
browser work out the layout, instead of fixing widths [25].

**How I put the two together:** use a grid to decide proportions and alignment lines on
desktop. Use content-driven limits (measure, min/max widths) to make it responsive. Line
things up strictly. Any alignment exception should have a reason you could explain [12].

### Breaking the grid on purpose (for character)

Framework grids (Bootstrap-style 1/2/3/4-block arrangements) became the default and much of
the web now looks the same. Magazines share conventions too but keep their personality,
because an art director makes choices for each story [27][28].

- **Asymmetry gives energy; symmetry gives calm** [10]. Pick based on the business: a clinic
  might want calm, a landscaper's portfolio energy.
- **Skinny column:** add one narrow extra column (print calls it a "bastard column") to a
  normal grid. Use it for captions, a logo, a pull quote, or as empty space that makes a
  structured layout feel dynamic. CSS: `grid-template-columns: 2fr 1fr 2fr 2fr 2fr` [27].
- **Modular grids:** columns × rows make modules. Join modules into "spacial zones" of
  different sizes so content stays in order but each zone is a different size [27]. Watch
  `grid-auto-flow: dense`: it changes visual order without changing source order, which
  matters for accessibility [27].
- **Compound grids** (two grids overlaid), irregular shapes that point towards the call to
  action, and styled captions placed beside images instead of under them [28].
- **Same house style, different art direction per piece of content.** ProPublica keeps the
  same fonts and grid but gives each story its own feel [28]. On a client site: the same
  type and colours everywhere, but one section (the portfolio, the "meet the team") gets a
  layout made for its content.

My rules for breaking the grid: (1) the grid has to be visible first, or the break reads as
a mistake; (2) break it once or twice per page, with one big element (a photo bleeding off
the edge, an oversized real number, a real quote in the margin); (3) keep body text on the
grid; (4) check the break at 390px, where it often has to become a full-width image.

---

## 4. Colour

### What a palette actually needs

You can't build a site from five hex codes [2]. You need:
- **Greys/neutrals:** 8–10 shades. "Almost everything in an interface is grey" [2].
- **Primary:** one, maybe two colours, each with 5–10 shades. The very light ones are for
  tinted backgrounds, the dark ones for text [2].
- **Accents and states:** e.g. red for danger, yellow for warning, green for success, each
  with a few shades, used sparingly [2].
- **Define shades in advance.** Generating `lighten()`/`darken()` on the fly gives "35
  slightly different blues that all look the same" [2].
- **Method:** pick the base (a shade that works as a button background), then the darkest
  (text) and lightest (tinted background), then fill 700 and 300, then the rest. Trust your
  eyes and tweak, but avoid adding new shades [2].
- **Map each step to a job.** Radix's 12-step scale: 1–2 backgrounds, 3–5 component
  backgrounds (normal/hover/pressed), 6–8 borders (6 for non-interactive, 7 for
  interactive, 8 for strong borders and focus rings), 9–10 solid fills (9 is the most
  saturated), 11–12 text [14].

### Colour skills that matter more than colour theory

- Named colour-theory palettes ("split complementary") don't predict good designs. The real
  skill is making variations of one base colour [7][8].
- **Darker variation:** lower brightness, higher saturation, and nudge the hue toward the
  nearest of red, green or blue. **Lighter variation:** the opposite [7]. Shadows on a real
  wall do this, which is why adding plain black looks dull [7].
- **Design in greyscale first,** then add one colour with a purpose. One hue in several
  strengths is the safest way to look clean [5].
- **Never pure black.** Real dark things are tinted dark greys. Add some of the brand hue to
  every grey: Ian Storm Taylor's Segment greys go from 2% saturation (lightest) to 22%
  (darkest) [17].
- Move colours a little away from pure primaries. Anything "too similar to a highlighter"
  looks cheap [12].
- **Don't put grey text on a coloured background.** Use white at lower opacity, or a darker
  or lighter version of the background's own hue [1].

### OKLCH (use it for building scales)

- `oklch(L C H)`: L is perceived lightness from 0 to 1, C is chroma (in practice below 0.37),
  H is hue angle. Rough hues: red 20, yellow 90, green 140, blue 220, purple 320 [15].
- Why not HSL: its lightness is wrong across hues. At HSL lightness 50, measured lightness
  runs from 33 to 96 [18]. So `darken()` and hue swaps give unpredictable contrast [15][13].
- Hold H, step L, and lower C near the ends, and you get a scale whose lightness steps look
  even. Stripe rebuilt its palette this way (in CIELAB) so every hue has the same contrast
  at the same step [13].
- Hover states in CSS: `oklch(from var(--accent) calc(l - 0.1) c h)`. All modern browsers
  support it [15].
- Evil Martians note that backgrounds at L ≥ 0.87 work with black text. Their changelog
  adds that OKLCH lightness is not a contrast check, so still test contrast (or use APCA)
  [15].
- Very saturated colours outside sRGB (P3) should sit inside `@media (color-gamut: p3)`
  [15]. Small-business sites rarely need them.

### Contrast numbers (WCAG 2.2, level AA)

| What | Minimum |
|---|---|
| Body text, and placeholder and hover text | 4.5:1 [19] |
| Large text: ≥ 24px regular, or ≥ 18.5px bold (18pt / 14pt) | 3:1 [19] |
| UI component edges needed to spot a control, state indicators, focus rings, meaningful graphics | 3:1 against adjacent colours [20] |
| Logos | exempt; brand-guideline colours are **not** exempt [19] |

These are hard thresholds: 4.499 fails [19]. Thin or light fonts render fainter than their
CSS colour, so go above the minimum with them [19]. A button with a readable text label
doesn't need a visible border, but it still needs a focus indicator with enough contrast
[20]. W3C's example input border, #767676 on white, passes [20].

**Shortcuts:** Stripe's scale puts colours at least 5 steps apart for small text and 4 for
icons and large text [13]. Material's HCT: a tone difference of 50 for small elements, 40 for
large ones [18]. Radix: steps 11 and 12 on step 2 are guaranteed APCA Lc 60 and Lc 90 [14].

### Getting the palette from the business's real world

Material You builds a whole theme from one wallpaper photo. It reduces the photo to a few
colours, scores them for colourfulness and how much of the image they cover, drops
near-greys, picks one source colour, and builds five tonal palettes from it [18]. Do the
same by hand for a client:

1. Collect the client's real material: logo, sign, van livery, uniforms, interior photos,
   products, and the street or landscape they work in.
2. Eyedrop 10–20 colours from their **own** photos (not stock). Group similar ones.
3. Choose the **primary** from something they already own: a colour that is distinctive and
   covers real area (the velvet chairs, the van paint), not a tiny detail.
4. Build its scale in OKLCH (hold H, step L). Tint all neutrals with the same hue at very
   low chroma [17].
5. Pick one **accent** from a second real material (brass fittings, hazard tape, lichen on
   stone). Note whether it works as text or only as a fill.
6. Choose **state colours** that can't be confused with the brand. If the brand is red,
   errors also need an icon and text [9].
7. Check every text/background pair against the table above.
8. Location affects the photos and light more than the palette: soft overcast light in
   UK/Irish photos, hard sun in UAE photos. Don't paste clichés (gold-and-black "luxury"
   for Dubai, shamrock green for Ireland) unless the client already uses them.

### Common colour mistakes

Palette-generator colours with no shades [2]; pure #000 text [17]; grey text on colour [1];
too many hues at similar strength, which flattens hierarchy (NN/g: around 2 primary + 2
secondary) [9]; brand colours that fail contrast as text (yellow, light green, brass);
HSL-made shades with uneven contrast [13][15]; colour as the only signal of state or error
[9][30].

---

## 5. Depth, borders and shadows

**Why use depth:** shadows show elevation, and people look at the nearest element first, so
you can use elevation to steer attention [16]. Light comes from above, so tops are lighter
and shadows fall below. Inputs, pressed buttons and checkboxes sit **inset**; buttons, cards,
dropdowns and popups sit **outset** [5]. Today's mostly-flat style keeps a little shadow to
show what can be pressed. Higher surfaces can also just be lighter, with no shadow [5].

**How to make shadows look right:**
- Offset vertically; don't just add big blur or spread [1].
- Use one light source for the whole page, so every shadow has the same x:y ratio (Comeau's
  demo uses y = 2x) [16].
- Higher elements: bigger offset, bigger blur, lower opacity [16].
- Stack 2–5 shadows for softness instead of one big blur [16].
- Tint shadows with the background's hue; transparent black greys out the surface [16].
- Make 3 elevation tokens (small, medium, large) and only use those [16].

**Borders:** use fewer. Try a shadow, two background shades, or more space first [1].
When you need one, use a quiet border for structure (Radix step 6) and a stronger one for
interactive things (steps 7–8) [14]. If a form field's border is the only thing showing
where the field is, it needs 3:1 against the page [20].

**When to avoid depth:**
- Don't elevate everything; then nothing stands out.
- GOV.UK's illustration guidance: flat blocks of colour, no shadows or gradients unless they
  show a real feature or layering [29].
- For a small-business site, keep shadows for things that really float (sticky header,
  menus, dialogs, a booking panel) and for things you can press. Content sections should be
  separated by space and background changes.

A grid of identical rounded cards with the same grey `rgba(0,0,0,.1)` shadow is one of the
AI tells in your anti-slop skill.

---

## 6. Imagery

### What research says people look at

- People study images that carry information (real staff, real products, product details)
  and ignore decorative "feel-good" pictures. In NN/g's eyetracking, a user spent 10% more
  time on the team photos than on the bios, even though the bios took up 316% more space.
  Stock photos of generic people were ignored. "Invest in good photo shoots" [31].
- Stock photos are generic and appear on competitors' sites. People overlook them and don't
  remember them [34]. GOV.UK: use photography for a lifelike view of something real, not to
  suggest an abstract feeling, and "avoid using generic stock photography" [29].
- Show the product or service where it's really used and who it's for [34]. Put each image
  next to the text it supports, on every screen size [34]. A few strong images beat ten
  similar ones [34]. Use high-resolution images [34].
- A large hero image should not bury the main task. Give each element visual weight
  according to how important its goal is [32].

### Photography direction (what to ask the client for or shoot)

From the UAE and CFPB design systems [35][36]:
- Real shoots first, stock only as a fallback. Simple backgrounds, natural light, natural
  colour, white balance corrected only. No colour filters or colour overlays.
- The subject fills about 50% of the frame in the foreground, with natural (lens) blur
  behind. Don't fake the blur.
- Rule of thirds for wide hero images. Single objects on plain backgrounds are centred.
- Team portraits: same location, same time of day, same framing, so they look like a set.
- Natural interaction and body language, not posed. Warm, real atmosphere. Include a range of
  people. Edit only levels, contrast and colour balance.
- Decide what each image is for before choosing it [36]. Each photo adds page weight, so use
  fewer [36].

### Cropping and scale

- Crop to the focal point and remove clutter. Use a small set of aspect ratios (e.g. 1:1,
  3:2, 16:9, 21:9) [35].
- Don't just shrink desktop images for phones. Re-crop: landscape to portrait, zoom in on
  the key detail, or remove images that add nothing. Text that sat over a quiet part of the
  desktop image can end up over a busy part on mobile [33]. Use `<picture>` or `srcset` to
  serve different crops [35].
- Vary image size by importance [23]; keep sizes few for calm [23]. One big image and two
  small ones creates hierarchy; five equal tiles creates none.

### Text on images

Kennedy's reliable methods: darken the whole image with an overlay; put text in a
semi-transparent box; blur the area behind the text; a "floor fade" (transparent to about 20%
black at the bottom); or a scrim (a soft elliptical dark gradient behind the text). With text
straight on the image, the image must be dark and calm, the text white, and you must test
every screen size [6]. UAE system: 30% black overlay on medium-busy images, 60% on very
bright ones; black overlays only; never coloured text on a bright image without an overlay;
better still, put text beside the image [35]. Text and every part of the image behind it
must meet WCAG 1.4.3 (4.5:1 for normal text) at every screen size and zoom level [29].
Avoid putting text inside image files [29][30].

### Alt text

Describe what the image tells the reader in 1–2 sentences. Don't start with "Image of". Use
`alt=""` for decorative images [29].

---

## 7. Common amateur and AI-made mistakes, and fixes

| Mistake | Fix |
|---|---|
| Everything big and bold; hierarchy from size alone | Colour/weight first; ≤3 sizes; ≤2 big elements [1][9] |
| Three equal CTAs | One primary, the others secondary or link-style [1] |
| "Label: value" lists everywhere | Combine them ("3 bedrooms"); make labels quieter [3] |
| Cramped, default-CSS spacing | Double it; use a spacing scale; bigger gaps between groups than within [5][26] |
| Random spacing values (13, 18, 22px) | Fixed non-linear scale with names [26] |
| Borders around everything | Space, background shades, or one subtle shadow [1] |
| Pure black text and flat grey neutrals | Tinted darks and greys [17] |
| Five generator hex codes, shades made with `lighten()` | Full scales set in advance, built in OKLCH [2][15] |
| Grey text on coloured panels | Background-hued text or white at lower opacity [1] |
| Brand colour used as small text and failing 4.5:1 | Use the darker step (e.g. 700) for text, keep the bright one for fills [2][19] |
| Random, inconsistent box shadows | One light source, 3 elevation tokens, tinted, layered [16] |
| 24px icons blown up to 96px as "feature icons" | Keep icons small, put them in a shape, or use a real photo [1] |
| Stock photos of smiling models | Client's own photos; a real shoot; show the actual work [31][34][36] |
| Hero image pushing phone/booking below the fold | Weight by goal; key action visible on first screen [32] |
| Text over a busy photo | Overlay, scrim, floor fade, or text beside the image [6][35] |
| Desktop images shrunk for phones | Re-crop, reorganise or remove [33] |
| Lines 120+ characters wide, centred paragraphs | `max-inline-size: 60ch`; centre only short lines [25][38] |
| Same line height everywhere | Tighter for headings, looser for long lines [4] |
| Framework 3-up card rows on every section | Grid chosen for the content; skinny column or modular zones [27] |
| Decoration for its own sake | "As little design as possible"; "nothing must be arbitrary" (Rams) [37] |

**AI-specific tells** (from your anti-slop-web-design skill, still valid): cream + big serif +
terracotta; near-black + one acid accent; purple/indigo gradients and glass effects;
identical rounded cards with soft grey shadows; an all-caps eyebrow over every heading; one
coloured word in the headline; decorative 01/02/03; vague copy. They all come from the same
root: defaults nobody chose. Rams' principles are a useful test: is it honest, is it built to
last rather than to follow fashion, and is every detail deliberate [37]? The fixes in this
file (real content, a palette from real materials, a grid made for the content, real photos)
are what replace those defaults.

---

## 8. Applying it to small-business sites

These are my suggested starting points, not sourced designs. Replace each one with colours
eyedropped from the client's real photos (section 4). All ratios below were calculated.

### Salon (example: plum-velvet chairs, brass mirrors, pale terrazzo floor)

| Role | Hex | OKLCH | Notes |
|---|---|---|---|
| Ink (text) | #2B1F26 | 0.26 0.022 343 | 14.8:1 on bg |
| Secondary text | #6B5560 | 0.48 0.033 347 | 6.3:1 on bg |
| Background | #FAF6F7 | 0.98 0.004 360 | faint rose tint, not cream |
| Surface | #F1E8EB | 0.94 0.010 355 | panels, price list |
| Primary (velvet) | #8E3B55 | 0.47 0.116 3 | white text 7.2:1 |
| Primary tint | #F4E3E8 | 0.93 0.020 358 | primary text on it 5.9:1 |
| Brass accent | #A57F35 | 0.62 0.102 81 | 3.7:1 on white: large text, rules and icons only |
| Brass dark | #7A5C22 | 0.49 0.084 81 | 6.2:1, safe for small text |

**Layout idea:** an asymmetric hero. On the right, 7 of 12 columns: a tight crop of a stylist
working (hands and hair), bleeding off the right edge. On the left, 5 columns: the name, one
plain sentence, a "Book an appointment" primary button, and the phone number as a link. Show
prices as a typographic menu (service left, price right-aligned) on the surface colour, with
no cards. Stylists as uniform portraits from the same shoot [35]. The one grid break: a real
client quote (with permission) set large in a skinny column [27].

### Garage (example: UK MOT and repairs, blue sign, yellow hazard markings)

| Role | Hex | OKLCH | Notes |
|---|---|---|---|
| Ink | #1B2228 | 0.25 0.015 244 | 14.7:1 on bg |
| Secondary text | #55616B | 0.49 0.022 243 | 5.1:1 even on surface |
| Background | #F3F5F6 | 0.97 0.003 229 | |
| Surface | #E3E8EB | 0.93 0.007 234 | |
| Primary (sign blue) | #1F4E8C | 0.43 0.115 257 | white text 8.3:1 |
| Primary tint | #E1EAF5 | 0.93 0.018 253 | |
| Hazard yellow | #F2C230 | 0.83 0.158 89 | **fill only**: 1.7:1 on white; ink on yellow 9.6:1 |

**Layout idea:** a firm, aligned, almost tabular page, like a job card. Services as rows
that combine label and value, e.g. "MOT test: £54.85, about 45 minutes" [3]. The hero is a real
photo of their bay with a car on the lift: a wide 21:9 crop on desktop, re-cropped to 4:3 on
the mechanic on mobile [33]. A full-width hazard-yellow strip with ink text holds the main
call to action and phone number. Signature element taken from the trade: the "enter your
reg" field styled like a UK number plate.

### Clinic (example: UAE physio clinic, teal uniforms, sandstone building)

| Role | Hex | OKLCH | Notes |
|---|---|---|---|
| Ink | #16302F | 0.29 0.032 192 | 13.4:1 on bg |
| Secondary text | #4F6463 | 0.49 0.025 193 | 6.0:1 on bg |
| Background | #F7FAFA | 0.98 0.003 197 | |
| Surface | #E6F0EF | 0.95 0.011 190 | |
| Primary (uniform teal) | #0F6B68 | 0.48 0.078 191 | white text 6.3:1 |
| Primary tint | #DDEFEE | 0.94 0.019 193 | primary text on it 5.3:1 |
| Sandstone | #E3CFA9 | 0.86 0.055 83 | calm panel fill; ink on it 9.2:1 |

**Layout idea:** calm and mostly symmetric, because symmetry reads as stable and quiet [10].
Booking, phone and WhatsApp reachable in the first view. Real practitioner portraits from one
shoot, plus interior photos of real treatment rooms [31]. Arabic and English: use CSS logical
properties (`margin-inline-start`) so the layout mirrors cleanly for right-to-left [39]. Keep
red only for errors, always with text. Numbered steps are fine for "your first visit"
because that is a real sequence, not decoration.

### Landscaper (example: Irish or Canadian garden builder, moss, limestone, timber)

| Role | Hex | OKLCH | Notes |
|---|---|---|---|
| Ink | #1F2A1E | 0.27 0.027 143 | 13.4:1 on bg |
| Secondary text | #59614F | 0.48 0.030 127 | 5.8:1 on bg |
| Background (limestone) | #F1F3EF | 0.96 0.006 129 | cool stone, not cream |
| Surface | #E5E6DB | 0.92 0.015 111 | |
| Primary (moss) | #2F5130 | 0.40 0.068 145 | white text 9.0:1 |
| Primary tint | #E2EBDD | 0.93 0.021 134 | |
| Lichen accent | #C8D36B | 0.84 0.129 114 | fill or text on moss (5.6:1); ink on lichen 9.2:1; never as text on white (1.6:1) |

**Layout idea:** editorial and photo-led. Here the photos are the product, so big images are
justified [31][32]. Use a modular grid of project photos with zones of different sizes
(Avaunt style) [27]: one lead project spans two rows and bleeds into the margin, the rest
stay in their modules. Captions beside the images with place, season and what was built
[28]. Before/after pairs at the same crop. Keep the "Get a quote" form short and close to the
work it relates to [11][34].

### A starter token sketch (any of the four)

```css
:root {
  --space-2xs: 4px; --space-xs: 8px; --space-s: 16px;
  --space-m: 32px;  --space-l: 64px; --space-xl: 96px;
  --measure: 60ch;
  --primary: oklch(0.47 0.116 3);          /* swap per client */
  --primary-hover: oklch(from var(--primary) calc(l - 0.06) c h);
  --shadow-color: 350deg 20% 40%;          /* tinted, per Comeau */
  --elev-1: 0 1px 1px hsl(var(--shadow-color) / .25), 0 2px 4px hsl(var(--shadow-color) / .15);
}
p, li, figcaption { max-inline-size: var(--measure); }
```

Before showing any page: squint test, greyscale test (is the hierarchy still clear without
colour? [5]), contrast check of every pair, and a look at 1440 / 768 / 390px widths.

---

## 9. Sources

Every source was read in full with web_extract, not from search snippets. Dates are as
shown on the page; "c." means approximate; "timeless" means foundational material.

## Sources

1. [7 Practical Tips for Cheating at Design — Adam Wathan & Steve Schoger (Refactoring UI), c. 2018](https://medium.com/refactoring-ui/7-practical-tips-for-cheating-at-design-40c736799886)
2. [Building Your Color Palette (Refactoring UI book preview) — Wathan & Schoger, c. 2018](https://www.refactoringui.com/previews/building-your-color-palette)
3. [Labels are a last resort (Refactoring UI book preview) — Wathan & Schoger, c. 2018](https://www.refactoringui.com/previews/labels-are-a-last-resort)
4. [Line-height is proportional (Refactoring UI book preview) — Wathan & Schoger, c. 2018](https://www.refactoringui.com/previews/line-height-is-proportional)
5. [7 Rules for Creating Gorgeous UI, Part 1 — Erik D. Kennedy, updated 15 Jun 2024](https://www.learnui.design/blog/7-rules-for-creating-gorgeous-ui-part-1.html)
6. [7 Rules for Creating Gorgeous UI, Part 2 — Erik D. Kennedy, updated 15 Jun 2024](https://www.learnui.design/blog/7-rules-for-creating-gorgeous-ui-part-2.html)
7. [Color in UI Design: A (Practical) Framework — Erik D. Kennedy, updated 15 Jun 2024](https://www.learnui.design/blog/color-in-ui-design-a-practical-framework.html)
8. [Why Beginning Designers Don't Need to Learn Grids, Type Scales, or Color Theory — Erik D. Kennedy, 17 Dec 2018](https://learnui.design/blog/why-beginning-designers-dont-need-grids-type-scales-color-theory.html)
9. [Visual Hierarchy in UX: Definition — Kelley Gordon (NN/g), 17 Jan 2021, updated 30 Jan 2024](https://www.nngroup.com/articles/visual-hierarchy-ux-definition)
10. [5 Principles of Visual Design in UX — Kelley Gordon (NN/g), 1 Mar 2020, updated 1 Sep 2026](https://www.nngroup.com/articles/principles-visual-design)
11. [Proximity Principle in Visual Design — Aurora Harley (NN/g), 2 Aug 2020](https://www.nngroup.com/articles/gestalt-proximity)
12. [Why Does a Design Look Good? — Kelley Gordon & Sarah Gibbons (NN/g), 7 Mar 2021](https://www.nngroup.com/articles/why-does-design-look-good)
13. [Designing accessible color systems — Daryl Koopersmith & Wilson Miner (Stripe), 15 Oct 2019](https://stripe.com/blog/accessible-color-systems)
14. [Radix Colors: Understanding the scale — Radix/WorkOS design-system docs, current (undated)](https://www.radix-ui.com/colors/docs/palette-composition/understanding-the-scale)
15. [OKLCH in CSS: why we moved from RGB and HSL — Andrey Sitnik & Travis Turner (Evil Martians), first pub. 2022, page dated 17 Sep 2025](https://evilmartians.com/chronicles/oklch-in-css-why-quit-rgb-hsl)
16. [Designing Beautiful Shadows in CSS — Josh W. Comeau, 13 Sep 2021, updated 27 Apr 2026](https://www.joshwcomeau.com/css/designing-shadows)
17. [Never Use Black — Ian Storm Taylor, 7 Aug 2012](https://ianstormtaylor.com/design-tip-never-use-black)
18. [The Science of Color & Design (Material Design 3) — James O'Leary (Google), 17 Feb 2022](https://m3.material.io/blog/science-of-color-design)
19. [Understanding SC 1.4.3 Contrast (Minimum), WCAG 2.2 — W3C WAI, current](https://www.w3.org/WAI/WCAG22/Understanding/contrast-minimum.html)
20. [Understanding SC 1.4.11 Non-text Contrast, WCAG 2.2 — W3C WAI, current](https://www.w3.org/WAI/WCAG22/Understanding/non-text-contrast.html)
21. [Five simple steps to designing grid systems (Preface + Parts 1-5) — Mark Boulton, Jun-Dec 2005](https://markboulton.co.uk/journal/five-simple-steps-to-designing-grid-systems-preface)
22. [Five simple steps to designing grid systems, Part 2: ratios and asymmetric grids — Mark Boulton, 16 Jul 2005](https://markboulton.co.uk/journal/five-simple-steps-to-designing-grid-systems-part-2)
23. [Grid and Design Philosophy — Josef Müller-Brockmann (excerpt from Grid Systems in Graphic Design, 1981)](https://www.neugraphic.com/muller-brockmann/muller-brockmann-text2.html)
24. [Every Layout: Modular scale — Heydon Pickering & Andy Bell, 2019-ongoing](https://every-layout.dev/rudiments/modular-scale)
25. [Every Layout: Axioms (measure) — Heydon Pickering & Andy Bell, 2019-ongoing](https://every-layout.dev/rudiments/axioms)
26. [Space in Design Systems — Nathan Curtis (EightShapes), 25 Sep 2016](https://medium.com/eightshapes-llc/space-in-design-systems-188bcbae0d62)
27. [Inspired Design Decisions: Avaunt Magazine (skinny columns, modular grids) — Andy Clarke (Smashing Magazine), Jun 2019](https://www.smashingmagazine.com/2019/06/inspired-design-decisions-avaunt-magazine)
28. [Art Directing Web Design (Direction 16 keynote summary) — Andy Clarke / Web Directions, talk 2016, summary 2017](https://webdirections.org/blog/direction-16-art-directing-web-design-andy-clarke)
29. [Images — GOV.UK Design System (GDS), updated Mar 2023](https://design-system.service.gov.uk/styles/images)
30. [Content design: Images — GOV.UK (GDS), current](https://www.gov.uk/guidance/content-design/images)
31. [Photos as Web Content — Jakob Nielsen (NN/g), 31 Oct 2010, reviewed 13 Aug 2026](https://www.nngroup.com/articles/photos-as-web-content)
32. [Image-Focused Design: Is Bigger Better? — Kathryn Whitenton (NN/g), 28 Sep 2014](https://www.nngroup.com/articles/image-focused-design)
33. [Big Pictures on Small Screens: Remove, Resize or Reorganize — Amy Schade (NN/g), 21 May 2017](https://www.nngroup.com/articles/big-pictures-small-screens)
34. [7 Tips for Memorable and Easy-to-Understand Imagery — Sara Paul (NN/g), 3 May 2024](https://www.nngroup.com/articles/7-tips-memorable-imagery)
35. [Imagery guideline — UAE Design System 2.0 (TDRA), current](https://designsystem.gov.ae/guidelines/imagery)
36. [Photography — CFPB Design System (US Consumer Financial Protection Bureau), edited 14 Oct 2026](https://cfpb.github.io/design-system/foundation/photography)
37. [The power of good design: Ten principles — Dieter Rams (via Vitsoe), principles late 1970s, timeless](https://www.vitsoe.com/gb/about/good-design)
38. [Practical Typography: Summary of key rules — Matthew Butterick, ongoing web book, timeless](https://practicaltypography.com/summary-of-key-rules.html)
39. [Spacing in CSS — Ahmad Shadeed, 19 Apr 2020](https://ishadeed.com/article/spacing-in-css)
