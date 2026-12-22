//! Keys for the agents' tools and the cloud providers (Keychain), and the tool environment.
use crate::model::Backend;
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq)]
pub struct ServiceKey {
    /// Keychain account
    pub id: &'static str,
    pub name: &'static str,
    pub env_key: &'static str,
    pub hint: &'static str,
    pub purpose: &'static str,
    pub signup_url: &'static str,
}

const fn sk(id: &'static str, name: &'static str, env_key: &'static str, hint: &'static str, purpose: &'static str, signup_url: &'static str) -> ServiceKey {
    ServiceKey { id, name, env_key, hint, purpose, signup_url }
}

/// Search and service keys (same list and Keychain accounts as the Swift ServiceKeys).
pub fn all() -> Vec<ServiceKey> {
    vec![
        sk("search.tavily", "Tavily", "TAVILY_API_KEY", "tvly-…", "Web search", "https://app.tavily.com"),
        sk("search.brave", "Brave Search", "BRAVE_SEARCH_API_KEY", "BSA…", "Web search", "https://api-dashboard.search.brave.com"),
        sk("search.exa", "Exa", "EXA_API_KEY", "", "Web search", "https://dashboard.exa.ai"),
        sk("search.serper", "Serper (Google)", "SERPER_API_KEY", "", "Web search", "https://serper.dev"),
        sk("search.firecrawl", "Firecrawl", "FIRECRAWL_API_KEY", "fc-…", "Web search and page extraction", "https://firecrawl.dev"),
        sk("search.jina", "Jina Reader", "JINA_API_KEY", "jina_…", "Page extraction (works without a key, faster with one)", "https://jina.ai/reader"),
        sk("service.github", "GitHub token", "GITHUB_TOKEN", "ghp_… or github_pat_…", "GitHub API from scripts (gh uses its own login)", "https://github.com/settings/tokens"),
        sk("service.replicate", "Replicate", "REPLICATE_API_TOKEN", "r8_…", "Image and video models", "https://replicate.com/account/api-tokens"),
        sk("service.elevenlabs", "ElevenLabs", "ELEVENLABS_API_KEY", "", "Voice and audio", "https://elevenlabs.io"),
    ]
}

fn env_value(k: &str) -> Option<String> { std::env::var(k).ok().filter(|v| !v.is_empty()) }

pub fn value(k: &ServiceKey) -> Option<String> {
    crate::keychain::get(k.id).filter(|v| !v.is_empty()).or_else(|| env_value(k.env_key))
}

#[derive(Clone, Debug, PartialEq)]
pub struct CloudProvider {
    pub id: &'static str,
    pub name: &'static str,
    /// Keychain account and environment variable fallback
    pub keychain_account: &'static str,
    pub env_key: &'static str,
    pub base_url: &'static str,
    pub backend: crate::model::Backend,
    pub default_models: Vec<&'static str>,
    /// Placeholder for the key field in Settings.
    pub key_hint: &'static str,
}

fn cp(id: &'static str, name: &'static str, backend: Backend, base_url: &'static str, env_key: &'static str, key_hint: &'static str,
      default_models: Vec<&'static str>) -> CloudProvider {
    CloudProvider { id, name, keychain_account: id, env_key, base_url, backend, default_models, key_hint }
}

/// Anthropic, OpenAI, Gemini, OpenRouter, Groq, DeepSeek, Mistral, xAI (same Keychain accounts as the Swift app).
pub fn cloud_providers() -> Vec<CloudProvider> {
    use Backend::*;
    vec![
        cp("anthropic", "Anthropic", Anthropic, "https://api.anthropic.com", "ANTHROPIC_API_KEY", "sk-ant-…",
           // Only shown when the live /v1/models list can't be fetched.
           vec!["claude-fable-5-2", "claude-opus-5-6", "claude-sonnet-5-6", "claude-haiku-5-5"]),
        cp("openai", "OpenAI", OpenAiCompatible, "https://api.openai.com/v1", "OPENAI_API_KEY", "sk-…", vec![]),
        cp("gemini", "Google Gemini", Gemini, "https://generativelanguage.googleapis.com/v1beta", "GEMINI_API_KEY", "AIza…", vec![]),
        cp("openrouter", "OpenRouter", OpenAiCompatible, "https://openrouter.ai/api/v1", "OPENROUTER_API_KEY", "sk-or-…", vec![]),
        cp("groq", "Groq", OpenAiCompatible, "https://api.groq.com/openai/v1", "GROQ_API_KEY", "gsk_…", vec![]),
        cp("deepseek", "DeepSeek", OpenAiCompatible, "https://api.deepseek.com/v1", "DEEPSEEK_API_KEY", "sk-…", vec!["deepseek-chat", "deepseek-reasoner"]),
        cp("mistral", "Mistral", OpenAiCompatible, "https://api.mistral.ai/v1", "MISTRAL_API_KEY", "", vec![]),
        cp("xai", "xAI", OpenAiCompatible, "https://api.x.ai/v1", "XAI_API_KEY", "xai-…", vec![]),
    ]
}

/// Keychain first, then the provider's environment variable (CloudProviders.key(for:)).
pub fn api_key(provider_id: &str) -> Option<String> {
    // The Keychain also holds Tensile Cloud's host token; no provider id may read it and send it to a model server.
    if provider_id == crate::cloud::KEYCHAIN_ACCOUNT { return None; }
    if let Some(k) = crate::keychain::get(provider_id).filter(|k| !k.is_empty()) { return Some(k); }
    cloud_providers().into_iter().find(|p| p.id == provider_id).and_then(|p| env_value(p.env_key))
}

/// The OpenAI key used for image generation (ImageGen.key).
pub fn image_key() -> Option<String> { api_key("openai") }

/// Environment for an agent CLI that may generate images. Empty when there is no key (ImageGen.environment).
pub fn image_environment(model: &str) -> BTreeMap<String, String> {
    let mut env = BTreeMap::new();
    if let Some(k) = image_key() {
        env.insert("TENSILE_OPENAI_API_KEY".into(), k);
        env.insert("TENSILE_IMAGE_MODEL".into(), model.into());
    }
    env
}

/// Environment for every agent and tool script: keys that are set, the image key/model, the desktop driver,
/// TENSILE_HOME.
pub fn environment(image_model: Option<&str>) -> BTreeMap<String, String> {
    let mut env = BTreeMap::new();
    for k in all() {
        if let Some(v) = value(&k) { env.insert(k.env_key.to_string(), v); }
    }
    if let Some(m) = image_model { env.extend(image_environment(m)); }
    if let Some(d) = crate::home::cua_driver() { env.insert("TENSILE_CUA_DRIVER".into(), d); }
    env.insert("TENSILE_HOME".into(), crate::paths::tensile_root().to_string_lossy().to_string());
    env
}

/// Which search provider the web tool will use first.
pub fn active_search_provider() -> String {
    all().into_iter().find(|k| k.purpose.starts_with("Web search") && value(k).is_some()).map(|k| k.name.to_string())
        .unwrap_or_else(|| "DuckDuckGo (no key, rate-limited)".into())
}

/// Every non-trivial secret value currently configured (Keychain or env), for masking in run logs.
pub fn secret_values() -> Vec<String> {
    let mut out: Vec<String> = all().iter().filter_map(value).collect();
    out.extend(cloud_providers().iter().filter_map(|p| api_key(p.id)));
    out.retain(|v| v.len() >= 8);
    out.sort();
    out.dedup();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_provider_can_read_the_cloud_host_token() {
        let _g = crate::paths::testenv::LOCK.lock();
        crate::keychain::set(crate::cloud::KEYCHAIN_ACCOUNT, Some("tch_abcdefghijklmnop"));
        assert_eq!(api_key(crate::cloud::KEYCHAIN_ACCOUNT), None);
        crate::keychain::set("someprovider-x", Some("k1"));
        assert_eq!(api_key("someprovider-x").as_deref(), Some("k1"));
        crate::keychain::set(crate::cloud::KEYCHAIN_ACCOUNT, None);
    }
    #[test]
    fn keys_and_environment() {
        crate::paths::testenv::home();
        assert_eq!(all().len(), 9);
        assert_eq!(cloud_providers().len(), 8);
        assert!(cloud_providers().iter().all(|p| p.keychain_account == p.id));
        crate::keychain::set("search.exa", Some("exa-test-key-123"));
        crate::keychain::set("openai", Some("sk-test-openai-1234"));
        let env = environment(Some("gpt-image-2"));
        assert_eq!(env.get("EXA_API_KEY").map(String::as_str), Some("exa-test-key-123"));
        assert_eq!(env.get("TENSILE_OPENAI_API_KEY").map(String::as_str), Some("sk-test-openai-1234"));
        assert_eq!(env.get("TENSILE_IMAGE_MODEL").map(String::as_str), Some("gpt-image-2"));
        assert_eq!(env.get("TENSILE_HOME").map(String::as_str), Some(crate::paths::tensile_root().to_str().unwrap()));
        assert!(environment(None).get("TENSILE_IMAGE_MODEL").is_none());
        assert_eq!(api_key("openai").as_deref(), Some("sk-test-openai-1234"));
        assert!(secret_values().contains(&"exa-test-key-123".to_string()));
        crate::keychain::set("search.exa", None);
        crate::keychain::set("openai", None);
    }
}
