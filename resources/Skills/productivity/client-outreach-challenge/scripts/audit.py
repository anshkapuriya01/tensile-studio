#!/usr/bin/env python3
"""Quick, evidence-only website audit for outreach leads (stdlib only).

  python3 audit.py https://example.com [--links 15]

Prints JSON: timings, page weight, HTTPS behaviour, mobile viewport, title/meta,
copyright year, CTA / click-to-call signals, images without alt, old libraries,
mixed content, broken internal links, and contact emails found on the homepage
plus common contact pages. Every finding is something you can verify yourself in
a browser; never put an issue in an email that this audit or your own check did
not actually observe.
"""
import argparse
import json
import re
import ssl
import sys
import time
import urllib.error
import urllib.request
from datetime import datetime
from html.parser import HTMLParser
from urllib.parse import urljoin, urlparse

UA = ("Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 "
      "(KHTML, like Gecko) Chrome/126.0 Safari/537.36")
EMAIL_RE = re.compile(r"[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,24}")
JUNK_EMAIL = re.compile(r"(example\.|sentry|wixpress|\.png|\.jpg|\.jpeg|\.gif|\.webp|\.svg|@2x|domain\.com|email\.com|yourdomain|godaddy|squarespace)", re.I)
CONTACT_PATHS = ["/contact", "/contact-us", "/contact.html", "/contact-us/", "/about", "/about-us"]


class Page(HTMLParser):
    def __init__(self):
        super().__init__(convert_charrefs=True)
        self.title, self.in_title = "", False
        self.meta, self.links, self.scripts, self.styles = {}, [], [], []
        self.imgs, self.imgs_no_alt, self.tel, self.mailto = 0, 0, [], []
        self.forms, self.buttons, self.iframes = 0, 0, 0
        self.text = []

    def handle_starttag(self, tag, attrs):
        a = {k.lower(): (v or "") for k, v in attrs}
        if tag == "title":
            self.in_title = True
        elif tag == "meta":
            key = (a.get("name") or a.get("property") or "").lower()
            if key:
                self.meta[key] = a.get("content", "")
        elif tag == "a":
            href = a.get("href", "")
            if href.startswith("tel:"):
                self.tel.append(href)
            elif href.startswith("mailto:"):
                self.mailto.append(href[7:].split("?")[0])
            elif href and not href.startswith(("#", "javascript:")):
                self.links.append(href)
        elif tag == "script" and a.get("src"):
            self.scripts.append(a["src"])
        elif tag == "link" and "stylesheet" in a.get("rel", ""):
            self.styles.append(a.get("href", ""))
        elif tag == "img":
            self.imgs += 1
            if not a.get("alt", "").strip():
                self.imgs_no_alt += 1
        elif tag == "form":
            self.forms += 1
        elif tag == "button":
            self.buttons += 1
        elif tag == "iframe":
            self.iframes += 1

    def handle_endtag(self, tag):
        if tag == "title":
            self.in_title = False

    def handle_data(self, data):
        if self.in_title:
            self.title += data
        elif data.strip():
            self.text.append(data.strip())


def fetch(url, timeout=20, method="GET"):
    req = urllib.request.Request(url, headers={"User-Agent": UA, "Accept": "text/html,*/*"}, method=method)
    t0 = time.time()
    ctx = ssl.create_default_context()
    try:
        with urllib.request.urlopen(req, timeout=timeout, context=ctx) as r:
            body = r.read(3_000_000) if method == "GET" else b""
            return {"ok": True, "status": r.status, "url": r.geturl(), "seconds": round(time.time() - t0, 2),
                    "bytes": len(body), "body": body.decode(r.headers.get_content_charset() or "utf-8", "replace"),
                    "headers": dict(r.headers)}
    except urllib.error.HTTPError as e:
        return {"ok": False, "status": e.code, "url": url, "seconds": round(time.time() - t0, 2), "error": str(e)}
    except ssl.SSLError as e:
        return {"ok": False, "status": None, "url": url, "error": f"SSL error: {e}"}
    except Exception as e:  # noqa: BLE001
        return {"ok": False, "status": None, "url": url, "error": f"{type(e).__name__}: {e}"}


def emails_in(html: str, parser: Page) -> set:
    found = set(m.lower() for m in EMAIL_RE.findall(html)) | set(e.lower() for e in parser.mailto)
    # mailto: hrefs can be empty or malformed ("mailto:", "mailto:?subject=..."),
    # so keep only real addresses; a bare string here crashed the domain sort.
    return {e.strip(".") for e in found if EMAIL_RE.fullmatch(e.strip(".")) and not JUNK_EMAIL.search(e)}


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("url")
    ap.add_argument("--links", type=int, default=15, help="internal links to test for 4xx/5xx")
    a = ap.parse_args()
    url = a.url if "://" in a.url else "https://" + a.url
    host = urlparse(url).hostname or ""
    report = {"input": a.url, "findings": [], "emails": []}

    home = fetch(url)
    if not home["ok"]:
        alt = fetch(url.replace("https://", "http://", 1)) if url.startswith("https://") else None
        if alt and alt["ok"]:
            report["findings"].append(f"HTTPS does not work ({home.get('error') or home.get('status')}); site only loads over plain http")
            home = alt
        else:
            report["error"] = home.get("error") or f"HTTP {home.get('status')}"
            print(json.dumps(report, indent=2)); sys.exit(1)
    if url.startswith("https://"):
        plain = fetch("http://" + url.split("://", 1)[1], timeout=15)
        if plain["ok"] and plain["url"].startswith("http://"):
            report["findings"].append("http:// version does not redirect to https:// (browsers show 'Not secure')")

    html = home["body"]
    p = Page(); p.feed(html)
    year_now = datetime.now().year
    years = [int(y) for y in re.findall(r"(?:©|&copy;|copyright)\s*(?:\d{4}\s*[-–]\s*)?(\d{4})", html, re.I)]
    gen = p.meta.get("generator", "")
    jq = re.findall(r"jquery[.-]?(\d+\.\d+(?:\.\d+)?)", " ".join(p.scripts) + html[:200000], re.I)
    mixed = [s for s in p.scripts + p.styles if s.startswith("http://")]
    text = " ".join(p.text)

    report.update({
        "final_url": home["url"], "status": home["status"], "load_seconds": home["seconds"],
        "html_kb": round(home["bytes"] / 1024), "title": p.title.strip()[:120],
        "meta_description": p.meta.get("description", "")[:200], "viewport": p.meta.get("viewport", ""),
        "generator": gen, "copyright_years": sorted(set(years)), "jquery_versions": sorted(set(jq)),
        "images": p.imgs, "images_without_alt": p.imgs_no_alt, "tel_links": len(p.tel),
        "forms": p.forms, "scripts": len(p.scripts), "stylesheets": len(p.styles), "words": len(text.split()),
    })
    f = report["findings"]
    if not p.meta.get("viewport"):
        f.append("no mobile viewport tag: the page renders as a shrunken desktop site on phones")
    if home["seconds"] > 3:
        f.append(f"homepage HTML took {home['seconds']}s to load (people start leaving after ~3s)")
    if home["bytes"] > 600_000:
        f.append(f"homepage HTML alone is {round(home['bytes']/1024)} KB, heavy for mobile")
    if years and max(years) < year_now - 1:
        f.append(f"footer copyright says {max(years)}, which makes the site look abandoned")
    if not p.title.strip():
        f.append("page has no <title>, so Google and browser tabs show nothing useful")
    if not p.meta.get("description"):
        f.append("no meta description, so Google picks random text for the search snippet")
    if p.imgs and p.imgs_no_alt / p.imgs > 0.5:
        f.append(f"{p.imgs_no_alt} of {p.imgs} images have no alt text (accessibility + SEO)")
    if not p.tel:
        f.append("no tap-to-call phone link, so mobile visitors can't call in one tap")
    if jq and min(tuple(int(x) for x in v.split(".")[:2]) for v in jq) < (3, 0):
        f.append(f"uses an old jQuery ({', '.join(sorted(set(jq)))}), usually a sign of an outdated build")
    if mixed:
        f.append(f"{len(mixed)} scripts/styles load over insecure http://")
    if p.scripts and len(p.scripts) > 25:
        f.append(f"{len(p.scripts)} separate script files on the homepage, which slows it down")
    if re.search(r"\b(flash|swfobject)\b", html, re.I):
        f.append("references Flash, which no browser supports any more")

    emails = emails_in(html, p)
    internal = []
    for href in p.links:
        full = urljoin(home["url"], href)
        if (urlparse(full).hostname or "").replace("www.", "") == host.replace("www.", "") and full not in internal:
            internal.append(full.split("#")[0])
    broken = []
    for link in internal[: a.links]:
        r = fetch(link, timeout=12, method="GET")
        if not r["ok"] and r.get("status") in (404, 410, 500, 502, 503):
            broken.append(f"{link} -> {r['status']}")
        elif r["ok"] and len(emails) < 5:
            sub = Page(); sub.feed(r["body"]); emails |= emails_in(r["body"], sub)
    if broken:
        f.append(f"{len(broken)} broken internal link(s): " + "; ".join(broken[:3]))
    if not emails:
        for path in CONTACT_PATHS:
            r = fetch(urljoin(home["url"], path), timeout=12)
            if r["ok"]:
                sub = Page(); sub.feed(r["body"]); emails |= emails_in(r["body"], sub)
            if emails:
                break
    same_domain = sorted(e for e in emails if e.split("@")[1].replace("www.", "").endswith(host.replace("www.", "")))
    report["emails"] = same_domain + sorted(emails - set(same_domain))
    report["broken_links"] = broken
    print(json.dumps(report, indent=2, ensure_ascii=False))


if __name__ == "__main__":
    main()
