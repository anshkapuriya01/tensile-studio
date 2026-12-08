// check-animation-deps.test.mjs — proves the checker flags a bad file and passes good ones.
// Run: node --test scripts/check-animation-deps.test.mjs   (no dependencies)
import { test } from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

const script = path.join(path.dirname(fileURLToPath(import.meta.url)), 'check-animation-deps.mjs');
const templates = path.join(path.dirname(fileURLToPath(import.meta.url)), '..', 'templates');

function project(files) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'anim-deps-'));
  for (const [name, body] of Object.entries(files)) {
    fs.mkdirSync(path.dirname(path.join(dir, name)), { recursive: true });
    fs.writeFileSync(path.join(dir, name), body);
  }
  return dir;
}
const run = (...args) => spawnSync(process.execPath, [script, ...args], { encoding: 'utf8' });

const GOOD = `import { motion } from 'motion/react';
export default function Card({ title }) {
  return <motion.article whileHover={{ y: -4 }}><h3>{title}</h3></motion.article>;
}`;
const BAD = `import { useState } from 'react';
export default function PlainCard({ title }) {
  const [open, setOpen] = useState(false);
  return <article onClick={() => setOpen(!open)}><h3>{title}</h3></article>;
}`;

test('flags a UI component that imports no animation library (exit 1)', () => {
  const dir = project({ 'src/Good.jsx': GOOD, 'src/PlainCard.jsx': BAD });
  const r = run(path.join(dir, 'src'));
  assert.equal(r.status, 1, r.stdout + r.stderr);
  assert.match(r.stdout, /FAIL\s+.*PlainCard\.jsx/);
  assert.doesNotMatch(r.stdout, /FAIL\s+.*Good\.jsx/);
});

test('passes when every UI file imports a library or composes ones that do (exit 0)', () => {
  const dir = project({
    'src/Good.jsx': GOOD,
    'src/Hero.tsx': `import gsap from 'gsap';\nimport { useGSAP } from '@gsap/react';\nexport const Hero = () => <h1>Hi</h1>;`,
    'src/Bg.jsx': `import { Renderer } from 'ogl';\nexport default () => <div className="bg" />;`,
    'src/App.jsx': `import Good from './Good.jsx';\nimport { Hero } from './Hero';\nexport default () => (<><Hero /><Good title="x" /></>);`,
    'src/util.js': `export const clamp = (v) => v;`,
    'site/index.html': `<!doctype html><html><head></head><body><h1>Hi</h1>
<script type="module">import { animate } from 'https://cdn.jsdelivr.net/npm/motion@12/+esm'; animate('h1', { opacity: 1 });</script></body></html>`
  });
  const r = run(path.join(dir, 'src'), path.join(dir, 'site'));
  assert.equal(r.status, 0, r.stdout + r.stderr);
  assert.match(r.stdout, /0 without an animation library/);
});

test('--strict refuses credit through local imports', () => {
  const dir = project({ 'src/Good.jsx': GOOD, 'src/App.jsx': `import Good from './Good.jsx';\nexport default () => <Good title="x" />;` });
  assert.equal(run(path.join(dir, 'src')).status, 0);
  const r = run(path.join(dir, 'src'), '--strict');
  assert.equal(r.status, 1);
  assert.match(r.stdout, /FAIL\s+.*App\.jsx/);
});

test('vue and svelte files are checked too', () => {
  const dir = project({
    'Bad.vue': `<template><div>hi</div></template><script setup>import { ref } from 'vue'</script>`,
    'Good.svelte': `<script>import { fly } from 'svelte/transition';</script><div transition:fly>hi</div>`
  });
  const r = run(dir);
  assert.equal(r.status, 1);
  assert.match(r.stdout, /FAIL\s+.*Bad\.vue/);
  assert.match(r.stdout, /ok\s+.*Good\.svelte/);
});

test('the bundled templates pass', () => {
  const r = run(templates);
  assert.equal(r.status, 0, r.stdout + r.stderr);
});
