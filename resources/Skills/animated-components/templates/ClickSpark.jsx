'use client';
/*
 * ClickSpark — short burst of sparks from the click point, for a CTA.
 * Pattern inspired by React Bits "ClickSpark" (MIT + Commons Clause,
 * (c) David Haz, https://reactbits.dev). Original implementation with motion
 * (no canvas); see references/LICENSE-react-bits.md.
 *
 * - 8 lines scale/translate out and fade in ~400 ms, then unmount
 * - pointer-events: none, never blocks the wrapped control
 * - reduced motion: no sparks
 */
import { useRef, useState } from 'react';
import { AnimatePresence, motion, useReducedMotion } from 'motion/react';
import './ClickSpark.css';

let nextId = 0;

export default function ClickSpark({ children, color = 'var(--accent)', count = 8, radius = 34, className = '' }) {
  const reduce = useReducedMotion();
  const [bursts, setBursts] = useState([]);
  const ref = useRef(null);

  const onPointerDown = e => {
    if (reduce) return;
    const r = ref.current.getBoundingClientRect();
    const burst = { id: nextId++, x: e.clientX - r.left, y: e.clientY - r.top };
    setBursts(b => [...b.slice(-3), burst]);
  };

  return (
    <span ref={ref} className={`click-spark ${className}`} onPointerDown={onPointerDown}>
      {children}
      <AnimatePresence>
        {bursts.map(b => (
          <motion.span
            key={b.id}
            className="click-spark__burst"
            style={{ left: b.x, top: b.y }}
            initial={{ opacity: 1 }}
            animate={{ opacity: 0 }}
            exit={{ opacity: 0 }}
            transition={{ duration: 0.42, ease: 'easeOut' }}
            onAnimationComplete={() => setBursts(list => list.filter(x => x.id !== b.id))}
            aria-hidden="true"
          >
            {Array.from({ length: count }, (_, i) => {
              const a = (i / count) * Math.PI * 2;
              return (
                <motion.span
                  key={i}
                  className="click-spark__line"
                  style={{ rotate: `${(a * 180) / Math.PI + 90}deg`, backgroundColor: color }}
                  initial={{ x: 0, y: 0, scaleY: 1 }}
                  animate={{ x: Math.cos(a) * radius, y: Math.sin(a) * radius, scaleY: 0.2 }}
                  transition={{ duration: 0.4, ease: [0.22, 1, 0.36, 1] }}
                />
              );
            })}
          </motion.span>
        ))}
      </AnimatePresence>
    </span>
  );
}
