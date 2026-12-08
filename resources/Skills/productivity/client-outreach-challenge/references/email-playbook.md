# Email playbook (write as Ansh)

## Ansh's rules for the current style (22 Oct 2026)

The first 107 emails pointed out a fault on each site (dead buttons, filler text,
broken pages) and got zero interested replies. Ansh's diagnosis: readers didn't get
what we were saying. New rules, all from Ansh:

- **Don't point out faults.** Say their website could look better and bring their
  business more customers (leads, calls, bookings, patients...). Positive upside,
  not criticism.
- **Same offer:** the $40 pay-only-if-you-like-it line below, unchanged.
- **Small email** with a **subject that grabs attention**.
- Ansh first asked for subjects that pose as a customer ("acting like a lead").
  He agreed (22 Oct) to **honest curiosity subjects** instead: a subject that
  misleads about the content is illegal under US CAN-SPAM (FTC fines over $50k per
  email; Canada's CASL and the UK's PECR are similar), and readers who open "new
  customer" and find a pitch click Report spam, which sinks every later send.
  Never pretend to be a customer, never fake `Re:`/`Fwd:`.

Voice (still Ansh's): short, simple, non-technical, friendly, a light touch of wit.
No insults: never call the site old, outdated, dated, ugly or bad (the queue gate
rejects these words). Frame everything as upside for them.

The humanizer rules still apply: no em or en dashes, no "I hope this finds you
well", no "I came across", none of elevate / seamless / leverage / online presence /
next level / game-changer / stunning. Plain text, no emojis, no bullet lists, no
links except the portfolio in the signature. **Never a `>` symbol** (Ansh's rule).
No opt-out line ("I won't follow up"); people who reply "stop" are still honoured.

## Choosing who to email (keeps the claim true)

"Your site could look better" must be honest, so email only businesses whose site
genuinely could: dated look, cramped or tiny text on a phone, cluttered, hard to
find the phone number or booking. Skip sites that already look modern and clean.
Check it on a phone-width screenshot (390x844) before queueing. Everything else in
SKILL.md still applies (published email only, no agency credit, no chains, no
India/DE/AT, `leads.py check` before anything).

## The offer line: pay only if you like it (Ansh's rule, unchanged)

Its own paragraph, word for word (the gate checks "3 rounds", "goes live",
"owe nothing" and "$40"):

```
Here's my offer: I redesign your website first, with 3 rounds of changes.
Like it? Pay $40 and it goes live. Don't like it? Walk away, you owe nothing.
```

The client takes zero risk, and Ansh's work stays his until they pay (the new site
goes live only after the $40). If a reply asks how it works, forward it to Ansh as
a hot lead; don't explain the terms yourself.

## First email: 35-50 words before the signature

1. Greeting: `Hi Sarah,` / `Hi there,` / `Hi Harbor Dental team,`
2. One sentence (12-16 words): their website could look (a lot) better and bring
   <Business> more <their customer word> (from <town>). Must name the business or
   its town (the gate checks). Use the niche's own word: patients, bookings, calls,
   jobs, learners, couples, guests, customers. A short witty clause is fine if it
   flatters them, never the site's flaws.
3. The offer line.
4. One short question (2-4 words): `Want me to start?` / `Shall I go ahead?` /
   `Worth a try?`. Only one question besides the offer's "Like it?".
5. Signature: append `templates/signature.txt` exactly (`cat` it onto the file).

Examples (style only; never send verbatim, vary every email):

```
Subject: more patients for Harbor Dental?

Hi Sarah,

Harbor Dental's website could look a lot better and bring you more patients from Leeds.

Here's my offer: I redesign your website first, with 3 rounds of changes.
Like it? Pay $40 and it goes live. Don't like it? Walk away, you owe nothing.

Want me to start?

<signature>
```

```
Subject: quick idea for Mellow Mutts

Hi Melanie,

Your grooming is clearly great. Your website could show it off better and fill more bookings.

Here's my offer: I redesign your website first, with 3 rounds of changes.
Like it? Pay $40 and it goes live. Don't like it? Walk away, you owe nothing.

Worth a try?

<signature>
```

```
Subject: Mike, 10 seconds?

Hi Mike,

A sharper website could bring Smith Plumbing more calls from people searching in Leeds.

Here's my offer: I redesign your website first, with 3 rounds of changes.
Like it? Pay $40 and it goes live. Don't like it? Walk away, you owe nothing.

Shall I go ahead?

<signature>
```

## Subject lines: honest curiosity, 2-8 words

About them, true, and intriguing enough to open. Unique within the day.
Patterns that work (invent new ones in this spirit):

- `more patients for Harbor Dental?` / `more bookings for Mellow Mutts?`
- `quick idea for Smith Plumbing`
- `Harbor Dental's website`
- `Sarah, 10 seconds?`
- `a thought about your website`
- `for the Brookfield Roofing team`

Never: anything that poses as a customer or an existing conversation (quote,
inquiry, enquiry, request, order, invoice, appointment, booking for, "are you
available", "how much", price for), fake `Re:`/`Fwd:`, "free", "$", "!",
"urgent", ALL CAPS, numbers we can't promise ("10 new clients"), or claims that
something was already made for them. `outreach_queue.py add` rejects most of these.

## Follow-ups: written at queue time, a NEW angle each

Both follow-ups are written when the lead is queued and stored with it. The sender
mails them in the same thread only if the lead hasn't replied (`leads.py due`).
20-55 words, signed `Ansh` on its own line, must mention $40, no faults, never
"just checking in".

### Follow-up 1 (day 2): paint the outcome

Help them picture the win: a customer in their town, on a phone, choosing between
sites. Then the risk-free offer and one question.

```
Hi Sarah, picture someone in Leeds looking for a dentist on their phone. The
clinic with the sharpest site gets the booking. I can make that Harbor Dental,
and you only pay $40 if you like it. Shall I start?

Ansh
```

### Follow-up 2 (day 5): final, with proof

Ansh's real result, never inflated: "A site I rebuilt for a manufacturer tripled
their enquiries." (Chetna Industries, see Portfolio notes in
`references/cron-jobs.md`.) Then the risk reversal and an open door.

```
Hi Sarah, last one from me. A site I rebuilt for a manufacturer tripled their
enquiries. Harbor Dental could be next, and you'd only pay $40 if you like it.
I'm one email or WhatsApp away.

Ansh
```

## Closing mail after a polite decline: warm, NO jokes

Thank them sincerely, acknowledge what they said (busy season, already have
someone, no budget), leave the door open, ask gently for referrals and wish them
well. 30-60 words.
```
Hi Sarah,

Thanks a lot for getting back to me, I really appreciate it. Totally understand.

If you ever need a hand with the website, I'm just an email or WhatsApp away. And
if you know anyone who needs help with theirs, I'd be grateful for an intro.

Have a great rest of the year!

Ansh
```

Don't send anything to people who said stop, unsubscribe, or were annoyed, or to
leads Ansh marked `no_followup`.

## Final self-check before `outreach_queue.py add`

- Could this site honestly look better? (If it's already modern, skip it.)
- No fault pointed out, no insult, no technical word a shop owner wouldn't use?
- 35-50 words before the signature, business or town named, one question?
- Offer line intact with "it goes live"?
- Subject true, curious, 2-8 words, nothing posing as a customer, unique today?
- fu1 = outcome picture, fu2 = Chetna proof, both 20-55 words, signed "Ansh"?
- No em dashes, no `>`, correct first name and email?
