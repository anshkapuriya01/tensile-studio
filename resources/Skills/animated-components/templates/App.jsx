'use client';
/*
 * App — demo landing page composed from the animated-components templates.
 * One signature moment (the hero: ogl contour field + gsap split headline);
 * everything else responds to the pointer instead of animating on scroll.
 * Patterns inspired by React Bits (MIT + Commons Clause, (c) David Haz,
 * https://reactbits.dev); see references/LICENSE-react-bits.md.
 */
import { MotionConfig } from 'motion/react';
import AnimatedNavbar from './AnimatedNavbar.jsx';
import AnimatedHero from './AnimatedHero.jsx';
import BentoGrid from './BentoGrid.jsx';
import TiltCard from './TiltCard.jsx';
import SpotlightCard from './SpotlightCard.jsx';
import CTASection from './CTASection.jsx';
import AnimatedFooter from './AnimatedFooter.jsx';
import './tokens.css';
import './App.css';

// Placeholder content: replace with the client's real work. Never invent clients or results.
const work = [
  { title: 'Harbour Dental', sector: 'Dental clinic', body: 'Booking moved to the first screen; calls replaced the contact form.', tone: 'var(--surface-2)' },
  { title: 'Kiln & Co.', sector: 'Pottery studio', body: 'A pottery studio site where the class calendar is the homepage.', tone: '#2a3a33' },
  { title: 'Northside Garage', sector: 'Car repair', body: 'Prices and bay availability up front, written like a job card.', tone: '#3a2f22' }
];

const steps = [
  { title: 'Brief', body: 'What the business does, for whom, and the one job the page has.' },
  { title: 'First screen', body: 'The hero is built and checked on a phone and a laptop before anything else.' },
  { title: 'The rest', body: 'Sections follow the same tokens; motion is added last and sparingly.' }
];

export default function App() {
  return (
    // reducedMotion="user": every motion component follows the OS setting.
    <MotionConfig reducedMotion="user">
      <div id="top" className="page">
      <AnimatedNavbar />
      <main>
        <AnimatedHero />

        <section className="work wrap" id="work" aria-labelledby="work-title">
          <h2 id="work-title" className="section-title">
            Recent work
          </h2>
          <div className="work__grid">
            {work.map(w => (
              <TiltCard key={w.title} tone={w.tone} href="#work">
                <span className="work__sector">{w.sector}</span>
                <h3>{w.title}</h3>
                <p>{w.body}</p>
              </TiltCard>
            ))}
          </div>
        </section>

        <BentoGrid />

        <section className="process wrap" id="process" aria-labelledby="process-title">
          <h2 id="process-title" className="section-title">
            How a project runs
          </h2>
          <div className="process__grid">
            {steps.map(s => (
              <SpotlightCard key={s.title} tone="var(--surface)">
                <h3>{s.title}</h3>
                <p>{s.body}</p>
              </SpotlightCard>
            ))}
          </div>
        </section>

        <CTASection />
      </main>
      <AnimatedFooter />
      </div>
    </MotionConfig>
  );
}
