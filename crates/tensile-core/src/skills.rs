//! Skills: loading, the index every prompt carries, view/manage tools, guidance (inlining), categories and
//! @mentions. Port of Skills.swift, SkillCategories.swift, SkillMentions.swift.
use crate::model::{Skill, SkillOrigin};
use anyhow::{anyhow, bail};
use once_cell::sync::Lazy;
use regex::Regex;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};

// MARK: - skill files (SkillFormat)

fn trim_ws(s: &str) -> &str { s.trim_matches([' ', '\t', '\r']) }

static BLOCK_SCALAR: Lazy<Regex> = Lazy::new(|| Regex::new(r"^[>|][-+]?$").unwrap());
static NESTED_TAGS: Lazy<Regex> = Lazy::new(|| Regex::new(r"\n\s+tags:\s*\[([^\]]*)\]").unwrap());

/// Parses YAML frontmatter fields (block scalars and lists supported).
pub fn frontmatter(text: &str) -> HashMap<String, String> {
    let mut out = HashMap::new();
    if !text.starts_with("---") { return out; }
    let lines: Vec<&str> = text.split('\n').collect();
    let mut i = 1;
    while i < lines.len() {
        let line = lines[i];
        if trim_ws(line) == "---" { break; }
        if let Some(colon) = line.find(':') {
            if !line.starts_with(' ') && !line.starts_with('\t') {
                let key = trim_ws(&line[..colon]).to_string();
                let mut value = trim_ws(&line[colon + 1..]).to_string();
                if value.is_empty() || BLOCK_SCALAR.is_match(&value) {
                    let mut parts = vec![];
                    while i + 1 < lines.len() && (lines[i + 1].starts_with(' ') || lines[i + 1].starts_with('\t')) {
                        i += 1;
                        let t = trim_ws(lines[i]);
                        parts.push(t.strip_prefix("- ").unwrap_or(t).to_string());
                    }
                    value = parts.join(if value.is_empty() { ", " } else { " " });
                }
                if value.starts_with('[') && value.ends_with(']') && value.len() >= 2 { value = value[1..value.len() - 1].to_string(); }
                out.insert(key, trim_ws(value.trim_matches(['"', '\''])).to_string());
            }
        }
        i += 1;
    }
    out
}

/// Tags from `tags:` or from nested `metadata: <agent>: tags: [...]` blocks.
pub fn tags(text: &str) -> Vec<String> {
    let mut raw = frontmatter(text).get("tags").cloned().unwrap_or_default();
    if raw.is_empty() {
        if let Some(c) = NESTED_TAGS.captures(text) { raw = c[1].to_string(); }
    }
    raw.split(',').map(|t| t.trim_matches([' ', '"', '\'']).to_lowercase()).filter(|t| !t.is_empty()).collect()
}

pub fn body(text: &str) -> String {
    if !text.starts_with("---") { return text.to_string(); }
    let lines: Vec<&str> = text.split('\n').collect();
    match lines.iter().enumerate().skip(1).find(|(_, l)| trim_ws(l) == "---") {
        Some((end, _)) => lines[end + 1..].join("\n").trim().to_string(),
        None => text.to_string(),
    }
}

fn is_hidden(name: &std::ffi::OsStr) -> bool { name.to_string_lossy().starts_with('.') }

pub fn load_skill(folder: &Path, origin: SkillOrigin, root: Option<&Path>) -> Option<Skill> {
    let text = std::fs::read_to_string(folder.join("SKILL.md")).ok()?;
    let fm = frontmatter(&text);
    let folder_s = folder.to_string_lossy().to_string();
    let mut files = vec![];
    let walker = walkdir::WalkDir::new(folder).min_depth(1).into_iter().filter_entry(|e| !is_hidden(e.file_name()));
    for e in walker.flatten() {
        if e.file_type().is_dir() { continue; }
        files.push(crate::paths::relative(&e.path().to_string_lossy(), &folder_s));
        if files.len() > 400 { break; }
    }
    files.sort();
    let b = body(&text);
    let first_heading = b.split('\n').find(|l| l.starts_with('#')).map(|l| l.trim_matches(['#', ' ']).to_string());
    let folder_name = folder.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let rel = root.map(|r| crate::paths::relative(&folder_s, &r.to_string_lossy())).unwrap_or_else(|| folder_name.clone());
    let parts: Vec<&str> = rel.split('/').filter(|p| !p.is_empty()).collect();
    Some(Skill {
        name: fm.get("name").cloned().or(first_heading).unwrap_or_else(|| folder_name.clone()),
        folder: folder_name,
        description: fm.get("description").cloned().unwrap_or_default(),
        tags: tags(&text),
        always: fm.get("always").map(|v| v.to_lowercase() == "true").unwrap_or(false),
        origin, path: folder_s, files, imported_from: None,
        declared_category: fm.get("category").cloned(), source_ref: None,
        priority: if fm.get("priority").map(|v| v.to_lowercase() == "high").unwrap_or(false) { Some(true) } else { None },
        group: if parts.len() > 1 { Some(parts[0].to_string()) } else { None },
        relative_path: Some(rel),
    })
}

/// Every folder under `root` holding a SKILL.md that is not inside another skill. Hidden folders are skipped.
pub fn top_level_skill_folders(root: &Path, depth: usize) -> Vec<PathBuf> {
    if root.join("SKILL.md").exists() { return vec![root.to_path_buf()]; }
    if depth == 0 { return vec![]; }
    let Ok(rd) = std::fs::read_dir(root) else { return vec![] };
    let mut items: Vec<PathBuf> = rd.flatten().filter(|e| e.file_type().map(|t| t.is_dir()).unwrap_or(false) && !is_hidden(&e.file_name()))
        .map(|e| e.path()).collect();
    items.sort_by_key(|p| p.file_name().map(|n| n.to_os_string()));
    items.iter().flat_map(|p| top_level_skill_folders(p, depth - 1)).collect()
}

static SLUG_RE: Lazy<Regex> = Lazy::new(|| Regex::new("[^a-z0-9]+").unwrap());
pub fn slug(s: &str) -> String {
    let lowered = SLUG_RE.replace_all(&s.to_lowercase(), "-").to_string();
    let t = lowered.trim_matches('-');
    if t.is_empty() { "skill".into() } else { t.chars().take(60).collect() }
}

// MARK: - skill store

pub fn root() -> PathBuf { crate::paths::skills_dir() }

/// Every skill under ~/.tensile/skills (calls home::prepare()). Bundled ones are core, the rest installed.
pub fn load_all() -> Vec<Skill> {
    crate::home::prepare();
    let bundled = crate::home::bundled_manifest();
    let r = root();
    let rs = r.to_string_lossy().to_string();
    let mut all: Vec<Skill> = top_level_skill_folders(&r, 4).iter().filter_map(|f| {
        let rel = crate::paths::relative(&f.to_string_lossy(), &rs);
        load_skill(f, if bundled.contains(&rel) { SkillOrigin::Core } else { SkillOrigin::Installed }, Some(&r))
    }).collect();
    all.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()).then(a.name.cmp(&b.name)));
    all
}

/// Copies skill folders from a local folder into the skills folder. Returns the installed names.
pub fn install_from(source: &Path, name: Option<&str>) -> anyhow::Result<Vec<String>> {
    let folders = top_level_skill_folders(source, 4);
    if folders.is_empty() { bail!("No SKILL.md found in {}.", source.display()); }
    let mut names = vec![];
    for f in &folders {
        let base = if folders.len() == 1 { name.map(String::from) } else { None }
            .unwrap_or_else(|| f.file_name().unwrap().to_string_lossy().to_string());
        let target = root().join(slug(&base));
        if target.exists() { std::fs::remove_dir_all(&target)?; }
        crate::home::copy_dir(f, &target)?;
        names.push(target.file_name().unwrap().to_string_lossy().to_string());
    }
    Ok(names)
}

/// Clones a git repository (shallow, URL after `--`) and installs every skill in it. Blocking.
pub fn install_git(url: &str) -> anyhow::Result<Vec<String>> {
    let ok = ["https://", "http://", "git://", "ssh://"].iter().any(|p| url.starts_with(p)) || url.starts_with("git@");
    if !ok { bail!("Enter an https:// or git@ repository URL."); }
    let tmp = std::env::temp_dir().join(format!("tensile-skill-{}", uuid::Uuid::new_v4()));
    let out = std::process::Command::new("/usr/bin/git").args(["clone", "--depth", "1", "--", url]).arg(&tmp).output()?;
    let res = if out.status.success() {
        let _ = std::fs::remove_dir_all(tmp.join(".git"));
        install_from(&tmp, None)
    } else {
        let err = String::from_utf8_lossy(&out.stderr).to_string();
        Err(anyhow!("git clone failed: {}", err.chars().rev().take(2000).collect::<String>().chars().rev().collect::<String>()))
    };
    let _ = std::fs::remove_dir_all(&tmp);
    res
}

/// Moves a skill folder to the Trash.
pub fn remove(skill: &Skill) -> anyhow::Result<()> { Ok(crate::file_blocks::trash(Path::new(&skill.path))?) }

// MARK: the index every prompt carries

/// The `<available_skills>` index text (disabled = Skill::id() values), grouped: `group:` then `- folder: description`.
/// `show_paths` adds each skill's relative folder (for agents that open SKILL.md themselves).
pub fn index(skills: &[Skill], disabled: &BTreeSet<String>, show_paths: bool) -> String {
    let mut groups: BTreeMap<String, Vec<&Skill>> = BTreeMap::new();
    for s in skills.iter().filter(|s| !disabled.contains(&s.id())) {
        groups.entry(s.group.clone().unwrap_or_else(|| s.folder.clone())).or_default().push(s);
    }
    let mut out = String::from("<available_skills>\n");
    for (key, mut list) in groups {
        list.sort_by(|a, b| a.folder.cmp(&b.folder));
        out += &format!("  {key}:\n");
        for s in list {
            let mut d = s.description.replace('\n', " ").trim_matches([' ', '\t']).to_string();
            if d.chars().count() > 90 { d = d.chars().take(87).collect::<String>() + "..."; }
            out += &format!("    - {}: {}", s.folder, d);
            if show_paths { out += &format!("  [{}]", s.relative_path.as_deref().unwrap_or(&s.folder)); }
            out += "\n";
        }
    }
    out + "</available_skills>"
}

// MARK: skill_view / skill_manage

pub fn find(name: &str, skills: Option<&[Skill]>) -> Option<Skill> {
    let loaded;
    let all = match skills { Some(s) => s, None => { loaded = load_all(); &loaded } };
    let n = name.trim().to_lowercase();
    all.iter().find(|s| s.folder.to_lowercase() == n)
        .or_else(|| all.iter().find(|s| s.name.to_lowercase() == n))
        .or_else(|| all.iter().find(|s| s.relative_path.as_deref().unwrap_or("").to_lowercase() == n))
        .or_else(|| all.iter().find(|s| slug(&s.name) == slug(&n)))
        .cloned()
}

/// A file inside a skill folder; symlinks are followed, so `references -> ~/.ssh` is refused.
fn skill_file(dir: &Path, relative: Option<&str>) -> anyhow::Result<PathBuf> {
    let u = crate::file_blocks::standardize(&dir.join(relative.unwrap_or("SKILL.md")));
    if !crate::file_blocks::is_inside(&u, dir) || crate::file_blocks::real_path(&u) == crate::file_blocks::real_path(dir) {
        bail!("file_path must stay inside the skill folder.");
    }
    Ok(u)
}

/// SKILL.md (plus linked file list) or one linked file.
pub fn view(name: &str, file_path: Option<&str>) -> anyhow::Result<String> {
    let s = find(name, None).ok_or_else(|| anyhow!("No skill named {name}. Call skills_list to see the installed skills."))?;
    let dir = PathBuf::from(&s.path);
    if let Some(fp) = file_path.filter(|f| !f.is_empty()) {
        let u = skill_file(&dir, Some(fp))?;
        return crate::file_blocks::read_text(&u, 400_000).ok_or_else(|| anyhow!("Cannot read {fp} in {}.", s.folder));
    }
    let text = std::fs::read_to_string(dir.join("SKILL.md")).unwrap_or_default();
    let linked: Vec<&String> = s.files.iter().filter(|f| *f != "SKILL.md").collect();
    let mut out = format!("skill: {}\nfolder: {}\n\n{}", s.folder, s.path, text);
    if !linked.is_empty() {
        out += "\n\n---\nLinked files (open with skill_view(name, file_path)):\n";
        out += &linked.iter().take(120).map(|f| format!("- {f}")).collect::<Vec<_>>().join("\n");
    }
    Ok(out)
}

#[derive(Clone, Debug, Default)]
pub struct ManageOp {
    pub action: String, pub name: String, pub content: Option<String>, pub category: Option<String>,
    pub old_string: Option<String>, pub new_string: Option<String>, pub replace_all: bool,
    pub file_path: Option<String>, pub file_content: Option<String>,
}

fn write_text(p: &Path, text: &str) -> std::io::Result<()> {
    let tmp = p.with_file_name(format!(".{}.tmp", p.file_name().unwrap().to_string_lossy()));
    std::fs::write(&tmp, text)?;
    std::fs::rename(&tmp, p)
}

/// skill_manage: atomic ops (create, patch, write_file, remove_file, delete), symlink-safe. On failure every touched
/// skill folder is restored.
pub fn manage(ops: &[ManageOp]) -> anyhow::Result<String> {
    let mut backups: Vec<(PathBuf, Option<PathBuf>)> = vec![];
    let mut log: Vec<String> = vec![];
    let root_s = root().to_string_lossy().to_string();
    let result = (|| -> anyhow::Result<()> {
        let mut backup = |dir: &Path| {
            if backups.iter().any(|b| b.0 == dir) { return; }
            if dir.exists() {
                let b = std::env::temp_dir().join(format!("tensile-skill-backup-{}", uuid::Uuid::new_v4()));
                let _ = crate::home::copy_dir(dir, &b);
                backups.push((dir.to_path_buf(), Some(b)));
            } else {
                backups.push((dir.to_path_buf(), None));
            }
        };
        for op in ops {
            let fp_label = op.file_path.as_deref().unwrap_or("SKILL.md");
            match op.action.as_str() {
                "create" => {
                    let Some(content) = op.content.as_deref().filter(|c| c.starts_with("---")) else {
                        bail!("create needs content: a full SKILL.md starting with YAML frontmatter (name, description).")
                    };
                    let fm = frontmatter(content);
                    if !fm.contains_key("name") || !fm.contains_key("description") { bail!("SKILL.md frontmatter needs name and description."); }
                    if find(&op.name, None).is_some() { bail!("A skill named {} exists; patch it instead.", op.name); }
                    let mut dir = root();
                    if let Some(c) = op.category.as_deref().filter(|c| !c.is_empty()) { dir = dir.join(slug(c)); }
                    dir = dir.join(slug(&op.name));
                    backup(&dir);
                    std::fs::create_dir_all(&dir)?;
                    let file = skill_file(&dir, None)?;
                    write_text(&file, content)?;
                    log.push(format!("created {}", crate::paths::relative(&dir.to_string_lossy(), &root_s)));
                }
                "patch" | "edit" => {
                    let s = find(&op.name, None).ok_or_else(|| anyhow!("No skill named {}.", op.name))?;
                    let dir = PathBuf::from(&s.path);
                    backup(&dir);
                    let file = skill_file(&dir, op.file_path.as_deref())?;
                    if let (Some(content), None) = (&op.content, &op.old_string) {
                        write_text(&file, content)?;
                        log.push(format!("rewrote {}/{}", s.folder, fp_label));
                    } else {
                        let (Some(old), Some(new)) = (&op.old_string, &op.new_string) else {
                            bail!("patch needs old_string and new_string (or content to replace the whole file).")
                        };
                        let text = std::fs::read_to_string(&file)?;
                        let n = if old.is_empty() { 0 } else { text.matches(old.as_str()).count() };
                        if n == 0 { bail!("old_string not found in {}/{}.", s.folder, fp_label); }
                        if n > 1 && !op.replace_all { bail!("old_string occurs {n} times; add context or set replace_all."); }
                        write_text(&file, &text.replace(old.as_str(), new))?;
                        log.push(format!("patched {}/{}", s.folder, fp_label));
                    }
                }
                "write_file" => {
                    let s = find(&op.name, None).ok_or_else(|| anyhow!("No skill named {}.", op.name))?;
                    let (Some(fp), Some(body)) = (op.file_path.as_deref(), op.file_content.as_deref().or(op.content.as_deref())) else {
                        bail!("write_file needs file_path and file_content.")
                    };
                    let first = fp.split('/').find(|p| !p.is_empty()).unwrap_or("");
                    if !["references", "templates", "scripts", "assets"].contains(&first) {
                        bail!("file_path must start with references/, templates/, scripts/ or assets/.");
                    }
                    let dir = PathBuf::from(&s.path);
                    backup(&dir);
                    let file = skill_file(&dir, Some(fp))?;
                    if let Some(parent) = file.parent() { std::fs::create_dir_all(parent)?; }
                    skill_file(&dir, Some(fp))?; // re-check once the folders exist
                    write_text(&file, body)?;
                    log.push(format!("wrote {}/{}", s.folder, fp));
                }
                "remove_file" => {
                    let (Some(s), Some(fp)) = (find(&op.name, None), op.file_path.as_deref()) else {
                        bail!("remove_file needs an existing skill and file_path.")
                    };
                    let dir = PathBuf::from(&s.path);
                    backup(&dir);
                    std::fs::remove_file(skill_file(&dir, Some(fp))?)?;
                    log.push(format!("removed {}/{}", s.folder, fp));
                }
                "delete" => {
                    let s = find(&op.name, None).ok_or_else(|| anyhow!("No skill named {}.", op.name))?;
                    crate::file_blocks::trash(Path::new(&s.path))?;
                    log.push(format!("deleted {} (moved to the Trash)", s.folder));
                }
                other => bail!("Unknown skill action {other}. Use create, patch, write_file, remove_file or delete."),
            }
        }
        Ok(())
    })();
    if let Err(e) = result {
        for (dir, b) in backups.iter().rev() {
            let _ = std::fs::remove_dir_all(dir);
            if let Some(b) = b { if std::fs::rename(b, dir).is_err() { let _ = crate::home::copy_dir(b, dir); } }
        }
        for (_, b) in &backups { if let Some(b) = b { let _ = std::fs::remove_dir_all(b); } }
        return Err(e);
    }
    for (_, b) in &backups { if let Some(b) = b { let _ = std::fs::remove_dir_all(b); } }
    Ok(log.join("\n"))
}

/// Folders an agent CLI may read and write: Tensile's own folder (skills, memory, tool scripts).
pub fn readable_dirs() -> Vec<String> { vec![crate::paths::tensile_root().to_string_lossy().to_string()] }

// MARK: inlined skills

pub struct Guidance { pub text: String, pub used: Vec<String> }

fn word_set(s: &str) -> HashSet<String> {
    s.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| w.chars().count() >= 4).map(String::from).collect()
}

/// Skills inlined into the system prompt: forced (@mentions) first (even when turned off), then, for models without
/// tools, the ones that match the job. Agents that can read files get a pointer to skills too long for the budget.
#[allow(clippy::too_many_arguments)]
pub fn guidance(skills: &[Skill], disabled: &BTreeSet<String>, category: Option<&str>, keywords: &str, budget: usize,
                can_read_files: bool, max_skills: usize, forced: &[Skill]) -> Guidance {
    let forced_ids: HashSet<String> = forced.iter().map(|s| s.id()).collect();
    let enabled: Vec<&Skill> = skills.iter().filter(|s| !disabled.contains(&s.id()) && !forced_ids.contains(&s.id())).collect();
    if enabled.is_empty() && forced.is_empty() { return Guidance { text: String::new(), used: vec![] }; }
    let words = word_set(keywords);
    let helping = category.map(SkillCategory::helping).unwrap_or_default();
    let ui = SkillCategory::mentions_ui(keywords);
    let score = |s: &Skill| -> i64 {
        let cat = SkillCategory::of(s);
        let mut n = if s.always { 100 } else { 0 };
        if let Some(c) = category { if s.tags.iter().any(|t| t == c) { n += 50; } }
        if helping.contains(&cat) { n += 40; }
        // UI work inside another kind of task still gets the design skills.
        if cat == SkillCategory::Frontend && category != Some("frontend") && ui { n += 45; }
        if s.priority == Some(true) && n >= 10 { n += 60; }
        n += s.tags.iter().filter(|t| words.contains(*t)).count() as i64 * 10;
        n += word_set(&s.name).intersection(&words).count() as i64 * 5;
        n
    };
    let mut ranked: Vec<(&Skill, i64)> = if max_skills == 0 { vec![] } else {
        enabled.iter().map(|s| (*s, score(s))).filter(|x| x.1 >= 10).collect()
    };
    ranked.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.name.cmp(&b.0.name)));
    let mut seen = HashSet::new();
    let ordered: Vec<&Skill> = forced.iter().filter(|s| seen.insert(s.id())).chain(ranked.into_iter().map(|x| x.0)).collect();
    let cap = max_skills + forced.len();
    let (mut text, mut used, mut remaining) = (String::new(), Vec::<String>::new(), budget as i64);
    for s in ordered {
        if used.len() >= cap { break; }
        let Ok(raw) = std::fs::read_to_string(Path::new(&s.path).join("SKILL.md")) else { continue };
        let b = body(&raw);
        let ships = can_read_files && s.files.iter().any(|f| f != "SKILL.md");
        let open = if ships {
            format!("<skill name=\"{}\" folder=\"{}\">\nFiles this skill mentions (references/, scripts/) are in the folder above; read them when the task needs them.\n", s.name, s.path)
        } else { format!("<skill name=\"{}\">\n", s.name) };
        let need = (b.chars().count() + open.chars().count() + 12) as i64;
        if need < remaining {
            text += &format!("{open}{b}\n</skill>\n\n");
            remaining -= need;
            used.push(s.name.clone());
        } else if can_read_files {
            let pointer = format!("<skill name=\"{}\" path=\"{}/SKILL.md\">\n{}\nThis skill is long: read the file above (and any files it points to) before you start.\n</skill>\n\n",
                                  s.name, s.path, s.description);
            let n = pointer.chars().count() as i64;
            if n >= remaining { continue; }
            text += &pointer;
            remaining -= n;
            used.push(s.name.clone());
        }
    }
    Guidance { text: text.trim().to_string(), used }
}

// MARK: - categories

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum SkillCategory { Frontend, Backend, Security, Testing, Production, Bugfix, Review, Planning, Devops, Docs, General }

/// Order used to break ties: the more specific job wins.
const PRIORITY: [SkillCategory; 10] = [SkillCategory::Security, SkillCategory::Bugfix, SkillCategory::Testing, SkillCategory::Production,
    SkillCategory::Frontend, SkillCategory::Backend, SkillCategory::Devops, SkillCategory::Docs, SkillCategory::Review, SkillCategory::Planning];

/// Words that point at a category. A trailing `*` matches as a prefix; entries with a space match as a phrase.
fn keywords(c: SkillCategory) -> &'static [&'static str] {
    use SkillCategory::*;
    match c {
        Security => &["security", "secure", "vulnerab*", "audit*", "owasp", "secret*", "threat*", "exploit*", "semgrep", "codeql",
                      "supply-chain", "supply chain", "cve", "cvss", "sanitiz*", "xss", "csrf", "injection", "hardening", "auth"],
        Bugfix => &["debug*", "bug", "bugs", "regression*", "root cause", "error recovery", "diagnos*", "patch*", "crash*",
                    "fix", "fixes", "broken", "failing", "reproduce*"],
        Testing => &["test", "tests", "testing", "tdd", "playwright", "e2e", "end-to-end", "qa", "fuzz*", "coverage", "selenium",
                     "mutation", "property-based", "unit", "spec"],
        Production => &["production", "launch*", "shipping", "ship", "lighthouse", "vitals", "performance", "observability",
                        "monitoring", "seo", "readiness", "verification", "optimi*", "speed", "latency", "release-ready"],
        Frontend => &["frontend", "front-end", "ui", "ux", "design*", "css", "tailwind", "animation*", "animate", "motion", "react",
                      "next.js", "nextjs", "accessibility", "a11y", "interface*", "taste", "slop", "typography", "layout*",
                      "landing", "page", "website", "component*", "html", "swiftui", "visual*", "responsive"],
        Backend => &["backend", "back-end", "api", "apis", "endpoint*", "database*", "postgres*", "sql", "server*", "schema*",
                     "migration*", "graphql", "rest", "microservice*", "queue*", "cache", "orm", "supabase", "auth-implementation"],
        Devops => &["ci", "ci/cd", "cicd", "deploy*", "docker*", "devops", "pipeline*", "github actions", "git", "worktree*",
                    "release", "container*", "kubernetes", "terraform", "devcontainer", "branch*", "infrastructure"],
        Docs => &["doc", "docs", "documentation", "readme", "adr", "adrs", "changelog", "writing", "writer", "openapi", "agents.md"],
        Review => &["review*", "quality", "simplif*", "refactor*", "clean", "lint*", "readab*", "code-review"],
        Planning => &["plan", "plans", "planning", "brainstorm*", "breakdown", "roadmap", "workflow", "incremental", "spec-driven",
                      "grill*", "requirements", "scope"],
        General => &[],
    }
}

fn cat_words(text: &str) -> Vec<String> {
    text.to_lowercase().split(|c: char| !(c.is_alphanumeric() || c == '-' || c == '.' || c == '/'))
        .map(|w| w.trim_matches(['.', '-', '/']).to_string()).filter(|w| !w.is_empty()).collect()
}

fn hits(c: SkillCategory, words: &[String], text: &str) -> usize {
    let mut n = 0;
    for k in keywords(c) {
        if k.contains(' ') { if text.contains(k) { n += 1; } }
        else if let Some(stem) = k.strip_suffix('*') { n += words.iter().filter(|w| w.starts_with(stem)).count(); }
        else { n += words.iter().filter(|w| w.as_str() == *k).count(); }
    }
    n
}

impl SkillCategory {
    pub const ALL: [SkillCategory; 11] = [SkillCategory::Frontend, SkillCategory::Backend, SkillCategory::Security, SkillCategory::Testing,
        SkillCategory::Production, SkillCategory::Bugfix, SkillCategory::Review, SkillCategory::Planning, SkillCategory::Devops,
        SkillCategory::Docs, SkillCategory::General];
    pub fn raw(self) -> &'static str {
        use SkillCategory::*;
        match self { Frontend => "frontend", Backend => "backend", Security => "security", Testing => "testing", Production => "production",
                     Bugfix => "bugfix", Review => "review", Planning => "planning", Devops => "devops", Docs => "docs", General => "general" }
    }
    pub fn from_raw(s: &str) -> Option<SkillCategory> { SkillCategory::ALL.into_iter().find(|c| c.raw() == s) }
    pub fn title(self) -> &'static str {
        use SkillCategory::*;
        match self { Frontend => "Frontend", Backend => "Backend", Security => "Security", Testing => "Testing", Production => "Production checks",
                     Bugfix => "Bug fixing", Review => "Code review", Planning => "Planning", Devops => "DevOps", Docs => "Docs", General => "General" }
    }
    pub fn blurb(self) -> &'static str {
        use SkillCategory::*;
        match self {
            Frontend => "Interfaces that look designed, not generated: layout, type, motion, accessibility.",
            Backend => "APIs, databases, error handling and server architecture.",
            Security => "Audits, threat checks, secrets, supply chain and static analysis.",
            Testing => "Test-first work, end-to-end browser tests, property and mutation testing.",
            Production => "Launch checklists, performance, Core Web Vitals, SEO and observability.",
            Bugfix => "Reproduce, find the root cause, patch and prove the fix.",
            Review => "Reviewing changes, simplifying code and keeping quality high.",
            Planning => "Specs, task breakdowns and working in small verified steps.",
            Devops => "CI/CD, git workflow, deploy pipelines and dev environments.",
            Docs => "READMEs, ADRs, API docs, changelogs and pull request text.",
            General => "Skills that don't fit one job.",
        }
    }
    pub fn of(s: &Skill) -> SkillCategory {
        SkillCategory::classify(s.declared_category.as_deref(), &s.tags, if s.name.is_empty() { &s.folder } else { &s.name }, &s.description)
    }
    /// Classifies a skill from its declared category, tags, name and description.
    pub fn classify(declared: Option<&str>, tags: &[String], name: &str, description: &str) -> SkillCategory {
        if let Some(d) = declared.map(str::to_lowercase) {
            if let Some(c) = SkillCategory::from_raw(&d).or_else(|| SkillCategory::from_task_category(&d)) { return c; }
        }
        let mut score: HashMap<SkillCategory, usize> = HashMap::new();
        for t in tags {
            if let Some(c) = SkillCategory::from_raw(t).or_else(|| SkillCategory::from_task_category(t)) { *score.entry(c).or_default() += 6; }
        }
        let name_text = name.to_lowercase().replace('-', " ");
        let mut name_words = cat_words(name);
        name_words.extend(cat_words(&name_text));
        let desc_text = description.to_lowercase();
        let desc_words = cat_words(description);
        for c in PRIORITY {
            *score.entry(c).or_default() += 3 * hits(c, &name_words, &name_text) + hits(c, &desc_words, &desc_text);
        }
        let best = score.values().copied().max().unwrap_or(0);
        if best == 0 { return SkillCategory::General; }
        PRIORITY.into_iter().find(|c| score.get(c) == Some(&best)).unwrap_or(SkillCategory::General)
    }
    /// Maps a plan task category (setup, backend, frontend, data, ...) to a skill category.
    pub fn from_task_category(c: &str) -> Option<SkillCategory> {
        use SkillCategory::*;
        Some(match c.to_lowercase().as_str() {
            "frontend" | "design" | "ui" => Frontend,
            "backend" | "data" | "api" => Backend,
            "security" => Security,
            "testing" | "test" => Testing,
            "devops" | "setup" => Devops,
            "docs" | "documentation" => Docs,
            "quality" | "review" => Review,
            "planning" => Planning,
            "production" => Production,
            "bugfix" | "debugging" => Bugfix,
            _ => return None,
        })
    }
    /// Skill categories whose skills help with a task of the given category.
    pub fn helping(c: &str) -> HashSet<SkillCategory> {
        use SkillCategory::*;
        let v: &[SkillCategory] = match c.to_lowercase().as_str() {
            "frontend" => &[Frontend], "backend" | "data" => &[Backend], "security" => &[Security], "testing" => &[Testing],
            "devops" => &[Devops, Production], "setup" => &[Devops], "docs" => &[Docs], "quality" => &[Review, Production],
            "planning" => &[Planning], "bugfix" => &[Bugfix], "production" => &[Production], _ => &[],
        };
        v.iter().copied().collect()
    }
    /// Guesses the task category of a free-form prompt.
    pub fn task_category_for_prompt(prompt: &str) -> String {
        use SkillCategory::*;
        match SkillCategory::classify(None, &[], "", prompt) {
            Frontend => "frontend", Backend => "backend", Security => "security", Testing => "testing", Production => "production",
            Bugfix => "bugfix", Review => "quality", Planning => "planning", Devops => "devops", Docs => "docs", General => "quality",
        }.to_string()
    }
    /// True when a request is about something people see: a page, screen, component, layout, styling or motion.
    pub fn mentions_ui(text: &str) -> bool {
        let t = text.to_lowercase();
        let w = cat_words(text);
        if hits(SkillCategory::Frontend, &w, &t) > 0 { return true; }
        const UI: [&str; 35] = ["ui", "ux", "page", "pages", "screen", "screens", "website", "site", "landing", "hero", "layout", "button",
            "navbar", "header", "footer", "modal", "dialog", "form", "dashboard", "css", "style", "styling", "theme", "animation", "animate",
            "transition", "design", "redesign", "component", "view", "sidebar", "card", "dashboard", "theme", "ux"];
        w.iter().any(|x| UI.contains(&x.as_str()))
    }
}

// MARK: - @mentions

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mentions { pub skills: Vec<Skill>, pub categories: Vec<SkillCategory>, pub unknown: Vec<String> }
impl Mentions { pub fn is_empty(&self) -> bool { self.skills.is_empty() && self.categories.is_empty() } }

#[derive(Clone, Debug, PartialEq)]
pub struct Suggestion { pub token: String, pub title: String, pub is_category: bool }

/// The token a skill is mentioned by: its folder name.
pub fn skill_token(s: &Skill) -> String { format!("@{}", mention_slug(&s.folder)) }
pub fn category_token(c: SkillCategory) -> String { format!("@{}", c.raw()) }

fn mention_slug(s: &str) -> String {
    let mut out = String::new();
    for ch in s.to_lowercase().chars() {
        let c = if ch.is_alphanumeric() { ch } else { '-' };
        if c == '-' && (out.is_empty() || out.ends_with('-')) { continue; }
        out.push(c);
    }
    while out.ends_with('-') { out.pop(); }
    out
}

fn is_token_char(c: char) -> bool { c.is_ascii_alphanumeric() || c == '_' || c == '.' || c == '-' }

/// (start of '@', end) of every mention: `@` not after a word char, `@` or `/`, then `[A-Za-z0-9][A-Za-z0-9_.-]*`.
fn mention_spans(text: &str) -> Vec<(usize, usize)> {
    let mut out = vec![];
    let mut prev: Option<char> = None;
    for (i, ch) in text.char_indices() {
        if ch == '@' && !prev.map(|p| p.is_alphanumeric() || p == '_' || p == '@' || p == '/').unwrap_or(false) {
            let rest = &text[i + 1..];
            if rest.chars().next().map(|c| c.is_ascii_alphanumeric()).unwrap_or(false) {
                let len = rest.find(|c: char| !is_token_char(c)).unwrap_or(rest.len());
                out.push((i, i + 1 + len));
            }
        }
        prev = Some(ch);
    }
    out
}

/// Every `@word` in the text, lowercased, in order, without duplicates. E-mail addresses are not mentions.
pub fn mention_tokens(text: &str) -> Vec<String> {
    let mut seen = HashSet::new();
    mention_spans(text).into_iter().map(|(s, e)| text[s + 1..e].to_lowercase().trim_matches(['.', '-', '_']).to_string())
        .filter(|t| !t.is_empty() && seen.insert(t.clone())).collect()
}

pub fn category_for(token: &str) -> Option<SkillCategory> {
    let t = mention_slug(token);
    if let Some(c) = SkillCategory::from_raw(&t) { return Some(c); }
    if let Some(c) = SkillCategory::ALL.into_iter().find(|c| mention_slug(c.title()) == t) { return Some(c); }
    use SkillCategory::*;
    Some(match t.as_str() {
        "design" | "ui" => Frontend, "bugs" | "debugging" => Bugfix, "tests" => Testing, "deploy" => Devops,
        "documentation" => Docs, "plan" => Planning, _ => return None,
    })
}

pub fn parse_mentions(text: &str, skills: &[Skill]) -> Mentions {
    let mut r = Mentions::default();
    for t in mention_tokens(text) {
        let s = mention_slug(&t);
        if let Some(skill) = skills.iter().find(|k| mention_slug(&k.folder) == s).or_else(|| skills.iter().find(|k| mention_slug(&k.name) == s)) {
            if !r.skills.contains(skill) { r.skills.push(skill.clone()); }
        } else if let Some(c) = category_for(&t) {
            if !r.categories.contains(&c) { r.categories.push(c); }
        } else {
            r.unknown.push(t);
        }
    }
    r
}

/// Named skills (even if disabled), then every enabled skill in each named category (core first, high priority first).
pub fn forced_skills(m: &Mentions, skills: &[Skill], disabled: &BTreeSet<String>) -> Vec<Skill> {
    let mut out = m.skills.clone();
    let rank = |s: &Skill| (if s.origin == SkillOrigin::Core { 0 } else { 2 }) + (if s.priority == Some(true) { 0 } else { 1 });
    for c in &m.categories {
        let mut in_cat: Vec<&Skill> = skills.iter().filter(|s| SkillCategory::of(s) == *c && !disabled.contains(&s.id())).collect();
        in_cat.sort_by_key(|s| rank(s));
        for s in in_cat { if !out.contains(s) { out.push(s.clone()); } }
    }
    out
}

/// One line for the prompt telling the agent which skills the user picked.
pub fn mentions_note(m: &Mentions) -> Option<String> {
    if m.is_empty() { return None; }
    let mut parts = vec![];
    if !m.skills.is_empty() { parts.push(format!("these skills: {}", m.skills.iter().map(|s| format!("\"{}\"", s.name)).collect::<Vec<_>>().join(", "))); }
    if !m.categories.is_empty() { parts.push(format!("every skill in: {}", m.categories.iter().map(|c| c.title()).collect::<Vec<_>>().join(", "))); }
    Some(format!("The user picked {}. They are included below; follow them closely. The @names in the request are skill picks, not files or people.",
                 parts.join("; and ")))
}

/// The text without @mentions (for keyword matching).
pub fn stripped(text: &str) -> String {
    let mut out = String::new();
    let mut last = 0;
    for (s, e) in mention_spans(text) { out += &text[last..s]; out.push(' '); last = e; }
    out + &text[last..]
}

/// The `@partial` being typed at the end of the text, if any.
pub fn trailing_partial(text: &str) -> Option<String> {
    let at = text.rfind('@')?;
    let after = &text[at + 1..];
    if after.chars().any(char::is_whitespace) { return None; }
    if let Some(before) = text[..at].chars().last() { if !(before.is_whitespace() || before == '(') { return None; } }
    Some(after.to_string())
}

/// Replaces the trailing `@partial` with a full token and a space.
pub fn complete(text: &str, token: &str) -> String {
    match (trailing_partial(text), text.rfind('@')) {
        (Some(_), Some(at)) => format!("{}{token} ", &text[..at]),
        _ => insert(token, text),
    }
}

/// Appends a token with sensible spacing, unless it is already there.
pub fn insert(token: &str, text: &str) -> String {
    if mention_tokens(text).contains(&token.trim_start_matches('@').to_lowercase()) { return text.to_string(); }
    let sep = if text.is_empty() || text.ends_with(char::is_whitespace) { "" } else { " " };
    format!("{text}{sep}{token} ")
}

/// Suggestions for a partial being typed: matching categories, then skills.
pub fn suggestions_for(partial: &str, skills: &[Skill], limit: usize) -> Vec<Suggestion> {
    let p = mention_slug(partial);
    let mut out = vec![];
    for c in SkillCategory::ALL.into_iter().filter(|c| *c != SkillCategory::General) {
        if p.is_empty() || c.raw().starts_with(&p) || mention_slug(c.title()).starts_with(&p) {
            out.push(Suggestion { token: category_token(c), title: format!("All {} skills", c.title()), is_category: true });
        }
    }
    let mut matching: Vec<&Skill> = skills.iter().filter(|s| p.is_empty() || mention_slug(&s.folder).contains(&p) || mention_slug(&s.name).contains(&p)).collect();
    let rank = |s: &Skill| (if mention_slug(&s.folder).starts_with(&p) { 0 } else { 2 }) + (if s.origin == SkillOrigin::Core { 0 } else { 1 });
    matching.sort_by(|a, b| rank(a).cmp(&rank(b)).then_with(|| a.name.cmp(&b.name)));
    out.extend(matching.into_iter().map(|s| Suggestion { token: skill_token(s), title: s.name.clone(), is_category: false }));
    out.truncate(limit);
    out
}

/// Suggestions for a trailing partial `@to` while typing: (token to insert, label). Empty when not typing a mention.
pub fn suggestions(text: &str, skills: &[Skill]) -> Vec<(String, String)> {
    match trailing_partial(text) {
        Some(p) => suggestions_for(&p, skills, 8).into_iter().map(|s| (s.token, s.title)).collect(),
        None => vec![],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all() -> Vec<Skill> { crate::paths::testenv::home(); load_all() }
    fn set(ids: &[String]) -> BTreeSet<String> { ids.iter().cloned().collect() }

    // SkillTests (StudioCoreTests.swift)
    #[test]
    fn frontmatter_block_scalars_and_lists() {
        let text = "---\nname: my-skill\ndescription: >\n  Line one\n  line two\ntags:\n  - a\n  - B\nalways: true\n---\n# Heading\nBody";
        let fm = frontmatter(text);
        assert_eq!(fm["name"], "my-skill");
        assert_eq!(fm["description"], "Line one line two");
        assert_eq!(fm["tags"], "a, B");
        assert_eq!(tags(text), vec!["a", "b"]);
        assert_eq!(body(text), "# Heading\nBody");
        let nested = "---\nname: x\nmetadata:\n  agent:\n    tags: [Design, \"ui\"]\n---\nb";
        assert_eq!(tags(nested), vec!["design", "ui"]);
        assert_eq!(frontmatter("---\ndescription: \"quoted: yes\"\nlist: [a, b]\n---\n")["description"], "quoted: yes");
        assert_eq!(slug("  Hello, World!! "), "hello-world");
        assert_eq!(slug("!!!"), "skill");
    }

    #[test]
    fn bundled_skills_load_from_the_tensile_folder() {
        let a = all();
        assert!(a.len() >= 80, "{}", a.len());
        let slop = a.iter().find(|s| s.folder == "anti-slop-web-design").expect("anti-slop-web-design");
        assert_eq!(slop.origin, SkillOrigin::Core);
        assert!(slop.path.starts_with(&root().to_string_lossy().to_string()));
        assert_eq!(slop.group.as_deref(), Some("creative"));
        assert_eq!(slop.relative_path.as_deref(), Some("creative/anti-slop-web-design"));
        assert!(slop.files.contains(&"SKILL.md".to_string()));
        let idx = index(&a, &BTreeSet::new(), true);
        assert!(idx.starts_with("<available_skills>\n") && idx.ends_with("</available_skills>"));
        assert!(idx.contains("  creative:\n") && idx.contains("    - anti-slop-web-design: "));
        assert!(idx.contains("  [creative/anti-slop-web-design]"));
        assert!(!index(&a, &BTreeSet::new(), false).contains("[creative/anti-slop-web-design]"));
        assert!(!index(&a, &set(&[slop.id()]), false).contains("anti-slop-web-design:"), "disabled skills are hidden");
        assert!(find("Anti-Slop-Web-Design", Some(&a)).is_some());
        assert!(view("anti-slop-web-design", None).unwrap().starts_with("skill: anti-slop-web-design\nfolder: "));
    }

    // SkillCategoryTests
    #[test]
    fn bundled_skills_land_in_their_job() {
        let a = all();
        let cat = |f: &str| a.iter().find(|s| s.folder == f).map(SkillCategory::of);
        assert_eq!(cat("anti-slop-web-design"), Some(SkillCategory::Frontend));
        assert_eq!(cat("systematic-debugging"), Some(SkillCategory::Bugfix));
        assert_eq!(cat("test-driven-development"), Some(SkillCategory::Testing));
        for old in ["design-direction", "design-anti-slop", "security-baseline", "docs-handoff"] {
            assert!(cat(old).is_none(), "{old} was replaced by the bundled skill set");
        }
    }

    #[test]
    fn untagged_skills_classified_from_name_and_description() {
        use SkillCategory::*;
        let c = |n: &str, d: &str| SkillCategory::classify(None, &[], n, d);
        assert_eq!(c("systematic-debugging", "Use when encountering any bug, test failure, or unexpected behavior"), Bugfix);
        assert_eq!(c("playwright-skill", "Browser automation for end-to-end tests"), Testing);
        assert_eq!(c("security-audit", "Multi-phase security audit with verified findings"), Security);
        assert_eq!(c("core-web-vitals", "Improve LCP, INP and CLS performance"), Production);
        assert_eq!(c("taste-skill", "Art direction and design for landing pages"), Frontend);
        assert_eq!(c("something", "Totally unrelated words"), General);
        assert_eq!(SkillCategory::classify(Some("security"), &[], "x", "a frontend design guide"), Security);
    }

    #[test]
    fn prompts_map_to_task_categories() {
        let t = SkillCategory::task_category_for_prompt;
        assert_eq!(t("Fix the login redirect loop"), "bugfix");
        assert_eq!(t("Make the landing page hero look premium"), "frontend");
        assert_eq!(t("Add rate limiting to the API endpoints"), "backend");
        assert_eq!(t("Write Playwright tests for checkout"), "testing");
        assert_eq!(t("Audit the app for security vulnerabilities"), "security");
    }

    #[test]
    fn guidance_uses_category_for_untagged_skills_and_points_to_long_ones() {
        let dir = crate::paths::testenv::tmp("sk");
        let make = |folder: &str, desc: &str, body: &str| -> Skill {
            let f = dir.join(folder);
            std::fs::create_dir_all(&f).unwrap();
            std::fs::write(f.join("SKILL.md"), format!("---\nname: {folder}\ndescription: {desc}\n---\n{body}\n")).unwrap();
            load_skill(&f, SkillOrigin::Installed, None).unwrap()
        };
        let debug = make("systematic-debugging", "Use when encountering any bug or test failure", "Find the root cause.");
        let big = make("bug-hunt-handbook", "Huge guide to hunting bugs", &"x".repeat(30_000));
        let css = make("css-tricks", "Frontend layout recipes", "Use grid.");
        let none = BTreeSet::new();
        let g = guidance(&[debug.clone(), big.clone(), css], &none, Some("bugfix"), "Fix the crash on save", 28_000, true, 8, &[]);
        assert!(g.used.contains(&"systematic-debugging".to_string()));
        assert!(g.used.contains(&"bug-hunt-handbook".to_string()));
        assert!(!g.used.contains(&"css-tricks".to_string()));
        assert!(g.text.contains(&format!("path=\"{}/SKILL.md\"", big.path)), "long skill becomes a pointer");
        let chat = guidance(&[debug, big], &none, Some("bugfix"), "fix", 28_000, false, 8, &[]);
        assert_eq!(chat.used, vec!["systematic-debugging"], "chat models can't follow pointers");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn mentioned_skill_is_inlined_with_its_folder() {
        let a = all();
        let slop = a.iter().find(|s| s.folder == "anti-slop-web-design").unwrap().clone();
        let g = guidance(&a, &BTreeSet::new(), None, "", 28_000, true, 0, std::slice::from_ref(&slop));
        assert_eq!(g.used, vec![slop.name.clone()]);
        assert!(g.text.contains(&format!("folder=\"{}\"", slop.path)) || g.text.contains(&format!("path=\"{}/SKILL.md\"", slop.path)),
                "agents that read files learn where the skill lives");
    }

    #[test]
    fn bundled_skills_are_seeded_and_free_of_the_old_agent_name() {
        let skills = crate::paths::resource("Skills").expect("bundled Skills");
        assert!(top_level_skill_folders(&skills, 4).len() >= 80);
        let old = format!("her{}", "mes");
        for e in walkdir::WalkDir::new(&skills).into_iter().flatten() {
            let ext = e.path().extension().map(|x| x.to_string_lossy().to_string()).unwrap_or_default();
            if !["md", "py", "txt", "json", "yaml", "sh"].contains(&ext.as_str()) { continue; }
            let text = std::fs::read_to_string(e.path()).unwrap_or_default();
            assert!(!text.to_lowercase().contains(&old), "{}", e.path().display());
        }
    }

    // SkillMentionTests
    #[test]
    fn mentions_resolve_skills_and_categories() {
        let a = all();
        let r = parse_mentions("Redo the hero @anti-slop-web-design and use @Frontend plus @bug-fixing. Mail me@site.com @nope", &a);
        assert_eq!(r.skills.iter().map(|s| s.folder.as_str()).collect::<Vec<_>>(), vec!["anti-slop-web-design"]);
        assert_eq!(r.categories, vec![SkillCategory::Frontend, SkillCategory::Bugfix]);
        assert_eq!(r.unknown, vec!["nope"], "e-mail addresses are not mentions");
        let forced = forced_skills(&r, &a, &BTreeSet::new());
        assert_eq!(forced.first().map(|s| s.folder.as_str()), Some("anti-slop-web-design"));
        assert!(forced.iter().any(|s| s.folder == "systematic-debugging"), "a category brings every skill in it");
    }

    #[test]
    fn mentioned_skills_go_in_even_when_off() {
        let a = all();
        let tdd = a.iter().find(|s| s.folder == "test-driven-development").unwrap();
        let off = set(&[tdd.id()]);
        let r = parse_mentions("Fix the header @test-driven-development", &a);
        let forced = forced_skills(&r, &a, &off);
        let g = guidance(&a, &off, None, "Fix the header", 28_000, true, 0, &forced);
        assert_eq!(g.used, vec![tdd.name.clone()]);
    }

    #[test]
    fn mentions_do_not_trigger_automatic_matching() {
        assert_eq!(stripped("Fix the API timeout @anti-slop-web-design").trim(), "Fix the API timeout");
        assert!(!SkillCategory::mentions_ui(&stripped("Fix the API timeout @anti-slop-web-design")));
        assert!(SkillCategory::mentions_ui("fix the bug on the pricing page"));
    }

    #[test]
    fn typing_helpers() {
        let a = all();
        assert_eq!(trailing_partial("Build it @fro").as_deref(), Some("fro"));
        assert_eq!(trailing_partial("mail me@site"), None);
        assert_eq!(trailing_partial("@frontend done"), None);
        assert_eq!(complete("Build it @fro", "@frontend"), "Build it @frontend ");
        assert_eq!(insert("@frontend", "x @frontend "), "x @frontend ", "no duplicates");
        assert!(suggestions_for("anti", &a, 8).iter().any(|s| s.token == "@anti-slop-web-design"));
        assert!(suggestions_for("front", &a, 8).first().map(|s| s.is_category).unwrap_or(false));
        assert!(!suggestions("Build it @fro", &a).is_empty());
        assert!(suggestions("Build it", &a).is_empty());
    }

    /// A skill folder zipped up (what the Mac app's drag-and-drop / "Add skill…" picker ultimately hands to
    /// `install_from` after unzipping) installs exactly like a plain folder would.
    #[test]
    fn install_from_a_zip_extracted_folder() {
        let _g = crate::paths::testenv::LOCK.lock();
        crate::paths::testenv::home();
        let src = crate::paths::testenv::tmp("zip-src");
        let skill_dir = src.join("my-cool-skill");
        std::fs::create_dir_all(&skill_dir).unwrap();
        std::fs::write(skill_dir.join("SKILL.md"), "---\nname: my-cool-skill\ndescription: zip test\n---\nBody.").unwrap();
        let zip = crate::paths::testenv::tmp("zip-out").join("my-cool-skill.zip");
        std::fs::create_dir_all(zip.parent().unwrap()).unwrap();
        let ok = std::process::Command::new("/usr/bin/zip").arg("-qr").arg(&zip).arg("my-cool-skill")
            .current_dir(&src).status().unwrap().success();
        assert!(ok, "zip must succeed");
        let extracted = crate::paths::testenv::tmp("zip-extracted");
        std::fs::create_dir_all(&extracted).unwrap();
        let unzipped = std::process::Command::new("/usr/bin/unzip").arg("-qq").arg(&zip).arg("-d").arg(&extracted)
            .status().unwrap().success();
        assert!(unzipped, "unzip must succeed");
        assert!(extracted.join("my-cool-skill/SKILL.md").is_file(), "unzip preserved the folder structure");
        let names = install_from(&extracted, Some("my-cool-skill")).unwrap();
        assert_eq!(names, vec!["my-cool-skill".to_string()]);
        let installed = find("my-cool-skill", None).expect("installed and discoverable");
        assert_eq!(installed.description, "zip test");
        std::fs::remove_dir_all(&installed.path).ok();
    }

    #[test]
    fn skill_manage_round_trip_and_symlinks() {
        let _g = crate::paths::testenv::LOCK.lock();
        all();
        let name = format!("tmp-skill-{}", uuid::Uuid::new_v4().simple());
        let op = |action: &str| ManageOp { action: action.into(), name: name.clone(), ..Default::default() };
        let mut create = op("create");
        create.content = Some(format!("---\nname: {name}\ndescription: test\n---\nStep one."));
        create.category = Some("Testing Things".into());
        assert!(manage(&[create]).unwrap().starts_with("created testing-things/"));
        let mut patch = op("patch");
        patch.old_string = Some("Step one.".into());
        patch.new_string = Some("Step two.".into());
        let mut bad = op("write_file");
        bad.file_path = Some("notes.md".into());
        bad.file_content = Some("x".into());
        assert!(manage(&[patch.clone(), bad]).is_err());
        let s = find(&name, None).unwrap();
        assert!(std::fs::read_to_string(Path::new(&s.path).join("SKILL.md")).unwrap().contains("Step one."), "rolled back");
        manage(&[patch]).unwrap();
        assert!(view(&name, None).unwrap().contains("Step two."));
        // A symlinked references folder pointing out of the skill is refused.
        let outside = crate::paths::testenv::tmp("outside");
        std::os::unix::fs::symlink(&outside, Path::new(&s.path).join("references")).unwrap();
        let mut w = op("write_file");
        w.file_path = Some("references/x.md".into());
        w.file_content = Some("pwned".into());
        assert!(manage(&[w]).is_err());
        assert!(!outside.join("x.md").exists());
        std::fs::remove_dir_all(Path::new(&s.path).parent().unwrap()).unwrap();
    }
}
