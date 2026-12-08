'use client';
/*
 * Magnet — element eases toward the pointer inside a padding zone, springs back.
 * Pattern inspired by React Bits "Magnet" (MIT + Commons Clause, (c) David Haz,
 * https://reactbits.dev). Original implementation with motion; see
 * references/LICENSE-react-bits.md.
 *
 * - motion springs on x/y only (transform), settles in ~250 ms
 * - touch / coarse pointers and reduced motion => no pull, plain element
 * - listeners removed on unmount
 */
import { useEffect, useRef } from 'react';
import { motion, useMotionValue, useSpring, useReducedMotion } from 'motion/react';
import './Magnet.css';

export default function Magnet({ children, padding = 80, strength = 0.35, className = '' }) {
  const ref = useRef(null);
  const reduce = useReducedMotion();
  const x = useMotionValue(0);
  const y = useMotionValue(0);
  const sx = useSpring(x, { stiffness: 320, damping: 22, mass: 0.6 });
  const sy = useSpring(y, { stiffness: 320, damping: 22, mass: 0.6 });

  useEffect(() => {
    if (reduce || !window.matchMedia('(pointer: fine)').matches) return undefined;
    const onMove = e => {
      const el = ref.current;
      if (!el) return;
      const r = el.getBoundingClientRect();
      const cx = r.left + r.width / 2;
      const cy = r.top + r.height / 2;
      const inside =
        e.clientX > r.left - padding &&
        e.clientX < r.right + padding &&
        e.clientY > r.top - padding &&
        e.clientY < r.bottom + padding;
      x.set(inside ? (e.clientX - cx) * strength : 0);
      y.set(inside ? (e.clientY - cy) * strength : 0);
    };
    window.addEventListener('pointermove', onMove, { passive: true });
    return () => window.removeEventListener('pointermove', onMove);
  }, [reduce, padding, strength, x, y]);

  return (
    <motion.span ref={ref} className={`magnet ${className}`} style={reduce ? undefined : { x: sx, y: sy }}>
      {children}
    </motion.span>
  );
}
