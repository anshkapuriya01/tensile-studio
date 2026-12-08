'use client';
/*
 * CTASection — closing call to action: one heading, one line, one magnetic
 * button that sparks on click. Solid panel, no gradient, no glow, no stats.
 * Uses Magnet + ClickSpark (patterns inspired by React Bits "Magnet" and
 * "ClickSpark", MIT + Commons Clause, (c) David Haz, https://reactbits.dev).
 * Original implementation; see references/LICENSE-react-bits.md.
 *
 * The heading's underline draws on hover of the panel (motion, 260 ms) — a
 * pointer response, not a scroll reveal.
 */
import { motion, useReducedMotion } from 'motion/react';
import Magnet from './Magnet.jsx';
import ClickSpark from './ClickSpark.jsx';
import './CTASection.css';

export default function CTASection({
  id = 'start',
  title = 'Have a page that needs to land?',
  body = 'Tell us what the business does and who it is for. You get a plan and a first screen within a week.',
  ctaLabel = 'Book a call',
  ctaHref = 'mailto:hello@example.com'
}) {
  const reduce = useReducedMotion();
  return (
    <section className="cta wrap" id={id} aria-labelledby={`${id}-title`}>
      <motion.div className="cta__panel" initial="rest" whileHover="hover" animate="rest">
        <h2 id={`${id}-title`} className="cta__title">
          {title}
          {!reduce && (
            <motion.span
              className="cta__rule"
              aria-hidden="true"
              variants={{ rest: { scaleX: 0.18 }, hover: { scaleX: 1 } }}
              transition={{ duration: 0.26, ease: [0.22, 1, 0.36, 1] }}
            />
          )}
        </h2>
        <p className="cta__body">{body}</p>
        <ClickSpark>
          <Magnet padding={60}>
            <a className="btn-solid" href={ctaHref}>
              {ctaLabel}
            </a>
          </Magnet>
        </ClickSpark>
      </motion.div>
    </section>
  );
}
