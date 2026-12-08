'use client';
/*
 * SplitHeadline — gsap SplitText headline that rises out of a word mask ON MOUNT
 * (never on scroll). Pattern inspired by React Bits "SplitText" (MIT + Commons
 * Clause, (c) David Haz, https://reactbits.dev). Original implementation; see
 * references/LICENSE-react-bits.md.
 *
 * - useGSAP with scope => every tween/split is reverted on unmount
 * - autoSplit re-splits after web fonts load, so lines never break wrongly
 * - SplitText keeps an aria-label on the element, screen readers get the sentence
 * - gsap.matchMedia: reduced motion => no split, no tween, text shows as-is
 */
import { useRef } from 'react';
import gsap from 'gsap';
import { SplitText } from 'gsap/SplitText';
import { useGSAP } from '@gsap/react';
import './SplitHeadline.css';

gsap.registerPlugin(SplitText, useGSAP);

export default function SplitHeadline({
  text,
  as: Tag = 'h1',
  className = '',
  delay = 0.1,
  stagger = 0.018,
  onComplete
}) {
  const ref = useRef(null);

  useGSAP(
    () => {
      const mm = gsap.matchMedia();
      mm.add('(prefers-reduced-motion: no-preference)', () => {
        const split = SplitText.create(ref.current, {
          type: 'words,chars',
          mask: 'words',
          autoSplit: true,
          onSplit: self =>
            gsap.from(self.chars, {
              yPercent: 115,
              rotate: 4,
              duration: 0.9,
              ease: 'expo.out',
              stagger,
              delay,
              onComplete
            })
        });
        return () => split.revert();
      });
      mm.add('(prefers-reduced-motion: reduce)', () => onComplete?.());
      return () => mm.revert();
    },
    { scope: ref }
  );

  return (
    <Tag ref={ref} className={`split-headline ${className}`}>
      {text}
    </Tag>
  );
}
