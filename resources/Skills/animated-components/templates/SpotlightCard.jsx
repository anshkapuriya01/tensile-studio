'use client';
/*
 * SpotlightCard — solid card lit by a soft light that follows the pointer.
 * Pattern inspired by React Bits "SpotlightCard" (MIT + Commons Clause,
 * (c) David Haz, https://reactbits.dev). Original implementation with motion;
 * see references/LICENSE-react-bits.md.
 *
 * Tensile rules: solid fill, no border/stroke, no translucency on the card
 * itself, no number badge. The light is a lighter tint of the card colour
 * inside the card (not a glow behind it). Fades in 200 ms.
 * Reduced motion / touch: the light is simply not shown.
 */
import { motion, useMotionValue, useMotionTemplate, useReducedMotion } from 'motion/react';
import { useState } from 'react';
import './SpotlightCard.css';

export default function SpotlightCard({
  children,
  as = 'article',
  className = '',
  tone = 'var(--surface)',
  light = 'rgb(236 231 221 / 0.09)',
  size = 360
}) {
  const reduce = useReducedMotion();
  const x = useMotionValue(-size);
  const y = useMotionValue(-size);
  const [lit, setLit] = useState(false);
  const background = useMotionTemplate`radial-gradient(${size}px circle at ${x}px ${y}px, ${light}, transparent 72%)`;
  const Tag = motion[as] ?? motion.article;

  const onPointerMove = e => {
    if (e.pointerType !== 'mouse') return;
    const r = e.currentTarget.getBoundingClientRect();
    x.set(e.clientX - r.left);
    y.set(e.clientY - r.top);
  };

  return (
    <Tag
      className={`spot-card ${className}`}
      style={{ backgroundColor: tone }}
      onPointerMove={reduce ? undefined : onPointerMove}
      onPointerEnter={e => !reduce && e.pointerType === 'mouse' && setLit(true)}
      onPointerLeave={() => setLit(false)}
    >
      {!reduce && (
        <motion.span
          aria-hidden="true"
          className="spot-card__light"
          style={{ background }}
          initial={false}
          animate={{ opacity: lit ? 1 : 0 }}
          transition={{ duration: 0.2, ease: [0.22, 1, 0.36, 1] }}
        />
      )}
      <div className="spot-card__body">{children}</div>
    </Tag>
  );
}
