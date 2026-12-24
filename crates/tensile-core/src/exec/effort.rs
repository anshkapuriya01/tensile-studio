//! Reasoning effort: which levels a model accepts. Each agent's own list is used where it publishes one (Claude's model
//! list, Codex's and Grok's catalogues, OpenCode's variants, OpenRouter); the other APIs document theirs.
use super::j;
use serde_json::Value;
use std::collections::HashMap;

/// Every level Tensile knows, least to most.
pub const LEVELS: [(&str, &str); 8] = [("none", "Off"), ("minimal", "Minimal"), ("low", "Low"), ("medium", "Medium"), ("high", "High"), ("xhigh", "Extra high"), ("max", "Max"), ("ultra", "Ultra")];

pub fn title(level: &str) -> &str { LEVELS.iter().find(|l| l.0 == level).map_or(level, |l| l.1) }

/// The known levels among `v`, least to most.
fn known<'a>(v: impl IntoIterator<Item = &'a str>) -> Vec<String> {
    let v: Vec<&str> = v.into_iter().collect();
    LEVELS.iter().filter(|l| v.contains(&l.0)).map(|l| l.0.to_string()).collect()
}

/// The levels every model in `all` has, for an agent's "default model" row.
pub fn shared<'a>(all: impl IntoIterator<Item = &'a Vec<String>>) -> Vec<String> {
    let all: Vec<_> = all.into_iter().collect();
    all.first().map(|f| f.iter().filter(|l| all.iter().all(|v| v.contains(l))).cloned().collect()).unwrap_or_default()
}

/// Anthropic's `/v1/models` entry; None when it doesn't say.
pub fn of_claude(model: &Value) -> Option<Vec<String>> {
    let e = model.get("capabilities")?.get("effort")?.as_object()?;
    Some(known(e.iter().filter(|(_, v)| j::b(v, "supported") == Some(true)).map(|(k, _)| k.as_str())))
}
/// What `claude --effort` takes, for models its list says nothing about.
pub fn claude_cli() -> Vec<String> { known(["low", "medium", "high", "xhigh", "max"]) }

/// OpenRouter's model entry: null means every level, no field means none.
pub fn of_openrouter(model: &Value) -> Vec<String> {
    let Some(r) = model.get("reasoning") else { return vec![] };
    match r.get("supported_efforts") {
        Some(Value::Null) => known(LEVELS.iter().map(|l| l.0).filter(|l| *l != "ultra" && !(*l == "none" && j::b(r, "mandatory") == Some(true)))),
        Some(_) => known(j::arr(r, "supported_efforts").iter().filter_map(|x| x.as_str())),
        None => vec![],
    }
}

/// `~/.codex/models_cache.json`, by model.
pub fn of_codex(cache: &Value) -> HashMap<String, Vec<String>> {
    j::arr(cache, "models").iter().filter_map(|m| Some((j::s(m, "slug")?.to_string(), known(j::arr(m, "supported_reasoning_levels").iter().filter_map(|x| j::s(x, "effort")))))).collect()
}

/// Grok Build's model cache, by model.
pub fn of_grok(cache: &Value) -> HashMap<String, Vec<String>> {
    cache.get("models").and_then(|m| m.as_object()).into_iter().flat_map(|m| m.values()).filter_map(|m| {
        let values = j::arr(m, "parameterDefinitions").iter().find(|p| j::s(p, "id") == Some("reasoning_effort"))
            .map(|p| j::arr(j::obj(j::obj(p, "parameterType"), "enumParameter"), "values")).unwrap_or(&[]);
        Some((j::s(m, "name")?.to_string(), known(values.iter().filter_map(|v| j::s(v, "value")))))
    }).collect()
}

/// `opencode models --verbose`: each model's id on its own line, then its JSON.
pub fn of_opencode(out: &str) -> HashMap<String, Vec<String>> {
    let (mut all, mut id, mut json) = (HashMap::new(), "", String::new());
    for l in out.lines() {
        if json.is_empty() && l != "{" { id = l.trim(); continue; }
        json.push_str(l);
        if l != "}" { continue; }
        if let Some(v) = serde_json::from_str::<Value>(&json).ok().and_then(|m| m.get("variants")?.as_object().map(|v| known(v.keys().map(String::as_str)))) { all.insert(id.to_string(), v); }
        json.clear();
    }
    all
}

/// The levels a provider's documentation gives for a model (checked December 2026). Empty when it has none.
pub fn documented(provider: &str, model: &str) -> Vec<String> {
    let m = model.trim_start_matches("models/").to_lowercase();
    let three = ["low", "medium", "high"];
    let after = |prefix: &str| m.strip_prefix(prefix).and_then(|r| r.split(['-', ' ']).next()?.parse::<f32>().ok());
    let mut v: Vec<&str> = vec![];
    match provider {
        "openai" if !m.contains("chat") => match after("gpt-") {
            Some(n) if n >= 5.2 => { v.extend(three); v.push("xhigh"); }
            Some(n) if n >= 5.0 => v.extend(three),
            _ => if m.strip_prefix('o').is_some_and(|r| r.starts_with(|c: char| c.is_ascii_digit())) { v.extend(three); },
        },
        "xai" | "grok-build" => match after("grok-") {
            Some(n) if n == 4.3 && provider == "xai" => v.extend(["none", "low", "medium"]),
            Some(n) if n == 4.5 => v.extend(three),
            Some(n) if n == 4.6 || n == 4.7 => { v.extend(three); v.push("xhigh"); }
            _ => {}
        },
        "gemini" => {
            let helium = m.starts_with("gemini-helium");
            if helium || after("gemini-").is_some_and(|n| n >= 2.5) { v.extend(three); }
            if helium { v.push("minimal"); }
            if helium || m.starts_with("gemini-4-neon") || m.starts_with("gemini-4-hydrogen") { v.push("xhigh"); }
        }
        "groq" if m.contains("qwen3.8") => { v.push("none"); v.extend(three); }
        "groq" if m.contains("muse-spark-open") => { v.extend(three); v.push("xhigh"); }
        "groq" | "ollama" | "lmstudio" if m.contains("gpt-oss") => v.extend(three),
        _ => {}
    }
    known(v)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn each_catalogue_gives_its_levels_in_order() {
        let yes = json!({"supported": true});
        assert_eq!(of_claude(&json!({"capabilities": {"effort": {"supported": true, "max": yes, "low": yes, "high": yes, "xhigh": {"supported": false}}}})), Some(vec!["low".into(), "high".into(), "max".into()]));
        assert_eq!(of_claude(&json!({"capabilities": {"effort": {"supported": false, "low": {"supported": false}}}})), Some(vec![]));
        assert_eq!(of_claude(&json!({"id": "x"})), None);
        assert_eq!(of_openrouter(&json!({"reasoning": {"supported_efforts": ["high", "none"]}})), ["none", "high"]);
        assert_eq!(of_openrouter(&json!({"reasoning": {"supported_efforts": null, "mandatory": true}}))[0], "minimal");
        assert!(of_openrouter(&json!({"reasoning": {"mandatory": false}})).is_empty() && of_openrouter(&json!({})).is_empty());
        let c = of_codex(&json!({"models": [{"slug": "a", "supported_reasoning_levels": [{"effort": "ultra"}, {"effort": "low"}]}, {"slug": "b", "supported_reasoning_levels": [{"effort": "low"}]}]}));
        assert_eq!(c["a"], ["low", "ultra"]);
        assert_eq!(shared(c.values()), ["low"]);
        let g = of_grok(&json!({"models": {"0": {"name": "auto"}, "1": {"name": "g", "parameterDefinitions": [{"id": "context"}, {"id": "reasoning_effort", "parameterType": {"enumParameter": {"values": [{"value": "low"}, {"value": "high"}]}}}]}}}));
        assert_eq!((g["g"].len(), g["auto"].len()), (2, 0));
        let o = of_opencode("a/b\n{\n  \"variants\": {\n    \"max\": {},\n    \"low\": {}\n  }\n}\nc/d\n{\n  \"variants\": {}\n}\n");
        assert_eq!(o["a/b"], ["low", "max"]);
        assert!(o["c/d"].is_empty());
    }

    #[test]
    fn documented_levels() {
        let d = |p, m| documented(p, m).join(" ");
        assert_eq!(d("openai", "gpt-6.2-sol"), "low medium high xhigh");
        assert_eq!(d("openai", "o4-mini"), "low medium high");
        assert_eq!(d("openai", "gpt-4.1") + &d("openai", "gpt-5-chat-latest") + &d("openai", "omni-x"), "");
        assert_eq!(d("xai", "grok-4.3"), "none low medium");
        assert_eq!(d("xai", "grok-4.7"), "low medium high xhigh");
        assert_eq!(d("gemini", "models/gemini-helium"), "minimal low medium high xhigh");
        assert_eq!(d("gemini", "gemini-4-carbon"), "low medium high");
        assert_eq!(d("gemini", "gemini-2.0-flash") + &d("mistral", "mistral-large"), "");
        assert_eq!(d("ollama", "gpt-oss:20b"), "low medium high");
    }
}
