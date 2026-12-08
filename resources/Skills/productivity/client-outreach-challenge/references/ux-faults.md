# Real UX faults: what to pitch (and what not to)

Ansh's rule: pitch only **real UX faults**, meaning things that break, mislead or
embarrass a visitor who is trying to call, book or buy. Owners already know their
site "looks old", so that pitch doesn't work and gets no replies.

## Never pitch these

- "looks old / dated / outdated", "stuck in 2016", any comment on the design era.
- The footer copyright year ("your footer says 2017"). Don't use the word "footer"
  in a way that points at the year.
- Old desktop-builder layouts on their own: Adobe Muse (`<meta name="generator"
  content="2017.0.0.xxx">`, `muse-uid`), Serif WebPlus (`wpscripts/`), hand-coded
  fixed-width XHTML pages. Ansh saw several of these .co.uk sites and judged the
  "same template" look as likely intentional. Skip the site unless it also has a
  real fault from the list below.
- Weak signals that can't stand alone: missing alt text, old jQuery, script count,
  no meta description. Mention them only to Ansh in the report, not in the email.

## Real faults, strongest first (verify each one in the browser)

1. **Template contact details**: contact page with `123 Street, New York`,
   `info@example.com`, `+012 345 6789`, "Your Site Name". The "Call/Book" button
   leads to it.
2. **Placeholder text visible to visitors**: Lorem ipsum, "Dolores sed duo clita"
   (HTML Codex filler), "Client Name", "Blog Title 3", "New post with image",
   "Service 1/2/3" in dropdowns, "Sample Page", "Hello world!", template
   testimonials ("John Miller", "Mary Doe") with filler text.
3. **Raw code on the page**: PHP like `query->meta_finder(...)`, `<?php`,
   "Warning: Undefined", "Deprecated:", shortcodes like `[contact-form-7 ...]`.
4. **Dead CTAs**: Book/Appointment/Contact/service boxes linking to `#`, an empty
   href, or a 404. Booking links pointing to a dead domain.
5. **Contact that can't work**: published email on a domain with no MX/NS
   (`dig +short MX domain`), broken form, WhatsApp link to the wrong number.
6. **Phone not tap-to-call** (no `tel:` link), only alongside a stronger fault.
7. **Mobile breakage on a responsive site**: business name or menu cut off, page
   wider than the screen (`scrollWidth > innerWidth`), text overlapping, a sticky
   header eating a big part of the screen, popups that can't be closed.
8. **Broken pieces**: broken images, expired Facebook-CDN images, map embeds
   erroring, Instagram/review widgets showing errors.
9. **Copy glitches visitors see**: glued text ("best dentalread more"), duplicate
   FAQ questions, typos in headings or the country name, a browser-tab title that
   is still the template's name ("DentCare - Dental Clinic Website Template").
10. **Security errors**: an expired or invalid SSL certificate (a 526 or browser
    warning page), not just "http only".

## How to verify (Elementor/theme sites hide a lot)

- Raw HTML often contains Lorem ipsum that visitors never see (collapsed tabs,
  hidden slides, 0-height blocks). Before citing it, scroll the page slowly to
  trigger animations, `scrollIntoView` the text node and check its parents for
  `display:none`, `visibility:hidden`, `opacity:0` or zero height. For accordions
  (FAQ), click the question and screenshot the open answer.
- Check at phone width (390x844, mobile UA) and screenshot every claim.
- Aim for 2+ verified faults per lead and list them all to Ansh. In the email
  use only the 1–2 most visible, described in plain non-technical words (see the
  "say it like this" table in `references/email-playbook.md`).

## Search queries that surface these faults

Search engines index visible text, so placeholder content is easy to find:
- `"lorem ipsum" <niche> <city>` (dentist Dublin, beauty salon Dubai, car repair
  Limerick, physiotherapy Cork, salon Malta, dental clinic Sharjah)
- `"Hello world!" "Sample Page" <niche> <country>`
- `"Just another WordPress site" <niche> <city>`
- `"Deprecated:" "wp-content" <niche> <country>`, `"Warning: Undefined" <niche> <city>`
- `"info@example.com" <niche> <city>`, `"123 Street, New York" clinic <city>`
- `"123 Fifth Avenue" "info@example.com" <trade>`: surfaces small owner-run
  Astra starter-template sites (landscapers, painters, auto shops) with fake
  contact blocks, dead "Get A Quote" buttons and "Hello world!" homepages.
- `"123 Fifth Avenue" "info@example.com" <trade>` with trade = cleaning services,
  auto repair, plumbing, landscaping filled a whole US run fast. The car-wash
  Elementor kit (`+1 910-626-85255`, "Make An Appointment / Get In Touch") is
  reused by carpet cleaners and pressure washers whose /services/ page still
  sells "Underbody Wash" with "Click edit button to change this text": a funny,
  plain-words hook. Also check the footer for a leftover template brand name
  ("Electric Scooters" on an engine shop, "Green Gardener" logo).
- Astra "Landscaping" starter-kit phrases find owner-built US lawn-care sites
  with visible filler fast: `"A line about the service you've mentioned above"
  lawn care`, `"Is you worker is certified" lawn`, `"Let us now emphasize on the
  main benefits" landscaping`. Typical citable faults: hero says "make sure it is
  attractive", 4 identical testimonials (Nadine Berger, Fashion Designer), phone
  box or social icons linking to `#`. Skip hits whose emails include a marketing
  agency (foundlocalmarketing@, wayupgraphics) or that credit one in the footer.
- `"Is you worker is certified" lawn` hits (US/Canada) filled a whole run: open
  each FAQ answer (some still read "Use this space to answer the commonly asked
  question..."), check the hero phone number's href (often `#`), "Get A Free
  Quote" buttons linking to `#`, and the /services/ page (Lorem testimonials by
  "Nadine Berger, Fashion Designer"). One kit variant's hero calls a lawn company
  "a beacon of responsible business consulting".
- `"A line about the service you've mentioned above" co.uk` and `"An attractive line
  about the heading above" co.uk`: the same Astra landscaping kit is reused by UK
  businesses that are NOT gardeners (beauty salon, pharmacy, glazier, florist), so
  the homepage sells "Fertilization / Waste Disposal" for a salon: a great plain-words
  hook. About half the hits carry a footer credit ("Powered by algorythms",
  "Developed by Mac Studios", "Powered by RQamar"); read the footer first. Unlinked
  but Google-indexed `/home/` drafts of the kit count as a fault (searchers land there).
- On contact blocks, list every `tel:`/`mailto:` href and `dig` every email domain:
  an EMAIL heading wired to a stranger's phone number, or a misspelled email domain
  with no MX/A, are strong faults that look fine in a screenshot.
- `"Just another WordPress site" <trade> UK` (roofing, plumbing, electrician):
  the tab-title hit itself is weak, but these owner-built sites often also have
  a linked "Sample Page" (bike messenger + dog named Jack), dead About links,
  critical-error pages or typos. Productive for UK trades.
- `"Got any book recommendations?" "Get In Touch" ltd UK <trade>` or
  `"Mindblown: a blog about philosophy" <trade>`: real businesses whose homepage
  is still the blank default WordPress theme, with a dead "Get In Touch" button.
  Most hits are blogs/universities; filter to trade names.
- `"Hello world!" "Sample Page" <trade> UK co.uk`: also surfaces sites whose
  published email is on a dead domain (check every listed address with `dig`).
- `"Medicross Health Care Center" clinic`: UAE/other clinics on the Medicross
  theme whose hero still says "Welcome to Medicross Health Care Center" (tab
  title "Home 1 - Medicross"). Same theme hides its Lorem in 0-height blocks on
  some sites (dallasmc.ae), so confirm width/height first.
- `"info@example.com" salon Dubai`: many owner-run UAE salons. Compare each
  mailto/tel href with the text shown: TNQ's visible Gmail address opened an
  email to a different salon, and its phone lines dialed other numbers.
- `curl -sL -w '%{http_code} %{url_effective}'` every Book Now href: internal
  `/book-an-appointment/` pages often redirect to an old booking provider that
  now shows a Cloudflare 526 error (Baily Point Physio, Galway).
- `"123 Fifth Avenue" "info@example.com" painting contractor` surfaces mobile car
  detailers on the car-wash kit: footer on every page still shows 123 Fifth Avenue,
  contact@example.com and "Call Toll Free 1800 254 2681", Lorem testimonials
  (Dennis Burke, Carol Greene), top "Book Now" to `#`. Several hide their real
  email only in JSON-LD (skip those).
- The Astra landscaping kit's counters (698 / 1,106 / 4,469 / 754, "Tons Of Goods",
  "Home Delivery") are theme defaults reused on unrelated sites. Note them to Ansh
  but don't pitch them as fake; the kit's FAQ filler is sometimes white on white
  on phones (invisible), so cite the blank section, not the filler.
- `"Click edit button to change this text" plumber co.uk` surfaces UK plumbers on
  one Elementor plumbing kit ("Serving Our Clients For Over 25 Years"): every
  service box still says "Click edit button...", More/Quote buttons link to `#`,
  some show "MY WORDPRESS" as the business name. Google-indexed `/home/` drafts of
  this kit show the American emergency number +1 910-626-8525 under a UK logo.
  About a third carry a footer credit ("Powered by Real Fun Company", Kyle Infotech).
- Read every `tel:` href against the number printed beside it: a mobile number
  wired to a different number (Siam Day Spa) or a body-text number one digit short
  (Bay Pest Control) are strong, plain-words faults.
- `"Click edit button to change this text" <trade>` (carpet cleaning, roofing
  contractor, electrician, hair salon, pest control) filled a US run fast. The
  filler usually sits on ONE inner page (a city landing page like "Roofer Golden
  CO", a service detail page, an About "Meet the Owner" bio), so open the hit URL
  itself, then curl sibling pages to say which ones carry it. Barber/salon kits
  sometimes keep the demo's industrial list ("Crankshaft Repairs", "Diesel
  diagnostic"): a great plain-words hook. Hit domains often show "Site by <agency>"
  in the footer; check before auditing deeper.
- `"Click edit button to change this text" electrician co.uk` / `roofing co.uk`:
  UK trades on the US plumbing kit often still show the kit's American numbers
  (+1 910-626-8525 under "Give us a call today") and plumbing FAQs in fake Latin
  on an electrician site. Roofing hits on the `rt-slider` kit carry "unknown
  printer took a galley of type" filler in "Who We Are". Also read every h1/h2:
  a heading typo ("York's number roofing company") is a clean, non-technical hook.

- `"Click edit button to change this text" <trade> co.uk` with trade = cleaning
  company, window cleaning, dog grooming, car repair garage, driving school filled
  an EU run fast. Prefer hits on the homepage URL; read every testimonial's text
  (one praised a different company, "Eagle Exterior Cleaning", on SSE's homepage)
  and compare headings with the area named elsewhere ("Crystal Place" heading vs
  "Crystal Palace" on the services page). Before citing an inner filler page as
  linked, check the menu's real href: SSE's menu pointed to /services-3/ (clean)
  while /services/ (plumbing kit) was orphaned. `audit.py` does not flag this
  filler; use the browser text search.

- `"Click edit button to change this text" <trade> co.uk` with trade = driving
  school, removals / man and van, painter decorator, photographer, physiotherapy
  OR massage, plus `... Ireland .ie` filled a 10-lead EU run. Good hooks found:
  copy still naming the theme's demo business ("rely on Example Driving School"),
  an FAQ repeating "Proin Gravida Nibh Vel Velit Auctor Aliquet?" four times,
  testimonial sliders signed "John Doe, CEO", package descriptions reading "I am
  text block.", clashing prices ("First Lesson GBP30" vs "JUST GBP36"). Roughly
  half the hits carry a footer credit or have no published email; `triage.py`
  weeds those out before the browser.

- `"Click edit button to change this text" <trade>` with trade = garage door repair,
  moving company, towing service, tree service removal, handyman services, painting
  contractor filled a 10-lead US run. Good hooks: a footer email misspelled on every
  page ("garagedoorrepairofreseville"), "We Have Tow Trucks in [cities]", homepage
  reviews by "Juli Charls, Manager" in filler, an FAQ answering "Is towing rough on my
  car?" with filler, a footer phone linked to an old web.archive.org page. Locksmith
  and junk-removal hits are mostly agency or lead-gen sites; skip fast.
- `"Emergency Plumbing" "We are open 24/7/365"` plus a non-plumbing trade finds the
  plumbing kit reused by pool cleaners, restoration companies and painters ("24/7
  Plumbing" boxes, 123 Fifth Avenue footer). Many publish only `contact@plumber.com`
  (skip: no real email).
- Check every published email's domain with `dig`: a typo'd domain with no DNS
  (pinteywoodspainting.com) is a great fault, but if it's the ONLY address the lead
  is contact-form only (skip and tell Ansh).

Filter results to the business's own domain, then verify in the browser.

## Verification tricks that worked

- Unstyled page on phone (giant icons, menu as a bullet list): `fetch()` each
  `link[rel=stylesheet]` href in the page; 500s on `uploads/elementor/css/*`
  prove the styling really fails for visitors, not just in automation.
- Empty social feed: a Twitter/X timeline widget whose iframe height is 0 means
  visitors see only the heading and "Tweets by @...". Citable as an empty box.
- Typo inside a rotating slider: click `.et-pb-arrow-next` (Divi) until the
  slide's text has width > 0, then screenshot it.
- A second, misspelled email on the contact page: `dig MX` and `dig A` both
  empty means messages to it vanish; strong, plain-words fault.
