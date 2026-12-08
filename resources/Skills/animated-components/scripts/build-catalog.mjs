#!/usr/bin/env node
// build-catalog.mjs — regenerate references/catalog.md from a React Bits checkout.
//
// Usage:
//   node scripts/build-catalog.mjs <path-to-react-bits-repo> [out.md]
//
// No dependencies. It walks src/content/<Category>/<Name>/*, parses every
// import / require / dynamic import, reads descriptions from
// src/constants/Information.js, scans the CSS for backdrop-filter and the
// source for scroll triggers and purple default colours, then applies the
// Tensile design rules (RULES below) to give each component a verdict.
// Dependencies and the scroll/glass/purple signals are parsed, never typed by hand.
// Verdict reasons for specific components live in OVERRIDES (judgement calls,
// kept here so they are reviewable and re-applied on every regeneration).

import fs from 'node:fs';
import path from 'node:path';
import { pathToFileURL, fileURLToPath } from 'node:url';

const repo = path.resolve(process.argv[2] || '');
if (!process.argv[2] || !fs.existsSync(path.join(repo, 'src/content'))) {
  console.error('usage: node build-catalog.mjs <react-bits-repo> [out.md]');
  process.exit(2);
}
const here = path.dirname(fileURLToPath(import.meta.url));
const out = path.resolve(process.argv[3] || path.join(here, '../references/catalog.md'));

const ANIMATION_LIBS = new Set([
  'motion', 'framer-motion', 'gsap', '@gsap/react', 'ogl', 'three', '@react-three/fiber',
  '@react-three/drei', '@react-three/postprocessing', '@react-three/rapier', 'postprocessing',
  'lenis', 'matter-js', '@use-gesture/react', 'maath', 'meshline', 'gl-matrix'
]);

// ---------- parsing ----------
const IMPORT_RE = [
  /\bimport\s+(?:[^'"`;]*?\s+from\s+)?['"]([^'"]+)['"]/g,
  /\bimport\(\s*['"]([^'"]+)['"]\s*\)/g,
  /\brequire\(\s*['"]([^'"]+)['"]\s*\)/g
];
const pkgName = spec => {
  if (spec.startsWith('.') || spec.startsWith('/') || spec.startsWith('@/')) return null;
  const parts = spec.split('/');
  return spec.startsWith('@') ? parts.slice(0, 2).join('/') : parts[0];
};
const stripComments = s => s.replace(/\/\*[\s\S]*?\*\//g, '').replace(/^\s*\/\/.*$/gm, '');

function parseDeps(code) {
  const deps = new Set();
  const src = stripComments(code);
  for (const re of IMPORT_RE) {
    re.lastIndex = 0;
    let m;
    while ((m = re.exec(src))) {
      const p = pkgName(m[1]);
      if (p && p !== 'react' && p !== 'react-dom') deps.add(p);
    }
  }
  return [...deps].sort();
}

const PURPLE = /#(5227ff|b19eef|7c3aed|8b5cf6|a855f7|9333ea|6366f1|4f46e5|ff9ffc|7b61ff|a78bfa|c084fc|8400ff|9b5de5)\b|\bpurple\b|\bviolet\b|\bindigo\b/i;

// ---------- design rules ----------
// verdict: 'allowed' | 'adapt' (allowed after the listed change) | 'not-hero' | 'disallowed'
const OVERRIDES = {
  // horizontal scrolling / marquees / carousels / auto-rotating decks
  LogoLoop: ['disallowed', 'Marquee of logos (horizontal scrolling + logo wall).'],
  CurvedLoop: ['disallowed', 'Looping marquee text along a curve.'],
  TextLoop: ['disallowed', 'Text marquee along SVG paths.'],
  ScrollVelocity: ['disallowed', 'Scroll-driven horizontal marquee.'],
  Carousel: ['disallowed', 'Carousel with autoplay.'],
  CircularCarousel: ['disallowed', 'Carousel (3D ring).'],
  DepthCarousel: ['disallowed', 'Carousel with auto-advance.'],
  FlexCarousel: ['disallowed', 'Infinite horizontal image row behind liquid glass.'],
  CircularGallery: ['disallowed', 'Horizontally dragged/scrolled gallery (carousel).'],
  MorphSlider: ['disallowed', 'Image slider (carousel).'],
  CardSwap: ['disallowed', 'Auto-rotating card deck on a timer (carousel behaviour).'],
  Stack: ['disallowed', 'Swipe-through card deck (carousel behaviour).'],
  InfiniteSpiral: ['disallowed', 'Endless looping image helix (marquee behaviour).'],
  DriftWall: ['disallowed', 'Endless drifting tile wall (marquee behaviour).'],
  FlyingPosters: ['disallowed', 'Endless scroll-driven poster column.'],
  FlowingMenu: ['disallowed', 'Each row reveals a scrolling marquee.'],
  // reveal-on-scroll / scroll-driven
  AnimatedContent: ['disallowed', 'Reveal-on-scroll wrapper.'],
  FadeContent: ['disallowed', 'Fade-in-on-scroll wrapper (the same fade-up everywhere).'],
  ScrollReveal: ['disallowed', 'Reveal-on-scroll text.'],
  ScrollFloat: ['disallowed', 'Scroll-driven text reveal/parallax.'],
  ScrollStack: ['disallowed', 'Scroll-pinned card stack (scroll reveal).'],
  ScrollExpand: ['disallowed', 'Scroll-driven media reveal.'],
  // stats / counters
  CountUp: ['not-hero', 'Count-up number. Never in the hero; avoid made-up stats anywhere.'],
  Counter: ['not-hero', 'Odometer counter. Never in the hero; only for live, real values (cart, price).'],
  // glass / translucent
  GlassSurface: ['disallowed', 'Translucent liquid-glass panel.'],
  GlassIcons: ['disallowed', 'Translucent glass icons.'],
  FluidGlass: ['disallowed', 'Glass refraction object (translucent surface).'],
  SpecularButton: ['disallowed', 'Glass button.'],
  Strands: ['disallowed', 'Frosted glass orb with glow.'],
  CrystalizedBall: ['disallowed', 'Glass ball with glowing rim.'],
  // gradient text / glow / stroked edges
  GradientText: ['disallowed', 'Gradient text.'],
  ShinyText: ['disallowed', 'Sheen sweep is a gradient on text.'],
  BorderGlow: ['disallowed', 'Glowing stroked border.'],
  ElectricBorder: ['disallowed', 'Stroked, glowing border.'],
  StarBorder: ['disallowed', 'Glowing travelling outline (stroke + glow).'],
  StrokeText: ['adapt', 'Outlined letters are fine only because they flood to fill; keep the fill end state.'],
  GlowCursor: ['disallowed', 'Glow effect.'],
  GhostCursor: ['disallowed', 'Glowing smoke trail (glow).'],
  NeonLogo: ['disallowed', 'Neon glow.'],
  ElectricLogo: ['disallowed', 'Glowing lightning outline.'],
  LaserFlow: ['disallowed', 'Glowing beam that pours over content.'],
  GradualBlur: ['disallowed', 'Blur layer (blur behind/over content).'],
  Aurora: ['disallowed', 'Soft glow wash behind the hero.'],
  SoftAurora: ['disallowed', 'Soft glow wash behind the hero.'],
  Orb: ['disallowed', 'Glowing orb behind the hero.'],
  LightRays: ['disallowed', 'Volumetric glow and haze behind the hero.'],
  SideRays: ['disallowed', 'Light shafts glow behind the hero.'],
  LightPillar: ['disallowed', 'Glowing pillar behind the hero.'],
  Lightning: ['disallowed', 'Glowing lightning behind the hero.'],
  PrismaticBurst: ['disallowed', 'Glowing prismatic burst; spectral/purple by default.'],
  Prism: ['disallowed', 'Glowing spectral prism.'],
  MagicRings: ['disallowed', 'Glowing pulsing rings.'],
  EvilEye: ['disallowed', 'Fiery glow eye.'],
  NeonGlyphs: ['disallowed', 'Neon bloom.'],
  GhostFibers: ['disallowed', 'Glowing fibres with depth-of-field blur.'],
  // numbered / testimonial-ish
  Stepper: ['disallowed', 'Numbered steps (numbered cards).'],
  // pointer interaction cards: allowed with solid fills
  SpotlightCard: ['adapt', 'Solid fill, no border (the source draws a hairline border). Source imports no animation library: use templates/SpotlightCard (motion).'],
  TiltedCard: ['allowed', 'Pointer tilt. Keep shadow subtle; solid image card.'],
  MagicBento: ['adapt', 'Turn off border glow and particles; solid card fills; keep tilt/magnet on pointer. Or use templates/BentoGrid.'],
  ChromaGrid: ['adapt', 'Drop the backdrop-filter overlay; solid cards.'],
  PixelCard: ['adapt', 'Solid fill, no border; pixel colours from the brand palette.'],
  DecayCard: ['allowed', 'Pointer-driven image card.'],
  HoloCard: ['adapt', 'Holo foil defaults are spectral/purple: retune to brand hues.'],
  ProfileCard: ['adapt', 'Remove the glass/backdrop layer and the gradient glow; not as a testimonial wall.'],
  ReflectiveCard: ['adapt', 'Uses the camera by default; use the video/image source.'],
  BounceCards: ['allowed', 'Photo fan; hover straightens a card.'],
  Lanyard: ['allowed', 'Signature 3D moment (one per page).'],
  ModelViewer: ['allowed', 'Product hero object (not split image/text hero).'],
  // navs
  Dock: ['adapt', 'Solid dock background (the CSS uses backdrop-filter).'],
  PillNav: ['adapt', 'Solid bar, no backdrop-filter; keep hover <300 ms.'],
  GooeyNav: ['adapt', 'Remove backdrop-filter; brand colours for the goo.'],
  CardNav: ['adapt', 'Solid panels, no backdrop-filter, no borders.'],
  StaggeredMenu: ['adapt', 'Solid panel; prelayer colours from brand palette (not purple).'],
  BubbleMenu: ['allowed', 'Mobile menu.'],
  LineSidebar: ['allowed', 'Docs/sidebar nav.'],
  // text
  SplitText: ['allowed', 'Hero headline signature. Trigger on mount, not on scroll (default uses ScrollTrigger: set threshold/rootMargin so it plays on load, or use templates/AnimatedHero).'],
  BlurText: ['adapt', 'Run once on mount in the hero only (the default waits for IntersectionObserver = scroll reveal elsewhere).'],
  RotatingText: ['allowed', 'Hero headline word swap (vertical, no marquee).'],
  DecryptedText: ['allowed', 'Headline or label on hover/mount.'],
  TextPressure: ['allowed', 'Pointer-driven display type.'],
  VariableProximity: ['allowed', 'Pointer-driven display type; needs a variable font.'],
  MaskedHeading: ['adapt', 'Mesh colours must not be a purple gradient; run on mount.'],
  Shuffle: ['allowed', 'Headline reveal on mount/hover.'],
  TextType: ['allowed', 'Typewriter line; one per page.'],
  TrueFocus: ['adapt', 'Uses blur focus; keep blur on the words only, never behind the hero.'],
  FallingText: ['allowed', 'Playful physics moment (matter-js); not in the hero.'],
  // backgrounds tuned to non-purple palettes
  Threads: ['allowed', 'Hero background; set a non-purple colour.'],
  Iridescence: ['adapt', 'Hero background; pick a narrow, non-purple colour.'],
  Silk: ['adapt', 'Hero background; default colour is lilac — set a brand hex.'],
  Beams: ['allowed', 'Hero background (three).'],
  Grainient: ['adapt', 'Hero background; replace the default purple/pink stops.'],
  Waves: ['allowed', 'Hero background (lines).'],
  LineWaves: ['allowed', 'Hero background (lines).'],
  DotGrid: ['allowed', 'Hero/section background.'],
  Dither: ['allowed', 'Hero background (retro).'],
  Galaxy: ['allowed', 'Hero background; avoid purple star palettes.'],
  Particles: ['adapt', 'Turn glow off; non-purple palette.'],
  LiquidChrome: ['allowed', 'Hero background.'],
  Ferrofluid: ['allowed', 'Hero background.'],
  Topography: ['adapt', 'Contour lines are fine; lower the glow.'],
  GridDistortion: ['allowed', 'Hero photo background.'],
  Ballpit: ['allowed', 'Playful hero background (three).'],
  Hyperspeed: ['adapt', 'Default trails are pink/purple: retune; heavy, desktop only.'],
  LiquidEther: ['adapt', 'Default palette is purple: retune.'],
  DarkVeil: ['adapt', 'Default veil is purple: use hueShift to a brand hue.'],
  Plasma: ['adapt', 'Default is purple/blue: retune.'],
  PlasmaWave: ['adapt', 'Glowy cores; retune and lower glow.'],
  ColorBends: ['adapt', 'Default palette is rainbow: narrow it.'],
  Balatro: ['adapt', 'Default palette red/blue; very loud, use only on playful brands.'],
  FloatingLines: ['adapt', 'Lower the glow; non-purple colour.'],
  GradientBlinds: ['adapt', 'Gradient stops must not be purple/indigo.'],
  GradientWaves: ['adapt', 'Remove the hazy horizon glow; non-purple palette.'],
  // cursors: allowed only as the single signature moment
  SplashCursor: ['adapt', 'Only as the single signature moment; heavy fluid sim, desktop only.'],
  BlobCursor: ['adapt', 'Only as the single signature moment.'],
  TargetCursor: ['adapt', 'Only as the single signature moment; never hide the system cursor on touch.'],
  Crosshair: ['adapt', 'Only as the single signature moment.'],
  // micro interactions
  Magnet: ['allowed', 'CTA/button magnet.'],
  ClickSpark: ['allowed', 'Click feedback on CTA/buttons.'],
  GlareHover: ['allowed', 'Hover sheen on a solid card or button (glare on hover only, not gradient text).'],
  Noise: ['allowed', 'Grain overlay on solid surfaces.'],
  PixelTransition: ['allowed', 'Card content swap on hover.']
};

const SECTION_BY_CATEGORY = {
  Backgrounds: 'Hero background',
  TextAnimations: 'Hero headline / section heading',
  Components: 'Sections (cards, nav, gallery)',
  Animations: 'Micro-interaction / cursor / wrapper',
  Micro: 'App UI micro-interaction (forms, buttons, toggles)'
};
const SECTION_OVERRIDES = {
  Dock: 'Navbar (app-style)', PillNav: 'Navbar', GooeyNav: 'Navbar', CardNav: 'Navbar',
  StaggeredMenu: 'Navbar (mobile menu)', BubbleMenu: 'Navbar (mobile menu)', LineSidebar: 'Sidebar nav',
  SpotlightCard: 'Feature cards', TiltedCard: 'Feature / product cards', MagicBento: 'Feature grid',
  ChromaGrid: 'Team / work grid', PixelCard: 'Feature cards', DecayCard: 'Work cards', HoloCard: 'Product card',
  ProfileCard: 'Team card', BounceCards: 'Gallery', Masonry: 'Gallery', DomeGallery: 'Gallery',
  AccordionGallery: 'Gallery / services', Folder: 'Feature detail', Lanyard: 'Signature 3D moment',
  ModelViewer: 'Hero product object', Magnet: 'CTA button', ClickSpark: 'CTA button', GlareHover: 'Cards / buttons',
  StarBorder: 'Button', CountUp: 'Stats (never hero)', Counter: 'Live numbers (never hero)',
  SplitText: 'Hero headline', BlurText: 'Hero headline', RotatingText: 'Hero headline',
  Noise: 'Texture overlay', AnimatedList: 'Lists / app UI', ElasticSlider: 'Form control',
  CurvedInput: 'Form control', OptionWheel: 'Form control', Stepper: 'Onboarding flow'
};

const NO_LIB = 'Source imports no animation library: drive it through the templates (ogl/motion/gsap) or pair it with a library-driven element in the same component.';
function verdictFor(name, signals) {
  if (OVERRIDES[name]) {
    const [v, why] = OVERRIDES[name];
    if (v === 'disallowed' || signals.anim || why.includes('no animation library')) return [v, why];
    return [v === 'allowed' ? 'adapt' : v, `${why} ${NO_LIB}`.trim()];
  }
  const notes = [];
  if (signals.scroll) notes.push('uses scroll triggers: trigger on mount/interaction instead');
  if (signals.glass) notes.push('remove backdrop-filter; solid surfaces');
  if (signals.purple) notes.push('default colours are purple/indigo: retune');
  if (!signals.anim) notes.push('imports no animation library: wrap with motion/gsap or prefer a library-driven alternative');
  return notes.length ? ['adapt', notes.join('; ') + '.'] : ['allowed', ''];
}

// ---------- walk ----------
const meta = {};
try {
  const info = await import(pathToFileURL(path.join(repo, 'src/constants/Information.js')).href);
  for (const v of Object.values(info.componentMetadata)) meta[v.name.toLowerCase()] = v;
} catch (e) {
  console.warn('could not load Information.js descriptions:', e.message);
}

const contentDir = path.join(repo, 'src/content');
const rows = [];
for (const category of fs.readdirSync(contentDir).sort()) {
  const catDir = path.join(contentDir, category);
  if (!fs.statSync(catDir).isDirectory()) continue;
  for (const name of fs.readdirSync(catDir).sort()) {
    const dir = path.join(catDir, name);
    if (!fs.statSync(dir).isDirectory()) continue;
    const files = fs.readdirSync(dir);
    let code = '', css = '';
    for (const f of files) {
      const t = fs.readFileSync(path.join(dir, f), 'utf8');
      if (/\.(jsx?|tsx?)$/.test(f)) code += '\n' + t; else if (f.endsWith('.css')) css += '\n' + t;
    }
    const deps = parseDeps(code);
    const animDeps = deps.filter(d => ANIMATION_LIBS.has(d));
    const signals = {
      anim: animDeps.length > 0,
      webgl: /getContext\(\s*['"]webgl2?['"]|WebGL2?RenderingContext|from ['"](ogl|three)['"]/.test(code),
      scroll: /ScrollTrigger|whileInView|useInView|useScroll\b|scrollTrigger/.test(code),
      glass: /backdrop-filter|backdropFilter/.test(css + code),
      purple: PURPLE.test(code + css)
    };
    const [verdict, reason] = verdictFor(name, signals);
    const m = meta[name.toLowerCase()];
    rows.push({
      name, category, deps, animDeps, signals, verdict, reason,
      description: m?.description || '',
      section: SECTION_OVERRIDES[name] || SECTION_BY_CATEGORY[category] || '',
      install: `npx shadcn@latest add @react-bits/${name}-JS-CSS`
    });
  }
}

// ---------- write ----------
const esc = s => String(s).replace(/\|/g, '\\|').replace(/\n/g, ' ');
const count = v => rows.filter(r => r.verdict === v).length;
const sigText = r => [r.signals.webgl && 'WebGL', r.signals.scroll && 'scroll', r.signals.glass && 'glass', r.signals.purple && 'purple-default']
  .filter(Boolean).join(', ');
let md = `# React Bits catalogue (generated)\n\n`;
md += `Generated by \`scripts/build-catalog.mjs\` from a React Bits checkout (${rows.length} free components). `;
md += `Do not edit by hand; re-run \`node scripts/build-catalog.mjs <react-bits-repo>\`.\n\n`;
md += `- Dependencies are parsed from the JS/JSX source imports (react/react-dom omitted). "none" means the component is raw CSS/Canvas/WebGL with no animation library.\n`;
md += `- Signals: WebGL (own GL context or ogl/three), scroll (ScrollTrigger/whileInView/useInView), glass (backdrop-filter), purple-default (purple/indigo default colours).\n`;
md += `- ${rows.filter(r => !r.signals.anim).length} of ${rows.length} components import **no** animation library (hand-written WebGL/Canvas/rAF). Under the Tensile standard they cannot ship as-is: every UI file must import motion/gsap/ogl/three/etc.\n`;
md += `- Verdicts under the Tensile rules: **allowed** ${count('allowed')}, **adapt** (allowed after the stated change) ${count('adapt')}, **not-hero** ${count('not-hero')}, **disallowed** ${count('disallowed')}.\n`;
md += `- Install one (licence-clean, copies source into the user's project): \`npx shadcn@latest add @react-bits/<Name>-JS-CSS\` (or \`-TS-TW\` etc.), then \`npm i <deps>\`.\n`;
md += `- Paid React Bits Pro blocks (heroes, footers, page sections, templates) are NOT in this repo and are not listed.\n\n`;

for (const category of [...new Set(rows.map(r => r.category))]) {
  md += `## ${category}\n\n| Component | Deps (parsed) | Signals | Suits | Verdict | Note | What it is |\n|---|---|---|---|---|---|---|\n`;
  for (const r of rows.filter(x => x.category === category)) {
    md += `| ${r.name} | ${esc(r.deps.join(', ') || 'none')} | ${esc(sigText(r))} | ${esc(r.section)} | ${r.verdict} | ${esc(r.reason)} | ${esc(r.description)} |\n`;
  }
  md += '\n';
}
md += `## Disallowed under the Tensile rules\n\n`;
for (const r of rows.filter(x => x.verdict === 'disallowed')) md += `- **${r.name}** (${r.category}): ${r.reason}\n`;
md += '\n';

fs.mkdirSync(path.dirname(out), { recursive: true });
fs.writeFileSync(out, md);
console.log(`wrote ${out} (${rows.length} components: allowed ${count('allowed')}, adapt ${count('adapt')}, not-hero ${count('not-hero')}, disallowed ${count('disallowed')})`);
