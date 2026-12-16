# 07 — UX for small local-business websites: what makes people call, book, visit and trust

Compiled 15 October 2026 for local-business redesign work (salons, garages, clinics, dentists, physios, landscapers, cleaners, roofers; UK, Ireland, UAE, USA, Canada).

**How to read this.** Every factual claim has a number in brackets that points to the source list at the end. Lines marked *Practice note* are my own recommendations drawn from the evidence, not findings. Items marked [unverified] are things I believe but did not confirm from a primary source in this session.

**Evidence strength, roughly:**
- Strong: large behavioural datasets (Google/SOASTA speed model, HTTP Archive, Microsoft dwell-time data via NN/g, Baymard benchmarks) and law/regulator text (CMA, FTC, CQC, GDC, DHA, CSLB).
- Medium: qualitative usability studies (most NN/g and Baymard articles, GOV.UK pattern research), consumer surveys (BrightLocal, Ofcom).
- Weaker: old or self-interested surveys (Google/Ipsos 2013 click-to-call, which comes from an ad seller; the Zbooni/YouGov WhatsApp poll, which was commissioned by a WhatsApp-commerce vendor).
- Most consumer data is US-only (BrightLocal) or UK-only (Ofcom). Treat percentages as direction, not as local truth for Dubai or Toronto.

---

## The short version

1. People decide in about 10 seconds whether to stay, so the first screen must say what you do, where, when you're open and how to get in touch.[6]
2. Hours, prices, address and phone are what local searchers actually look for.[38][2]
3. The phone is still the main conversion for local services. Make it one tap, never hide it, and put the hours next to it.[37][2]
4. WhatsApp is near-universal in the UK and the preferred business channel in the UAE. Offer it as well as the phone, not instead of it.[35][36]
5. Real photos of real staff and premises get looked at. Stock photos get ignored.[3][4]
6. Reviews decide the shortlist. Show a live Google rating with the count, keep it recent, and never cherry-pick or fake it, because both are now illegal in the UK and US.[1][30][31]
7. Show prices or price ranges. Sites that hide rates get ruled out within seconds.[4][40]
8. Forms: 3–5 fields, no account, validate when the user leaves a field, specific error messages.[2][22][23]
9. Speed targets: LCP ≤ 2.5 s, INP ≤ 200 ms, CLS ≤ 0.1, measured on real mobile users. Fewer than half of mobile sites pass.[14][17]
10. Healthcare and trades have legal display rules (CQC, GDC, HCPC titles, DHA, CSLB licence numbers). Getting these right is a trust signal and protects the client.[28][29][41]

---

## 1. What visitors to a local-business site want first

### The first 10 seconds decide the visit
Microsoft data on 2 billion page visits (analysed by NN/g) shows that the chance of leaving is highest in the first 10 seconds. If a page survives about 30 seconds, people often stay for minutes.[6] NN/g's conclusion is that you must state your value proposition within 10 seconds.[6] People also read only about a quarter of the text on the pages they do visit.[6]

Attention sits at the top of the page. In NN/g's 2018 eyetracking analysis (120 people, 130,000+ fixations), 57% of viewing time was above the fold and 74% was in the first two screens.[5] NN/g's advice: put key business and user goals at the top and keep major calls to action above the fold.[5]

### What local searchers are actually looking for
- **Opening hours.** In Google/Ipsos research on UK smartphone users (late 2014), business hours were the local feature searched for most often, in every sector.[38]
- **Prices.** The same study found prices were the most relevant information across all sectors.[38]
- **Address, phone, hours and time zone.** NN/g's contact-page research says to show local addresses and phone numbers, link addresses to a map app, and include hours of operation.[2]
- **Proof.** After reading positive reviews, 54% of US consumers go on to visit the business's website, up from 32% in 2019.[1] Two-thirds (66%) keep researching after a positive review, and only 34% are ready to buy or book straight away.[1] So the website is where the decision gets made, and it has to back up what the reviews said.

### The questions the first screen must answer
*Practice note*, built from the evidence above:

| Question | What to show above the fold on mobile |
|---|---|
| What? | One plain sentence: service + who it's for ("Family and NHS dentist", "MOT, servicing and repairs"). No slogans. |
| Where? | Town/area plus "Get directions", or for trades the list of areas covered. |
| When? | Today's hours or "Open now — closes 6pm", plus out-of-hours response time. |
| How much? | "From £X" or a price range for the top 2–3 services, or a link to the price list. |
| How do I get in touch? | Tap-to-call button, WhatsApp button (UK/UAE), and "Book online" if there's a booking system. |
| Can I trust you? | Google star rating + number of reviews (live, linked), plus one key credential. |

### What wastes the first screen
- **Decorative hero images.** NN/g eyetracking shows people ignore big feel-good images that are purely decorative.[3]
- **Auto-rotating carousels.** In an NN/g test, a user never saw a £100 offer in a rotating panel. Because the panel rotated, the offer was on screen only 20% of the time, and users tend to assume moving things are ads.[11]
- **Vague labels.** Clever navigation labels stop people judging whether the content they need exists, which damages trust.[4] NN/g found users look for the label "Contact Us" specifically, in the top-right corner or the footer.[2]
- **Asking for details before giving anything.** NN/g saw users distrust a site that asked for an address before showing any content.[4]

### Keep the website and Google Business Profile consistent
Google says local ranking depends mainly on relevance, distance and prominence. It tells businesses to keep the address, hours (including special hours) and category complete and accurate.[33] Prominence partly depends on reviews and links.[33] BrightLocal also advises keeping website and listing information accurate because AI tools now recommend local businesses: 45% of US consumers used ChatGPT-type tools for local recommendations in 2026, up from 6% the year before.[1] *Practice note:* hours, phone, address and services should match exactly between the website, the Google profile and any booking system.

---

## 2. Trust signals that work, and fake ones that backfire

### What works

**Real photos of the actual people and premises.** In NN/g eyetracking, a user spent 10% more time on staff portrait photos than on the biographies, even though the bios took up 316% more space. The point is that these were real employees, while stock photos of generic people were ignored.[3] Stanford's credibility research (three years, 4,500+ participants) also found that showing a real organisation helps: list a physical address, show a photo of the offices, and show the real people behind the business.[26] In NN/g's study of cleaning-company sites, users wanted photos of the work being done and of who would do it, not just finished rooms. Generic end-result photos were treated as filler.[4] *Practice note:* budget for a half-day photo shoot. NN/g's own line is that a great photographer can add a fortune to a site's business value.[3]

**Show the whole range of customers you serve.** Cleaners whose portfolio showed only big condos and offices put off people with small homes. People don't want to feel like second-rate customers.[4]

**Reviews, shown honestly and with the right numbers.**
- 97% of US consumers read reviews for local businesses, and 41% "always" do, up from 29%.[1]
- 47% won't use a business with fewer than 20 reviews, 74% only care about reviews from the last three months, and 31% will only use a business rated 4.5 stars or higher (up from 17%). 68% need at least 4 stars.[1]
- The most important factor is consistency: other reviews that say similar things.[1]
- 89% expect owners to reply to reviews. Generic, templated replies put off 50%.[1]
- In Northwestern's Spiegel Research Center data, purchase likelihood with five reviews was 270% higher than with none. Ratings in the 4.0–4.7 range converted best, and near-perfect 5.0 scores converted less well because they look too good to be true.[27]
- People trust reviews on outside sites more than testimonials on the business's own site, and they suspect that a company site shows only positive reviews.[4] Linking out to those reviews signals confidence.[4]

*Practice note:* show the live Google rating and review count with a link to the full Google reviews, plus three or four recent, dated, named reviews that reflect the overall pattern. Don't hand-pick a "best of" wall.

**Upfront disclosure.** NN/g's four trust factors (first identified in 1999 and reconfirmed in 2016) are design quality, upfront disclosure, comprehensive and current content, and connection to the rest of the web.[4] One test user dismissed a cleaning company after 35 seconds because it didn't show its rates and wanted people to write in instead.[4]

**Visible contact details.** Showing a phone number tells people you want to be reached. Hiding it makes the business look evasive and unreliable.[2] Stanford lists clear contact details (phone, physical address, email) as a simple credibility boost.[26]

**Credentials and expertise, stated precisely.** Give team members' credentials and make any respected affiliations clear.[26] For regulated professions, see section 6.

**Signs the site is looked after.** People rate sites as more credible when they look recently updated, and typos and broken links hurt more than most owners think.[26] An NN/g participant lost confidence in a moving company after one spelling mistake on its homepage.[4]

### Fake or clumsy signals that backfire
- **Stock photos of "smiling team" models.** They get ignored at best,[3] and they undercut the "real organisation" signal.[26]
- **Fake, bought or staff-written reviews.** In the UK these have been explicitly banned since April 2025 under the DMCC Act. The ban covers fake reviews, hidden incentivised reviews, and publishing genuine reviews in a misleading way.[30] The US FTC's 2024 rule bans fake reviews (including AI-generated ones), paying for reviews of a particular sentiment, undisclosed insider reviews, and claiming that displayed reviews are all or most of them when negative ones were suppressed.[31]
- **Cherry-picked testimonials.** The CMA names suppressing genuine negative reviews, selectively promoting positive ones, and leaving up outdated reviews after the service has materially changed as ways a trader can break the law.[30] It also says even a small trader publishing its own customers' reviews must take reasonable, proportionate steps to stop fake ones.[30]
- **Asking for reviews in return for a discount.** 11% of US consumers were offered an incentive specifically to write a positive review. BrightLocal notes that this can bring an FTC fine.[1]
- **A perfect 5.0 from a handful of reviews.** It converts worse than a believable 4.x.[27]
- **Pop-ups and heavy promotion.** Stanford advises restraint with promotional content and warns that pop-ups cost credibility.[26]
- **Superlatives in healthcare.** Dubai's health regulator bans words such as "the best", "unique" and "the only" in medical advertising.[43] The UK GDC forbids implying specialist status unless the dentist is on a specialist list.[29]

---

## 3. Contact and booking

### Phone: still the main conversion for local services
In Google/Ipsos research with 3,000 recent mobile purchasers (2013), 70% said they had used click-to-call from search results. In local services, 76% said they would call to schedule an appointment.[37] Nearly half said that having no call option would frustrate them and make them more likely to choose another brand.[37] Caveats: this is old, and it comes from a company that sells call ads. NN/g's independent usability work points the same way. Most participants preferred to talk to a real person on the phone, and used email or chat only when the matter wasn't urgent.[2]

*Practice note:* on mobile, make the number a real `tel:` link in international format (`tel:+44…`, `tel:+971…`). Show it as a big button in the header and a sticky bottom bar. Show "Mon–Fri 8am–6pm, Sat 9am–1pm" right beside it. GOV.UK warns that phone links can confuse people on devices that can't make calls,[25] so on desktop show the number as plain, selectable text.

### Hours and reply times next to every channel
GOV.UK's tested contact pattern says to give opening hours, explain exceptions such as bank holidays, tell people how long they'll wait for a reply, and list social media channels last.[24] NN/g found most users expect a reply to an email or form within 24 hours and don't want to wait more than a few minutes on the phone or chat. Its advice is to state availability and reply times for each channel, then keep those promises.[2]

### WhatsApp (important for the UK, Ireland and UAE)
- UK: 90% of online adults used WhatsApp in 2025, and 74% used it every day (up from 64% in May 2024).[35]
- UAE: in a YouGov poll of 1,000 residents commissioned by Zbooni (a WhatsApp-commerce vendor, so treat with care), 65% had used WhatsApp for a product or service enquiry in the past year, compared with 55% who used a call centre and 48% who used email. 85% wanted businesses to offer WhatsApp.[36] The same poll found 87% want a real person rather than a chatbot.[36]
- NN/g's rule for any extra channel: offer it only if trained people actually staff it, and never as the only channel.[2]

*Practice note:* use a `https://wa.me/<number>?text=` link with a pre-filled message such as "Hi, I'd like to book…". Put it next to the call button, show staffed hours and the usual reply time, and keep the phone visible too.

### Address, maps and directions
- Link the address so it opens the phone's map app.[2]
- On mobile, embedded interactive maps cause problems. People trying to scroll the page end up panning the map, pins are too small to tap, and maps respond slowly on poor connections. In NN/g's tests no user missed a map when only a list with distances was shown.[8]
- Finding a physical location is a three-step task (find the locator, use it, get there), and failing any step loses the customer. NN/g measured 63% success on big brands' locators, and each extra guideline followed raised success by about 7%.[9]

*Practice note:* for a single-location business, use a static map image or plain address card with a "Get directions" button. Add parking, the nearest landmark and an entrance photo. Keep a full map only on the contact page, with side margins so people can still scroll past it.

### Contact forms
- Offer a form only as well as the phone, never instead of it. Keep it to 3–5 fields and never make people create an account to get in touch.[2]
- Baymard's e-commerce data: 18% of US shoppers abandoned a purchase because the site wanted them to create an account, and 17% because the process was too long or complicated.[21]
- Mark both required and optional fields. When only optional fields were marked, 32% of test users triggered a validation error.[20] Only ask for a phone number if you need it, and say why.[25] In a Baymard survey, 15% said they would never give out their phone number.[20]
- Validate as people go, but not too early. In Luke Wroblewski's test, inline validation gave 22% higher success, 22% fewer errors, 31% higher satisfaction and 42% faster completion. Validating after each field ("on blur") beat validating while typing, and showing errors before people had typed anything was worst.[22] Baymard confirms this: avoid premature validation, remove the error as soon as it's fixed, and validate on blur. 31% of sites still have no inline validation.[18]
- Error messages: show them next to the field and in a summary at the top, keep everything the person already typed, and make each message specific about what went wrong and how to fix it.[23]
- Phone fields: `type="tel"` and `autocomplete="tel"`, accept any format (spaces, brackets, +44), no input masks, and don't reformat what people typed.[25]
- Mobile keyboards: a numeric keyboard makes each key 521% bigger than the standard one, yet 54% of sites failed to trigger optimised keyboards. Turn autocorrect off for names, addresses and emails.[19]

### Booking widgets
There's no peer-reviewed study of salon or clinic booking widgets in my sources, so these are inferences from the checkout and form research.
- No forced account. This was the 18% abandonment reason above.[21]
- Show the full price, deposit and any fees before the final step. "Extra costs too high" is the top fixable abandonment reason at 40%, and 12% left because they couldn't see the total up front.[21] In the UK, a headline price followed by mandatory charges added later ("drip pricing") is now banned.[40]
- *Practice note:* let people pick the service first, then the person, then the time. Show real availability. Confirm by SMS/WhatsApp and email with an "add to calendar" link. Keep a "Prefer to call?" link visible on every booking step.
- US health clinics: HHS guidance says tracking tools on an unauthenticated page that lets people schedule appointments may have access to protected health information in certain circumstances.[32] A June 2024 court ruling vacated part of that guidance, so get the clinic's compliance adviser to sign off before adding Meta or Google ad pixels to booking flows.[32]

---

## 4. Mobile and speed

### Targets (Core Web Vitals)
- **Good:** LCP ≤ 2.5 s, INP ≤ 200 ms, CLS ≤ 0.1, met at the 75th percentile of real page loads, measured separately for mobile and desktop.[14]
- **Poor:** LCP > 4 s, INP > 500 ms, CLS > 0.25.[15]
- **Where the web is:** in 2025 only 48% of mobile sites had good Core Web Vitals (56% on desktop). 62% of mobile pages had a good LCP.[17] Images are the LCP element on 76% of mobile pages, and most are still JPG (57%) or PNG (26%).[17] So the hero image is usually the thing to fix.

### Why it matters for leads
- Google's neural-network model (Google/SOASTA, 2017) found that as load time goes from 1 to 10 seconds, the probability of a mobile visitor bouncing rises by 123%.[12]
- In Google's 2018 sample of 11 million mobile landing pages, 70% took more than 5 seconds to show the content above the fold, and 79% weighed over 1 MB.[12] Simply compressing images and text could save more than 250 KB on 25% of pages.[12]
- In the Google/Deloitte "Milliseconds Make Millions" study (37 brands, 30m sessions, 2020), a 0.1 s mobile speed improvement on lead-generation sites came with a 21.6% uplift in people moving from the first form step to submission.[13] Honest caveat: in that same lead-gen sample, overall conversion rates did not rise.[13]
- Vodafone Italy improved LCP by 31% and got 8% more sales in an A/B test.[16]

### Touch and layout
- Make tap targets at least 1 cm × 1 cm physical size, and bigger for primary actions or for people on the move.[10] The accessibility floor is WCAG 2.2 AA: at least 24 × 24 CSS pixels, or enough spacing around the target.[39]
- *Practice note:* use a sticky bottom bar on mobile with Call | WhatsApp | Book (or Directions), about 56–64 px tall. No autoplay video heroes and no sliders. Reserve space for images and embeds so the layout doesn't jump (CLS). Load chat widgets, review widgets and maps only after the page has rendered.

---

## 5. Content: service pages, pricing, location pages, FAQs

**Service pages.** Thorough, relevant content signals expertise, and the site must cover the full range of services, not just the headline ones.[4] Each main service deserves its own page: what it is, who it suits, price or range, how long it takes, what's included, real photos of the work, short FAQs and a call to action. *Practice note:* write it the way customers phrase it. People search for their problem, not your solution.[7]

**Pricing transparency.**
- Show prices or ranges. Users rule out sites that don't, but they also hate long quote forms. Ranges are fine as long as all the line items (fees, minimums, call-out charges) are shown.[4]
- UK law: an invitation to purchase must give the total price including mandatory fees, or explain how the price is calculated when it can't be known in advance. Drip pricing is prohibited.[40]
- *Practice note:* use "from" prices with what's included, a clear "what changes the price" list, and any deposit or cancellation fee next to the price, not in the terms.

**Location and area pages.** Showing a full address helps people find you through searches like "dentist Salem", because search engines need to know where you are.[2] Google ranks local results partly on relevance, which depends on complete and detailed business information.[33] *Practice note:* for trades covering several towns, write one genuine area page per main town (local jobs, photos, reviews from that town, travel/call-out info) instead of near-identical pages with only the town name swapped.

**FAQs.** FAQs still work. Use real customer questions, not invented ones (NN/g called made-up FAQs a top-10 design mistake), group them by topic so people can scan, and link them from the footer.[7] Good FAQs also answer unspoken pre-purchase worries and show the business is candid.[7] *Practice note:* ask the client for the 10 questions the front desk answers most often by phone. That list is the FAQ.

**About page.** Real people, credentials, the year the business started, the premises, memberships.[26][3]

**Keep it current.** Credibility drops when content looks stale.[26] UK dental websites must show the date the site was last updated.[29]

---

## 6. Niche-specific must-haves

### Hair and beauty salons, barbers
- Price list with "from" prices and durations for every service. Include deposits and cancellation fees beside the prices, because UK rules ban headline prices that later gain mandatory extras.[40]
- Guest booking with no account, real stylist availability, and pick-your-stylist with real photos.[21][3]
- A portfolio of the salon's own work, labelled by stylist. Stock model photos get ignored.[3]
- WhatsApp booking/enquiry for UK and UAE clients, with reply hours.[35][36]
- Visible Google rating and recent reviews. Recency matters: 74% only care about reviews from the last three months.[1]
- *Practice note:* patch-test policy for colour and lashes, accessibility and parking info, and an Instagram link (BrightLocal reports 37% of US consumers use Instagram to check local businesses).[unverified — figure seen on a BrightLocal statistics page, not in the full survey text I read]

### Car garages (MOT, servicing, repairs)
- Prices for MOTs, interim and full services, diagnostics and the hourly labour rate. In the UK the legal maximum MOT fee for a car is £54.85, with no VAT, so a garage charging less can say so.[34]
- Big tap-to-call. In Google/Ipsos research, 62% of people searching for auto parts and services said they would be very likely to use click-to-call, and 57% would call to compare prices.[37]
- Photos of the real workshop, ramps and mechanics, not stock "mechanic with spanner" images.[3][26]
- How drop-off works: key drop, courtesy car, wait-while-you-wait, collection/delivery, Saturday hours.
- Approvals and memberships (MOT testing station, manufacturer or trade-body schemes) shown as text with a verification link.[26] [unverified: specific UK garage scheme names were not checked in this session]

### Clinics, dentists, physiotherapists
- **UK, CQC-rated services** (GP practices, independent doctors and clinics) must legally show their current CQC rating on their website within 21 days of publication.[28] Primary dental services aren't rated, but registered providers may use the "Regulated by CQC" graphics.[28]
- **UK dentists (GDC).** Each dental professional named must show their qualification, the country it's from, and their GDC number. The practice site must also show its address and contact details, a link to the GDC, the complaints procedure, whether the practice is NHS, mixed or private, and the date the site was last updated.[29] Don't use "specialist" or "orthodontist"-type titles unless the dentist is on the GDC specialist list.[29]
- **UK physiotherapists.** "Physiotherapist" and "Physical Therapist" are protected titles that only HCPC-registered people may use. Show HCPC numbers and link to the public register.[42]
- **Dubai (DHA).** Official clinic social accounts must show the MOHAP medical advertisement licence number. Before/after images need a "results may vary" disclaimer, patient testimonials need written consent, and superlatives such as "the best" or "unique" are banned.[43] *Practice note:* apply the same rules to the website and check MOHAP/DoH rules for Abu Dhabi.
- **US clinics.** Be careful with ad-tracking pixels on appointment and symptom pages (see section 3).[32]
- Private fees, insurers accepted, new-patient steps, accessibility, and emergency or same-day availability shown up front, following the upfront-disclosure principle.[4]

### Landscapers, cleaners, roofers and other home trades
- Show the people and the process: who will come to the house and what they do, not just finished results. This is what NN/g's cleaning-service users looked for.[4]
- Show jobs of every size, including small gardens and flats, so smaller customers don't feel second-rate.[4]
- Quick price ranges and "typical job" examples instead of a long quote form, with call-out or minimum charges shown.[4]
- Real before/after photos with town and date.[3][4]
- **US licences.** California contractors must put their licence number on all advertising, websites included, with civil penalties of $100–$1,000 for a first offence.[41] *Practice note:* check the equivalent rule in each US state or Canadian province and show the licence number in the footer with a lookup link.
- **UK trades.** Show insurance, written guarantees and any government-endorsed or trade-body scheme membership with a verification link.[26] [unverified: TrustMark, Gas Safe and similar scheme rules were not fetched in this session]
- For roofers and emergency trades, put "24/7 emergency line" and the call-out fee on the first screen.

---

## 7. Conversion checklist

Use this to audit a prospect's current site and to sign off our own redesigns. Test on a mid-range Android phone on 4G, not on a desktop.

**First screen (mobile)**
1. A plain one-line statement of what the business does and for whom, with no slogan.[6]
2. Town/area or service area visible.
3. Today's opening hours or "open now" visible, with exceptions such as bank holidays handled.[24][38]
4. Tap-to-call button visible without scrolling.[37][5]
5. WhatsApp button where the market uses it (UK, Ireland, UAE).[35][36]
6. "Book online" button if there is a booking system.
7. Google rating and review count, live and linked.[1][4]
8. No auto-rotating carousel or autoplay video hero.[11][3]
9. The main call to action sits in the top part of the page.[5]

**Contact and booking**
10. Phone number appears in the header and the footer, and on the contact page.[2]
11. Hours appear next to the phone number, plus reply times for email, WhatsApp and forms.[2][24]
12. The address opens the map app, and there's a "Get directions" link.[2]
13. No interactive map blocks scrolling on mobile.[8]
14. Parking, entrance and landmark info for walk-in businesses.
15. The contact form has 3–5 fields and no account requirement.[2][21]
16. Required and optional fields are both marked.[20]
17. Validation happens on blur, never before typing, and errors disappear once fixed.[22][18]
18. Error messages sit next to the field, appear in a summary, are specific, and keep what the user typed.[23]
19. Phone fields use `type="tel"` and `autocomplete="tel"`, accept any format and have no input mask.[25]
20. A confirmation screen (and message) says what happens next and when.[2]
21. Booking works as a guest, and the total price, deposit and cancellation fee show before the last step.[21][40]

**Trust**
22. Real photos of the team, premises and work, with no stock people.[3][26]
23. The service process and the people doing the work are shown, especially for home services.[4]
24. Credentials and registration numbers are shown, with links to the public registers.[26][29][42]
25. Reviews are dated, named and representative, and none are cherry-picked, fake or incentivised.[30][31]
26. There's a link out to Google and other review platforms.[4]
27. The owner replies to reviews in a personal way, not with templates.[1]
28. No typos, broken links or out-of-date staff or offers.[4][26]
29. No pop-ups and no fake urgency.[26]

**Content**
30. Each main service has its own page with price or range, duration, what's included and a call to action.[4]
31. Prices or ranges are public, with all mandatory fees included (UK).[4][40]
32. FAQs come from real customer questions and are grouped by topic.[7]
33. Area pages are genuinely local, not swapped-name duplicates.
34. The About page shows real people, credentials and history.[26]
35. Name, address, phone, hours and services match the Google Business Profile exactly.[33]

**Mobile and speed**
36. LCP ≤ 2.5 s, INP ≤ 200 ms and CLS ≤ 0.1 at p75 on mobile (field data where available, otherwise lab with throttling).[14]
37. The hero image is under about 150 KB in WebP/AVIF, sized for mobile and given priority loading.[17][12]
38. Tap targets are at least 1 cm, and never under 24 × 24 CSS px.[10][39]
39. The sticky mobile action bar doesn't cover content or the cookie banner.
40. Third-party widgets (chat, reviews, maps, pixels) load after the main content.
41. Forms trigger the right mobile keyboards, with autocorrect off for names, addresses and emails.[19]

**Legal and niche checks**
42. UK clinics show their CQC rating if rated.[28]
43. UK dentists show GDC numbers and qualifications, NHS/private status, the complaints route and a last-updated date.[29]
44. UK physios only use protected titles with HCPC registration shown.[42]
45. Dubai clinics: MOHAP ad licence number, before/after disclaimers, consented testimonials, no superlatives.[43]
46. US contractors show their licence number (required in California).[41]
47. US clinics: compliance adviser has signed off on tracking pixels on booking pages.[32]
48. Garages show MOT and service prices (UK MOT maximum £54.85).[34]

---

## Gaps and caveats

- No independent peer-reviewed study on salon or clinic booking widgets was found. The booking advice is borrowed from Baymard's e-commerce checkout research, which tested shopping, not appointments.[21]
- NN/g's contact-page study used business professionals on corporate sites (B2B).[2] The pull towards the phone may be even stronger for urgent local services, but that's an assumption.
- The UAE WhatsApp data comes from a vendor-commissioned poll.[36] Before promising WhatsApp-driven results to a UAE client, look for independent GWI or TDRA data.
- Google/Ipsos click-to-call (2013) and UK local search (2014) data are old.[37][38] The direction (phone and hours matter) is backed by newer NN/g and BrightLocal findings, but the percentages are dated.
- BrightLocal's 2026 survey covers 1,002 US adults only.[1]

## Sources

[1] https://www.brightlocal.com/research/local-consumer-review-survey — BrightLocal — Local Consumer Review Survey 2026 (Rosie Murphy, 11 Feb 2026; n=1,002 US adults)
[2] https://www.nngroup.com/articles/contact-us-pages — Nielsen Norman Group — 'Contact Us' Page Guidelines (18 Aug 2019)
[3] https://www.nngroup.com/articles/photos-as-web-content — Nielsen Norman Group — Photos as Web Content (Jakob Nielsen, 31 Oct 2010; reviewed 2026)
[4] https://www.nngroup.com/articles/trustworthy-design — Nielsen Norman Group — Trustworthiness in Web Design: 4 Credibility Factors (Aurora Harley, 8 May 2016)
[5] https://www.nngroup.com/articles/scrolling-and-attention — Nielsen Norman Group — Scrolling and Attention (15 Apr 2018)
[6] https://www.nngroup.com/articles/how-long-do-users-stay-on-web-pages — Nielsen Norman Group — How Long Do Users Stay on Web Pages? (Jakob Nielsen, 11 Sep 2011)
[7] https://www.nngroup.com/articles/faqs-deliver-value — Nielsen Norman Group — FAQs Still Deliver Great Value (21 Dec 2014)
[8] https://www.nngroup.com/articles/mobile-maps-locations — Nielsen Norman Group — Maps and Location Finders on Mobile Devices (19 Jan 2014)
[9] https://www.nngroup.com/articles/helping-users-find-physical-locations — Nielsen Norman Group — Helping Users Find Physical Locations (Jakob Nielsen, 7 Jul 2001)
[10] https://www.nngroup.com/articles/touch-target-size — Nielsen Norman Group — Touch Targets on Touchscreens (5 May 2019)
[11] https://www.nngroup.com/articles/auto-forwarding — Nielsen Norman Group — Auto-Forwarding Carousels and Accordions Annoy Users (Jakob Nielsen, 19 Jan 2013)
[12] https://business.google.com/ca-en/think/marketing-strategies/mobile-page-speed-new-industry-benchmarks — Think with Google — New Industry Benchmarks for Mobile Page Speed (Daniel An; 2017, updated with 2018 data)
[13] https://www.thinkwithgoogle.com/_qs/documents/9757/Milliseconds_Make_Millions_report_hQYAbZJ.pdf — Google / Deloitte Digital / 55 — Milliseconds Make Millions (2020; 37 brands, 30m sessions)
[14] https://web.dev/articles/vitals — web.dev — Web Vitals (Philip Walton; updated 31 Oct 2024)
[15] https://web.dev/articles/defining-core-web-vitals-thresholds — web.dev — How the Core Web Vitals thresholds were defined (updated 7 May 2025)
[16] https://web.dev/case-studies/vitals-business-impact — web.dev — The business impact of Core Web Vitals (case studies)
[17] https://almanac.httparchive.org/en/2025/performance — HTTP Archive — Web Almanac 2025, Performance chapter
[18] https://baymard.com/blog/inline-form-validation — Baymard Institute — Usability Testing of Inline Form Validation (Edward Scott, 9 Jan 2024)
[19] https://baymard.com/blog/mobile-touch-keyboards — Baymard Institute — Touch Keyboard Implementations (Christian Holst, 15 Dec 2015)
[20] https://baymard.com/blog/required-optional-form-fields — Baymard Institute — Mark Both Required and Optional Fields (2 Oct 2018)
[21] https://baymard.com/lists/cart-abandonment-rate — Baymard Institute — Cart Abandonment Rate Statistics (updated 22 Sep 2025)
[22] https://alistapart.com/article/inline-validation-in-web-forms — Luke Wroblewski — Inline Validation in Web Forms, A List Apart (2009)
[23] https://design-system.service.gov.uk/components/error-message — GOV.UK Design System — Error message component
[24] https://design-system.service.gov.uk/patterns/contact-a-department-or-service-team — GOV.UK Design System — Contact a department or service team pattern
[25] https://design-system.service.gov.uk/patterns/telephone-numbers — GOV.UK Design System — Phone numbers pattern
[26] https://credibility.stanford.edu/guidelines/index.html — Stanford Persuasive Technology Lab — Stanford Guidelines for Web Credibility (B.J. Fogg, May 2002; 4,500+ participants)
[27] https://spiegel.medill.northwestern.edu/how-online-reviews-influence-sales — Medill Spiegel Research Center, Northwestern — How Online Reviews Influence Sales (2017; page updated Dec 2025)
[28] https://www.cqc.org.uk/cqc-ratings-and-promotional-graphics/how-providers-must-display-ratings — Care Quality Commission — How providers must display ratings
[29] https://www.gdc-uk.org/standards-guidance/standards-and-guidance/gdc-guidance-for-dental-professionals/guidance-on-advertising — General Dental Council — Guidance on advertising (effective 30 Sep 2013)
[30] https://assets.publishing.service.gov.uk/media/67eeb64fe9c76fa33048c790/CMA208_-_Fake_reviews_guidance.pdf — UK Competition and Markets Authority — CMA208 Fake reviews guidance (4 Apr 2025)
[31] https://www.ftc.gov/news-events/news/press-releases/2024/08/federal-trade-commission-announces-final-rule-banning-fake-reviews-testimonials — US Federal Trade Commission — Final Rule Banning Fake Reviews and Testimonials (Aug 2024)
[32] https://www.hhs.gov/hipaa/for-professionals/privacy/guidance/hipaa-online-tracking/index.html — US HHS Office for Civil Rights — Use of Online Tracking Technologies by HIPAA Covered Entities (reviewed 26 Jun 2024)
[33] https://support.google.com/business/answer/7091 — Google Business Profile Help — Tips to improve your local ranking on Google
[34] https://www.gov.uk/getting-an-mot/mot-test-fees — GOV.UK — Getting an MOT: MOT costs
[35] https://www.ofcom.org.uk/siteassets/resources/documents/research-and-data/online-research/online-nation/2025/online-nations-report-2025.pdf?v=409837 — Ofcom — Online Nation 2025 report (published 10 Dec 2025)
[36] https://communicateonline.me/news/85-percent-of-uae-residents-want-businesses-to-use-whatsapp — Communicate Online — Zbooni/YouGov survey of 1,000 UAE residents on WhatsApp (12 Feb 2024; vendor-commissioned)
[37] https://adwords.googleblog.com/2013/09/new-research-shows-that-70-of-mobile.html — Google Inside AdWords — Google/Ipsos click-to-call research, 3,000 mobile searchers (24 Sep 2013)
[38] https://www.thinkwithgoogle.com/_qs/documents/2915/Google_Local_Search_Behavior_UK_2015_1.pdf — Google / Ipsos — Understanding Consumers' Local Search Behavior, UK (Dec 2014)
[39] https://www.w3.org/WAI/WCAG22/Understanding/target-size-minimum.html — W3C WAI — Understanding WCAG 2.2 SC 2.5.8 Target Size (Minimum)
[40] https://assets.publishing.service.gov.uk/media/691b9bd821ef5aaa6543ee6f/Unfair_commercial_practices_CMA207_18_Nov_2025__2_.pdf — UK Competition and Markets Authority — CMA207 Unfair commercial practices guidance (18 Nov 2025)
[41] https://www.cslb.ca.gov/resources/guidesandpublications/advertisingguidelines.pdf — California Contractors State License Board — Advertising Guidelines for Contractors
[42] https://www.csp.org.uk/content/regulation-physiotherapy — Chartered Society of Physiotherapy — Regulation of physiotherapy
[43] https://www.dha.gov.ae/uploads/042022/Standards%20for%20Medical%20Advertisement%20Content%20in%20Social%20Media2022433965.pdf — Dubai Health Authority — Standards for Medical Advertisement Content on Social Media (2022)
