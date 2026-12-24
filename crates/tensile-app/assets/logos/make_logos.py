"""Provider logos for the model picker.

Sources (fetched once, kept here as 128 px PNGs with alpha):
- LobeHub Icons (MIT), dark variants: https://unpkg.com/@lobehub/icons-static-png@2.13.0/dark/<name>.png
- GitHub organisation avatars for projects LobeHub doesn't cover (ggml-org for llama.cpp, ml-explore for MLX).
- Simple Icons (CC0) for services LobeHub doesn't cover, painted in the brand's colour (light where that is too dark here).
- context7.com's own favicon. DeepWiki is made by Devin and uses its mark.
- grokbot.png: Grok Bot's own app icon, cropped to its tile by hand (this script doesn't fetch it).

Logos are trademarks of their owners and are shown only to identify each provider.
Run: uv run --with pillow --with resvg-py python make_logos.py  (needs network)
"""
import io, os, sys, urllib.request
from PIL import Image

HERE = os.path.dirname(os.path.abspath(__file__))
LOBE = "https://unpkg.com/@lobehub/icons-static-png@2.13.0/dark/{}.png"
SOURCES = {
    "claude-color": LOBE, "claudecode-color": LOBE, "anthropic": LOBE, "openai": LOBE, "codex-color": LOBE,
    "antigravity-color": LOBE, "opencode": LOBE, "gemini-color": LOBE, "geminicli-color": LOBE, "grok": LOBE, "xai": LOBE,
    "apple": LOBE, "lmstudio": LOBE, "ollama": LOBE, "openrouter": LOBE, "groq": LOBE, "deepseek-color": LOBE,
    "mistral-color": LOBE,
    "ggml": "https://github.com/ggml-org.png?size=256",
    "cloudflare-color": LOBE, "huggingface-color": LOBE, "github": LOBE, "notion": LOBE, "exa-color": LOBE, "microsoft-color": LOBE,
    "devin-color": LOBE,
    "linear": "#F2F2F2", "sentry": "#F2F2F2", "supabase": "#3FCF8E", "stripe": "#7A73FF", "atlassian": "#2684FF", "playwright": "#45BA4B",
    "context7": "https://context7.com/favicon.ico",
    "mlx": "https://github.com/ml-explore.png?size=256",
}
SIZE = 128


def fetch(name, tpl):
    if tpl.startswith("#"):
        import resvg_py
        with urllib.request.urlopen(f"https://cdn.jsdelivr.net/npm/simple-icons@latest/icons/{name}.svg", timeout=30) as r:
            svg = r.read().decode().replace("<svg ", f'<svg fill="{tpl}" ', 1)
        return Image.open(io.BytesIO(bytes(resvg_py.svg_to_bytes(svg_string=svg, width=512)))).convert("RGBA")
    url = tpl.format(name) if "{}" in tpl else tpl
    with urllib.request.urlopen(urllib.request.Request(url, headers={"User-Agent": "Mozilla/5.0"}), timeout=30) as r:
        return Image.open(io.BytesIO(r.read())).convert("RGBA")


def main():
    offline = "--offline" in sys.argv
    only = [a for a in sys.argv[1:] if not a.startswith("-")]
    for name, tpl in SOURCES.items():
        if only and name not in only:
            continue
        out = os.path.join(HERE, f"{name}.png")
        img = Image.open(out).convert("RGBA") if offline else fetch(name, tpl)
        # Trim transparent padding so every mark fills its tile the same way, then pad to a square.
        bbox = img.getchannel("A").getbbox()
        if bbox:
            img = img.crop(bbox)
        side = max(img.size)
        sq = Image.new("RGBA", (side, side), (0, 0, 0, 0))
        sq.paste(img, ((side - img.width) // 2, (side - img.height) // 2))
        sq.resize((SIZE, SIZE), Image.LANCZOS).save(out, optimize=True)
        print(name, os.path.getsize(out))


if __name__ == "__main__":
    main()
