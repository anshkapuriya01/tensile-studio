//! App settings, JSON-compatible with the Swift app's settings.json.
use crate::model::PermissionMode;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The character that sits on the message box and begs for tokens. What the names of its looks, colours and hats mean is
/// up to the app that draws it: one it doesn't know falls back to its first.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Pet {
    /// Shown at all.
    pub on: bool,
    /// Says something about your usage in a speech bubble.
    pub talks: bool,
    pub name: String,
    pub look: String,
    pub color: String,
    pub hat: String,
    /// A picture of your own instead of the drawn character.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub picture: Option<String>,
}
impl Default for Pet {
    fn default() -> Pet { Pet { on: true, talks: true, name: "Hungry Babe".into(), look: "babe".into(), color: "peach".into(), hat: "none".into(), picture: None } }
}

/// Smallest and largest `magnify_percent`.
pub const MAGNIFY: (i64, i64) = (20, 100);

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CustomCli {
    pub id: String,
    pub name: String,
    pub template: String,
}

/// OpenAI image model used by the image-generation skill by default (ImageGen.defaultModel).
pub const DEFAULT_IMAGE_MODEL: &str = "gpt-image-2.5-flare";

/// Current OpenAI image models (ImageGen.models).
pub const IMAGE_MODELS: [(&str, &str); 5] = [
    ("gpt-image-2.5-flare", "GPT Image 2.5 Flare (fast, high quality)"),
    ("gpt-image-2.6-flare", "GPT Image 2.6 Flare (newest)"),
    ("gpt-image-2.5-sunburst", "GPT Image 2.5 Sunburst (precise)"),
    ("gpt-image-2", "GPT Image 2"),
    ("gpt-image-1-mini", "GPT Image 1 Mini (cheapest)"),
];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", from = "RawSettings")]
pub struct StudioSettings {
    pub permission: PermissionMode,
    pub concurrency: i64,
    /// No longer applied (runs have no time limit); kept so settings files round-trip with older versions.
    pub timeout_minutes: i64,
    pub airllm_models: Vec<String>,
    #[serde(rename = "customCLIs")]
    pub custom_clis: Vec<CustomCli>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub colibri_dir: Option<String>,
    pub recent_workspaces: Vec<String>,
    pub disabled_skills: Vec<String>,
    pub first_run_done: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub projects_dir: Option<String>,
    #[serde(rename = "defaultAgentID", skip_serializing_if = "Option::is_none")]
    pub default_agent_id: Option<String>,
    pub image_generation: bool,
    pub image_model: String,
    pub browser_headed: bool,
    /// Check GitHub Releases for a new version and download it in the background.
    pub auto_update: bool,
    /// Count this copy: send a random id, the version and the OS to Tensile Cloud (`ping`).
    pub usage_ping: bool,
    /// Compact a thread before the next message once its context passes `compact_percent` of the model's window.
    pub auto_compact: bool,
    pub compact_percent: i64,
    /// Install MarkItDown in the background when it is missing.
    pub auto_install_markitdown: bool,
    /// The browser agents drive: "auto" (Obscura when installed, else Chrome), "obscura" or "chrome".
    pub browser_engine: String,
    /// Install Obscura in the background when it is missing.
    pub auto_install_obscura: bool,
    /// Tensile Cloud: keep this Mac reachable from the owner's browser (needs a linked account and an active plan).
    pub cloud_remote: bool,
    /// Tensile Cloud: allow a terminal on this Mac from the browser (a full shell as this user). Off by default.
    pub cloud_terminal: bool,
    /// MCP servers the user added (keys are in the Keychain).
    #[serde(rename = "mcpConnectors", skip_serializing_if = "Vec::is_empty")]
    pub connectors: Vec<crate::mcp::Connector>,
    /// The reasoning effort chosen for an agent, by its id; agents not listed use their model's default.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub efforts: BTreeMap<String, String>,
    /// Sidebar rows grow under the pointer, like the Dock, by `magnify_percent`.
    pub magnify: bool,
    pub magnify_percent: i64,
    pub pet: Pet,
}

impl Default for StudioSettings {
    fn default() -> Self {
        StudioSettings {
            permission: PermissionMode::WorkspaceWrite, concurrency: 4, timeout_minutes: 30, airllm_models: vec![], custom_clis: vec![],
            colibri_dir: None, recent_workspaces: vec![], disabled_skills: vec![], first_run_done: false, projects_dir: None,
            default_agent_id: None, image_generation: true, image_model: DEFAULT_IMAGE_MODEL.into(), browser_headed: false,
            auto_update: true, usage_ping: true, auto_compact: true, compact_percent: 60, auto_install_markitdown: true,
            browser_engine: "auto".into(), auto_install_obscura: true, cloud_remote: false, cloud_terminal: false, connectors: vec![],
            efforts: BTreeMap::new(), magnify: true, magnify_percent: 50, pet: Pet::default(),
        }
    }
}

/// Every key optional (Swift decodes with decodeIfPresent), plus the legacy `defaultPlannerID`.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawSettings {
    permission: Option<PermissionMode>,
    concurrency: Option<i64>,
    timeout_minutes: Option<i64>,
    airllm_models: Option<Vec<String>>,
    #[serde(rename = "customCLIs")]
    custom_clis: Option<Vec<CustomCli>>,
    colibri_dir: Option<String>,
    recent_workspaces: Option<Vec<String>>,
    disabled_skills: Option<Vec<String>>,
    first_run_done: Option<bool>,
    projects_dir: Option<String>,
    #[serde(rename = "defaultAgentID")]
    default_agent_id: Option<String>,
    #[serde(rename = "defaultPlannerID")]
    default_planner_id: Option<String>,
    image_generation: Option<bool>,
    image_model: Option<String>,
    browser_headed: Option<bool>,
    auto_update: Option<bool>,
    usage_ping: Option<bool>,
    auto_compact: Option<bool>,
    compact_percent: Option<i64>,
    auto_install_markitdown: Option<bool>,
    browser_engine: Option<String>,
    auto_install_obscura: Option<bool>,
    cloud_remote: Option<bool>,
    cloud_terminal: Option<bool>,
    #[serde(rename = "mcpConnectors")]
    connectors: Option<Vec<serde_json::Value>>,
    efforts: Option<BTreeMap<String, String>>,
    magnify: Option<bool>,
    magnify_percent: Option<i64>,
    pet: Option<serde_json::Value>,
}

impl From<RawSettings> for StudioSettings {
    fn from(r: RawSettings) -> Self {
        let d = StudioSettings::default();
        StudioSettings {
            permission: r.permission.unwrap_or(d.permission),
            concurrency: r.concurrency.unwrap_or(d.concurrency),
            timeout_minutes: r.timeout_minutes.unwrap_or(d.timeout_minutes),
            airllm_models: r.airllm_models.unwrap_or_default(),
            custom_clis: r.custom_clis.unwrap_or_default(),
            colibri_dir: r.colibri_dir,
            recent_workspaces: r.recent_workspaces.unwrap_or_default(),
            disabled_skills: r.disabled_skills.unwrap_or_default(),
            first_run_done: r.first_run_done.unwrap_or(false),
            projects_dir: r.projects_dir,
            // Plan mode is gone: its planner becomes the default agent when none was picked.
            default_agent_id: r.default_agent_id.or(r.default_planner_id).map(claude_code_alias),
            image_generation: r.image_generation.unwrap_or(true),
            image_model: r.image_model.unwrap_or(d.image_model),
            browser_headed: r.browser_headed.unwrap_or(false),
            auto_update: r.auto_update.unwrap_or(true),
            usage_ping: r.usage_ping.unwrap_or(true),
            auto_compact: r.auto_compact.unwrap_or(true),
            compact_percent: r.compact_percent.unwrap_or(d.compact_percent).clamp(20, 95),
            auto_install_markitdown: r.auto_install_markitdown.unwrap_or(true),
            browser_engine: r.browser_engine.filter(|e| ["auto", "obscura", "chrome"].contains(&e.as_str())).unwrap_or(d.browser_engine),
            auto_install_obscura: r.auto_install_obscura.unwrap_or(true),
            cloud_remote: r.cloud_remote.unwrap_or(false),
            cloud_terminal: r.cloud_terminal.unwrap_or(false),
            // One entry this version can't read must not reset every other setting.
            connectors: r.connectors.unwrap_or_default().into_iter().filter_map(|v| serde_json::from_value(v).ok()).collect(),
            efforts: r.efforts.unwrap_or_default(),
            magnify: r.magnify.unwrap_or(d.magnify),
            magnify_percent: r.magnify_percent.unwrap_or(d.magnify_percent).clamp(MAGNIFY.0, MAGNIFY.1),
            pet: r.pet.and_then(|v| serde_json::from_value(v).ok()).unwrap_or_default(),
        }
    }
}

/// Claude Code rows were pinned versions ("claude-code:claude-opus-5-5"); they are now family aliases ("claude-code:opus").
fn claude_code_alias(id: String) -> String {
    let Some(rest) = id.strip_prefix("claude-code:claude-") else { return id };
    let family = rest.split('-').next().unwrap_or_default();
    if crate::discovery::CLAUDE_CODE_ALIASES.iter().any(|(a, _)| *a == family) { format!("claude-code:{family}") } else { id }
}

impl StudioSettings {
    pub fn load() -> StudioSettings { Self::load_from(&crate::paths::settings_file()) }
    pub fn load_from(path: &std::path::Path) -> StudioSettings {
        std::fs::read(path).ok().and_then(|d| serde_json::from_slice(&d).ok()).unwrap_or_default()
    }
    pub fn save(&self) { let _ = self.save_to(&crate::paths::settings_file()); }
    /// Pretty, sorted keys, slashes unescaped (like Swift's JSONFile), written atomically.
    pub fn save_to(&self, path: &std::path::Path) -> anyhow::Result<()> {
        let v = serde_json::to_value(self)?; // serde_json's Map is a BTreeMap: keys come out sorted
        let text = serde_json::to_string_pretty(&v)?;
        if let Some(dir) = path.parent() { std::fs::create_dir_all(dir)?; }
        let tmp = path.with_extension(format!("json.tmp-{}", std::process::id()));
        std::fs::write(&tmp, text)?;
        std::fs::rename(&tmp, path)?;
        Ok(())
    }
    /// The effort to run `agent` with: the chosen one, while the agent still offers it.
    pub fn effort_for(&self, agent: &crate::model::AgentDescriptor) -> Option<String> { self.efforts.get(&agent.id).filter(|e| agent.efforts.contains(e)).cloned() }
    /// Where new and cloned projects go (default ~/TensileProjects, like the Swift app).
    pub fn projects_path(&self) -> std::path::PathBuf {
        match &self.projects_dir {
            Some(p) if !p.is_empty() => std::path::PathBuf::from(p),
            _ => crate::paths::home().join("TensileProjects"),
        }
    }
    /// Colibri's folder (default ~/colibri).
    pub fn colibri_path(&self) -> std::path::PathBuf {
        match &self.colibri_dir {
            Some(p) if !p.is_empty() => std::path::PathBuf::from(p),
            _ => crate::paths::home().join("colibri"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_settings_migrate_planner_to_default_agent() {
        let old = r#"{"planFirst":false,"defaultPlannerID":"claude-code:claude-opus-5-5","concurrency":4,"routing":{}}"#;
        let s: StudioSettings = serde_json::from_str(old).unwrap();
        assert_eq!(s.default_agent_id.as_deref(), Some("claude-code:opus"));
        for (old, new) in [("claude-code:claude-haiku-5-5", "claude-code:haiku"), ("claude-code:default", "claude-code:default"), ("anthropic:claude-opus-5-5", "anthropic:claude-opus-5-5")] {
            assert_eq!(claude_code_alias(old.into()), new);
        }
        assert!(s.image_generation);
        assert_eq!(s.image_model, DEFAULT_IMAGE_MODEL);
        assert_eq!(s.permission, PermissionMode::WorkspaceWrite);
        let empty: StudioSettings = serde_json::from_str("{}").unwrap();
        assert_eq!(empty, StudioSettings::default());
    }

    #[test]
    fn real_swift_settings_file_loads_and_round_trips() {
        let real = crate::paths::home().join("Library/Application Support/TensileStudio/settings.json");
        let Ok(text) = std::fs::read_to_string(&real) else { eprintln!("no Swift settings.json; skipped"); return };
        let s: StudioSettings = serde_json::from_str(&text).expect("Swift settings.json decodes");
        let raw: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(s.concurrency, raw["concurrency"].as_i64().unwrap_or(4));
        if let Some(r) = raw["recentWorkspaces"].as_array() { assert_eq!(s.recent_workspaces.len(), r.len()); }
        // Writing it back to a temp file and reading again keeps every value (never touches the real file).
        let tmp = crate::paths::testenv::tmp("settings").join("settings.json");
        s.save_to(&tmp).unwrap();
        assert_eq!(StudioSettings::load_from(&tmp), s);
        // Every key Swift wrote is still there (Swift's decoder needs no more than this).
        let back: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&tmp).unwrap()).unwrap();
        for k in raw.as_object().unwrap().keys() { assert!(back.get(k).is_some(), "{k} lost"); }
        assert!(!std::fs::read_to_string(&tmp).unwrap().contains("\\/"), "slashes unescaped");
    }

    #[test]
    fn connectors_round_trip_and_an_unreadable_one_costs_nothing_else() {
        let t = r#"{"concurrency":7,"mcpConnectors":[{"id":"a","name":"A","transport":{"type":"http","url":"https://a.example/mcp"}},{"id":"b","transport":{"type":"carrier-pigeon"}}]}"#;
        let s: StudioSettings = serde_json::from_str(t).unwrap();
        assert_eq!((s.concurrency, s.connectors.len()), (7, 1));
        assert!(s.connectors[0].enabled);
        assert_eq!(serde_json::from_str::<StudioSettings>(&serde_json::to_string(&s).unwrap()).unwrap(), s);
    }

    #[test]
    fn effort_applies_only_while_the_agent_offers_it() {
        use crate::model::{AgentDescriptor, AgentKind, Backend};
        let mut s: StudioSettings = serde_json::from_str(r#"{"efforts":{"codex:x":"max"},"magnifyPercent":900,"pet":{"name":"Gus","hat":"crown"}}"#).unwrap();
        assert_eq!((s.pet.name.as_str(), s.pet.hat.as_str(), s.pet.look.as_str(), s.pet.on), ("Gus", "crown", "babe", true));
        assert_eq!(serde_json::from_str::<StudioSettings>(r#"{"pet":7}"#).unwrap().pet, Pet::default(), "a broken entry resets only itself");
        assert_eq!(s.magnify_percent, MAGNIFY.1);
        let mut a = AgentDescriptor::new("codex:x", "X", "Codex CLI", AgentKind::CliAgent, Backend::Codex, "x", "codex");
        assert_eq!(s.effort_for(&a), None);
        a.efforts = vec!["low".into(), "max".into()];
        assert_eq!(s.effort_for(&a).as_deref(), Some("max"));
        s.efforts.clear();
        assert_eq!(s.effort_for(&a), None);
        assert_eq!(serde_json::from_str::<StudioSettings>(&serde_json::to_string(&s).unwrap()).unwrap(), s);
    }

    #[test]
    fn projects_path_default() {
        let s = StudioSettings::default();
        assert_eq!(s.projects_path(), crate::paths::home().join("TensileProjects"));
    }
}
