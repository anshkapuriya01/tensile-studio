"""Validator for rewritten articles. Copy next to briefs/ and src/, edit OUT, BRAND, ALLOWED_CTA, BANNED, LINK_RE.
Usage: python3 validate.py <slug> [<slug> ...]   (exit 1 if any FAIL)
Brief JSON: {title, headings:[[tag,text]], faq_questions:[...], min_words}. Source text: src/<slug>.txt.
Article JSON: {slug,title,metaTitle,description,keywords,category,excerpt,body(HTML),faq:[{q,a}],sources?}"""
import json, re, sys, os, html
D = os.path.dirname(os.path.abspath(__file__))
OUT = os.path.expanduser('~/PROJECT/site-src/data/blog2')        # EDIT
BRAND = 'Company Name'                                            # EDIT
ALLOWED_CTA = {'gas', 'moulding', 'ppr', 'fittings', 'sanitary', 'custom', 'quote', 'sample', 'export'}
BANNED = ['competitorname', 'iso 14001', 'within 24 hours']        # EDIT: competitor name + claims the client can't make
LINK_RE = r'^/(products/([a-z0-9\-]+/)?(\?c=[a-z]+)?|contact/|faq/|blog/[a-z0-9\-]+/|about/)(#[a-z0-9\-]+)?$'

words = lambda h: len(html.unescape(re.sub(r'<[^>]+>', ' ', h)).split())
norm = lambda s: re.sub(r'\s+', ' ', html.unescape(re.sub(r'<[^>]+>', '', s))).strip()

def check(slug):
    b = json.load(open(f'{D}/briefs/{slug}.json')); p = f'{OUT}/{slug}.json'
    if not os.path.exists(p): return [f'missing {p}'], 0, 0, 0
    a = json.load(open(p)); e = []
    if a.get('title') != b['title']: e.append(f'title must be exactly {b["title"]!r}')
    if not (30 <= len(a.get('metaTitle', '')) <= 65) or BRAND not in a.get('metaTitle', ''): e.append('metaTitle 30-65 chars incl. brand')
    if not (110 <= len(a.get('description', '')) <= 165): e.append('description 110-165 chars')
    body = a.get('body', '')
    got = [norm(m.group(2)) for m in re.finditer(r'<(h[23])[^>]*>(.*?)</\1>', body, re.S)]
    e += [f'missing heading {h!r}' for _, h in b['headings'] if norm(h) not in got]
    qs = [norm(f.get('q', '')) for f in a.get('faq', [])]
    e += [f'missing FAQ {q!r}' for q in b['faq_questions'] if norm(q) not in qs]
    e += [f'short FAQ answer {f["q"]!r}' for f in a.get('faq', []) if words(f.get('a', '')) < 40]
    w = words(re.sub(r'<!--.*?-->', '', body)) + sum(words(f.get('a', '')) for f in a.get('faq', []))
    if w < b['min_words']: e.append(f'too short {w} < {b["min_words"]}')
    ctas = re.findall(r'<!--cta:([a-z]+)-->', body)
    if len(ctas) < 2 or any(c not in ALLOWED_CTA for c in ctas): e.append(f'CTA markers {ctas}')
    low = (body + json.dumps(a.get('faq', []))).lower()
    e += [f'banned {x!r}' for x in BANNED if x in low]
    e += [f'odd link {u}' for u in re.findall(r'href="(/[^"]*)"', body) if not re.match(LINK_RE, u)]
    sh = lambda t: (lambda w: set(' '.join(w[i:i+8]) for i in range(len(w) - 7)))(re.findall(r"[a-z0-9']+", t.lower()))
    A = sh(norm(body) + ' ' + ' '.join(norm(f['a']) for f in a.get('faq', [])))
    ov = len(sh(open(f'{D}/src/{slug}.txt').read()) & A) / max(1, len(A))
    if ov > 0.03: e.append(f'too close to source: {ov:.1%} of 8-word runs copied (max 3%)')
    return e, w, len(ctas), ov

if __name__ == '__main__':
    bad = 0
    for s in sys.argv[1:]:
        e, w, c, ov = check(s)
        print('OK  ' if not e else 'FAIL', s, f'words={w} ctas={c} overlap={ov:.1%}', *['\n   - ' + x for x in e]); bad += bool(e)
    sys.exit(1 if bad else 0)
