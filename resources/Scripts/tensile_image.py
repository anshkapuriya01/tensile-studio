#!/usr/bin/env python3
"""Generate one image with the OpenAI Images API and save it.

Usage: tensile_image.py "<prompt>" --out path.png [--size 1536x1024] [--quality high] [--transparent] [--model id]

The key comes from TENSILE_OPENAI_API_KEY (set by Tensile Studio) or OPENAI_API_KEY. It is never printed.
Standard library only.
"""
import argparse
import base64
import json
import os
import sys
import urllib.error
import urllib.request

API = "https://api.openai.com/v1/images/generations"


def main() -> int:
    ap = argparse.ArgumentParser(description="Generate an image with OpenAI")
    ap.add_argument("prompt")
    ap.add_argument("--out", required=True, help="output file (.png, .webp or .jpg)")
    ap.add_argument("--size", default="1536x1024", help="1024x1024, 1536x1024, 1024x1536 or auto")
    ap.add_argument("--quality", default="high", help="low, medium, high or auto")
    ap.add_argument("--transparent", action="store_true", help="transparent background (png/webp)")
    ap.add_argument("--model", default=os.environ.get("TENSILE_IMAGE_MODEL") or "gpt-image-2.5-flare")
    a = ap.parse_args()

    key = os.environ.get("TENSILE_OPENAI_API_KEY") or os.environ.get("OPENAI_API_KEY")
    if not key:
        print("No OpenAI key is set. Add one in Tensile Studio > Settings > Images (OpenAI).", file=sys.stderr)
        return 2

    ext = os.path.splitext(a.out)[1].lower().lstrip(".") or "png"
    fmt = {"jpg": "jpeg", "jpeg": "jpeg", "webp": "webp"}.get(ext, "png")
    body = {"model": a.model, "prompt": a.prompt, "n": 1, "size": a.size, "quality": a.quality, "output_format": fmt}
    if a.transparent:
        if fmt == "jpeg":
            print("Transparent images need a .png or .webp output.", file=sys.stderr)
            return 2
        body["background"] = "transparent"

    req = urllib.request.Request(API, data=json.dumps(body).encode(), method="POST",
                                 headers={"Authorization": "Bearer " + key, "Content-Type": "application/json"})
    try:
        with urllib.request.urlopen(req, timeout=300) as r:
            data = json.loads(r.read())
    except urllib.error.HTTPError as e:
        detail = e.read().decode(errors="replace")
        try:
            detail = json.loads(detail)["error"]["message"]
        except Exception:
            pass
        print(f"OpenAI returned HTTP {e.code}: {detail}", file=sys.stderr)
        return 1
    except urllib.error.URLError as e:
        print(f"Could not reach OpenAI: {e.reason}", file=sys.stderr)
        return 1

    item = (data.get("data") or [{}])[0]
    if item.get("b64_json"):
        raw = base64.b64decode(item["b64_json"])
    elif item.get("url"):
        with urllib.request.urlopen(item["url"], timeout=120) as r:
            raw = r.read()
    else:
        print("OpenAI returned no image.", file=sys.stderr)
        return 1

    os.makedirs(os.path.dirname(os.path.abspath(a.out)), exist_ok=True)
    with open(a.out, "wb") as f:
        f.write(raw)
    print(f"saved {a.out} ({len(raw) // 1024} KB, {a.size}, {a.model})")
    return 0


if __name__ == "__main__":
    sys.exit(main())
