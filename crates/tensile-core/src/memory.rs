//! MEMORY.md / USER.md, entries separated by a line holding only §. Port of Memory.swift.
use anyhow::bail;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MemoryTarget { Memory, User }
impl MemoryTarget {
    pub const ALL: [MemoryTarget; 2] = [MemoryTarget::Memory, MemoryTarget::User];
    pub fn limit(self) -> usize { match self { MemoryTarget::Memory => 2200, MemoryTarget::User => 1375 } }
    pub fn file(self) -> &'static str { match self { MemoryTarget::Memory => "MEMORY.md", MemoryTarget::User => "USER.md" } }
    pub fn title(self) -> &'static str {
        match self { MemoryTarget::Memory => "MEMORY (your notes)", MemoryTarget::User => "USER PROFILE (who the user is)" }
    }
    pub fn raw(self) -> &'static str { match self { MemoryTarget::Memory => "memory", MemoryTarget::User => "user" } }
    pub fn from_raw(s: &str) -> Option<MemoryTarget> {
        match s { "memory" => Some(MemoryTarget::Memory), "user" => Some(MemoryTarget::User), _ => None }
    }
}
pub const SEPARATOR: &str = "\n§\n";

/// Bare-minimum notes every Tensile install starts with: environment facts and coding conventions.
pub const DEFAULT_MEMORY: [&str; 5] = [
    "macOS host: there is no `timeout` binary (use a background job and kill it, or the tool's own timeout); ffmpeg and node are installed.",
    "The login shell exports NODE_ENV=production, so npm omits devDependencies (tsc/vite go missing, Vite dev shows \"$RefreshSig$ is not defined\"); run npm/npx with `env -u NODE_ENV`.",
    "Reddit's JSON endpoints return 403; /r/<sub>/new/.rss works.",
    "Local DNS sinkholes some domains and direct DNS-over-HTTPS calls are blocked; for DNS/IP lookups use web_extract on https://dns.google/resolve?name=X&type=A and https://ipinfo.io/IP/json.",
    "Git commits are authored by the user only; never add an assistant Co-authored-by trailer.",
];

pub fn url(t: MemoryTarget) -> std::path::PathBuf { crate::paths::memories_dir().join(t.file()) }

pub fn entries(t: MemoryTarget) -> Vec<String> {
    let text = std::fs::read_to_string(url(t)).unwrap_or_default();
    text.split('§').map(|e| e.trim().to_string()).filter(|e| !e.is_empty()).collect()
}

/// Characters the entries take once joined (what the limit counts).
pub fn size(entries: &[String]) -> usize { entries.join(SEPARATOR).chars().count() }

pub fn save_entries(t: MemoryTarget, entries: &[String]) -> anyhow::Result<()> {
    let u = url(t);
    let tmp = u.with_extension("md.tmp");
    std::fs::write(&tmp, entries.join(SEPARATOR))?;
    std::fs::rename(&tmp, &u)?;
    Ok(())
}

pub struct Operation { pub action: String, pub content: Option<String>, pub old_text: Option<String> }

/// Applies operations atomically; the size limit is checked on the final result only.
pub fn apply(ops: &[Operation], t: MemoryTarget) -> anyhow::Result<String> {
    let mut e = entries(t);
    for op in ops {
        match op.action.as_str() {
            "add" => {
                let c = op.content.as_deref().map(str::trim).unwrap_or("");
                if c.is_empty() { bail!("add needs content"); }
                if !e.iter().any(|x| x == c) { e.push(c.to_string()); }
            }
            "replace" | "patch" => {
                let (Some(old), Some(c)) = (op.old_text.as_deref().filter(|o| !o.is_empty()), op.content.as_deref()) else {
                    bail!("{} needs old_text and content", op.action)
                };
                let hits: Vec<usize> = (0..e.len()).filter(|&i| e[i].contains(old)).collect();
                if hits.len() != 1 {
                    if hits.is_empty() { bail!("No entry contains that old_text."); }
                    bail!("old_text matches {} entries; make it unique.", hits.len());
                }
                let i = hits[0];
                e[i] = if op.action == "patch" { e[i].replace(old, c) } else { c.to_string() };
            }
            "remove" => {
                let Some(old) = op.old_text.as_deref().filter(|o| !o.is_empty()) else { bail!("remove needs old_text") };
                let before = e.len();
                e.retain(|x| !x.contains(old));
                if e.len() == before { bail!("No entry contains that old_text."); }
            }
            other => bail!("Unknown memory action {other}. Use add, replace, patch or remove."),
        }
    }
    let used = size(&e);
    if used > t.limit() {
        bail!("{} would be {}/{} chars. Remove or shorten entries in the same call. Current entries:\n{}", t.file(), used, t.limit(),
              entries(t).join("\n§\n"));
    }
    save_entries(t, &e)?;
    Ok(format!("{} saved: {} entries, {}/{} chars.", t.file(), e.len(), used, t.limit()))
}

/// The block shown in every system prompt.
pub fn prompt_block() -> String {
    let mut out = String::new();
    for t in MemoryTarget::ALL {
        let e = entries(t);
        let used = size(&e);
        out += "══════════════════════════════════════════════\n";
        out += &format!("{} [{}% — {}/{} chars]\n", t.title(), (used * 100 / t.limit().max(1)).min(100), used, t.limit());
        out += "══════════════════════════════════════════════\n";
        if e.is_empty() { out += "(empty)\n\n"; } else { out += &(e.join("\n§\n") + "\n\n"); }
    }
    out
}

pub fn seed_defaults() {
    if !url(MemoryTarget::Memory).exists() {
        let _ = save_entries(MemoryTarget::Memory, &DEFAULT_MEMORY.iter().map(|s| s.to_string()).collect::<Vec<_>>());
    }
    if !url(MemoryTarget::User).exists() { let _ = save_entries(MemoryTarget::User, &[]); }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn op(a: &str, c: Option<&str>, o: Option<&str>) -> Operation {
        Operation { action: a.into(), content: c.map(String::from), old_text: o.map(String::from) }
    }

    #[test]
    fn memory_keeps_entries_within_its_limit() {
        assert_eq!(size(&["one".into(), "two".into()]), "one\n§\ntwo".chars().count());
        let defaults: Vec<String> = DEFAULT_MEMORY.iter().map(|s| s.to_string()).collect();
        assert!(size(&defaults) <= MemoryTarget::Memory.limit());
        assert!(!defaults.join("").contains("Ansh"), "no personal or client info in the defaults");
    }

    #[test]
    fn apply_operations_atomically() {
        crate::paths::testenv::home();
        let _g = crate::paths::testenv::LOCK.lock();
        crate::home::prepare();
        let t = MemoryTarget::User;
        save_entries(t, &[]).unwrap();
        apply(&[op("add", Some("Prefers tabs"), None), op("add", Some("Lives in Pune"), None)], t).unwrap();
        assert_eq!(entries(t), vec!["Prefers tabs", "Lives in Pune"]);
        apply(&[op("patch", Some("spaces"), Some("tabs"))], t).unwrap();
        assert_eq!(entries(t)[0], "Prefers spaces");
        apply(&[op("replace", Some("Lives in Mumbai"), Some("Pune"))], t).unwrap();
        assert_eq!(entries(t)[1], "Lives in Mumbai");
        assert!(apply(&[op("remove", None, Some("nothing-matches"))], t).is_err());
        // Over the limit: nothing is written.
        let big = "x".repeat(2000);
        let err = apply(&[op("add", Some(&big), None)], t).unwrap_err().to_string();
        assert!(err.contains("USER.md would be"), "{err}");
        assert_eq!(entries(t).len(), 2);
        apply(&[op("remove", None, Some("Prefers"))], t).unwrap();
        assert_eq!(entries(t), vec!["Lives in Mumbai"]);
        let block = prompt_block();
        assert!(block.contains("USER PROFILE (who the user is) ["));
        assert!(block.contains("Lives in Mumbai"));
        assert!(block.contains("MEMORY (your notes)"));
        save_entries(t, &[]).unwrap();
    }
}
