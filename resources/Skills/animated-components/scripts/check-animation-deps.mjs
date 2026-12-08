#!/usr/bin/env node
// check-animation-deps.mjs — fail when a UI component imports no animation library.
//
// Usage:
//   node check-animation-deps.mjs [dir ...] [--strict] [--json]
//
//   dir       one or more folders/files to scan (default: ./src)
//   --strict  every UI file must import a library itself (no credit for
//             importing a local component that does)
//   --json    machine-readable output
//
// Scans .jsx .tsx .vue .svelte .html (skips node_modules, dist, build, .next,
// .svelte-kit, coverage, *.test.*, *.spec.*, *.stories.*, *.d.ts).
// A file "renders UI" when it contains markup: JSX tags in jsx/tsx, a
// <template> in .vue, markup outside <script>/<style> in .svelte, <body> or
// visible elements in .html.
// A file passes when it imports an animation library (bare import, subpath,
// dynamic import, require, CDN URL such as esm.sh/cdn.jsdelivr/unpkg in a
// <script>), or — unless --strict — imports a LOCAL component file that passes
// (composition files such as App.jsx / page.tsx).
// Escape hatch for files that genuinely must stay static (e.g. an icon sprite):
// put  `animation-deps: ignore <reason>`  in a comment. The reason is required.
// Exit codes: 0 ok, 1 offending files found, 2 usage error. No dependencies.

import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

export const ANIMATION_LIBS = [
  'motion', 'framer-motion', 'gsap', '@gsap/react', 'ogl', 'three', '@react-three/fiber',
  '@react-three/drei', '@react-three/postprocessing', '@react-three/rapier', 'postprocessing',
  'lenis', '@studio-freight/lenis', 'matter-js', '@react-spring/web', '@react-spring/three',
  'react-spring', 'animejs', 'popmotion', '@use-gesture/react', 'lottie-react', 'lottie-web',
  '@lottiefiles/dotlottie-react', '@rive-app/react-canvas', '@rive-app/canvas', 'pixi.js',
  '@pixi/react', 'theatre', '@theatre/core', '@formkit/auto-animate', 'motion-v', '@vueuse/motion',
  'svelte/motion', 'svelte/transition', 'svelte/animate', 'curtainsjs', 'vanta', 'maath'
];

const EXTS = new Set(['.jsx', '.tsx', '.vue', '.svelte', '.html']);
const SKIP_DIRS = new Set(['node_modules', 'dist', 'build', '.next', '.svelte-kit', 'coverage', '.git', '.turbo', 'out']);
const SKIP_FILE = /\.(test|spec|stories)\.[jt]sx?$|\.d\.ts$/;

const pkgOf = spec => {
  if (/^(https?:)?\/\//.test(spec)) {
    // CDN: https://esm.sh/gsap@3, https://cdn.jsdelivr.net/npm/motion@12/+esm, https://unpkg.com/three
    const m = spec.match(/(?:esm\.sh|jsdelivr\.net\/npm|unpkg\.com|cdn\.skypack\.dev|ga\.jspm\.io\/npm:|cdnjs\.cloudflare\.com\/ajax\/libs)\/(@[^/@]+\/[^/@]+|[^/@]+)/);
    return m ? m[1].toLowerCase() : null;
  }
  if (spec.startsWith('.') || spec.startsWith('/')) return null;
  const parts = spec.split('/');
  return spec.startsWith('@') ? parts.slice(0, 2).join('/') : parts[0];
};
const isAnimSpec = spec => {
  if (ANIMATION_LIBS.includes(spec)) return true; // exact subpath entries (svelte/motion)
  const p = pkgOf(spec);
  if (!p) return false;
  if (p === 'svelte') return false; // only svelte/motion|transition|animate count (exact above)
  return ANIMATION_LIBS.includes(p) || /^(gsap|three|ogl|motion|lenis)$/i.test(p);
};

const stripComments = s => s.replace(/<!--[\s\S]*?-->/g, '').replace(/\/\*[\s\S]*?\*\//g, '').replace(/(^|[^:'"`])\/\/.*$/gm, '$1');

function specifiers(src) {
  const out = [];
  const res = [
    /\bimport\s+(?:type\s+)?(?:[^'"`;]*?\s+from\s+)?['"]([^'"]+)['"]/g,
    /\bimport\(\s*['"]([^'"]+)['"]\s*\)/g,
    /\brequire\(\s*['"]([^'"]+)['"]\s*\)/g,
    /\bexport\s+[^'"`;]*?\s+from\s+['"]([^'"]+)['"]/g,
    /<script[^>]*\bsrc=["']([^"']+)["']/gi,
    /\bimportmap[\s\S]*?\{([\s\S]*?)\}\s*<\/script>/gi
  ];
  for (const re of res) {
    let m;
    while ((m = re.exec(src))) {
      if (re.source.startsWith('\\bimportmap')) {
        for (const u of m[1].matchAll(/["']([^"']+)["']\s*:\s*["']([^"']+)["']/g)) out.push(u[1], u[2]);
      } else out.push(m[1]);
    }
  }
  return out;
}

function rendersUI(file, src) {
  const ext = path.extname(file);
  if (ext === '.vue') return /<template[\s>]/.test(src);
  if (ext === '.svelte') {
    const markup = src.replace(/<script[\s\S]*?<\/script>/g, '').replace(/<style[\s\S]*?<\/style>/g, '');
    return /<[a-zA-Z][\w:-]*[\s/>]/.test(markup);
  }
  if (ext === '.html') {
    const body = src.replace(/<head[\s\S]*?<\/head>/i, '').replace(/<script[\s\S]*?<\/script>/gi, '').replace(/<style[\s\S]*?<\/style>/gi, '');
    return /<(body|main|section|div|header|footer|nav|button|a|h[1-6]|p|canvas)[\s>]/i.test(body);
  }
  // jsx/tsx: closing tags, self-closing component/element tags, or fragments
  return /<\/[A-Za-z][\w.:-]*\s*>|<[A-Za-z][\w.:-]*(\s+[^<>]*)?\/>|<>\s*|<\/>/.test(src);
}

function walk(target, files = []) {
  if (!fs.existsSync(target)) return files;
  const st = fs.statSync(target);
  if (st.isFile()) {
    if (EXTS.has(path.extname(target)) && !SKIP_FILE.test(target)) files.push(path.resolve(target));
    return files;
  }
  for (const name of fs.readdirSync(target)) {
    if (SKIP_DIRS.has(name) || name.startsWith('.')) continue;
    walk(path.join(target, name), files);
  }
  return files;
}

function resolveLocal(fromFile, spec) {
  if (!spec.startsWith('.')) return null;
  const base = path.resolve(path.dirname(fromFile), spec);
  const cands = [base, ...['.jsx', '.tsx', '.js', '.ts', '.vue', '.svelte'].map(e => base + e),
    ...['index.jsx', 'index.tsx', 'index.js', 'index.ts'].map(i => path.join(base, i))];
  return cands.find(c => fs.existsSync(c) && fs.statSync(c).isFile()) || null;
}

export function check(targets, { strict = false } = {}) {
  const files = targets.flatMap(t => walk(t));
  const info = new Map();
  const analyse = file => {
    if (info.has(file)) return info.get(file);
    const raw = fs.readFileSync(file, 'utf8');
    const src = stripComments(raw);
    const specs = specifiers(src);
    const rec = {
      file,
      ui: EXTS.has(path.extname(file)) ? rendersUI(file, src) : false,
      direct: specs.filter(isAnimSpec).map(s => pkgOf(s) || s),
      locals: specs.map(s => resolveLocal(file, s)).filter(Boolean),
      ignored: /animation-deps:\s*ignore\s+\S+/.test(raw)
    };
    info.set(file, rec);
    return rec;
  };
  const passes = (file, seen = new Set()) => {
    if (seen.has(file)) return false;
    seen.add(file);
    const r = analyse(file);
    if (r.direct.length) return true;
    if (strict) return false;
    return r.locals.some(l => passes(l, seen));
  };
  const results = files.map(f => {
    const r = analyse(f);
    const via = r.direct.length ? [...new Set(r.direct)] : (!strict ? r.locals.filter(l => passes(l)).map(l => path.basename(l)) : []);
    const ok = !r.ui || r.ignored || passes(f);
    return { file: f, ui: r.ui, ok, ignored: r.ignored, via, kind: r.direct.length ? 'direct' : via.length ? 'local' : 'none' };
  });
  return results;
}

// ---------- CLI ----------
const isMain = process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url);
if (isMain) {
  const args = process.argv.slice(2);
  const strict = args.includes('--strict');
  const asJson = args.includes('--json');
  const targets = args.filter(a => !a.startsWith('--'));
  if (!targets.length) targets.push('src');
  const missing = targets.filter(t => !fs.existsSync(t));
  if (missing.length) {
    console.error(`check-animation-deps: not found: ${missing.join(', ')}`);
    process.exit(2);
  }
  const results = check(targets, { strict });
  const ui = results.filter(r => r.ui);
  const bad = ui.filter(r => !r.ok);
  if (asJson) {
    console.log(JSON.stringify({ scanned: results.length, ui: ui.length, failing: bad.map(b => b.file), results }, null, 2));
  } else {
    for (const r of ui) {
      const rel = path.relative(process.cwd(), r.file);
      if (!r.ok) console.log(`FAIL  ${rel}  (renders UI, imports no animation library)`);
      else if (r.ignored) console.log(`skip  ${rel}  (animation-deps: ignore)`);
      else console.log(`ok    ${rel}  ${r.kind === 'direct' ? r.via.join(', ') : 'via ' + r.via.join(', ')}`);
    }
    console.log(`\n${ui.length} UI files scanned, ${bad.length} without an animation library${strict ? ' (strict)' : ''}.`);
    if (bad.length) {
      console.log('Fix: import motion / gsap (+ @gsap/react) / ogl / three etc. and drive a real interaction with it. See SKILL.md.');
    }
  }
  process.exit(bad.length ? 1 : 0);
}
