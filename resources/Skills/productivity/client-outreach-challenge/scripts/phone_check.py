# Phone-width verification helpers for browser_exec.
# Usage at the top of every browser_exec call:
#   import os; exec(open(os.path.expanduser('~/.tensile/skills/productivity/client-outreach-challenge/scripts/phone_check.py')).read())
#   check('https://site/page/')        # loads at 390x844 + iPhone UA, scrolls, prints visible filler, dead links, tel/mailto, footer tail
#   ctx('Click edit', 2)               # nearest heading + effective background colour (catches white-on-white)
#   vf('some text')                    # visible matches only (ancestor opacity/visibility, rect, elementFromPoint)
# Must be exec'd (not imported) so cdp/js/goto_url from the browser_exec globals are visible.
import json, time
UA = "Mozilla/5.0 (iPhone; CPU iPhone OS 17_5 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.5 Mobile/15E148 Safari/604.1"

def phone():
    cdp('Emulation.setDeviceMetricsOverride', width=390, height=844, deviceScaleFactor=2, mobile=True)
    cdp('Emulation.setUserAgentOverride', userAgent=UA)

def go(url, wait=4):
    phone()
    try:
        goto_url(url)
    except Exception as e:
        print('nav err', e)
        try:
            ensure_real_tab()
        except Exception:
            pass
    time.sleep(wait)
    try:
        wait_for_load()
    except Exception:
        pass
    phone()
    return js('location.href')

def dims():
    return js('[innerWidth, document.documentElement.scrollWidth, window.visualViewport ? visualViewport.scale : null]')

def find(text):
    """All matches incl. hidden ones (w/h 0 = not visible)."""
    return js("""(() => {
      const t = %s.toLowerCase(); const out = [];
      const w = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT); let n;
      while ((n = w.nextNode())) {
        if (n.textContent.toLowerCase().includes(t)) {
          const el = n.parentElement; const r = el.getBoundingClientRect(); const cs = getComputedStyle(el);
          out.push({tag: el.tagName, txt: n.textContent.trim().slice(0,160), w: Math.round(r.width), h: Math.round(r.height), top: Math.round(r.top + scrollY), left: Math.round(r.left), color: cs.color, vis: cs.visibility, op: cs.opacity, disp: cs.display});
        }
        if (out.length > 12) break;
      }
      return out;
    })()""" % json.dumps(text))

def links(pattern=''):
    return js("""(() => [...document.querySelectorAll('a')].filter(a => ((a.innerText||'') + ' ' + a.getAttribute('href')).toLowerCase().includes(%s)).slice(0,40).map(a => [(a.innerText||'').trim().slice(0,60), a.getAttribute('href'), Math.round(a.getBoundingClientRect().width)]))()""" % json.dumps(pattern.lower()))

def tail(n=400):
    return js('document.body.innerText.slice(-%d)' % n)

def vf(text, maxn=8):
    """Visible matches only: ancestors not hidden, nonzero rect, on-screen x, elementFromPoint hits it."""
    return js("""(() => {
      document.documentElement.style.scrollBehavior='auto';
      const t = %s.toLowerCase(); const out = [];
      const w = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT); let n;
      const hidden = (el) => { for (let e = el; e && e !== document.documentElement; e = e.parentElement) { const cs = getComputedStyle(e); if (cs.display === 'none' || cs.visibility === 'hidden' || parseFloat(cs.opacity) < 0.05) return true; } return false; };
      while ((n = w.nextNode())) {
        if (!n.textContent.toLowerCase().includes(t)) continue;
        const el = n.parentElement; let r = el.getBoundingClientRect();
        if (r.width < 2 || r.height < 2 || hidden(el)) continue;
        el.scrollIntoView({block: 'center', behavior: 'instant'}); r = el.getBoundingClientRect();
        if (r.left >= innerWidth || r.right <= 0) continue;
        const cx = Math.min(innerWidth - 2, Math.max(1, r.left + Math.min(r.width/2, 40))), cy = r.top + Math.min(r.height/2, 10);
        const hit = document.elementFromPoint(cx, cy);
        const ok = hit && (hit === el || el.contains(hit) || hit.contains(el));
        out.push({txt: n.textContent.trim().slice(0, 140), w: Math.round(r.width), h: Math.round(r.height), top: Math.round(r.top + scrollY), color: getComputedStyle(el).color, hit: ok ? 'yes' : (hit ? hit.tagName + '.' + (hit.className||'').toString().slice(0,30) : 'none')});
        if (out.length >= %d) break;
      }
      scrollTo(0, 0); return out;
    })()""" % (json.dumps(text), maxn))

def deadlinks():
    return js("""(() => [...document.querySelectorAll('a')].filter(a => { const h = a.getAttribute('href'); const r = a.getBoundingClientRect(); return (h === '#' || h === '' || h === null || (h||'').startsWith('javascript')) && r.width > 2 && r.height > 2 && a.innerText.trim(); }).slice(0, 25).map(a => [a.innerText.trim().slice(0, 40), a.getAttribute('href')]))()""")

def scrollall(sec=5):
    js("(()=>{(async()=>{for(let y=0;y<document.body.scrollHeight;y+=500){scrollTo(0,y);await new Promise(r=>setTimeout(r,120));}scrollTo(0,0)})();return 1})()")
    time.sleep(sec)

def check(url, words=('lorem', 'click edit', 'example.com', 'sample page', 'hello world', '123 fifth', 'your site name', 'a line about'), wait=4):
    print('URL', go(url, wait))
    scrollall(); phone()
    print('dims', dims(), 'title', js('document.title'))
    for wd in words:
        r = vf(wd)
        if r:
            print('VIS', wd, r[:4])
    print('dead', deadlinks())
    print('tel', links('tel:')[:6], 'mail', links('mailto:')[:4])
    print('tail', tail(250).replace(chr(10), ' | '))

def ctx(text, n=1):
    """Nearest heading above a match plus its effective background (white text on white bg = invisible)."""
    return js("""(() => {
      const t = %s.toLowerCase(); const out = [];
      const w = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT); let x;
      while ((x = w.nextNode())) {
        if (!x.textContent.toLowerCase().includes(t)) continue;
        const el = x.parentElement; const r = el.getBoundingClientRect(); if (r.width < 2) continue;
        let bg = 'none';
        for (let e = el; e; e = e.parentElement) { const cs = getComputedStyle(e); if (cs.backgroundImage !== 'none') { bg = 'img:' + cs.backgroundImage.slice(0, 60); break; } if (cs.backgroundColor !== 'rgba(0, 0, 0, 0)' && cs.backgroundColor !== 'transparent') { bg = cs.backgroundColor; break; } }
        const hs = [...document.querySelectorAll('h1,h2,h3,h4,h5,h6')].filter(h => h.getBoundingClientRect().top + scrollY <= r.top + scrollY + 2 && h.getBoundingClientRect().width > 0);
        out.push({txt: x.textContent.trim().slice(0, 100), color: getComputedStyle(el).color, bg, heading: hs.length ? hs[hs.length-1].innerText.trim().slice(0, 80) : ''});
        if (out.length >= %d) break;
      }
      return out;
    })()""" % (json.dumps(text), n))
