'use client';
/*
 * AnimatedFooter — footer with motion-driven link hovers (label rolls up to a
 * copy of itself) and a large wordmark whose letters lift under the pointer.
 * Link roll inspired by React Bits "PillNav" label roll (MIT + Commons Clause,
 * (c) David Haz, https://reactbits.dev). Original implementation with motion;
 * see references/LICENSE-react-bits.md.
 *
 * - 220 ms rolls, transform only; focus-visible triggers the same roll
 * - reduced motion: plain underline on hover, letters do not move
 * - no marquee, no logo wall, no newsletter glass card
 */
import { motion, useReducedMotion } from 'motion/react';
import './AnimatedFooter.css';

const roll = { rest: { y: '0%' }, hover: { y: '-100%' } };
const rollTransition = { duration: 0.22, ease: [0.22, 1, 0.36, 1] };

function RollLink({ href, children }) {
  const reduce = useReducedMotion();
  if (reduce) {
    return (
      <a className="foot__link is-static" href={href}>
        {children}
      </a>
    );
  }
  return (
    <motion.a className="foot__link" href={href} initial="rest" animate="rest" whileHover="hover" whileFocus="hover">
      <span className="foot__roll">
        <motion.span className="foot__roll-track" variants={roll} transition={rollTransition}>
          <span>{children}</span>
          <span aria-hidden="true">{children}</span>
        </motion.span>
      </span>
    </motion.a>
  );
}

function Wordmark({ text }) {
  const reduce = useReducedMotion();
  return (
    <p className="foot__wordmark" aria-label={text}>
      {[...text].map((ch, i) => (
        <motion.span
          key={`${ch}-${i}`}
          aria-hidden="true"
          whileHover={reduce ? undefined : { y: '-0.12em' }}
          transition={{ type: 'spring', stiffness: 500, damping: 18 }}
        >
          {ch}
        </motion.span>
      ))}
    </p>
  );
}

const defaultColumns = [
  { title: 'Studio', links: [{ label: 'Work', href: '#work' }, { label: 'Process', href: '#process' }, { label: 'Contact', href: '#start' }] },
  { title: 'Elsewhere', links: [{ label: 'GitHub', href: '#' }, { label: 'LinkedIn', href: '#' }, { label: 'Email', href: 'mailto:hello@example.com' }] },
  { title: 'Legal', links: [{ label: 'Privacy', href: '#' }, { label: 'Terms', href: '#' }] }
];

export default function AnimatedFooter({ brand = 'Ferrule', columns = defaultColumns, note = 'Small studio, careful websites.' }) {
  return (
    <footer className="foot">
      <div className="wrap">
        <div className="foot__top">
          <p className="foot__note">{note}</p>
          <div className="foot__cols">
            {columns.map(col => (
              <nav key={col.title} aria-label={col.title} className="foot__col">
                <h2 className="foot__heading">{col.title}</h2>
                <ul>
                  {col.links.map(l => (
                    <li key={l.label}>
                      <RollLink href={l.href}>{l.label}</RollLink>
                    </li>
                  ))}
                </ul>
              </nav>
            ))}
          </div>
        </div>
        <Wordmark text={brand} />
        <p className="foot__legal">© {new Date().getFullYear()} {brand}</p>
      </div>
    </footer>
  );
}
