#!/usr/bin/env python3
"""Tensile web tools: search the web and read pages, with the search keys set in Tensile Studio > Settings > Keys.

Usage:
  tensile_web.py search "query" [--limit 5]
  tensile_web.py extract URL [URL ...] [--chars 15000]

Search providers, first one with a key wins: Tavily, Brave Search, Exa, Serper, Firecrawl; without any key,
DuckDuckGo's HTML results. Extraction: Firecrawl (key), then Jina Reader (works without a key), then a plain fetch.
Output is JSON on stdout. Standard library only; keys are read from the environment and never printed.
"""
import html
import json
import os
import re
import sys
import urllib.parse
import urllib.request

UA = "Mozilla/5.0 (Macintosh; Intel Mac OS X 15_0) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.0 Safari/605.1.15"


def http(url, data=None, headers=None, timeout=30):
    h = {"User-Agent": UA}
    h.update(headers or {})
    body = None
    if data is not None:
        body = json.dumps(data).encode()
        h.setdefault("Content-Type", "application/json")
    req = urllib.request.Request(url, data=body, headers=h)
    with urllib.request.urlopen(req, timeout=timeout) as r:
        return r.read().decode("utf-8", "replace")


def env(name):
    v = os.environ.get(name, "").strip()
    return v or None


def search(query, limit):
    errors = []
    providers = [
        ("TAVILY_API_KEY", lambda k: [
            {"url": r.get("url"), "title": r.get("title"), "description": r.get("content", "")[:400]}
            for r in json.loads(http("https://api.tavily.com/search", {"api_key": k, "query": query, "max_results": limit}))
            .get("results", [])]),
        ("BRAVE_SEARCH_API_KEY", lambda k: [
            {"url": r.get("url"), "title": r.get("title"), "description": re.sub("<[^>]+>", "", r.get("description", ""))}
            for r in json.loads(http("https://api.search.brave.com/res/v1/web/search?" + urllib.parse.urlencode({"q": query, "count": limit}),
                                     headers={"X-Subscription-Token": k, "Accept": "application/json"}))
            .get("web", {}).get("results", [])]),
        ("EXA_API_KEY", lambda k: [
            {"url": r.get("url"), "title": r.get("title"), "description": (r.get("text") or "")[:400]}
            for r in json.loads(http("https://api.exa.ai/search", {"query": query, "numResults": limit, "contents": {"text": {"maxCharacters": 400}}},
                                     headers={"x-api-key": k})).get("results", [])]),
        ("SERPER_API_KEY", lambda k: [
            {"url": r.get("link"), "title": r.get("title"), "description": r.get("snippet", "")}
            for r in json.loads(http("https://google.serper.dev/search", {"q": query, "num": limit}, headers={"X-API-KEY": k}))
            .get("organic", [])]),
        ("FIRECRAWL_API_KEY", lambda k: [
            {"url": r.get("url"), "title": r.get("title"), "description": r.get("description", "")}
            for r in (lambda d: d.get("data", {}).get("web", d.get("data", [])) if isinstance(d.get("data"), dict) else d.get("data", []))(
                json.loads(http("https://api.firecrawl.dev/v2/search", {"query": query, "limit": limit},
                                headers={"Authorization": "Bearer " + k})))]),
    ]
    for key_name, fn in providers:
        k = env(key_name)
        if not k:
            continue
        try:
            results = [r for r in fn(k) if r.get("url")][:limit]
            return {"provider": key_name.split("_")[0].lower(), "results": results}
        except Exception as e:  # try the next provider
            errors.append(f"{key_name.split('_')[0].lower()}: {e}")
    try:
        # DuckDuckGo flags Python's TLS client as a bot; the system curl gets normal results.
        import subprocess
        page = subprocess.run(["/usr/bin/curl", "-sL", "-m", "20", "-A", UA,
                               "https://html.duckduckgo.com/html/?" + urllib.parse.urlencode({"q": query})],
                              capture_output=True, text=True, timeout=30).stdout
        results = []
        for block in re.split(r'class="result results_links', page)[1:]:
            a = re.search(r'class="result__a"[^>]*href="([^"]+)"[^>]*>(.*?)</a>', block, re.S) or \
                re.search(r'href="([^"]+)"[^>]*class="result__a"[^>]*>(.*?)</a>', block, re.S)
            if not a:
                continue
            sn = re.search(r'class="result__snippet"[^>]*>(.*?)</(?:a|div|td)>', block, re.S)
            href = html.unescape(a.group(1))
            q = urllib.parse.parse_qs(urllib.parse.urlparse(href).query)
            url = q.get("uddg", [href])[0]
            if url.startswith("//"):
                url = "https:" + url
            if "duckduckgo.com/y.js" in url:   # ads
                continue
            results.append({"url": url, "title": strip(a.group(2)), "description": strip(sn.group(1)) if sn else ""})
            if len(results) >= limit:
                break
        out = {"provider": "duckduckgo", "results": results}
        if not results:
            out["note"] = ("No search key is set and the keyless fallback returned nothing (it rate-limits). "
                           "Add a Tavily, Brave, Exa, Serper or Firecrawl key in Tensile Studio > Settings > Keys, "
                           "or open a search page with the browser tool.")
        if errors:
            out["errors"] = errors
        return out
    except Exception as e:
        return {"error": f"search failed: {e}", "errors": errors}


def strip(s):
    return html.unescape(re.sub(r"<[^>]+>", "", s)).strip()


def html_to_text(page):
    page = re.sub(r"(?is)<(script|style|noscript|svg|template)[^>]*>.*?</\1>", " ", page)
    title = re.search(r"(?is)<title[^>]*>(.*?)</title>", page)
    page = re.sub(r"(?i)<br\s*/?>|</(p|div|li|h[1-6]|tr|section|article)>", "\n", page)
    page = re.sub(r"(?i)<h([1-6])[^>]*>", lambda m: "\n" + "#" * int(m.group(1)) + " ", page)
    text = html.unescape(re.sub(r"<[^>]+>", " ", page))
    text = re.sub(r"[ \t\r\f\v]+", " ", text)
    text = re.sub(r"\n\s*\n+", "\n\n", text).strip()
    return (strip(title.group(1)) if title else ""), text


def clip(text, limit):
    if len(text) <= limit:
        return text
    head = int(limit * 0.7)
    return text[:head] + f"\n\n[... {len(text) - limit} characters omitted ...]\n\n" + text[-(limit - head):]


def extract(url, limit):
    errors = []
    k = env("FIRECRAWL_API_KEY")
    if k:
        try:
            d = json.loads(http("https://api.firecrawl.dev/v2/scrape", {"url": url, "formats": ["markdown"]},
                                headers={"Authorization": "Bearer " + k}, timeout=60)).get("data", {})
            return {"url": url, "title": d.get("metadata", {}).get("title", ""), "content": clip(d.get("markdown", ""), limit)}
        except Exception as e:
            errors.append(f"firecrawl: {e}")
    try:
        h = {"Accept": "text/plain"}
        if env("JINA_API_KEY"):
            h["Authorization"] = "Bearer " + env("JINA_API_KEY")
        text = http("https://r.jina.ai/" + url, headers=h, timeout=60)
        if text.strip():
            t = re.search(r"^Title: (.*)$", text, re.M)
            return {"url": url, "title": t.group(1) if t else "", "content": clip(text, limit)}
    except Exception as e:
        errors.append(f"jina: {e}")
    try:
        title, text = html_to_text(http(url))
        return {"url": url, "title": title, "content": clip(text, limit)}
    except Exception as e:
        errors.append(f"fetch: {e}")
        return {"url": url, "error": "; ".join(errors)}


def main(argv):
    if argv and argv[0] in ("-h", "--help", "help"):
        print(__doc__)
        return 0
    if len(argv) < 2 or argv[0] not in ("search", "extract"):
        print(__doc__, file=sys.stderr)
        return 2
    cmd, rest = argv[0], argv[1:]
    limit, chars, items = 5, 15000, []
    i = 0
    while i < len(rest):
        if rest[i] == "--limit" and i + 1 < len(rest):
            limit = int(rest[i + 1]); i += 2
        elif rest[i] == "--chars" and i + 1 < len(rest):
            chars = int(rest[i + 1]); i += 2
        else:
            items.append(rest[i]); i += 1
    if cmd == "search":
        print(json.dumps(search(" ".join(items), max(1, min(limit, 20))), ensure_ascii=False, indent=1))
    else:
        print(json.dumps({"results": [extract(u, chars) for u in items[:5]]}, ensure_ascii=False, indent=1))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
