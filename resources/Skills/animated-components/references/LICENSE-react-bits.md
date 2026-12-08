# React Bits licence and how this skill uses it

React Bits (https://reactbits.dev, https://github.com/DavidHDev/react-bits) is
Copyright (c) 2026 David Haz and is licensed under **MIT + Commons Clause
License Condition v1.0**. Summary of what that means for Tensile agents (read
the full text in the React Bits repo, `LICENSE.md`):

- **Allowed:** using, copying and modifying React Bits components **as part of an
  application, website or product**, including commercial and client work. The
  copyright notice must stay with the code.
- **Not allowed:** selling, sublicensing or redistributing **the components
  themselves**, alone, in a bundle, or as a ported version (and the same for the
  React Bits tools, sounds and exports as standalone packs).
- **React Bits Pro** (pro.reactbits.dev: 255 Pro components, 400 page-section
  blocks such as heroes and footers, App UI, templates, Agent Kit) is a paid
  product. Never copy, recreate from screenshots, or install Pro code unless the
  user has their own Pro licence and asks for it.

## What this skill ships, and why it ships no React Bits source

Tensile Studio bundles skills inside the app. Bundling React Bits source files
here would be redistributing the components "in a bundle", which the Commons
Clause forbids. So:

1. **The templates in `templates/` are original implementations** written for
   this skill. Several follow interaction *patterns* that React Bits made
   popular (spotlight card, tilted card, magnet, click spark, split-text
   headline, pill nav label roll, contour/thread shader backgrounds). Each such
   file carries a header comment crediting the React Bits component that
   inspired it and pointing to this file. No React Bits code was copied.
2. **`references/catalog.md` contains only metadata** (names, parsed npm
   dependencies, one-line descriptions, docs URLs, verdicts). It contains no
   component source.
3. **When an agent wants an actual React Bits component**, it installs it into
   the user's own project with the official CLI, which is use "as part of an
   application" and fully allowed:

   ```bash
   npx shadcn@latest add @react-bits/SplitText-JS-CSS      # JS + plain CSS
   npx shadcn@latest add @react-bits/SpotlightCard-TS-TW   # TS + Tailwind
   # or
   npx jsrepo@latest add https://reactbits.dev/r/SplitText-JS-CSS
   ```

   then keeps the React Bits copyright header in the installed file and adds the
   component's npm dependencies (`npm i gsap @gsap/react` etc.).

## Credit line to keep in adapted files

```js
/*
 * Adapted from React Bits "<Component>" by David Haz — https://reactbits.dev
 * MIT + Commons Clause (c) 2026 David Haz. Used as part of this site; the
 * component itself may not be sold or redistributed.
 */
```
