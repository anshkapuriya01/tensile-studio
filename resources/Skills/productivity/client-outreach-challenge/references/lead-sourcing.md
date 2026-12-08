# Lead sourcing

Target: small owner-run businesses (1–50 staff) whose site has a visible,
fixable problem and that publish an email address. A $40 redesign has to make
sense for them.

## Niches to rotate

plumber, electrician, roofer, landscaper, cleaning service, pest control,
dentist, physiotherapist, chiropractor, vet, cafe, bakery, restaurant, food truck,
hair salon, barber, nail salon, spa, gym, yoga studio, personal trainer,
accountant, bookkeeper, small law firm, real estate agent, insurance broker,
auto repair, car detailing, B&B, guest house, boutique, florist, photographer,
wedding planner, tutor, driving school, dog groomer, tailor.

## Places to rotate

- **us** (USA/Canada; the runs land around 10:00 ET): mid-size US cities and
  suburbs (Dayton, Tulsa, Boise, Spokane, Knoxville, Des Moines, Fresno,
  Albuquerque, Omaha, Wichita, Toledo, Akron, Chattanooga, Savannah, Reno);
  Canada (Hamilton, Halifax, Winnipeg, London ON, Victoria, Kelowna).
- **eu** (the runs land in UK/EU morning and UAE midday): UK towns (Leeds,
  Sheffield, Leicester, Norwich, Plymouth, Swansea, Derby, Stoke, Preston),
  Ireland (Cork, Galway, Limerick), Netherlands, Belgium, Spain, Portugal, Malta,
  Nordics (English-speaking sites only), Switzerland, UAE (Dubai, Sharjah,
  Abu Dhabi, Ajman). Skip Germany and Austria. Write in English; skip sites with
  no English.

Never contact businesses in India.

## Fastest queries for the 22 Oct style (no fault needed)

Since the email no longer cites a fault, the query only has to surface small
owner-run sites that publish an email: `<niche> <city> "@gmail.com"` (or
`"email us"`) returned 3-5 usable US leads per 8 batched searches on 23 Oct
(groomers, piano teachers, photographers, massage, tutors, small engine repair).
Run `chk.sh`-style `leads.py check` + `triage.py` on all hits, then screenshot the
survivors at 390px and judge only "could it honestly look better?". Wix sites that
report a 320px viewport (scale 1.22) are desktop layouts shrunk onto the phone:
usually a keep. To judge several screenshots in one vision call, tile them with
`ffmpeg -i a.png -i b.png -filter_complex "[0]scale=390:-1[a];[1]scale=390:-1[b];[a][b]hstack=2" t.png`.
Skip florist-network (FTD/Teleflora) shop sites: they're platform templates.
EU on 23 Oct: 16 searches gave 12 queued leads in ~15 minutes. Best yield: `B&B Kerry Ireland "@gmail.com"`
(old WordPress/Colorlib B&B sites), `chimney sweep Norfolk "@gmail.com"` (NACS listings point to small
Wix sites), Galway/Cork photographers and therapists, Sheffield/Leeds music teachers. Directory hits
(business.wiki, NACS, repairmystuff.ie) are fine for discovery; confirm the email on the business's own site.
Several search hits were hijacked casino domains (divadogsgrooming, bomaris): skip as closed.
US second run 23 Oct: 20 searches, ~55 domains, 10 queued in ~15 minutes. Best yield: Winnipeg-area driving
schools, Wix/GoDaddy trade sites (locksmith Jonesboro, appliance repair Nashville, seamstress, horse trainer Reno,
dog daycare Akron NY). Boise dog trainers and Tulsa cleaners were mostly agency-hosted ("Hosted by", "Managed By",
"Powered By <marketing co>"): read `triage.py`'s `credit` field and the tail before screenshotting. Platform
footers ("Powered and secured by Wix", GoDaddy "Powered by", Bandzoogle, Webador) are site builders, not agencies.
Pipe `triage.py` through a small formatter in a .sh file (inline loops/`python3 -c` are blocked in cron).
US run 26 Oct: 12 searches, ~45 domains, 12 queued in ~15 minutes using `chk.sh` + `phone_shots.sh`. Best
yield: Albuquerque massage therapists (Wix), Halifax NS driving schools, Kelowna photographers, Knoxville
groomers, Chattanooga lawn care, Paw Paw MI small engine, Snohomish piano. Chattanooga/Wichita trade sites
and Fresno shops were mostly agency-credited; Des Moines cleaners mostly bot-walled or dead. To write the
first email, follow-ups and the `$Q add` call for a batch, put all leads in one .py file (dict per lead) that
writes the three files and calls `outreach_queue.py add` via subprocess, with a `--dry` word-count pass first.

EU run 27 Oct: 14 searches, ~45 domains, 12 queued in ~10 minutes (chk.sh + phone_shots.sh + a
build_eu27.py dict file). Best yield: Isle of Skye B&B/self-catering (`self catering cottage Isle of Skye
"@gmail.com"`), Yorkshire/Lancashire catteries and kennels, Donegal and Clare B&Bs, Cork groomers,
Northumberland cottages (Wix). Agency-heavy, skip next time: Connemara B&Bs (Cuan Mara Design), Swansea
driving instructors, Pembrokeshire. Unused but plausible for a later run (not skipped): glencoekennelsandcattery.com
(Accrington), isleofskye-selfcatering.co.uk (Bruaich Mhor), barryevansswanseadrivinginstructor.co.uk.

US run 27 Oct: 16 searches, ~60 domains, 10 queued in ~17 minutes (chk.sh + phone_shots.sh + build_us27.py).
Best yield: alterations/seamstress `"@gmail.com"` hits (GoDaddy/Google Sites owner sites in OH, MO, KY), Spokane/Wichita
groomers and boarding, Victoria BC bakeries, Vermont B&Bs, ABMP `*.massagetherapy.com` therapist pages. Mostly modern or
agency-built, skip next time: Savannah photographers, Smoky Mountain cabin rentals (Creative Web Designs), Hamilton/London ON
driving schools, Winnipeg upholstery. Unused but plausible (not skipped): ironboundmaine.com (Hancock ME inn+restaurant,
overlapping text at 390px, closed for the season), bser.com (fixed-width antique engine parts site, Marion IA),
blueberryfieldsbandb.com, international-driving.ca, peacefulcabinrentals.com, frysbakery.com. phone_shots.sh fails on a
few Wix/Squarespace sites when 16 run at once; rerun the failures in a small batch.

US run 28 Oct: 10 searches, ~42 domains, 10 queued in ~20 minutes (chk.sh + phone_shots.sh + build_us28.py). Best yield:
watch repair `"@gmail.com"` hits (Kane PA, Akron, Beavercreek free-Wix), Iowa piano tuners (Des Moines, Boone fixed-width),
WI framing shops (Holmen Homestead site), cobblers (Utah County, Little Canada MN), longarm quilters, Ottawa-area kennels.
Christmas tree farm searches return listing sites whose farms mostly show no email on their own site; PA pottery and Saskatoon
upholstery hits were modern or agency-credited. Unused but plausible (not skipped): appletonpianoservices.com (Des Moines,
low-contrast text over photo), chronoswatchrepair.com (Carrollton TX, big empty gaps; email only in FAQ privacy text),
distinctinteriors.ca (Saskatoon, faded logo), katiesclaystudio.com (Gibsonia PA), theframega.com (not screenshotted).

US run 10 Nov: 18 searches, ~65 domains, 12 queued in ~20 minutes (chk.sh + phone_check.py `check()` + build_us1110.py).
Fastest keep signal: `check()` dims `[320, 320, 1.21875]` = Wix desktop layout shrunk (M&S Mechanical, Angel's Pet
Boarding, Always Waggin', Back In Black's, Double Oak Tack); `[902,902,1]` = fixed-width table site. vision_analyze gave
generic or refused answers on tiled shots this run; ask it for a 1-5 polish rating per tile, which it answers. Best yield:
Indiana kennels, WI small engine (Wix), clock/sewing repair, Montana taxidermy (Weebly/GoDaddy). Mostly modern or
agency-credited, skip next time: Ontario horse stables, Omaha groomers, Missouri luthiers, Like Sew dealer sites.
Unused but plausible (not skipped): theworkbenchrepairs.com (Fenton MO, 11px text), fivepointskennels.com,
stcroixcycle-tirecraft.com (Wix desktop, Honda dealer), frysbakery.com.

EU run 14 Nov: 8 searches, ~42 domains, 12 queued in ~10 minutes (chk.sh + phone_shots.sh + phone_check `go()`/`dims()` +
build_eu1114.py). Best yield: Derbyshire/Sussex catteries (`cattery Derbyshire "@gmail.com"`), Mayo B&Bs (old Colorlib WP 5.2
sites), UK clock restorers, Scottish/Devon/Dorset trades, Stoke kennels (Wix shrunk). Agency-heavy, skip next time: Kerry
self-catering (Moriarty, Futura Media, Colm McGill), Devon upholsterers. Unused but plausible (not skipped): abchimneysweeps.co.uk
(no town shown), sunnymead.co.uk (Serif WebPlus), pianotuningcompany.co.uk, mtserviceschimneysweep.com (Webador, looked decent).

## Queries that surface real faults (old style, still useful)

Use the placeholder/defect queries in `references/ux-faults.md` ("lorem ipsum"
+ niche + city, "Sample Page", "info@example.com", PHP warnings). Don't hunt for
old copyright years any more: Ansh ruled out the "looks old" pitch, and those
queries mostly return old desktop-builder sites (Adobe Muse, Serif WebPlus) that
he wants skipped.

Check the published email's domain has MX records (`dig +short MX domain`)
before adding a lead; a dead mail domain means skip (contact form only).

Ignore Yelp, Yell, Tripadvisor, Facebook, Instagram, Google Maps, Houzz,
Angi, Thumbtack, Checkatrade and other directories. Open the business's own domain.

## Qualify fast (about 2 minutes per site)

Good leads: a real UX fault from `references/ux-faults.md` (template contact
details, visible placeholder text, raw code, dead buttons, broken booking path,
invalid SSL, mobile breakage on a responsive site), ideally 2+ of them.

Skip and record with `leads.py skip`: modern, clean sites; chains and
franchises (several branch emails); agency-credited footers; no published email
or a dead mail domain; sites that look closed or parked; very large companies;
old desktop-builder sites (Muse, WebPlus, fixed-width) whose only problem is the
dated layout.
