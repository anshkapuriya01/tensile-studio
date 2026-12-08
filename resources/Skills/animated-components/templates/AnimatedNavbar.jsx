'use client';
/*
 * AnimatedNavbar — solid top bar whose hover pill glides between links
 * (motion layoutId), with an animated mobile menu.
 * Pattern inspired by React Bits "PillNav" / "GooeyNav" (MIT + Commons Clause,
 * (c) David Haz, https://reactbits.dev). Original implementation with motion;
 * see references/LICENSE-react-bits.md.
 *
 * - solid background (no backdrop-filter / glass), no borders
 * - pill moves on hover AND keyboard focus; 200-260 ms springs
 * - mobile: menu button with aria-expanded, Escape closes, transform/opacity only
 * - reduced motion: pill jumps, menu appears without travel
 */
import { useEffect, useId, useState } from 'react';
import { AnimatePresence, motion, useReducedMotion } from 'motion/react';
import './AnimatedNavbar.css';

const defaultLinks = [
  { label: 'Work', href: '#work' },
  { label: 'Features', href: '#features' },
  { label: 'Process', href: '#process' },
  { label: 'Contact', href: '#start' }
];

export default function AnimatedNavbar({ brand = 'Ferrule', links = defaultLinks }) {
  const [hovered, setHovered] = useState(null);
  const [open, setOpen] = useState(false);
  const reduce = useReducedMotion();
  const menuId = useId();
  const pillTransition = reduce ? { duration: 0 } : { type: 'spring', stiffness: 520, damping: 40, mass: 0.6 };

  useEffect(() => {
    if (!open) return undefined;
    const onKey = e => e.key === 'Escape' && setOpen(false);
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [open]);

  return (
    <header className="nav">
      <div className="nav__bar wrap">
        <a className="nav__brand" href="#top">
          {brand}
        </a>

        <nav aria-label="Primary" className="nav__links" onPointerLeave={() => setHovered(null)}>
          {links.map(link => (
            <a
              key={link.href}
              href={link.href}
              className="nav__link"
              onPointerEnter={() => setHovered(link.href)}
              onFocus={() => setHovered(link.href)}
              onBlur={() => setHovered(null)}
            >
              {hovered === link.href && (
                <motion.span layoutId="nav-pill" className="nav__pill" transition={pillTransition} aria-hidden="true" />
              )}
              <span className="nav__label">{link.label}</span>
            </a>
          ))}
        </nav>

        <button
          type="button"
          className="nav__toggle"
          aria-expanded={open}
          aria-controls={menuId}
          onClick={() => setOpen(v => !v)}
        >
          <span className="visually-hidden">{open ? 'Close menu' : 'Open menu'}</span>
          <motion.span className="nav__bars" animate={open ? 'open' : 'closed'} initial={false} aria-hidden="true">
            <motion.span variants={{ closed: { y: -4, rotate: 0 }, open: { y: 0, rotate: 45 } }} transition={{ duration: 0.2 }} />
            <motion.span variants={{ closed: { y: 4, rotate: 0 }, open: { y: 0, rotate: -45 } }} transition={{ duration: 0.2 }} />
          </motion.span>
        </button>
      </div>

      <AnimatePresence>
        {open && (
          <motion.nav
            id={menuId}
            aria-label="Mobile"
            className="nav__sheet"
            initial={reduce ? { opacity: 0 } : { opacity: 0, y: -12 }}
            animate={{ opacity: 1, y: 0 }}
            exit={reduce ? { opacity: 0 } : { opacity: 0, y: -8 }}
            transition={{ duration: 0.22, ease: [0.22, 1, 0.36, 1] }}
          >
            {links.map((link, i) => (
              <motion.a
                key={link.href}
                href={link.href}
                className="nav__sheet-link"
                onClick={() => setOpen(false)}
                initial={reduce ? false : { opacity: 0, y: -6 }}
                animate={{ opacity: 1, y: 0 }}
                transition={{ duration: 0.2, delay: reduce ? 0 : 0.03 * i }}
              >
                {link.label}
              </motion.a>
            ))}
          </motion.nav>
        )}
      </AnimatePresence>
    </header>
  );
}
