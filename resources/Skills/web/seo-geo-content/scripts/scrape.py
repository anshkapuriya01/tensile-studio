"""Scrape pages for SEO research: python3 scrape.py urls.txt out.json
Outputs per URL: title, description, keywords, h1, headings [(tag,text)], faq (FAQPage questions),
ld_types, words, text (main text with ## headings; nav/header/footer/script stripped)."""
import json, re, sys, urllib.request, concurrent.futures as cf
from html.parser import HTMLParser

UA = {'User-Agent': 'Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 Chrome/145 Safari/537.36'}

class P(HTMLParser):
    def __init__(s):
        super().__init__(); s.title = ''; s.meta = {}; s.heads = []; s.body = []; s.cur = None
        s.skip = 0; s.ld = []; s.inld = False; s.ldbuf = ''; s.intitle = False
    def handle_starttag(s, t, a):
        a = dict(a)
        if t == 'title': s.intitle = True
        if t == 'meta':
            k = a.get('name') or a.get('property')
            if k: s.meta[k] = a.get('content', '')
        if t == 'script' and a.get('type') == 'application/ld+json': s.inld = True; s.ldbuf = ''
        elif t in ('script', 'style', 'noscript', 'svg', 'nav', 'footer', 'header'): s.skip += 1
        if t in ('h1', 'h2', 'h3', 'h4'): s.cur = [t, '']
        if t in ('p', 'li', 'td', 'th', 'h1', 'h2', 'h3', 'h4', 'summary', 'dt', 'dd', 'blockquote'):
            s.body.append('\n')
            if t in ('h2', 'h3', 'h4'): s.body.append('#' * int(t[1]) + ' ')
            if t == 'li': s.body.append('- ')
    def handle_endtag(s, t):
        if t == 'title': s.intitle = False
        if t == 'script' and s.inld:
            s.inld = False
            try: s.ld.append(json.loads(s.ldbuf))
            except Exception: pass
        elif t in ('script', 'style', 'noscript', 'svg', 'nav', 'footer', 'header'): s.skip = max(0, s.skip - 1)
        if s.cur and t == s.cur[0]:
            s.heads.append((s.cur[0], re.sub(r'\s+', ' ', s.cur[1]).strip())); s.cur = None
    def handle_data(s, d):
        if s.intitle: s.title += d
        if s.inld: s.ldbuf += d; return
        if s.skip: return
        if s.cur: s.cur[1] += d
        s.body.append(d)

def walk(o, fn):
    if isinstance(o, dict):
        fn(o)
        for v in o.values(): walk(v, fn)
    elif isinstance(o, list):
        for v in o: walk(v, fn)

def get(url):
    try:
        html = urllib.request.urlopen(urllib.request.Request(url, headers=UA), timeout=40).read().decode('utf-8', 'replace')
    except Exception as e:
        return {'url': url, 'error': str(e)}
    p = P(); p.feed(html)
    text = re.sub(r'[ \t]+', ' ', ''.join(p.body)); text = re.sub(r'\n\s*\n+', '\n', text).strip()
    faq, types = [], set()
    walk(p.ld, lambda o: faq.append(o.get('name')) if o.get('@type') == 'Question' else None)
    walk(p.ld, lambda o: types.add(str(o['@type'])) if '@type' in o else None)
    return {'url': url, 'slug': url.rstrip('/').split('/')[-1].replace('.html', ''), 'title': p.title.strip(),
            'description': p.meta.get('description', ''), 'keywords': p.meta.get('keywords', ''),
            'h1': [h for t, h in p.heads if t == 'h1'], 'headings': p.heads, 'faq': faq, 'ld_types': sorted(types),
            'words': len(text.split()), 'text': text}

if __name__ == '__main__':
    urls = [u.strip() for u in open(sys.argv[1]) if u.strip()]
    out = []
    with cf.ThreadPoolExecutor(6) as ex:
        for r in ex.map(get, urls): out.append(r); print(r.get('words'), r['url'][-70:], flush=True)
    json.dump(out, open(sys.argv[2], 'w'), indent=1, ensure_ascii=False)
