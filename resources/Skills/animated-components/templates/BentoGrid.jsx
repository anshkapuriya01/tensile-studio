'use client';
/*
 * BentoGrid — feature grid of SOLID cards with pointer interaction.
 * Pattern inspired by React Bits "MagicBento" (MIT + Commons Clause,
 * (c) David Haz, https://reactbits.dev), with its border glow and particles
 * removed to meet the Tensile rules. Original implementation with motion;
 * see references/LICENSE-react-bits.md.
 *
 * - solid fills in different tones, no borders, no glass, no numbers
 * - each card is a SpotlightCard; the feature art inside leans toward the
 *   pointer (motion springs, transform only)
 * - no scroll reveal: cards are simply there when you arrive
 */
import { motion, useMotionValue, useSpring, useReducedMotion } from 'motion/react';
import SpotlightCard from './SpotlightCard.jsx';
import './BentoGrid.css';

function LeaningArt({ shape = 'arc', color = 'var(--accent)' }) {
  const reduce = useReducedMotion();
  const x = useSpring(useMotionValue(0), { stiffness: 200, damping: 20 });
  const y = useSpring(useMotionValue(0), { stiffness: 200, damping: 20 });

  const onMove = e => {
    if (reduce || e.pointerType !== 'mouse') return;
    const card = e.currentTarget.closest('.bento__item');
    const r = card.getBoundingClientRect();
    x.set(((e.clientX - r.left) / r.width - 0.5) * 18);
    y.set(((e.clientY - r.top) / r.height - 0.5) * 18);
  };

  return (
    <div className="bento__art" aria-hidden="true" onPointerMove={onMove} onPointerLeave={() => (x.set(0), y.set(0))}>
      <motion.svg viewBox="0 0 120 120" style={reduce ? undefined : { x, y }}>
        {shape === 'arc' && <path d="M0 120 A120 120 0 0 1 120 0 L120 120 Z" fill={color} />}
        {shape === 'dot' && <circle cx="60" cy="60" r="60" fill={color} />}
        {shape === 'bars' && (
          <g fill={color}>
            <rect x="0" y="60" width="28" height="60" rx="4" />
            <rect x="46" y="30" width="28" height="90" rx="4" />
            <rect x="92" y="0" width="28" height="120" rx="4" />
          </g>
        )}
        {shape === 'square' && <rect x="0" y="0" width="120" height="120" rx="28" fill={color} />}
      </motion.svg>
    </div>
  );
}

const defaultItems = [
  { title: 'Motion with a job', body: 'Every movement answers a pointer, a click or a load. Nothing drifts in for decoration.', span: 'wide', tone: 'var(--surface-2)', shape: 'arc' },
  { title: 'Fast first paint', body: 'Shaders pause offscreen and cap pixel density, so phones stay cool.', tone: 'var(--surface)', shape: 'dot', color: 'var(--sage)' },
  { title: 'Respects settings', body: 'Reduced-motion users get a still, complete page.', tone: 'var(--surface)', shape: 'square', color: 'var(--ink)' },
  { title: 'Keyboard first', body: 'Visible focus on every control, and nothing that only works on hover.', span: 'wide', tone: 'var(--surface-3)', shape: 'bars' }
];

export default function BentoGrid({ items = defaultItems, title = 'Built to feel considered', id = 'features' }) {
  return (
    <section className="bento wrap" id={id} aria-labelledby={`${id}-title`}>
      <h2 id={`${id}-title`} className="section-title">
        {title}
      </h2>
      <div className="bento__grid">
        {items.map(item => (
          <SpotlightCard key={item.title} tone={item.tone} className={`bento__item ${item.span === 'wide' ? 'is-wide' : ''}`}>
            <LeaningArt shape={item.shape} color={item.color} />
            <h3>{item.title}</h3>
            <p>{item.body}</p>
          </SpotlightCard>
        ))}
      </div>
    </section>
  );
}
