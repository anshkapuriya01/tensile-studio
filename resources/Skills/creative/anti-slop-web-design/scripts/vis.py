"""Review screenshots with an OpenAI vision model when no image-viewing tool is available.

Usage:
  VMODEL=gpt-5.4 python3 vis.py "question" shot1.png [shot2.png ...]

Reads OPENAI_API_KEY from ~/.tensile/.env (never prints it). Transparent PNGs are flattened on
magenta so cutout edges/halos are visible. Send single full-size screenshots: downscaled grids of
many frames make the model invent defects. Verify any claimed defect with DOM measurements
(getBoundingClientRect, scrollWidth) before fixing it.
"""
import base64, io, json, os, sys, urllib.request, urllib.error

key = [l.split("=", 1)[1].strip().strip('"').strip("'") for l in open(os.path.expanduser("~/.tensile/.env"))
       if l.startswith("OPENAI_API_KEY=")][0]
MODEL = os.environ.get("VMODEL", "gpt-5.4")
q, imgs = sys.argv[1], sys.argv[2:]
content = [{"type": "input_text", "text": q}]
for p in imgs:
    b = open(p, "rb").read()
    try:
        from PIL import Image
        im = Image.open(io.BytesIO(b))
        if im.mode in ("RGBA", "LA"):
            bg = Image.new("RGB", im.size, (255, 0, 255)); bg.paste(im, mask=im.split()[-1]); im = bg
        im = im.convert("RGB"); im.thumbnail((1600, 1600))
        o = io.BytesIO(); im.save(o, "JPEG", quality=85); b = o.getvalue()
    except Exception:
        pass
    content.append({"type": "input_image", "image_url": "data:image/jpeg;base64," + base64.b64encode(b).decode()})
body = json.dumps({"model": MODEL, "input": [{"role": "user", "content": content}]}).encode()
req = urllib.request.Request("https://api.openai.com/v1/responses", data=body,
                             headers={"Authorization": f"Bearer {key}", "Content-Type": "application/json"})
try:
    d = json.load(urllib.request.urlopen(req, timeout=180))
except urllib.error.HTTPError as e:
    print("HTTP", e.code, e.read().decode()[:300]); sys.exit(1)
print("".join(c.get("text", "") for o in d.get("output", []) if o.get("type") == "message" for c in o.get("content", [])))
