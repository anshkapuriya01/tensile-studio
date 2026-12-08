'use client';
/*
 * TiltCard — solid card that tilts toward the pointer with a spring.
 * Pattern inspired by React Bits "TiltedCard" (MIT + Commons Clause,
 * (c) David Haz, https://reactbits.dev). Original implementation with motion;
 * see references/LICENSE-react-bits.md.
 *
 * - rotateX/rotateY/scale only (transform), spring settles < 300 ms
 * - mouse only; touch and reduced motion get a flat, static card
 * - keyboard focus lifts the card slightly so focus is visible without hover
 */
import { useRef } from 'react';
import { motion, useMotionValue, useSpring, useReducedMotion } from 'motion/react';
import './TiltCard.css';

const spring = { stiffness: 260, damping: 24, mass: 0.5 };

export default function TiltCard({
  children,
  className = '',
  tone = 'var(--surface-2)',
  maxTilt = 10,
  href
}) {
  const ref = useRef(null);
  const reduce = useReducedMotion();
  const rx = useSpring(useMotionValue(0), spring);
  const ry = useSpring(useMotionValue(0), spring);
  const scale = useSpring(1, spring);

  const onMove = e => {
    if (reduce || e.pointerType !== 'mouse') return;
    const r = ref.current.getBoundingClientRect();
    const px = (e.clientX - r.left) / r.width - 0.5;
    const py = (e.clientY - r.top) / r.height - 0.5;
    ry.set(px * maxTilt * 2);
    rx.set(-py * maxTilt * 2);
    scale.set(1.03);
  };
  const reset = () => {
    rx.set(0);
    ry.set(0);
    scale.set(1);
  };

  const Tag = href ? motion.a : motion.article;
  return (
    <div className={`tilt-card-stage ${className}`}>
      <Tag
        ref={ref}
        href={href}
        className="tilt-card"
        style={reduce ? { backgroundColor: tone } : { backgroundColor: tone, rotateX: rx, rotateY: ry, scale }}
        onPointerMove={onMove}
        onPointerLeave={reset}
        onFocus={() => !reduce && scale.set(1.02)}
        onBlur={reset}
      >
        {children}
      </Tag>
    </div>
  );
}
