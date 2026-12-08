# 06 — Interaction design & motion: what makes a site feel crafted

Study notes for Ansh (freelance web dev: salons, garages, clinics, landscapers, cleaners in UK / IE / UAE / US / CA). Written October 2026.

**How to read these notes.** Every sentence with a number like [4] comes from a source in section 8, which I read in full. Sentences with no number are my own synthesis or opinion, so treat them as a starting point and test them. Sources were chosen by the rule "practitioners and primary docs only": no listicles, no agency SEO posts.

**One-paragraph summary.** Crafted interfaces respond immediately, explain cause and effect, and then get out of the way. Motion is a seasoning, not a sauce: keep UI motion under ~300 ms, use ease-out for anything the user is waiting on, animate only `transform` and `opacity`, never animate high-frequency or keyboard actions, and give people with motion sensitivity a calm version. Save novelty for one or two moments per site that actually teach something, like a before/after slider on a garage site, not a fade-up on every section.

---

## 1. Principles of good interaction

### 1.1 Feedback: the interface should feel like it is listening
- Acknowledge every action as soon as possible. A submitted form shows a loading state; copy-to-clipboard shows a success state [4].
- The cheapest win is a pressed state. `transform: scale(0.97)` on `:active` makes buttons feel physical [4]. Linear's mobile app does the same thing in native form: touched elements lift slightly as a "quick pulse of feedback" [34].
- Confirm selection, not just activation. macOS context menus appear with no animation, but the chosen item blinks the accent colour before the menu fades out, as reassurance [1].
- Stripe Checkout (2014) is still a good model for a booking form. A phone field slides in *because* you ticked "Remember me", so the cause is visible. The form shakes "its head at you" on an error. The submit button's label changes as each step completes, and payment ends with a checkmark [32]. Villar's test for any form animation: "If you disable animations, the flow should feel broken; if it is not, this might mean your animations are superfluous" [32].
- Hover, active and focus states should have *more* contrast than the rest state, not less [6].

### 1.2 Responsiveness: the first frames matter most
- Speed shapes perceived performance. A 180 ms dropdown feels more responsive than a 400 ms one, and a faster-spinning spinner makes the same load feel quicker [3].
- Ease-out starts fast, so the user sees a reaction immediately. With the same 300 ms duration, ease-in feels slower because it "delays the moment" of response [4].
- Rauno's rule for gestures: apply the user's input *immediately* (for example, scale follows the pinch at once), then animate to completion once past a threshold. Waiting for the threshold before anything moves gives "zero affordance" [1].
- Realtime vs non-realtime (Issara Willenskomer): in realtime interactions the user directly manipulates an object. Non-realtime transitions happen *after* an action and "briefly lock the user out" until they finish [13]. So every non-realtime transition is a small tax. Keep them short.

### 1.3 Direct manipulation: things follow the hand
- Dragged things track the pointer 1:1, keep momentum when flicked, and slow down rather than stop dead at limits. Emil's Vaul drawer dismisses on a fast flick even over a short distance, and damps the drag when you pull past the top, because "things in real life don't suddenly stop" [26]. Sonner removes a toast if the swipe passes a distance threshold *or* its velocity is above 0.11 px/ms [27].
- Everything should be interruptible, like a book page you can stop turning halfway [1]. A mis-tapped iOS Settings transition that can't be reversed mid-way feels broken [1]. CSS transitions can be interrupted and retargeted; `@keyframes` animations can't [2][27].
- Whether to trigger *during* or *after* a gesture depends on the stakes. Lightweight, reversible actions (showing an overlay) can fire mid-gesture. Destructive ones (dismissing an app) only fire on release, so the user can change their mind [1].

### 1.4 Affordance: make the right action obvious
- Reuse metaphors people already know. Swiping horizontally pages through content because that's how books work, and every gesture you teach unlocks others [1].
- No dead zones: if part of a control looks clickable, all of it should be. Checkbox, radio and label share one hit target. Visual targets under 24 px get a hit area of at least 24 px, and at least 44 px on mobile [6].
- Spatial consistency: things leave the way they came. A toast that enters and exits from the same edge makes swipe-to-dismiss feel obvious [3]. Dropdowns and popovers should grow out of their trigger (`transform-origin` at the button, not the default `center`) [4][5].
- Choreograph near the trigger first. When iOS opens Search from a button, the change happens at the button first and the rest follows a little later, so you know your tap was understood [29].
- Fitts's law: bigger, closer targets are faster to hit. Screen edges and corners are effectively infinite targets [1]. For small-business sites this argues for a sticky, thumb-reachable "Call" or "Book" button on mobile.

### 1.5 Forgiveness: absorb imprecision and mistakes
- Hover menus need tolerance. Amazon's mega-menu keeps a submenu open while the cursor moves inside a triangle towards it, and switches instantly otherwise. No sluggish fixed delay is needed [33]. The cheap CSS version is a ~300 ms `transition-delay` before a hover menu closes [7]. Vercel calls these "prediction cones" [6].
- Tooltips: delay the first one to avoid accidental triggers, then show neighbours instantly with no animation [4][6].
- Don't cancel a drag when the finger slides off a small slider. People's thumbs cover the control [1].
- Confirm destructive actions, or offer Undo with a safe window [6]. Don't block paste, and don't block typing. Accept the input, then explain the problem [6]. Don't pre-disable submit. Let people submit and show them what's missing [6].
- Vaul ignores extra fingers once a drag has started, and adds a 100 ms guard so fast scrolling inside a drawer doesn't accidentally fling it closed [26].

---

## 2. Motion rules, with numbers

### 2.1 When to animate at all
Ask "what does this motion explain?" Valid answers are state change, spatial origin, cause and effect, feedback, or a rare moment of delight [2][3][16]. Vercel's version: animate only to clarify cause and effect, or for *deliberate* delight [6].

**Frequency decides.** Emil never animates keyboard-initiated actions, because they repeat hundreds of times a day. Raycast has no open animation "and it feels right" [2][3]. A hover effect seen many times a day is often better with no animation at all [3]. Rauno animated list changes in his bookmarking app, found them sluggish after a few days, removed them, and "suddenly felt like I was moving much faster" [1]. Apple's HIG says the same: avoid motion on frequent interactions, and let people cancel motion rather than wait for it [16].

| How often the user sees it | What to do |
|---|---|
| Many times per visit (nav hovers, tab switches, filter clicks) | Instant, or a colour/opacity change ≤150 ms. No movement |
| A few times per visit (menu open, drawer, accordion) | Short, purposeful motion, 150–300 ms |
| Once per visit or less (first load, booking confirmed) | You can afford a little delight, up to ~500 ms |
| Once ever (first visit / onboarding) | The one place for a signature moment |

**Novelty budget.** Rauno suggests "make 90% of the experience familiar, and 10% novel". His Devouring Details site plays its welcome transition only right after login, and a reload shows the page with no motion. Paco's site staggers in on first load, but not when you navigate back [28]. Novelty works as *contrast*, and it wears off with repetition [28].

### 2.2 Durations

| Element | Duration | Source |
|---|---|---|
| Toggle, checkbox, pressed state | ~100 ms (feels immediate but noticeable) | [14] |
| Tooltip in/out | 125 ms, ease-out, from `scale(0.97)` | [4] |
| Dropdown / select | ~180 ms (vs a sluggish 400 ms) | [3][4] |
| General UI ceiling | under 300 ms | [2][3][4] |
| Modal / larger screen change | 200–300 ms | [14] |
| Big moves across large screens | up to 400 ms ("very slow") | [14] |
| "Feels like a drag" | 500 ms and above, for normal UI | [14] |
| iOS-style bottom sheet / drawer | 500 ms with `cubic-bezier(0.32, 0.72, 0, 1)` | [26] |

- **Exits are shorter than entrances.** For example, a popup might take 300 ms in and 200–250 ms out [14]. Material 3 agrees, because exits "require less attention than the user's next task" [15].
- **Scale duration with distance or area.** Small areas get short durations and large traversals get longer ones, which keeps the sense of speed consistent [15].
- **Material 3 starter pairs** [15]: standard 300 ms (on screen), standard-decelerate 250 ms (enter), standard-accelerate 200 ms (exit), emphasized 500 / 400 / 200 ms. M3 has since moved its components to a spring-based system and calls the easing/duration tables "no longer maintained", so treat them as a sane baseline, not gospel [15].
- **Asymmetric hover.** Josh's hover lift enters in 125 ms and settles back in 450 ms: snappy response, relaxed return [7]. He describes this as thinking in *actions* (mouse-enter, mouse-leave) rather than states [7].
- Marketing pages can be a bit slower than app UI [3]. Emil's Sonner is deliberately "a bit slower than usual" and uses `ease` because it suits the brand [2]. Speed is part of personality.

### 2.3 Easing
- **Default to ease-out** for anything entering, appearing or responding [4][14]. It "starts quickly but slows down", which feels responsive and lets the eye settle where the object stops [14].
- **ease-in** only for things leaving and ending invisible or off-screen. Otherwise the sudden stop is jarring [7].
- **ease-in-out** for something already on screen moving to a new place, like a car accelerating and braking [5], and for loops [7].
- **ease** (the CSS default) is fine for simple hover colour changes [5][7].
- **linear** almost never for UI [7][14]. The exception is scroll-linked animation, where the scroll itself is the clock (see §5).
- Built-in CSS curves are weak, so prefer custom cubic-béziers [4][5]. Curves I can attribute:

```css
:root {
  /* Material standard set (as used in Chrome's view-transition examples) */
  --ease-standard:   cubic-bezier(0.4, 0, 0.2, 1);   /* move on screen */
  --ease-decelerate: cubic-bezier(0, 0, 0.2, 1);     /* enter */
  --ease-accelerate: cubic-bezier(0.4, 0, 1, 1);     /* leave for good */
  --ease-sheet:      cubic-bezier(0.32, 0.72, 0, 1); /* Vaul / iOS sheet, 500ms */
  --ease-reveal:     cubic-bezier(0.77, 0, 0.175, 1);/* Emil's clip-path reveal */
  --dur-press: 100ms; --dur-tip: 125ms; --dur-menu: 180ms;
  --dur-modal: 250ms; --dur-sheet: 500ms;
}
```
(Curve sources: [20] for the Material set, [26] for the sheet curve, [25] for the reveal curve. Durations come from the table above.)

### 2.4 Springs
- A spring has three knobs: **mass** (heft, inertia), **tension/stiffness** (snappiness) and **friction/damping** (how quickly the bounce dies) [8]. Springs are mostly *not* bouncy. High friction gives smooth motion with no overshoot [8].
- Springs feel natural because, unlike fixed-duration curves, they retain velocity when interrupted [9]. Use them for motion, not for colour or opacity [8].
- Real springs need JavaScript, which stutters if the main thread is busy [8]. CSS `linear()` (in all major browsers since Dec 2023, ~88% support as of Oct 2025) approximates springs in pure CSS. Generate the values with Jake Archibald and Adam Argyle's Linear() Easing Generator or with Easing Wizard rather than writing them by hand [9].
- `linear()` limits: it's still time-based, and when interrupted it shortens and reverses the curve rather than carrying momentum, which looks off for loose springs [9]. Josh stores a few springs as CSS variables with a cubic-bezier fallback in `@supports`, and keeps ≥80% of animations on those tokens [9].
- Pointer-following effects feel less artificial through a spring, but only when they're decorative. On a functional chart, an instant update is better [5].

### 2.5 Small craft details
- Never animate from `scale(0)`. Start at 0.9 or more (Emil uses 0.93 to 0.97) plus opacity, because "nothing disappears completely" [4].
- If a crossfade between two states still feels off, add ~2 px of `filter: blur()` during the swap to bridge them [4].
- Stagger groups of *similar* siblings slightly, the way a flock of birds doesn't move in perfect sync. Staggering a grid of loaded items doesn't feel slower [29]. Issara adds that offset timing tells the user which objects are separate [13].
- Review motion in slow motion or frame by frame, and again the next day with fresh eyes [2][5].

### 2.6 Motion accessibility
**Who is affected.** Vestibular disorders affect balance. Up to 35% of US adults over 40 have had some vestibular dysfunction [10]. Motion can trigger dizziness, nausea and migraines, and also affects some people with epilepsy, ADHD, autism and other conditions [10][11]. WCAG notes reactions can be bad enough to need bed rest [17].

**What triggers it** (Val Head, from interviews with affected people) [11]:
1. Size of motion *relative to the screen*. A full-screen wipe is risky; a small rotating button isn't.
2. Mismatched direction or speed, such as parallax, scroll-jacking, or sideways movement while the user scrolls down.
3. Large perceived distance, such as big zooms.

Opacity, colour and blur changes are unlikely to cause problems [11]. Parallax was named as a problem by *every* person Val spoke to [12].

**Rules:**
- Honour `prefers-reduced-motion` [6][17]. "Reduce" doesn't mean "none". Swap movement for a fade so the meaning survives [12][20]. Val Head keeps the same duration and easing and only changes the animated property [12].
- WCAG 2.3.3 (AAA): motion triggered by interaction must be able to be turned off unless essential. Colour and opacity changes don't count as motion. Scrolling content into view is essential; extra effects added to scrolling are not [17].
- Autoplaying motion running more than 5 seconds next to other content needs pause, stop or hide controls [6]. Un-pausable auto-carousels are a known trigger [11].
- Josh's safer pattern is to put motion *inside* `@media (prefers-reduced-motion: no-preference)`, so browsers that don't support the query get none [10]. He avoids the global `* { animation-duration: 0.01ms !important }` hack because fades are fine and the hack can make JS-driven animations faster and more dizzying [10].
- For motion-heavy pages, add a visible motion toggle that defaults from the OS setting and is saved in `localStorage` [12].
- Don't use motion as the *only* way to communicate something [16].
- Test it: DevTools → Command menu → "Emulate CSS prefers-reduced-motion: reduce" [10].

```css
/* Base: no movement, just a gentle fade (safe for everyone, and for old browsers) */
.reveal { transition: opacity 200ms ease; }
.reveal[data-hidden] { opacity: 0; }

/* Add movement only for people who haven't asked for less */
@media (prefers-reduced-motion: no-preference) {
  .reveal { transition: opacity 200ms ease, transform 250ms var(--ease-decelerate); }
  .reveal[data-hidden] { transform: translateY(8px); }
}
```

---

## 3. Invisible-details checklist

**Focus**
- [ ] `:focus-visible` rings on every focusable element, never removed. Use `:focus-within` for grouped controls [6].
- [ ] Rings follow the element's radius. Rauno's approach is a double box-shadow (`0 0 0 2px var(--bg), 0 0 0 4px var(--focus)`) with `transition: none`, so the ring appears instantly [30].
- [ ] Sticky headers never cover the focused element. Set `scroll-margin-top` on anchored headings [6].
- [ ] Dialogs and drawers trap focus and return it to the trigger when closed [6].

**Hover vs touch**
- [ ] Wrap hover effects in `@media (hover: hover) and (pointer: fine)`. `hover: none` matches most phones, which only fake hover through awkward taps [35].
- [ ] Avoid "doom flicker": if hover moves an element, put the effect on an inner child so the hit area stays still [7].
- [ ] `touch-action: manipulation` on controls (no double-tap zoom delay), and a styled `-webkit-tap-highlight-color` [6].
- [ ] Every drag or swipe also has a tap/click and keyboard alternative [6].

**Pressed and selected states**
- [ ] `:active { transform: scale(0.97) }` on buttons [4]. Selected options are distinguished by more than colour alone [6].

**Scroll**
- [ ] `overscroll-behavior: contain` inside drawers and modals, so scrolling to the end doesn't scroll the page behind [6].
- [ ] Back/Forward restores scroll position. Deep-link filters, tabs and open panels in the URL [6].
- [ ] No scroll-jacking. Disable `scroll-behavior: smooth` under reduced motion [10][12].

**Loading**
- [ ] Buttons show a spinner *and keep their label*. Use "Saving…" and "Loading…" with a real ellipsis character [6].
- [ ] Wait ~150–300 ms before showing a spinner, then keep it visible at least ~300–500 ms, so it doesn't flicker [6].
- [ ] Skeletons match the final layout exactly, with no layout shift. Images have explicit dimensions [6].

```js
// Spinner etiquette: don't flash for fast responses, don't vanish instantly once shown
async function withLoading(btn, task, showDelay = 200, minVisible = 400) {
  let shownAt = 0;
  const t = setTimeout(() => { btn.dataset.loading = ''; shownAt = performance.now(); }, showDelay);
  try { return await task(); }
  finally {
    clearTimeout(t);
    const left = shownAt ? minVisible - (performance.now() - shownAt) : 0;
    if (left > 0) await new Promise(r => setTimeout(r, left));
    delete btn.dataset.loading;
  }
}
```

**Optimistic UI**
- [ ] When success is likely, update the UI immediately and reconcile with the server. On failure, roll back with a clear error or Undo [6]. Example: tick "slot held" straight away while the booking request runs.

**Inputs and forms**
- [ ] Input font ≥16 px on mobile to stop iOS auto-zoom. Never disable zoom [6].
- [ ] Correct `type`, `inputmode` and `autocomplete` (`tel`, `email`, `postal-code`). Enter submits [6].
- [ ] Errors sit next to the field. On submit, focus the first error [6]. Error copy says how to fix it [6].
- [ ] Inside a mobile drawer, the keyboard can push content off-screen. Vaul listens to `visualViewport` resize and repositions itself [26].

**Small things people notice without knowing why**
- [ ] Toast timers pause while the tab is hidden, so nobody misses "Booking confirmed" [27]. Toasts are announced with polite `aria-live` [6].
- [ ] Theme toggles temporarily disable all transitions, so the page swaps cleanly instead of smearing [31].
- [ ] Prices and times use `font-variant-numeric: tabular-nums` [6]. Currency and dates are formatted for the visitor's locale [6].
- [ ] Use real `<a>` links for navigation, so middle-click and cmd-click work [6].

---

## 4. Signature interactions for small-business sites

Pick **one or two per site** that make the business's actual value tangible. Everything else stays calm [28].

### 4.1 Before/after slider (garages, cleaners, landscapers, salons, aesthetic clinics)
This is the most persuasive interaction a trades site can have, because it shows the result instead of claiming it. Emil builds it by stacking two images and changing the top image's `clip-path: inset()` as you drag. It's hardware-accelerated and needs no extra wrappers [25]. Using a native range input adds keyboard and screen-reader support for free.

```html
<figure class="ba">
  <img src="after.jpg"  alt="Bonnet after paintless dent repair" width="1200" height="800">
  <img src="before.jpg" alt="Bonnet before repair, with a large dent" width="1200" height="800" class="ba-before">
  <span class="ba-handle" aria-hidden="true"></span>
  <input class="ba-range" type="range" min="0" max="100" value="50"
         aria-label="Compare before and after: slide to reveal the before photo">
  <figcaption>Dent repair, Ford Focus, 2 hours</figcaption>
</figure>
```
```css
.ba { position: relative; display: grid; overflow: clip; }
.ba > img, .ba-handle, .ba-range { grid-area: 1 / 1; }
.ba img { width: 100%; height: auto; display: block; }
.ba-before { clip-path: inset(0 50% 0 0); }
.ba-handle { width: 100%; pointer-events: none; transform: translateX(50%); } /* % of its own (full) width */
.ba-handle::before { content: ""; position: absolute; inset: 0 auto 0 -1px; width: 2px; background: #fff; }
.ba-range { width: 100%; height: 100%; margin: 0; opacity: 0; cursor: ew-resize; } /* whole image = hit area */
.ba-range:focus-visible + * , .ba:has(.ba-range:focus-visible) .ba-handle::before { box-shadow: 0 0 0 3px var(--focus); }
```
```js
for (const fig of document.querySelectorAll('.ba')) {
  const range = fig.querySelector('.ba-range');
  const before = fig.querySelector('.ba-before');
  const handle = fig.querySelector('.ba-handle');
  const update = () => {
    const v = Number(range.value);
    before.style.clipPath = `inset(0 ${100 - v}% 0 0)`;   // set directly on the element...
    handle.style.transform = `translateX(${v}%)`;          // ...not via a CSS variable on the parent
  };
  range.addEventListener('input', update); update();
}
```
Notes: the styles are set directly on the moving elements because a CSS variable on a parent forces style recalculation for every child, which is what made Vaul's drag laggy [26]. Rauno's "don't cancel the drag when the thumb leaves" comes free with a native range input [1]. Test on a real phone that vertical page-scrolling still works over the image. No animation is needed on load; the user's drag *is* the motion.

### 4.2 Booking drawer (salons, clinics, cleaners)
On mobile a bottom sheet feels native. Emil prefers a drawer over a modal on mobile for exactly that reason [26]. Build it on `<dialog>`, which gives you focus handling, Esc to close and a backdrop. `@starting-style` plus `allow-discrete` transitions on `display`/`overlay` animate both entry and exit [22].

```html
<button type="button" data-open="book">Book an appointment</button>
<dialog id="book" class="sheet" aria-labelledby="book-title">
  <div class="sheet-body">
    <h2 id="book-title">Book an appointment</h2>
    <!-- service picker (4.3), date/time, contact fields -->
    <form method="dialog"><button>Close</button></form>
  </div>
</dialog>
```
```css
.sheet { margin: auto auto 0; padding: 0; border: 0; width: min(640px, 100%);
  max-height: 88dvh; border-radius: 16px 16px 0 0; overscroll-behavior: contain;
  transform: translateY(100%);
  /* exit: shorter, accelerating away */
  transition: transform 250ms var(--ease-accelerate),
              display 250ms allow-discrete, overlay 250ms allow-discrete; }
.sheet[open] { transform: translateY(0);
  /* enter: iOS-like sheet */
  transition: transform 500ms var(--ease-sheet),
              display 500ms allow-discrete, overlay 500ms allow-discrete; }
@starting-style { .sheet[open] { transform: translateY(100%); } }
.sheet-body { padding: 24px; overflow: auto; }
.sheet::backdrop { background: rgb(0 0 0 / .4); opacity: 0; transition: opacity 250ms, display 250ms allow-discrete, overlay 250ms allow-discrete; }
.sheet[open]::backdrop { opacity: 1; }
@starting-style { .sheet[open]::backdrop { opacity: 0; } }
@media (min-width: 900px) { .sheet { margin: 0 0 0 auto; height: 100dvh; max-height: none;
  border-radius: 0; transform: translateX(100%); } .sheet[open] { transform: none; }
  @starting-style { .sheet[open] { transform: translateX(100%); } } }      /* side panel on desktop */
@media (prefers-reduced-motion: reduce) { .sheet, .sheet[open] { transform: none; }
  .sheet { opacity: 0; transition: opacity 200ms, display 200ms allow-discrete, overlay 200ms allow-discrete; }
  .sheet[open] { opacity: 1; } @starting-style { .sheet[open] { opacity: 0; } } }
html:has(.sheet[open]) { overflow: hidden; }
```
```js
const dlg = document.getElementById('book');
document.querySelector('[data-open="book"]').addEventListener('click', () => dlg.showModal());
dlg.addEventListener('click', e => { if (e.target === dlg) dlg.close(); }); // backdrop click (body fills the dialog)
```
The enter and exit timings differ on purpose: entrances get attention, exits get out of the way [14][15]. Adding drag-to-dismiss is a bigger job. If you do it, copy Vaul's details: velocity-based flick, damping past the top, ignoring a second finger, and a scroll guard [26].

### 4.3 Service picker (salons, garages, cleaners)
Use native radios wrapped in big label "cards", so the whole card is the hit target with no dead zones [6], and keyboard arrows work for free.

```html
<fieldset class="services"><legend>Choose a service</legend>
  <label class="svc"><input type="radio" name="service" value="cut">
    <span class="svc-name">Cut &amp; finish</span><span class="svc-meta">45 min · from £38</span></label>
  <!-- … -->
</fieldset>
```
```css
.svc { display: grid; padding: 16px; border: 1px solid var(--line); border-radius: 12px; cursor: pointer;
       transition: border-color 120ms ease, background-color 120ms ease; }
.svc input { position: absolute; opacity: 0; }
.svc:has(input:checked) { border-color: var(--accent); background: var(--accent-tint); }
.svc:has(input:focus-visible) { box-shadow: 0 0 0 2px var(--bg), 0 0 0 4px var(--focus); }
.svc-meta { font-variant-numeric: tabular-nums; }
```
Selection is a high-frequency action, so it gets a colour change and nothing that moves [3]. Remember the choice in the URL (`?service=cut`), so "Book" links from service pages can preselect it [6].

### 4.4 Interactive price estimator (landscapers, cleaners, garages, window cleaners)
"Lawn size + extras → from £X" turns a vague phone call into a confident enquiry. Issara's "value change" principle says animating a value as it updates connects the number to the thing behind it [13]. Keep it subtle: no counting-up odometer, and no layout shift.

```html
<form id="quote">
  <fieldset><legend>Lawn size</legend>
    <label><input type="radio" name="size" value="35" checked> Small (up to 50 m²)</label>
    <label><input type="radio" name="size" value="55"> Medium (50–150 m²)</label>
  </fieldset>
  <label><input type="checkbox" name="extra" value="12"> Edging &amp; strimming</label>
  <p>Estimated price: <output name="total" aria-live="polite">£35</output></p>
</form>
```
```js
const form = document.getElementById('quote');
const fmt = new Intl.NumberFormat('en-GB', { style: 'currency', currency: 'GBP', maximumFractionDigits: 0 });
form.addEventListener('input', () => {
  const data = new FormData(form);
  const total = Number(data.get('size')) + data.getAll('extra').reduce((s, v) => s + Number(v), 0);
  form.elements.total.value = fmt.format(total);
  history.replaceState(null, '', '?' + new URLSearchParams(data)); // shareable quote link
});
```
Swap the locale and currency per client (`en-IE`/EUR, `en-AE`/AED, `en-US`/USD, `en-CA`/CAD) [6]. Use the same number of decimal places throughout [6].

### 4.5 Map reveal (every local business)
Embedded maps are heavy. Show a static map image with a "Show interactive map" button, load the real map on click, and reveal it as a circle growing from where you clicked. That's origin-aware motion, again using `clip-path` [4][25].

```js
btn.addEventListener('click', e => {
  const box = wrap.getBoundingClientRect();
  const x = e.detail ? e.clientX - box.left : box.width / 2;   // keyboard "click" has no coordinates
  const y = e.detail ? e.clientY - box.top  : box.height / 2;
  btn.textContent = 'Loading map…';
  const map = Object.assign(document.createElement('iframe'),
    { src: MAP_URL, title: 'Map to Smith & Sons Garage', loading: 'eager' });
  map.addEventListener('load', () => {
    btn.remove();
    if (matchMedia('(prefers-reduced-motion: no-preference)').matches)
      map.animate({ clipPath: [`circle(0 at ${x}px ${y}px)`, `circle(150% at ${x}px ${y}px)`] },
                  { duration: 500, easing: 'cubic-bezier(0.77, 0, 0.175, 1)' });
  });
  wrap.append(map);
});
```
The reveal waits for `load` so you never animate a blank frame. The loading text uses a real ellipsis [6].

### 4.6 Other small, honest touches
- **"Open now / closes at 18:00" badge** computed from opening hours and the business's own time zone. No motion needed.
- **Gallery → full image** with a view transition (§5.2), so the thumbnail grows into the full photo [20].
- **Sticky mobile "Call" / "Book" bar** that sits where thumbs reach [1].

---

## 5. Scroll-driven animation and View Transitions

### 5.1 Scroll-driven animations
**What they are.** You tie a CSS animation to scroll progress instead of time. `scroll()` tracks a scroller's position; `view()` tracks an element crossing the viewport. Both run off the main thread [18]. In Chrome's case study, a scroll-listener progress bar went janky under heavy JS while the CSS version stayed smooth [19]. Support per the Chrome docs: Chrome/Edge 115+ and Safari 26, but not Firefox at time of reading [18]. So treat them as progressive enhancement.

**Meaning vs decoration.**
- *Adds meaning*: a reading-progress bar on a long guide [18]. A carousel step indicator [18]. A "How it works: 1 → 2 → 3" line that fills as you read the steps. A before/after image unclipping as it scrolls into view. Each one tells you where you are.
- *Decoration* (and an AI tell): every section fading and sliding up as it enters. Parallax backgrounds, which are a known vestibular trigger [12][17]. Horizontal movement while scrolling down [11].
- WCAG treats scrolling itself as essential, but effects layered on top need to be switchable [17]. Always guard them with reduced-motion checks.

```css
/* Reading progress: scroll is the clock, so linear easing is right here */
@keyframes grow-x { from { transform: scaleX(0); } to { transform: scaleX(1); } }
.progress { display: none; }
@supports (animation-timeline: scroll()) {
  .progress { display: block; position: fixed; inset: 0 0 auto 0; height: 3px;
              background: var(--accent); transform-origin: 0 50%;
              animation: grow-x linear both;
              animation-timeline: scroll(root block); } /* must come AFTER the shorthand [18] */
}

/* "How it works" connector fills as each step crosses the viewport */
@keyframes grow-y { from { transform: scaleY(0); } to { transform: scaleY(1); } }
@supports (animation-timeline: view()) {
  @media (prefers-reduced-motion: no-preference) {
    .step-line { transform-origin: top; animation: grow-y linear both;
                 animation-timeline: view(); animation-range: entry 25% cover 50%; }
  }
}
```
`animation-range` decides which part of the element's journey drives the animation. `entry 25% cover 50%` means "start when a quarter of it has entered, finish when it's halfway through" [18]. Ranges are computed from the *untransformed* box, so scaling the subject won't cause feedback flicker [18].

### 5.2 View Transitions
**What they are.** The browser snapshots the old state, you update the DOM, and it animates between them with CSS. The default is a crossfade. Elements that share a `view-transition-name` morph position and size between the two states [20].

- **Multi-page sites (most small-business sites):** add `@view-transition { navigation: auto; }` to *both* pages. It only works for same-origin navigations, and is supported in Chrome 126+ and Safari 18.2+ [21]. If the new page takes more than about 4 seconds, the transition is skipped. Fast pages matter, and Chrome suggests prerendering via Speculation Rules [21].
- **Same-page changes** (gallery filters, an expanded card): wrap the DOM update in `document.startViewTransition()`. Fetch data *before* calling it, because the page is frozen during the callback [20].
- Names must be unique on the page, or the whole transition is skipped [20]. Only one transition runs at a time [20]. Treat it as an enhancement, so the app never errors if the animation fails [20].
- Use `view-transition-class` to style many cards at once [20], and transition *types* for forward/back direction [21].

```css
@view-transition { navigation: auto; }                      /* on every page */
/* services.html: each card image  |  /services/colour.html: the hero image */
.svc-card--colour img, .page-colour .hero img { view-transition-name: svc-colour; }
::view-transition-group(svc-colour) { animation-duration: 350ms; animation-timing-function: var(--ease-standard); }
@media (prefers-reduced-motion: reduce) {
  ::view-transition-group(*), ::view-transition-old(*), ::view-transition-new(*) { animation: none !important; }
}
```
```js
// same-document: e.g. filtering a gallery
function withTransition(update) {
  if (!document.startViewTransition) return update();
  document.startViewTransition(update);
}
```
The Chrome team itself notes that reduced motion "doesn't mean the user wants no motion". A plain crossfade without the movement is a fair middle ground [20].

**When View Transitions add meaning:** a service card growing into the service page hero (it tells you "you went *into* this"). A gallery thumbnail becoming the lightbox. A header that stays put while content changes [20]. **When they're decoration:** a fancy wipe on every page change. Rauno's point is that an elaborate route transition is lovely on a one-off microsite, but not as the navigation for a whole site [28].

---

## 6. Performance rules for animation

1. **Animate `transform` and `opacity` only.** They skip layout and paint and go straight to compositing [2][24]. `height`, `width`, `top`, `left` and `margin` trigger layout for siblings too. `background-color` and shadows repaint every frame [7][23]. In the web.dev comparison, moving a box with `top`/`left` dropped ~50% of frames, against ~1% with `transform` [23].
2. **Fake expensive properties.** To animate a shadow, put the shadow on a pseudo-element and fade its opacity [30]. To reveal something, animate `clip-path` instead of height, which also avoids layout shift [25]. For layout changes, FLIP (animate a transform from old position to new) [24].
3. **Never `transition: all`.** List the properties you mean [6][7].
4. **Prefer CSS, then the Web Animations API, then JS libraries** [6]. CSS/WAAPI animations of transform and opacity stay smooth when the main thread is busy. `requestAnimationFrame`-driven libraries don't [2]. Vercel's dashboard tab indicator dropped frames during page loads until it moved to CSS [2].
5. **`will-change` sparingly.** It can fix the CPU→GPU hand-off "snap" on text [7], but every layer costs memory and can hurt on low-end phones [23][24]. Don't apply it globally [24].
6. **Don't drive many children from a CSS variable on a parent.** It forces style recalculation for every descendant on every frame [26].
7. **Budget:** 60 fps leaves ~16.6 ms per frame [7]. Compositing during scroll or transitions should stay around 4–5 ms [24].
8. **Use scroll timelines, not scroll listeners,** for scroll-linked effects [19]. Use IntersectionObserver (not a heavy library) for one-off "in view" triggers [25].
9. **Video, not GIF,** for looping clips: `<video autoplay muted loop playsinline>` with a still fallback, and honour reduced motion [6].
10. **Test like a client's customer:** a mid-range Android phone, iOS Low Power Mode, CPU throttling, the DevTools FPS meter and Paint Flashing [6][7][23].

---

## 7. AI-generated motion clichés, and what to do instead

| Cliché | Why it reads as "AI / template" | Better |
|---|---|---|
| Every section fades and slides up on scroll | Same motion everywhere means motion explains nothing. Novelty becomes noise [28] | No entrance motion on content. Spend the motion budget on one signature interaction (§4). If you stagger, do it once on first load [28][29] |
| Every card lifts and gets a bigger shadow on hover | Implies everything is clickable. Repeated constantly. Shadow animation repaints [3][30] | Hover only on genuinely interactive items, gated to fine pointers [35]. Use a contrast/colour shift plus a pressed state [4][6]. If you lift, fade a pseudo-element shadow [30] |
| 600–1000 ms eases on buttons, menus, tabs | Feels slow and disconnected [3][14] | UI under 300 ms, exits faster than entrances [3][14][15] |
| Things pop in from `scale(0)` or bounce | "Comes out of nowhere"; bounce clashes with a calm brand [4] | `scale(0.95)` + opacity, origin-aware [4][5]. Damped springs if any [8] |
| Parallax hero, scroll-jacking, horizontal scroll sections | Top vestibular triggers. Fights the user's scroll [11][12][17] | Static or barely-moving hero. Content scrolls normally |
| Auto-playing testimonial / logo carousels | No control; known trigger [11][6] | Static grid, or user-driven with pause and buttons [6] |
| Counters ticking up ("1,200+ happy customers") on scroll | Decorative value change with no real data behind it | Just print the number. Animate values only when *the user* changed them (estimator) [13] |
| Preloader or intro sequence on every visit | Taxes every visit [28] | First visit only, or nothing [28] |
| Same `ease`/`linear` everywhere, `transition: all` | Weak curves; animates things you didn't mean to [4][7] | A small set of easing/duration tokens (§2.3) |
| Symmetric hover in/out | Feels mechanical | Fast in, relaxed out [7] |
| Ignoring reduced motion, or killing *all* animation globally | Harmful, or needlessly flat [10] | Swap movement for fades [12] |
| Keyframed toasts and indicators | Jump when retriggered [27] | Interruptible transitions [2][27] |

Other tells I see often: typewriter headlines, gradient blobs drifting behind the hero, custom cursor followers, magnetic buttons. Each is fine in exactly one place on a portfolio site, and wrong on a dentist's homepage. The honest test is Villar's: turn it off, and if nothing feels broken, it was decoration [32].

---

## 8. Sources

All read in full in October 2026 via curl or text extraction. Emil Kowalski's posts show no date on the page; where I could find one, the Wayback Machine first-capture date is given as a lower bound. "Updated" dates are as shown on the page.

## Sources

[1] https://rauno.me/craft/interaction-design — Rauno Freiberg — Invisible Details of Interaction Design (Jul 2023)
[2] https://emilkowal.ski/ui/great-animations — Emil Kowalski — Great Animations (undated on page)
[3] https://emilkowal.ski/ui/you-dont-need-animations — Emil Kowalski — You Don't Need Animations (undated on page)
[4] https://emilkowal.ski/ui/7-practical-animation-tips — Emil Kowalski — 7 Practical Animation Tips (undated on page)
[5] https://emilkowal.ski/ui/good-vs-great-animations — Emil Kowalski — Good vs Great Animations (undated on page; archived Apr 2025)
[6] https://vercel.com/design/guidelines — Vercel — Web Interface Guidelines (living document, read Oct 2026)
[7] https://www.joshwcomeau.com/animation/css-transitions — Josh W. Comeau — An Interactive Guide to CSS Transitions (Feb 2021, updated May 2026)
[8] https://www.joshwcomeau.com/animation/a-friendly-introduction-to-spring-physics — Josh W. Comeau — A Friendly Introduction to Spring Physics (Sep 2020, updated Nov 2025)
[9] https://www.joshwcomeau.com/animation/linear-timing-function — Josh W. Comeau — Springs and Bounces in Native CSS (Oct 2025)
[10] https://www.joshwcomeau.com/react/prefers-reduced-motion — Josh W. Comeau — Accessible Animations in React (May 2020, updated Apr 2026)
[11] https://alistapart.com/article/designing-safer-web-animation-for-motion-sensitivity — Val Head — Designing Safer Web Animation for Motion Sensitivity, A List Apart (Sep 2015)
[12] https://www.smashingmagazine.com/2020/09/design-reduced-motion-sensitivities — Val Head — Designing With Reduced Motion For Motion Sensitivities, Smashing (Sep 2020)
[13] https://medium.com/ux-in-motion/creating-usability-with-motion-the-ux-in-motion-manifesto-a87a4584ddc — Issara Willenskomer — The UX in Motion Manifesto (Mar 2017)
[14] https://www.nngroup.com/articles/animation-duration — Page Laubheimer, NN/g — Executing UX Animations: Duration and Motion Characteristics (Feb 2020)
[15] https://m3.material.io/styles/motion/easing-and-duration/applying-easing-and-duration — Google Material Design 3 — Easing and duration (read Oct 2026)
[16] https://developer.apple.com/design/human-interface-guidelines/motion — Apple HIG — Motion (change log to Sep 2025)
[17] https://www.w3.org/WAI/WCAG22/Understanding/animation-from-interactions.html — W3C WAI — Understanding SC 2.3.3 Animation from Interactions (updated Sep 2025)
[18] https://developer.chrome.com/docs/css-ui/scroll-driven-animations — Bramus Van Damme — Scroll-driven animations, Chrome for Developers (May 2023)
[19] https://developer.chrome.com/blog/scroll-animation-performance-case-study — Yuriko Hirota — Scroll-driven animations performance case study, Chrome for Developers
[20] https://developer.chrome.com/docs/web-platform/view-transitions/same-document — Jake Archibald & Bramus — Same-document view transitions (Aug 2021, updated Sep 2024)
[21] https://developer.chrome.com/docs/web-platform/view-transitions/cross-document — Bramus — Cross-document view transitions (updated Apr 2024)
[22] https://developer.mozilla.org/en-US/docs/Web/CSS/@starting-style — MDN — @starting-style
[23] https://web.dev/articles/animations-guide — Kayce Basques & Rachel Andrew — How to create high-performance CSS animations, web.dev (updated Oct 2020)
[24] https://web.dev/articles/stick-to-compositor-only-properties-and-manage-layer-count — Paul Lewis — Stick to Compositor-Only Properties and Manage Layer Count, web.dev (Mar 2015)
[25] https://emilkowal.ski/ui/the-magic-of-clip-path — Emil Kowalski — The Magic of Clip Path (undated on page)
[26] https://emilkowal.ski/ui/building-a-drawer-component — Emil Kowalski — Building a Drawer Component (undated; archived Nov 2023)
[27] https://emilkowal.ski/ui/building-a-toast-component — Emil Kowalski — Building a Toast Component (undated on page)
[28] https://rauno.me/craft/novelty — Rauno Freiberg — Novelty (Feb 2026)
[29] https://rauno.me/craft/depth — Rauno Freiberg — Designing Depth (Jul 2024)
[30] https://rauno.me/craft/nextjs — Rauno Freiberg — Crafting the Next.js Website (Apr 2023)
[31] https://paco.me/writing/disable-theme-transitions — Paco Coursey — Disable transitions on theme toggle (Mar 2020)
[32] https://medium.com/bridge-collection/improve-the-payment-experience-with-animations-3d1b0a9b810e — Michaël Villar — Improve the payment experience with animations (Stripe Checkout) (Apr 2014)
[33] https://bjk5.com/post/44698559168/breaking-down-amazons-mega-dropdown — Ben Kamens — Breaking down Amazon's mega dropdown (Mar 2013)
[34] https://linear.app/now/linear-liquid-glass — Robb Böhnke, Linear — A Linear spin on Liquid Glass (Oct 2025)
[35] https://developer.mozilla.org/en-US/docs/Web/CSS/@media/hover — MDN — hover media feature
