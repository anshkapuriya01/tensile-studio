# 03 — UX & Usability Fundamentals (incl. Accessibility)

Practical notes for redesigning small local-business sites (salons, garages, clinics, landscapers, cleaners) in the UK, Ireland, UAE, USA and Canada. Written October 2026 from primary sources only: research organisations (NN/g, WebAIM), government design teams (GDS / GOV.UK), standards bodies (W3C WAI), free courses (web.dev) and practitioners' own writing (Luke Wroblewski, Steven Hoober, Steve Krug, Jon Yablonski). Numbers in square brackets point to the Sources list at the end. Anything marked *(my synthesis)* is my own application to small-business sites, not a claim made by a source.

**The short version.** People don't read websites. They scan, and they decide within about 10 seconds whether to stay.[5] Most attention goes to the top of the page.[6] So the top of every page must say plainly, in the customer's own words, what the business does, where, and how to book or call.[8][7] Stick to familiar conventions and keep navigation visible.[45][10] Make tap targets big, and keep forms short with visible labels and helpful errors.[12][15][24] Meet the WCAG 2.2 AA basics: 95.9% of popular home pages fail them, so this alone sets a site apart.[44]

---

## 1. The core usability heuristics, applied to small-business sites

Nielsen's 10 heuristics (1990–94, unchanged since 1994) are broad rules of thumb, not detailed guidelines.[1]

| # | Heuristic | What it means on a salon / garage / clinic / cleaner site |
|---|---|---|
| 1 | **Visibility of system status.** Keep users informed with quick feedback.[1] | Highlight the current page in the nav.[9] The submit button changes to "Sending…" and a confirmation page follows. Booking steps say "Step 2 of 3". Hours show "Open today until 6pm". Respond within ~400 ms or show progress.[49] |
| 2 | **Match the real world.** Use the user's words and natural order.[1] | "Book an MOT", "Boiler repair", "Ladies' cut & blow-dry", not "Solutions". Use the local word: postcode (UK), Eircode (IE), ZIP (US), postal code (CA). Many UAE addresses have no postcode, so don't require one *(my synthesis)*. Prices in local currency. |
| 3 | **User control and freedom.** Give clear "emergency exits".[1] | A Back link on every booking step, and the browser Back still works.[23] Menus and modals close easily. Bookings can be cancelled or rescheduled. No entry pop-ups.[8] |
| 4 | **Consistency and standards.** Users spend most of their time on *other* sites (Jakob's Law).[1][45] | Logo top-left links home. Nav in the header. The same CTA wording everywhere ("Book a visit", not "Book" here and "Schedule" there). Contact help in the same place on every page (WCAG 3.2.6).[32] |
| 5 | **Error prevention.** Use constraints and good defaults.[1] | Date pickers block closed days. Phone fields accept spaces, brackets and +44.[26] No "Clear form" button.[15] Ask for confirmation before cancelling an appointment. |
| 6 | **Recognition rather than recall.** Keep options visible.[1] | Visible labels, not placeholders.[16] Visible desktop nav.[9] A booking summary ("Gel nails · Sat 14 Nov · 10:30 · Priya") stays on screen while details are entered. |
| 7 | **Flexibility and efficiency.** Offer accelerators.[1] | Several routes: tap-to-call, WhatsApp, short form, online booking. Autofill works through correct `autocomplete` values.[42] A "Book again" option for regulars. |
| 8 | **Aesthetic and minimalist design.** Every extra element competes with the important ones.[1] | One primary CTA per screen. Cut the welcome blurb ("happy talk").[54][8] Real photos of work and team, not generic stock.[7][8] |
| 9 | **Recognise, diagnose, recover from errors.** Plain language, precise, constructive.[1] | "Enter a UK mobile number, like 07700 900982", not "Invalid input". Keep what the user typed.[17][24] |
| 10 | **Help and documentation.** Task-focused, in context.[1] | FAQs on price ranges, parking, duration, what to bring and cancellation. Hints sit next to the field that needs them. Krug says help should be brief, timely and unavoidable.[53] |

**Laws worth carrying around** (Jon Yablonski, Laws of UX):
- **Jakob's Law:** reuse existing mental models.[45]
- **Fitts's Law:** time to hit a target depends on its distance and size, so make key targets big and near the user's attention.[46]
- **Hick's Law:** more choices means slower decisions. Highlight a recommended option, but "be careful not to simplify to the point of abstraction".[47]
- **Miller's Law:** chunk content. Don't use the "magic number seven" to justify arbitrary limits.[48]
- **Aesthetic–usability effect:** attractive designs feel easier and earn forgiveness, but they can mask real problems in testing.[50]
- **Von Restorff effect:** make the one key action distinctive, with restraint, so it isn't mistaken for an ad.[51]
- **Goal-gradient effect:** people speed up near the finish, so show progress in multi-step booking.[52]

---

## 2. How people actually read and scan pages

**What the research says**
- People rarely read online; they scan. This has held across NN/g eyetracking studies from 2006 to 2019 (500+ participants, 750+ hours).[3]
- **F-pattern:** on unformatted text, people read across the top, then a shorter line, then down the left edge. First lines and first words get the most attention. It happens on mobile too, and is mirrored in Arabic (relevant for UAE clients).[2]
- Other patterns include **layer-cake** (headings only) and **spotted** (hunting for a phone number, price or address).[2] **Lawn-mower** (row by row) is the pattern for card grids and zig-zag layouts.[3] **Commitment** (reading everything) is rare.[2]
- The F-pattern is bad for business. It happens when text lacks formatting cues, and then content on the right gets missed.[2]
- **Attention is top-heavy.** About 57% of viewing time is above the fold, 74% within the first two screens, and over 42% in the top 20% of the page.[6]
- **The first 10 seconds decide** whether someone stays. Pages that survive about 30 seconds tend to keep people much longer.[5] Visitors have time to read only about a quarter of the text.[5]
- **Writing style changes outcomes.** Compared with promotional copy, concise text scored 58% better on usability, scannable 47%, objective 27%, and all three combined 124%.[4]
- Krug's three "facts of life": we scan, we satisfice (take the first reasonable option), and we muddle through.[54]

**Layout implications**
- The first screen answers four questions: what is this, where does it operate, why choose it, how do I book or call. Use a tagline that says what you do, not "Welcome to…".[8]
- Lead with words, not just a giant image. Picture-only heroes give weak information scent, and visitors from search leave.[7]
- Avoid "false floors" that look finished at the fold. Lead people down the page.[8]
- Krug's "Billboard Design 101": clear visual hierarchy, conventions, clearly defined areas, obviously clickable things, low noise.[54]
- Group related chunks with borders or background panels. Use bullets, bold key terms and numbered steps.[2]
- Keep key information out of right-hand columns, which read as ads.[7]
- No animation on the logo, tagline or headline. No autoplay video, and no pop-ups except legally required consent.[8]

**Copy implications**
- Put the most important point in the first two paragraphs. Front-load headings and links so the first two words carry the meaning.[2]
- Use facts instead of adjectives. "Gas Safe registered, 4.9★ from 312 Google reviews, same-week visits" beats "passionate about excellence". Users detest marketese.[4]

---

## 3. Navigation and information architecture for 5–10 page sites

**Default structure** *(my synthesis; adapt per client)*: Home · Services (one page per main service if it should rank in search) · Prices · About/Team · Reviews or Gallery · Areas covered/Location · FAQ · Contact/Book. Put name, address, phone and hours in the footer of every page.

**Rules from the research**
- **Keep navigation visible on larger screens.** In NN/g's study, hidden (hamburger) navigation cut content discoverability by more than 20%.[10] Desktop users were at least 39% slower, and tasks felt 21% harder.[10] NN/g calls the hamburger "a necessary evil on smaller screens", not something for desktop.[9]
- **On mobile, use combo navigation.** Keep the top 1–3 items visible ("Call", "Book", a key service) and put the rest in the menu. Hidden-only navigation was 15% slower than combo on phones.[10] Wroblewski documents engagement falling when sections moved behind a menu, and rising when they returned to a visible tab bar.[20]
- **Use expected locations:** primary nav in the header, utility nav above it, footer menu at the bottom.[9]
- **Show where the user is.** Missing current-location cues is "probably the single most common mistake" NN/g sees on menus.[9] Many visitors land on inner pages from Google, so every service page must orient them.[9]
- **Labels:** use the customer's words, be specific, front-load, and left-align vertical menus. No invented names.[9]
- **Submenus:** open on click/tap, not hover (touch and keyboard users can't hover). Mark them with a caret. Avoid multi-level cascades.[9]
- **Avoid gimmicky navigation.** Keep menu items tappable and high-contrast, never laid over a busy carousel.[9]
- **Link home twice:** logo plus an explicit "Home" link, because the homepage is a "safe harbor" for lost users.[8]
- **Information scent:** "Learn more", "Click here" and "Explore" don't say where they lead. "See boiler service prices" does.[7][8]
- **Clicks vs certainty:** "It doesn't matter how many times I have to click, as long as each click is a mindless, unambiguous choice". Krug's rule of thumb is that three mindless clicks equal one that needs thought.[53]
- **Krug's trunk test** *(from secondary summaries of Ch. 6; not verified against the book)*: dropped on any inner page, a visitor should instantly know the site, the page, the major sections, the options at this level, where they are, and how to search. On small sites, swap "search" for "how to contact/book".
- **Sticky headers:** small, opaque and high-contrast. On touch, 1 cm targets and ~16pt text.[11] Partially persistent headers (reappearing on scroll up, with a 300–400 ms slide) work "moderately well".[11] Only add one if users need it on every page.[11]

---

## 4. Mobile UX specifics

**How people hold phones** (Hoober: 1,300+ street observations in several countries, plus 651 in schools, offices and homes)[13]
- 75% tap with one thumb, but fewer than half hold the phone one-handed. 36% cradle it in two hands, and 10% hold it in one hand and tap with the other.[13]
- 41% use both hands and both thumbs when typing. Grips shift constantly, so don't design for one grip.[14]

**"Thumb zones": the nuance**
- Hoober calls the popular thumb-sweep chart "well-known, but incorrect". In the field, the top-corner Back button is often the most-used control.[13]
- People prefer to **look at and tap the centre**, scrolling content there. Key actions go in the middle half to two-thirds of the screen, secondary actions along the top and bottom edges, and tertiary ones in menus.[13][14]
- Accuracy drops at the edges. Targets can be ~**7 mm in the centre but need ~12 mm in the corners**, sized to contain 95% of real taps.[13]
- Pad the bottom of long pages and forms so the last item can scroll to mid-screen. Keep dangerous actions away from common ones.[14][13]

**Tap-target sizes**

| Source | Minimum | Notes |
|---|---|---|
| NN/g | **1 cm × 1 cm** | Fingertips are 1.6–2 cm wide and the thumb's contact area is ~2.5 cm.[12] |
| Hoober | **7 mm centre / ~12 mm corners** | 95% of observed taps.[13] |
| WCAG 2.2 **2.5.8 (AA)** | **24 × 24 CSS px** | Or spaced so a 24 px circle round each target doesn't overlap another. Inline text links exempt.[33] |
| WCAG **2.5.5 (AAA)** | **44 × 44 CSS px** | Good target for key controls.[34] |

*Conversion (my calculation; check on devices):* a typical modern phone is ~390 CSS px across a ~64 mm wide screen, so 1 CSS px ≈ 0.16 mm. That makes 44 px ≈ 7 mm and 1 cm ≈ 60 px. **Working rule:** nothing interactive under 44 × 44 px, at least 8 px between targets, and primary CTAs and sticky call/book bars 48–60 px tall. Hoober advises specifying in physical sizes and allowing ±20% device variation.[13]
- Size first, then spacing: spacing can't rescue tiny targets.[12] Make targets bigger for primary CTAs, people on the move, and older users.[12]
- Fingers hide what they tap, so leave room for the tapped state to show.[14]

**Sticky call/book bars** *(my synthesis)*
- A slim bottom bar with 1–2 actions suits phone-first local services. Keep the content-to-chrome ratio high.[11]
- It must not cover focused elements. WCAG 2.2's *Focus Not Obscured* (2.4.11, AA) uses exactly this sticky-footer case as its failure example.[32] Add bottom padding equal to the bar height.
- The bottom edge is less accurate, so make the bar taller, not thinner.[13]

**Tap-to-call**
- On phones, a visible, tappable number is a core action for local services *(my synthesis)*. Write it in a familiar spaced format (020 7946 0000).[28] Give opening hours with exceptions ("Monday to Friday, 9am to 5pm, closed bank holidays").[28]
- GOV.UK warns that `tel:` links on devices that can't call may trigger confusing setup flows.[26] So: a big call button on mobile, plain copyable text on desktop.
- State response times per channel (email, WhatsApp, form) so people can choose.[28]

**Maps and location**
- Map pins on touchscreens are tiny and crowded. NN/g suggests **list view as the default**, with the map secondary.[12]
- WCAG exempts map pins from target size as "essential", but encourages alternatives.[33] The A11Y Project asks for a text alternative for maps.[37]
- *(My synthesis)* For a single location: address as text, a big "Get directions" button opening the native maps app, plus parking and access notes. Any embedded map is optional. A static image linking out avoids slow third-party loads.

**Other mobile rules**
- Mobile first means the small screen forces you to prioritise key tasks.[21] "Mobile-first should not equal mobile-only."[10]
- Reflow at **320 CSS px** with no two-way scrolling (WCAG 1.4.10).[35] Support any orientation, never disable zoom, and make sure text works at **200%**.[37]
- On mobile, context gets scrolled past, so link labels must make sense on their own.[7]

---

## 5. Forms and booking flows

**Why it matters:** in a CHI study cited by NN/g, forms that followed basic guidelines were submitted error-free first time 78% of the time, against 42% for forms that broke them.[15]

**Structure**
- **Keep it short.** Cut fields you can derive, collect later or drop. Every cut raises conversion.[15] Know why you ask each question.[23]
- **Single column** in a logical, real-world order. Short related fields (city and postcode) may share a row.[15]
- **One question per page** is GOV.UK's starting point for longer flows.[23] A 3–5 field enquiry form can stay on one page *(my synthesis)*.
- **Back link** at the top of each step, without breaking the browser's Back button.[23]
- **Never ask twice.** Pre-fill, or offer earlier answers to select (WCAG 2.2, 3.3.7 Redundant Entry).[32][23]
- **Progress:** showing it motivates (goal-gradient), but GOV.UK adds progress indicators only when research shows they help.[52][23]

**Labels, hints and inputs**
- **Labels go above fields.** They are fastest for familiar data (one fixation takes in label and field), and they suit mobile.[18]
- **No placeholder-as-label.** Placeholders disappear, strain memory, prevent checking, have poor contrast and look like pre-filled data. Essential hints go outside the field.[16]
- **Mark optional fields "(optional)", never required ones with asterisks.**[23] Keep optional fields to one or two.[15]
- **Match the field to the input.** Radios beat a dropdown for 2–3 options, and field width should suit the expected answer.[15] Use `type="tel"`/`type="email"` for the right keyboard,[43] plus `autocomplete` (`name`, `email`, `tel`, `postal-code`) for autofill.[42] WCAG 1.3.5 requires the latter.[26]
- **Phone fields** accept spaces, hyphens, brackets and country codes. No input masks, and don't reformat the number back at the user. Say why you need it and offer another contact route.[26]
- **Be forgiving.** Accept postcodes with or without spaces and names with apostrophes or accents. Strip stray spaces and punctuation rather than rejecting.[25] State any format rules up front.[15]
- **No Reset/Clear buttons.**[15] Offer "I'm not sure" where it's a valid answer.[23]

**When to validate: the sources disagree, so choose deliberately**
- Wroblewski's 2009 test (22 users, six variants): inline validation gave +22% success, −22% errors, +31% satisfaction, −42% completion time and −47% eye fixations.[19] Validating **after** a field (on blur) was 7–10 s faster than validating while typing. "Before and while" was worst.[19]
- GOV.UK: don't validate on blur. Validate on submit, and add live validation only if research shows a need, because it is hard to make accessible and troubles slow typists.[25]
- NN/g: premature errors are "a hostile pattern". Reserve live validation for error-prone fields.[17]
- **My default:** validate on submit. Optionally validate on blur, but only for error-prone fields (email, phone), only once something is typed, and never while typing *(my synthesis)*.

**How to show errors**
- On submit: an **error summary at the top** linking to each field, keyboard focus moved to it, and "Error: " added to the page `<title>`.[25][37]
- Each message sits **next to its field**, in red with a red border, plus text and weight, never colour alone.[24][15] Tie it to the input programmatically (`aria-describedby`).[37]
- **Keep everything the user typed**, including wrong answers.[24][17]
- **Wording:** say what happened and how to fix it, reusing the label's words ("What is your phone number?" → "Enter your phone number"). Be specific, for example "Date you started the course must be after 31 August 2017". Avoid "please", "sorry", "invalid", "oops", "forbidden" and error codes.[24] Never blame the user.[17]
- Don't use field errors for problems users can't fix, such as no availability or being outside the service area. Show a page explaining it and offering next steps.[24]
- Always validate on the server too, because client-side scripts can fail.[25]

**Confirmation**
- Include a reference number, **what happens next and when**, contact details, useful next links, and a way to keep a record. Some users bookmark it as a receipt.[27]
- *(My synthesis)* For bookings, repeat service, date, time, staff member, address, price or deposit, and the cancellation policy. Offer "add to calendar" and send the same by email or SMS.

**Accounts:** don't force memorising or puzzles to log in. Allow password managers and paste, or magic links (WCAG 2.2, 3.3.8).[32]

---

## 6. Accessibility essentials with concrete numbers

**Why bother:** "Accessible design is good design… The people who most need our services are often the people who find them hardest to use."[22] In February 2026, 95.9% of the top million home pages had detectable WCAG A/AA failures, averaging 56.1 errors per page.[44] Six error types account for 96% of them.[44]

| Most common failure (WebAIM 2026) | % of home pages |
|---|---|
| Low-contrast text | 83.9% |
| Missing image alt text | 53.1% |
| Missing form labels | 51% |
| Empty links | 46.3% |
| Empty buttons | 30.6% |
| Missing page language | 13.5% |

On top of that, 18.1% of pages have more than one `<h1>` and 41.8% skip heading levels. 45% of images missing alt are *linked* images, which leaves links with no name.[44]

**Contrast**
- Normal text **4.5:1**. Large text (≥ 24 px, or ≥ 18.5 px bold) **3:1**. Logos and pure decoration are exempt.[38]
- Icons, input borders, focus indicators and meaningful graphics **3:1** against adjacent colours (WCAG 1.4.11).[36]
- Check text over images or video. Default placeholder grey usually fails.[37][16]
- Never use colour alone: underline body links, and give errors text as well as red. Viewing in greyscale is a quick test.[38][37]

**Keyboard and focus**
- Everything works by keyboard. Focus order matches visual order. No positive `tabindex`.[39]
- **Never** `outline: none` without a strong replacement.[39] A good target is the AAA *Focus Appearance* criterion: an indicator at least as large as a 2 px perimeter, with 3:1 change in contrast.[32]
- Sticky headers and footers must not hide focus (2.4.11, AA).[32]
- Add a "Skip to main content" link that appears on focus. Hidden menus and closed modals must not take focus.[39][37]

**Images and alt text**
- Informative images: describe the meaning in context ("Balayage on shoulder-length dark hair, finished in soft waves").[41]
- Decorative images: `alt=""`, never a missing alt.[41]
- Functional images (logo link, icon button): describe the action or destination.[41]
- Text inside an image goes in the alt. Maps and charts need a longer alternative.[37]
- Avoid filler such as "image", file names, or text repeated from nearby.[44]

**Structure**
- One `<h1>` stating the page's purpose (not the site name), with no skipped heading levels.[37]
- Use real lists, landmarks (`header`, `nav`, `main`, `footer`), a unique `<title>` and a `lang` attribute.[37]
- `<button>` for actions, `<a href>` for navigation. Every link and button has a unique descriptive name. Every input has a `<label>`, with `fieldset`/`legend` for groups.[37]

**Motion**
- Respect `prefers-reduced-motion`. Default to less motion where it isn't essential.[40]
- Anything moving or auto-updating for more than **5 seconds** needs pause, stop or hide, which covers background video and auto-advancing carousels.[40][8]
- Nothing flashes more than **3 times per second**.[40]
- By age 40, over 35% of adults have had vestibular dysfunction.[40] Parallax and scroll-jacking can trigger it.[8]

**Reading and cognition**
- Plain language at about an 8th-grade reading level, left-aligned (no centred or justified paragraphs).[37]
- No `autofocus`. No unannounced new-tab links. Avoid or allow extension of timeouts.[37]
- Other WCAG 2.2 additions: *Dragging Movements* (AA) needs a non-drag alternative, for example on before/after sliders. *Consistent Help* (A), *Redundant Entry* (A) and *Accessible Authentication* (AA) also apply.[32]

---

## 7. UX writing and microcopy basics

- **Aim to be "boring":** "If people do not notice your copy, you're probably doing it right."[29] Approachable, not overly familiar, and no jokey error messages.[29][17]
- **Short and direct.** One idea per sentence, paragraphs of five sentences or fewer, and split sentences over 25 words.[30] Drop needless words: "Total cost", not "This is the total cost".[29] Krug: "Get rid of half the words on each page, then get rid of half of what's left."[54]
- **Plain words, active voice.** "Buy" not "purchase", "help" not "assist".[30] In England, 1 in 6 adults have very poor literacy, and 80% of people prefer plain English. Specialists prefer it even more.[30]
- **Contractions:** positive ones ("you'll") are fine. Avoid negative ones ("can't", "don't"), which some readers misread.[30]
- **Use customers' vocabulary.** Check what they search for ("lorry" vs "heavy goods vehicle").[30]
- **Facts over hype:** objective copy measurably beats promotional copy.[4] "Happy talk must die."[54]
- **Buttons and links:** start with a verb and name the outcome ("Book a free quote", "Call 020 7946 0000", "See prices"). Avoid "Submit", "Click here" and "Learn more".[7][31] Link text should be front-loaded and unique per destination. Say when a link leaves the site.[31]
- **Instructions must not rely on position or colour** ("click the green button", "the menu on the left").[29]
- **Sentence case** everywhere. The business is "we" and the customer is "you".[29]
- **Headings describe what follows**, so a scan of headings alone tells the story.[29][2]
- **Error wording:** use instructions for empty fields ("Enter your name") and descriptions for other problems ("Name must be 35 characters or less"), consistently.[24]
- **Contact copy:** hours with exceptions, response times per channel, and any call charges.[28]
- **Confirmation copy:** "Booking confirmed" plus details and what happens next, rather than a bare "Thank you for your submission!".[29][27]

---

## 8. Heuristic review checklist (for any prospect's site or our own designs)

Score each item **Pass / Partial / Fail** on a real phone (~390 px) and on desktop. Use a keyboard, a contrast checker, and WAVE or axe as a first pass. Automated tools catch only part of the problems.[44]

**A. First impression (10-second test)**
1. A stranger can say what the business does, where, and for whom within 10 seconds, from a tagline that says what you do, not "Welcome".[5][8]
2. The primary action (Call / Book / Quote) is visible on the first mobile screen.[6][8]
3. The hero carries informative text, not just an image.[7]
4. Proof sits near the top: ratings, accreditations, real work photos.[4][8]
5. There is no entry pop-up, autoplay video, or unpausable carousel.[8][40]
6. The logo is top-left and links home, and there is also a Home link.[8]
7. The logo, headline and tagline are not animated.[8]

**B. Navigation and IA**
8. The desktop nav is fully visible (no hamburger).[9][10]
9. Mobile keeps the 1–3 key actions outside the menu.[10][20]
10. The current page is indicated.[9]
11. Labels are customer words, specific and front-loaded.[9][7]
12. Submenus open on click/tap, carry a caret, and have one level only.[9]
13. Trunk test: on a random inner page you can tell the site, page, sections, location and how to contact (Krug).
14. Phone, address and hours appear in every footer, and help sits in a consistent place.[32][28]
15. Every service page works as a Google landing page: clear H1, what, where, price guide, CTA.[9][2]

**C. Content**
16. The key point comes in the first two paragraphs, under front-loaded headings, with no walls of text.[2]
17. Bullets, bold key terms, paragraphs of five sentences or fewer, and sentences of 25 words or fewer.[2][30]
18. Copy is factual, not promotional.[4]
19. No "Learn more", "Click here" or "Submit". Every label names its outcome.[7][31]
20. Prices or ranges, service areas and turnaround times are stated plainly *(my synthesis)*.

**D. Mobile**
21. Targets are at least 44 × 44 px (never under 24 × 24), and primary CTAs are 48–60 px tall and spaced apart.[33][34][12]
22. The phone number is tap-to-call on mobile and readable text on desktop.[26]
23. Any sticky bar or header is slim and opaque, and never hides focus or content.[11][32]
24. No horizontal scrolling at 320 px. Zoom is allowed, and the layout survives 200% text.[35][37]
25. Location has text plus "Get directions", not just a tiny-pin map.[12][37]
26. There is bottom padding, so the last content can reach mid-screen.[14]

**E. Forms and booking**
27. Only necessary fields are asked for. Count them and challenge each one.[15][23]
28. Single column with visible top labels, and no placeholder-as-label.[15][16][18]
29. Optional fields say "(optional)", with no asterisks.[23]
30. `type` and `autocomplete` are set for name, email, tel and postcode.[42][43]
31. Phone and postcode fields accept common formats, with no input masks.[25][26]
32. Errors appear on submit (or blur), never while typing. They show as a summary plus inline, specific, not colour-only, with input kept.[19][24][25]
33. Multi-step flows have a Back link, a working browser Back, no repeated questions, and progress shown.[23][32]
34. The confirmation page has a reference, what happens next and when, contact details and a way to save it.[27]
35. Feedback after submit is immediate (button state, then confirmation).[1][49]

**F. Accessibility**
36. Body text is at least 4.5:1, and large text, icons and input borders at least 3:1, including over images.[38][36]
37. Colour is never the only signal.[37][38]
38. Everything is reachable by Tab, with a visible focus ring, logical order and a skip link.[39][37]
39. Alt text: meaningful for informative images, empty for decorative ones, and icon controls have names.[41][44]
40. One H1, no skipped levels, landmarks, a unique `<title>`, and `lang` set.[37][44]
41. `prefers-reduced-motion` is honoured, nothing moves for more than 5 s without pause, and nothing flashes.[40][37]
42. Every input has a `<label>`, and there are no empty links or buttons.[44][37]

**G. Consistency and trust**
43. CTA wording, button styles and contact position are identical on every page.[1][9]
44. Patterns are conventional, with no novelty scroll effects or unusual navigation.[45][9][8]
45. The 404 page explains the problem in plain words and links to home, services and contact.[17]
46. Pages are fast on mobile. NN/g cites Google data that bounce probability rises 32% as load time goes from 1 s to 3 s.[8]

**Reporting:** for each Fail, record where (screenshot), which heuristic, the business cost (lost calls or abandoned forms) and the fix. Rank by severity: blocks a booking or call > causes errors > slows people down > cosmetic.

---

## 9. Sources

All sources below were read in full (web extraction or curl) unless noted. Dates are as shown on each page. "Living" means maintained guidance with no single date, read October 2026. Krug's book is paywalled and was not read in full. His ideas here come from the publisher's free sample pages [53] and a university course summary [54]. The trunk test is from secondary summaries of Chapter 6.

### Sources

[1] https://www.nngroup.com/articles/ten-usability-heuristics — Jakob Nielsen (NN/g) — 10 Usability Heuristics for User Interface Design (1994; updated 2020; reviewed Jan 2024)

[2] https://www.nngroup.com/articles/f-shaped-pattern-reading-web-content — Kara Pernice (NN/g) — F-Shaped Pattern of Reading on the Web: Misunderstood, But Still Relevant (Nov 2017)

[3] https://www.nngroup.com/articles/how-people-read-online — Kate Moran (NN/g) — How People Read Online: New and Old Findings (Apr 2020)

[4] https://www.nngroup.com/articles/concise-scannable-and-objective-how-to-write-for-the-web — John Morkes & Jakob Nielsen (NN/g) — Concise, SCANNABLE, and Objective: How to Write for the Web (1997)

[5] https://www.nngroup.com/articles/how-long-do-users-stay-on-web-pages — Jakob Nielsen (NN/g) — How Long Do Users Stay on Web Pages? (Sep 2011)

[6] https://www.nngroup.com/articles/scrolling-and-attention — Therese Fessenden (NN/g) — Scrolling and Attention (Apr 2018)

[7] https://www.nngroup.com/articles/information-scent — Raluca Budiu (NN/g) — Information Scent: How Users Decide Where to Go Next (Feb 2020)

[8] https://www.nngroup.com/articles/homepage-design-principles — Huei-Hsin Wang (NN/g) — Homepage Design: 5 Fundamental Principles (Mar 2024)

[9] https://www.nngroup.com/articles/menu-design — Page Laubheimer (NN/g) — Menu-Design Checklist: 17 UX Guidelines (Jun 2024)

[10] https://www.nngroup.com/articles/hamburger-menus — Kara Pernice & Raluca Budiu (NN/g) — Hamburger Menus and Hidden Navigation Hurt UX Metrics (Jun 2016)

[11] https://www.nngroup.com/articles/sticky-headers — Page Laubheimer (NN/g) — Sticky Headers: 5 Ways to Make Them Better (Apr 2021)

[12] https://www.nngroup.com/articles/touch-target-size — Aurora Harley (NN/g) — Touch Targets on Touchscreens (May 2019)

[13] https://www.uxmatters.com/mt/archives/2017/03/design-for-fingers-touch-and-people-part-1.php — Steven Hoober (UXmatters) — Design for Fingers, Touch, and People, Part 1 (Mar 2017)

[14] https://www.uxmatters.com/mt/archives/2017/05/design-for-fingers-touch-and-people-part-2.php — Steven Hoober (UXmatters) — Design for Fingers, Touch, and People, Part 2 (May 2017)

[15] https://www.nngroup.com/articles/web-form-design — Kathryn Whitenton (NN/g) — Website Forms Usability: Top 10 Recommendations (May 2016)

[16] https://www.nngroup.com/articles/form-design-placeholders — Katie Sherwin (NN/g) — Placeholders in Form Fields Are Harmful (May 2014; reviewed 2018)

[17] https://www.nngroup.com/articles/error-message-guidelines — Tim Neusesser & Evan Sunwall (NN/g) — Error-Message Guidelines (May 2023)

[18] https://www.lukew.com/ff/504/top-right-or-left-aligned-form-labels — Luke Wroblewski — Top, Right or Left Aligned Form Labels (Apr 2007)

[19] https://alistapart.com/article/inline-validation-in-web-forms — Luke Wroblewski (A List Apart) — Inline Validation in Web Forms (Sep 2009)

[20] https://www.lukew.com/ff/entry.asp?1945 — Luke Wroblewski — Obvious Always Wins (Apr 2015)

[21] https://www.lukew.com/ff/entry.asp?933 — Luke Wroblewski — Mobile First (Nov 2009)

[22] https://www.gov.uk/guidance/government-design-principles — Government Digital Service — Government Design Principles (2012; updated Apr 2025)

[23] https://design-system.service.gov.uk/patterns/question-pages — GOV.UK Design System (GDS) — Question pages pattern (living guidance, read Oct 2026)

[24] https://design-system.service.gov.uk/components/error-message — GOV.UK Design System (GDS) — Error message component (last changed Jan 2024)

[25] https://design-system.service.gov.uk/patterns/validation — GOV.UK Design System (GDS) — Recover from validation errors pattern (living guidance)

[26] https://design-system.service.gov.uk/patterns/telephone-numbers — GOV.UK Design System (GDS) — Phone numbers pattern (living guidance)

[27] https://design-system.service.gov.uk/patterns/confirmation-pages — GOV.UK Design System (GDS) — Confirmation pages pattern (living guidance)

[28] https://design-system.service.gov.uk/patterns/contact-a-department-or-service-team — GOV.UK Design System (GDS) — Contact a department or service team pattern (living guidance)

[29] https://www.gov.uk/service-manual/design/writing-for-user-interfaces — GOV.UK Service Manual (GDS) — Writing for user interfaces (Oct 2017; updated Apr 2018)

[30] https://guidance.publishing.service.gov.uk/writing-to-gov-uk-standards/writing-guidelines/clear-language — GOV.UK content guidance (GDS) — Use clear language (living guidance)

[31] https://guidance.publishing.service.gov.uk/writing-to-gov-uk-standards/writing-guidelines/add-links — GOV.UK content guidance (GDS) — Write effective links (living guidance)

[32] https://www.w3.org/WAI/standards-guidelines/wcag/new-in-22 — W3C WAI — What's New in WCAG 2.2 (WCAG 2.2 Recommendation, Oct 2023)

[33] https://www.w3.org/WAI/WCAG22/Understanding/target-size-minimum.html — W3C WAI — Understanding SC 2.5.8 Target Size (Minimum) (WCAG 2.2)

[34] https://www.w3.org/WAI/WCAG22/Understanding/target-size-enhanced.html — W3C WAI — Understanding SC 2.5.5 Target Size (Enhanced) (WCAG 2.2)

[35] https://www.w3.org/WAI/WCAG22/Understanding/reflow.html — W3C WAI — Understanding SC 1.4.10 Reflow (WCAG 2.2)

[36] https://www.w3.org/WAI/WCAG22/Understanding/non-text-contrast.html — W3C WAI — Understanding SC 1.4.11 Non-text Contrast (WCAG 2.2)

[37] https://www.a11yproject.com/checklist — The A11Y Project — Checklist (living resource, read Oct 2026)

[38] https://web.dev/learn/accessibility/color-contrast — Carie Fisher (web.dev Learn Accessibility) — Color and contrast (updated Sep 2022)

[39] https://web.dev/learn/accessibility/focus — Carie Fisher (web.dev Learn Accessibility) — Keyboard focus (updated Oct 2022)

[40] https://web.dev/learn/accessibility/motion — Carie Fisher (web.dev Learn Accessibility) — Animation and motion (updated Sep 2022)

[41] https://web.dev/learn/accessibility/images — Carie Fisher (web.dev Learn Accessibility) — Images (updated Sep 2022)

[42] https://web.dev/learn/forms/autofill — Michael Scharnagl (web.dev Learn Forms) — Autofill (Nov 2021)

[43] https://web.dev/learn/forms/fields — Michael Scharnagl (web.dev Learn Forms) — Form fields in depth (Nov 2021)

[44] https://webaim.org/projects/million — WebAIM — The WebAIM Million: 2026 report on the accessibility of the top 1,000,000 home pages (Feb 2026 data)

[45] https://lawsofux.com/jakobs-law — Jon Yablonski (Laws of UX) — Jakob's Law (timeless)

[46] https://lawsofux.com/fittss-law — Jon Yablonski (Laws of UX) — Fitts's Law (timeless; Fitts 1954)

[47] https://lawsofux.com/hicks-law — Jon Yablonski (Laws of UX) — Hick's Law (timeless; Hick & Hyman 1952)

[48] https://lawsofux.com/millers-law — Jon Yablonski (Laws of UX) — Miller's Law (timeless; Miller 1956)

[49] https://lawsofux.com/doherty-threshold — Jon Yablonski (Laws of UX) — Doherty Threshold (timeless)

[50] https://lawsofux.com/aesthetic-usability-effect — Jon Yablonski (Laws of UX) — Aesthetic-Usability Effect (timeless; Kurosu & Kashimura 1995)

[51] https://lawsofux.com/von-restorff-effect — Jon Yablonski (Laws of UX) — Von Restorff Effect (timeless; von Restorff 1933)

[52] https://lawsofux.com/goal-gradient-effect — Jon Yablonski (Laws of UX) — Goal-Gradient Effect (timeless; Hull 1932)

[53] https://informit.com/content/images/9780321965516/samplepages/0321965515.pdf — Steve Krug — Don't Make Me Think, Revisited (3rd ed., 2014): publisher sample pages incl. preface and Chapter 4

[54] https://www.eg.bucknell.edu/~cs475/F2011-S2012/DontMakeMeThink.pdf — Bucknell University CS475 course slides — summary of Steve Krug's Don't Make Me Think (2011)
