'use client';
/*
 * AnimatedHero — the hero signature: ogl shader background + gsap split headline
 * + exactly ONE call to action (magnetic). No stats, no badges, no image/text
 * split, no blur or glow behind the copy.
 * Background inspired by React Bits "Threads"/"Topography", headline by "SplitText",
 * CTA by "Magnet" (MIT + Commons Clause, (c) David Haz, https://reactbits.dev).
 * Original implementation; see references/LICENSE-react-bits.md.
 *
 * Supporting copy and the CTA come in with one short gsap timeline after the
 * headline (on mount, never on scroll). Reduced motion: everything is visible
 * immediately and the shader shows one still frame.
 */
import { useRef } from 'react';
import gsap from 'gsap';
import { useGSAP } from '@gsap/react';
import ShaderBackground from './ShaderBackground.jsx';
import SplitHeadline from './SplitHeadline.jsx';
import Magnet from './Magnet.jsx';
import './AnimatedHero.css';

gsap.registerPlugin(useGSAP);

export default function AnimatedHero({
  headline = 'Ship the page your brand deserves',
  sub = 'Describe the business, pick the moment that matters, and get a fast, accessible site with motion that earns its place.',
  ctaLabel = 'Start a project',
  ctaHref = '#start',
  palette = { ground: '#11181c', line: '#2e3e48', accent: '#e3a33b' }
}) {
  const scope = useRef(null);

  useGSAP(
    () => {
      const mm = gsap.matchMedia();
      mm.add('(prefers-reduced-motion: no-preference)', () => {
        gsap.from('.hero__after', {
          y: 14,
          autoAlpha: 0,
          duration: 0.6,
          ease: 'power3.out',
          stagger: 0.08,
          delay: 0.55
        });
      });
      return () => mm.revert();
    },
    { scope }
  );

  return (
    <section ref={scope} className="hero" aria-labelledby="hero-title">
      <ShaderBackground {...palette} />
      <div className="hero__inner wrap">
        <SplitHeadline text={headline} className="hero__title" as="h1" />
        <p className="hero__sub hero__after">{sub}</p>
        <div className="hero__after hero__cta">
          <Magnet>
            <a className="btn-solid" href={ctaHref}>
              {ctaLabel}
            </a>
          </Magnet>
        </div>
      </div>
    </section>
  );
}
