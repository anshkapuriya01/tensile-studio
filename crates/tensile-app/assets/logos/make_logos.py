"""Provider logos for the model picker.

Sources (fetched once, kept here as 128 px PNGs with alpha):
- LobeHub Icons (MIT), dark variants: https://unpkg.com/@lobehub/icons-static-png@2.13.0/dark/<name>.png
- GitHub organisation avatars for projects LobeHub doesn't cover (ggml-org for llama.cpp, ml-explore for MLX).

Logos are trademarks of their owners and are shown only to identify each provider.
Run: python3 make_logos.py  (needs Pillow and network)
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
    "mlx": "https://github.com/ml-explore.png?size=256",
}
SIZE = 128


def fetch(name, tpl):
    url = tpl.format(name) if "{}" in tpl else tpl
    with urllib.request.urlopen(url, timeout=30) as r:
        return Image.open(io.BytesIO(r.read())).convert("RGBA")


def main():
    offline = "--offline" in sys.argv
    for name, tpl in SOURCES.items():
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
