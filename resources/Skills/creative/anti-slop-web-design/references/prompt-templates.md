# Prompt templates

Fill the brackets. Never paste a template without real business content.

## 1. Brief (always first)

```
<brief>
Business: [name, trade, city]
Audience: [who visits, on what device]
The page's one job: [call / book / get a quote / visit]
Real content: [services, prices, hours, phone, address, photos available]
Subject world: [materials, place, rituals, printed things in this trade]
Keep: [logo, brand colour, existing photos]
Likes / dislikes: [sites or details the owner likes or hates]
Constraints: [stack, pages, languages]
</brief>
```

## 2. Plan pass (no code)

```
Do not write code yet. From the brief, write a design plan:
- Colour: 4-6 named hex values with roles.
- Type: 1-2 typefaces with roles and a type scale.
- Layout: one-sentence concept plus an ASCII wireframe of the hero and each section, with alignment.
- Principles: 2-3 rules that make this page belong to this business only.
Then review the plan: which parts would you also produce for any similar business?
Revise those parts and say what you changed and why.
```

## 3. Build prompt with named bans (Opus 5.5 technique)

```
Build [stack] following the approved plan. Build the hero first and stop.
Do not use: a cream or off-white background with a terracotta accent, purple or
indigo gradients, gradient text, glass panels, identical icon cards in a row,
soft grey shadows on resting cards, all-caps eyebrow labels above headings,
pill badges, numbered 01/02/03 labels, monospace labels, an italic or coloured
accent word in the headline, arrows appended to buttons, or Inter/Roboto/Arial,
dots between words, sparkle icons, everything in cards, coloured left borders,
pulsing green dots, a blurred glow behind a split hero, Instrument Serif,
dithered photos, sections fading in on scroll, two-word sentences, the words
"quiet" and "real", or any stat you cannot source.
Instead: one bold sans at monumental scale, a cutout image over the type, one
light source with one real shadow, a Swiss grid with ~60% empty space, a CSS
glass control dock, and one living hero moment.
Use only real content from the brief. No invented reviews, awards or prices.
```

After the first result, note which new defaults appeared and add them to the list.

## 4. Hostile critic pass

```
Do not compliment the implementation. Act as a hostile senior designer.
Score /10: originality, typography, spacing, colour, hierarchy, interaction,
accessibility, phone layout. List the 10 weakest decisions, then fix only
those. Do not redesign the whole page.
```

## 5. Redesign of an existing site

```
First inspect the current site at 1440 and 390 wide: content, brand colour,
logo, photos, what works, what is broken. Do not change anything yet.
List what to keep and what to fix, then plan as above.
```
