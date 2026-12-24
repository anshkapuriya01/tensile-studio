//! Provider logos for the agent picker, chat turns and usage cards: the real marks of each company or project
//! (LobeHub Icons and GitHub organisation avatars, fetched by `assets/logos/make_logos.py`), decoded once into
//! textures. Providers without a logo keep the initials tile.
use crate::theme::*;
use eframe::egui::{self, pos2, vec2, Color32, Painter, Rect};

struct Logo { file: &'static str, bytes: &'static [u8], tile: bool }

macro_rules! logo {
    ($name:literal, $tile:expr) => { Logo { file: $name, bytes: include_bytes!(concat!("../assets/logos/", $name, ".png")), tile: $tile } };
}

/// `tile`: the artwork is a full square (an avatar or app icon) and fills the tile instead of sitting on one.
static LOGOS: &[Logo] = &[
    logo!("claudecode-color", false), logo!("anthropic", false), logo!("openai", false), logo!("codex-color", true),
    logo!("antigravity-color", false), logo!("opencode", false), logo!("gemini-color", false), logo!("geminicli-color", true),
    logo!("grok", false), logo!("xai", false), logo!("apple", false), logo!("lmstudio", false), logo!("ollama", false),
    logo!("openrouter", false), logo!("groq", false), logo!("deepseek-color", false), logo!("mistral-color", false),
    logo!("ggml", true), logo!("mlx", true), logo!("claude-color", false),
    logo!("grokbot", false),
    // Services in the connector catalog.
    logo!("context7", true), logo!("devin-color", false), logo!("microsoft-color", false), logo!("cloudflare-color", false), logo!("huggingface-color", false),
    logo!("exa-color", false), logo!("github", false), logo!("notion", false), logo!("linear", false), logo!("sentry", false), logo!("supabase", false),
    logo!("stripe", false), logo!("atlassian", false), logo!("playwright", false),
];

/// The logo file for an agent family ("Claude Code", "Codex CLI", "LM Studio", "Google Gemini"…).
pub fn file_for(family: &str) -> Option<&'static str> {
    let f = family.to_lowercase();
    Some(match f.as_str() {
        "claude code" => "claudecode-color",
        "anthropic" => "anthropic",
        "codex cli" | "codex" => "codex-color",
        "antigravity cli" | "antigravity" => "antigravity-color",
        "opencode" => "opencode",
        "gemini cli" => "geminicli-color",
        "google gemini" | "gemini" => "gemini-color",
        "grok build" | "grok" => "grok",
        "grok bot" => "grokbot",
        "xai" => "xai",
        "apple intelligence" => "apple",
        "lm studio" => "lmstudio",
        "ollama" => "ollama",
        "openai" => "openai",
        "openrouter" => "openrouter",
        "groq" => "groq",
        "deepseek" => "deepseek-color",
        "mistral" => "mistral-color",
        "llama.cpp" => "ggml",
        "mlx-lm" | "mlx" => "mlx",
        "context7" => "context7",
        "deepwiki" => "devin-color",
        "microsoft learn" => "microsoft-color",
        "cloudflare docs" | "cloudflare" => "cloudflare-color",
        "hugging face" => "huggingface-color",
        "exa" => "exa-color",
        "github" => "github",
        "notion" => "notion",
        "linear" => "linear",
        "sentry" => "sentry",
        "supabase" => "supabase",
        "stripe" => "stripe",
        "atlassian" => "atlassian",
        "playwright" => "playwright",
        _ if f.contains("claude") => "claude-color",
        _ => return None,
    })
}

fn texture(ctx: &egui::Context, file: &'static str) -> Option<(egui::TextureHandle, bool)> {
    let logo = LOGOS.iter().find(|l| l.file == file)?;
    let id = egui::Id::new(("provider-logo", file));
    if let Some(t) = ctx.data(|d| d.get_temp::<Option<egui::TextureHandle>>(id)) { return t.map(|t| (t, logo.tile)); }
    let tex = image::load_from_memory(logo.bytes).ok().map(|img| {
        let img = img.to_rgba8();
        let ci = egui::ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw());
        let opts = egui::TextureOptions { magnification: egui::TextureFilter::Linear, minification: egui::TextureFilter::Linear,
            wrap_mode: egui::TextureWrapMode::ClampToEdge, mipmap_mode: Some(egui::TextureFilter::Linear) };
        ctx.load_texture(format!("logo-{file}"), ci, opts)
    });
    ctx.data_mut(|d| d.insert_temp(id, tex.clone()));
    tex.map(|t| (t, logo.tile))
}

/// The provider's brand colour (from its logo), for charts and legends; the app's identity tint for the rest.
pub fn brand_color(family: &str) -> Color32 {
    match file_for(family) {
        Some("claudecode-color" | "claude-color" | "anthropic") => Color32::from_rgb(0xD9, 0x77, 0x57),
        Some("codex-color" | "openai") => Color32::from_rgb(0x74, 0xAA, 0x9C),
        Some("antigravity-color") => Color32::from_rgb(0xF5, 0xB4, 0x00),
        Some("gemini-color" | "geminicli-color") => Color32::from_rgb(0x5B, 0x8D, 0xEF),
        Some("grok" | "xai") => Color32::from_rgb(0xE8, 0xE8, 0xE8),
        Some("grokbot") => Color32::from_rgb(0xA9, 0xB4, 0xC2),
        Some("opencode") => Color32::from_rgb(0xB8, 0xBE, 0xC6),
        Some("lmstudio") => Color32::from_rgb(0x7D, 0xB8, 0xF0),
        Some("ollama") => Color32::from_rgb(0xC4, 0xDA, 0xD4),
        Some("deepseek-color") => Color32::from_rgb(0x4D, 0x6B, 0xFE),
        Some("mistral-color") => Color32::from_rgb(0xFA, 0x82, 0x0F),
        Some("groq") => Color32::from_rgb(0xF5, 0x50, 0x36),
        Some("openrouter") => Color32::from_rgb(0x9F, 0xB4, 0xC7),
        Some("ggml" | "mlx" | "apple") => Color32::from_rgb(0xD8, 0xCB, 0xBE),
        _ => agent_color(family),
    }
}

/// Paints the provider's logo on a dark tile in `r`. Returns false when there is no logo (the caller draws initials).
pub fn paint(p: &Painter, r: Rect, family: &str) -> bool {
    let Some(file) = file_for(family) else { return false };
    let Some((tex, tile)) = texture(p.ctx(), file) else { return false };
    // An app icon or avatar brings its own tile.
    let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    let rad = (r.height() * 0.26).min(16.0);
    if tile || file == "grokbot" { p.add(egui::epaint::RectShape::filled(r, rad, Color32::WHITE).with_texture(tex.id(), uv)); return true; }
    p.rect_filled(r, rad, RAISED2);
    let img = r.shrink(r.width() * 0.2);
    p.image(tex.id(), img, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
    true
}

/// Snapshot helper: every logo with the family it stands for.
#[allow(dead_code)]
pub fn sheet(ui: &mut egui::Ui) {
    let fams = ["Claude Code", "Codex CLI", "Antigravity CLI", "OpenCode", "Gemini CLI", "Grok Build", "Grok Bot", "Apple Intelligence", "LM Studio", "Ollama",
        "llama.cpp", "MLX-LM", "Anthropic", "OpenAI", "Google Gemini", "OpenRouter", "Groq", "DeepSeek", "Mistral", "xAI", "Colibri"];
    egui::Grid::new("logo-sheet").spacing(vec2(18.0, 14.0)).show(ui, |ui| {
        for (i, f) in fams.iter().enumerate() {
            ui.vertical(|ui| {
                ui.set_width(90.0);
                let (r, _) = ui.allocate_exact_size(vec2(40.0, 40.0), egui::Sense::hover());
                crate::views::provider_mark(ui.painter(), r, f);
                ui.label(egui::RichText::new(*f).size(9.0).color(TEXT3));
            });
            if i % 7 == 6 { ui.end_row(); }
        }
    });
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_mapped_family_has_an_embedded_logo_that_decodes() {
        for fam in ["Claude Code", "Codex CLI", "Antigravity CLI", "OpenCode", "Gemini CLI", "Grok Build", "Grok Bot", "Apple Intelligence", "LM Studio", "Ollama",
                    "llama.cpp", "MLX-LM", "Anthropic", "OpenAI", "Google Gemini", "OpenRouter", "Groq", "DeepSeek", "Mistral", "xAI"].into_iter().chain(tensile_core::mcp::CATALOG.iter().map(|p| p.name).filter(|n| *n != "Files")) {
            let f = super::file_for(fam).unwrap_or_else(|| panic!("no logo for {fam}"));
            let l = super::LOGOS.iter().find(|l| l.file == f).unwrap_or_else(|| panic!("{f} not embedded"));
            let img = image::load_from_memory(l.bytes).unwrap();
            assert_eq!((img.width(), img.height()), (128, 128), "{f}");
        }
        assert!(super::file_for("Colibri").is_none());
    }
}
