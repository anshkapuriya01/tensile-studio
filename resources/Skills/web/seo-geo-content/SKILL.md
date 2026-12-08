---
name: seo-geo-content
description: "Use when asked to rank a site on Google or AI search."
version: 1.0.0
author: Tensile (for Ansh Kapuriya)
metadata:
  tensile:
    tags: [seo, geo, llms-txt, blog, keywords, content]
    related_skills: [anti-slop-web-design, grounded-citations, humanizer]
---

# SEO + GEO content production (client sites)

For requests like "see which keywords competitor X ranks for, copy all their blogs with our name,
add CTAs, make a GEO page and llms.txt so we rank on Google, ChatGPT, Gemini, Claude, Grok and AI Overviews".
Competitor keyword research, original blog rewrites at scale with a validator, GEO page, llms.txt.

## Always-on rules
- **Never copy competitor articles, even renamed.** It is copyright infringement and Google treats it as
  duplicate content (it would not rank). Keep the competitor's exact titles, H2/H3 headings and FAQ
  questions (short phrases people search; matching them is the point), and write every sentence fresh.
  Tell the user this in one line in the report; don't ask first.
- Enforce originality mechanically: an 8-word-shingle overlap check against the source (max ~3%).
- **Company facts come only from the client's own published material.** Build a FACTS.md first (address,
  founding year, certifications actually held, export reach, lead times, materials, tolerances, products
  with URLs) plus an explicit "do NOT claim" list (competitor's certs, machine counts, years, "within 24h").
  Writers may use general engineering knowledge; claims about the client stay inside FACTS.md.
- Be honest about keyword data: without Search Console/Ahrefs/Semrush you can't see real rankings or
  volumes. Say keywords were mined from page titles, meta, headings, FAQ schema and live search results.
- Length ">= the original": count the source body only (strip nav, related posts, sources), target +10%.
- Keep pages fast: static HTML, no images in articles except small lazy cutouts in CTA boxes, no new JS.
- Match the reference site's tone (e.g. expert-to-buyer, short paragraphs, checklists, "good answer /
  red flag", British spelling) and ban hype words.

## Procedure
1. **Inventory the competitor.** Fetch `/sitemap.xml` with curl (it is often an index of
   `sitemap-en-blog.xml`, `-core`, `-products`, `-resources`); list blog URLs. The `/blog/` URL may 404.
2. **Scrape** all posts and core pages with `scripts/scrape.py urls.txt out.json` (stdlib, 6 threads):
   title, meta, H1-H4, FAQPage questions from JSON-LD, body text, word count. Exact display titles are
   often only in the breadcrumb text (`Home›Blog›<title>`), not `<title>`.
3. **Keyword research.** n-gram counts (2-4 words) over competitor titles/meta/headings/FAQ; then 15-30
   `web_search` queries for the client's products x target cities; collect domains (skip IndiaMart,
   TradeIndia, JustDial and other directories), scrape their homepages' titles, meta keywords, headings.
   Drop spam domains (meta keywords about slots/casino). Curate `keywords.json` by intent (core money
   terms, product lines, materials/standards, buyer questions, entities), keeping only terms the client
   really makes. Deliver `seo/KEYWORDS.md`, `competitors.csv`, the competitor page list CSV and raw
   search results inside the project.
4. **Briefs** per post: exact title, headings (minus boilerplate: sources, related, "looking for...",
   and the FAQ heading which the build renders), exact FAQ questions, faq heading, min_words, source text file.
5. **Writer guide + validator** (`templates/validate.py`, adapt paths/banned list): checks exact title,
   every heading, every FAQ question, FAQ answers >= 40 words, total words, 2-4 `<!--cta:KIND-->` markers
   of allowed kinds, banned claims, allowed internal links, shingle overlap. Writers dump JSON from a
   small Python script (json.dump, ensure_ascii=False) to avoid escaping errors.
6. **Parallel writing:** split posts into ~10 groups balanced by min_words, spawn subagents with the
   writer guide path, FACTS.md, keywords and their slug list; each runs the validator until OK. Build
   the site integration while they run; re-validate everything yourself afterwards.
7. **Site integration** (static generator): article page = breadcrumbs, H1, byline/read time/updated date,
   lead (excerpt), body with CTA markers replaced by product-matched CTA boxes (tinted, no border, real
   product cutout, red quote button + secondary link, `data-cta` for tracking), visible FAQ as H2 + H3
   question + answer, sources, related posts, end CTA. JSON-LD: BlogPosting (wordCount, keywords,
   articleSection), FAQPage, BreadcrumbList. Keyword-tune titles/meta of core pages and add
   `<meta name="keywords">`.
   **Blog index = cards** (Ansh wants a "Blog" tab in the desktop navbar opening a page of all blog cards):
   grid 4/3/2 columns (desktop/tablet/phone; excerpt hidden on phones), each card a real product cutout
   thumbnail on a white tile + topic + read time + title + 3-line excerpt, no borders. Make 320px webp
   thumbnails (~13 KB, PIL `thumbnail` q72) from the client's cutouts and rotate a per-topic pool so cards
   vary; use thumbnails for old posts too (mixed photo backgrounds look broken). Topic filter chips with
   counts + search (small inline JS, `hidden` toggling) and the chosen topic in the URL hash, so article
   breadcrumbs can link `/blog/#<topic>` straight to a filtered view. Check the nav still fits one line
   at the smallest desktop breakpoint after adding the tab.
8. **GEO page** (`/ai-answers/`): one plain summary paragraph naming the entity, a facts list (dl),
   product specs, "Questions about <Company>" with direct answers, the top 2 FAQs of every guide with
   links, every guide with its 1-2 sentence answer. JSON-LD Organization (knowsAbout, areaServed,
   credential), FAQPage, WebPage with speakable. Link it in the footer.
9. **llms.txt** (summary, key facts, main pages, products, every guide with one line) and **llms-full.txt**
   (company Q&A, product list, full text of every guide as markdown); regenerate robots.txt allowing
   Googlebot, Google-Extended, GPTBot, OAI-SearchBot, ChatGPT-User, ClaudeBot, Claude-SearchBot,
   Claude-User, PerplexityBot, Applebot(-Extended), Meta-ExternalAgent, Amazonbot, CCBot, with sitemap.
10. **QA:** validator over all files, build, screenshots of article/CTA/index/GEO page at 1440 and 390,
    no horizontal overflow; then report counts, what's verified, and the copying/keyword-data caveats.

## Pitfalls
- Renaming competitor -> client in briefs turns company-specific headings/FAQs into false or odd questions
  ("Why does <Client> not cast?"). After writing, grep FAQ questions and headings containing the client name
  and rewrite those that assert something untrue; generic search questions stay exact.
- Parallel writers share the work folder: tell each to name its helper file uniquely (e.g. `_<groupN>.py`),
  otherwise they overwrite one shared `_common.py`.
- Writers flag unverified dates/regulation numbers they took from the source (exemption expiries,
  implementing decisions); list them for the client in the report.
- In ES modules, functions declared inside `eval`'d code don't leak into module scope (strict mode);
  splice shared include code into the generator file instead of eval-ing it.
- Check the generator for existing helper names (e.g. `slugify`) before injecting code: a duplicate
  declaration breaks the build.
- Article `.prose a` styles leak into CTA buttons (underline, link colour): reset `text-decoration` and
  colours for `.cta-box a.btn`. Stack the CTA box to one column on phones.
- Paired-column fact grids leave holes when one value is long; use a single column of label/value rows.
