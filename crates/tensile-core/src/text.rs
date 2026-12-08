//! Small text helpers: run titles, `Needs input:` questions, task size. Port of ModelAdvisor.swift (RunTitle,
//! TaskSize) and NeedsInput in TaskPrompt.swift.
use once_cell::sync::Lazy;
use regex::Regex;
use std::collections::HashSet;

/// The question from a `Needs input: …` line in the agent's report (the last one wins), or None.
pub fn needs_input_question(answer: &str) -> Option<String> {
    let mut found = None;
    for raw in answer.split('\n') {
        let mut line = raw.trim();
        while let Some(f) = line.chars().next() {
            if "*_>`-".contains(f) { line = line[f.len_utf8()..].trim(); } else { break; }
        }
        if !line.to_lowercase().starts_with("needs input") { continue; }
        let Some(colon) = line.find(':') else { continue };
        let q = line[colon + 1..].trim().trim_end_matches(['*', '_', '`']).trim_start_matches(['*', '_', '`']).trim();
        if !q.is_empty() { found = Some(q.to_string()); }
    }
    found
}

static SENTENCE_END: Lazy<Regex> = Lazy::new(|| Regex::new(r"[.!?](\s|$)").unwrap());
static FILLERS: Lazy<Vec<Regex>> = Lazy::new(|| {
    [r"^(hey|hi|hello|ok|okay|so|now|also|please|kindly)[,!]?\s+",
     r"^(can|could|would|will) you( please)?\s+",
     r"^(i|we) (want|need|would like|'d like|have|had)( you)? to\s+",
     r"^(i|we) (want|need)\s+",
     r"^(help me|let'?s|let us|go ahead and|try to|make sure to)\s+",
     r"^(this|the) (folder|repo|repository|project|codebase|app) (has|contains|is)( the)?( code for)?\s+",
     r"^(there is|there's) (a|an)\s+",
     r"^please\s+"].iter().map(|p| Regex::new(&format!("(?i){p}")).unwrap()).collect()
});

/// A short title (3-7 words) for a prompt, like a chat title: filler and the trailing explanation removed.
pub fn run_title(prompt: &str) -> String { run_title_max(prompt, 7) }

pub fn run_title_max(prompt: &str, max_words: usize) -> String {
    let mut s = prompt.trim().to_string();
    if let Some(first) = s.split(['\n', '\r']).find(|l| !l.is_empty()) { s = first.to_string(); }
    if let Some(m) = SENTENCE_END.find(&s) {
        if s[..m.start()].chars().count() >= 12 { s.truncate(m.start()); }
    }
    let mut changed = true;
    while changed {
        changed = false;
        for f in FILLERS.iter() {
            if let Some(m) = f.find(&s) {
                if m.end() > m.start() { s.replace_range(m.start()..m.end(), ""); changed = true; }
            }
        }
    }
    let mut words: Vec<String> = s.split(' ').filter(|w| !w.is_empty()).map(String::from).collect();
    const CUT: [&str; 8] = ["which", "that", "so", "because", "where", "while", "but", "and"];
    if let Some(cut) = (3..words.len()).find(|&i| CUT.contains(&words[i].to_lowercase().as_str()) || words[i - 1].ends_with(',')) {
        words.truncate(cut);
    }
    words.truncate(max_words);
    const TAIL: [&str; 14] = ["a", "an", "the", "and", "or", "of", "to", "for", "with", "in", "on", "by", "my", "our"];
    while words.last().map(|w| TAIL.contains(&w.to_lowercase().as_str())).unwrap_or(false) { words.pop(); }
    let mut title = words.join(" ").trim_matches([' ', ',', ';', ':', '-']).to_string();
    let lower = title.to_lowercase();
    if ["a ", "an ", "the "].iter().any(|p| lower.starts_with(p)) && words.len() > 2 {
        title = title.split_once(' ').map(|x| x.1.to_string()).unwrap_or(title);
    }
    let mut chars = title.chars();
    match chars.next() {
        None => prompt.chars().take(40).collect(),
        Some(f) => f.to_uppercase().collect::<String>() + chars.as_str(),
    }
}

/// `Title: ...` line an agent was asked to put in its final report. The last one outside code blocks wins, so a
/// `title:` key in a YAML or JS snippet the agent quoted never becomes the chat's name.
pub fn title_from_answer(answer: &str) -> Option<String> {
    let mut in_fence = false;
    let mut found = None;
    for line in answer.split(['\n', '\r']).filter(|l| !l.is_empty()) {
        let raw = line.trim();
        if raw.starts_with("```") || raw.starts_with("~~~") { in_fence = !in_fence; continue; }
        if in_fence { continue; }
        let t = raw.trim_matches(['*', '#', '_', ' ', '>']);
        if !t.to_lowercase().starts_with("title:") { continue; }
        let v = t["title:".len()..].trim_matches([' ', '*', '_', '"', '\'', '`', '.']);
        let n = v.split(' ').filter(|w| !w.is_empty()).count();
        if (1..=10).contains(&n) && v.chars().count() <= 70 { found = Some(v.to_string()); }
    }
    found
}

/// The report without the `Title:` line (leading or trailing) the agent added for the chat's name.
pub fn without_title_line(answer: &str) -> String {
    let t = answer.trim();
    let is_title = |l: &str| { let x = l.trim().trim_matches(['*', '#', '_', ' ', '>']).to_lowercase(); x.starts_with("title:") };
    let mut lines: Vec<&str> = t.lines().collect();
    if lines.first().is_some_and(|l| is_title(l)) { lines.remove(0); }
    while lines.last().is_some_and(|l| l.trim().is_empty()) { lines.pop(); }
    if lines.last().is_some_and(|l| is_title(l)) { lines.pop(); }
    lines.join("\n").trim().to_string()
}

/// 64-bit FNV-1a: a stable, dependency-free content hash (cache keys, bundled-skill fingerprints).
pub fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in bytes { h ^= *b as u64; h = h.wrapping_mul(0x100000001b3); }
    h
}

/// How big a task is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TaskSize { Small, Medium, Large }

impl TaskSize {
    pub fn raw(self) -> &'static str { match self { TaskSize::Small => "small", TaskSize::Medium => "medium", TaskSize::Large => "large" } }
    pub fn title(self) -> &'static str { match self { TaskSize::Small => "Small", TaskSize::Medium => "Medium", TaskSize::Large => "Large" } }

    /// From a free-form prompt: short, contained edits are small; building, redesigning or touching the whole
    /// project is large.
    pub fn from_prompt(prompt: &str) -> TaskSize {
        let p = prompt.to_lowercase();
        let words: Vec<&str> = p.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
        let set: HashSet<&str> = words.iter().copied().collect();
        const BIG: [&str; 27] = ["build", "implement", "redesign", "architecture", "migrate", "migration", "rewrite", "app", "application",
            "system", "platform", "entire", "whole", "full", "authentication", "auth", "payments", "dashboard", "backend", "database", "deploy",
            "refactor", "scaffold", "website", "integrate", "integration", "audit"];
        const SMALL: [&str; 33] = ["typo", "typos", "rename", "comment", "comments", "tweak", "minor", "small", "quick", "color", "colour",
            "label", "text", "copy", "wording", "spacing", "padding", "margin", "bump", "lint", "log", "docstring", "readme", "title", "icon",
            "button", "link", "font", "one", "single", "change", "update", "remove"];
        let big_set: HashSet<&str> = BIG.iter().copied().collect();
        let small_set: HashSet<&str> = SMALL.iter().copied().collect();
        let big = set.intersection(&big_set).count();
        let small = set.intersection(&small_set).count();
        if words.len() > 70 || big >= 2 { return TaskSize::Large; }
        if big == 1 { return if words.len() > 30 { TaskSize::Large } else { TaskSize::Medium }; }
        if small > 0 && words.len() <= 30 { return TaskSize::Small; }
        if words.len() <= 12 { TaskSize::Small } else { TaskSize::Medium }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn needs_input() {
        assert_eq!(needs_input_question("Title: Hero\nI stopped.\n\nNeeds input: Should the hero use the brass photo or the drawing?").as_deref(),
                   Some("Should the hero use the brass photo or the drawing?"));
        assert_eq!(needs_input_question("**Needs input:** Which port?").as_deref(), Some("Which port?"));
        assert_eq!(needs_input_question("All done. Nothing needs input from you."), None);
        assert_eq!(needs_input_question("Needs input:"), None);
    }

    #[test]
    fn short_titles_from_prompts() {
        assert_eq!(run_title("We have to develop a system which can clone and pack the learnt skills of any AI agents like claude into a package"), "Develop a system");
        assert_eq!(run_title("This folder has the code for a system that tests the benchmark of any AI model. Rearrange the UI and make it look user friendly"),
                   "System that tests the benchmark");
        assert_eq!(run_title("Can you please fix the login redirect loop?"), "Fix the login redirect loop");
        assert_eq!(run_title("Add a dark mode toggle and remember the choice"), "Add a dark mode toggle");
        assert_eq!(run_title("hey, rename the header component"), "Rename the header component");
        for t in [run_title("x"), run_title("A habit tracker with 30-day streaks that works well on a phone")] {
            assert!(t.split(' ').count() <= 7);
            assert!(!t.is_empty());
        }
    }

    #[test]
    fn titles_from_answers() {
        assert_eq!(title_from_answer("Title: Dark mode toggle with saved choice\n\nChanged files: ...").as_deref(), Some("Dark mode toggle with saved choice"));
        assert_eq!(title_from_answer("Done.\n**Title:** Fixed login loop\n").as_deref(), Some("Fixed login loop"));
        assert_eq!(title_from_answer("No title line here"), None);
        // A `title:` key inside a code block is never the chat's title; the report's own line wins.
        let a = "Added the page.\n```yaml\ntitle: Home\n```\nTitle: Blog front matter\n";
        assert_eq!(title_from_answer(a).as_deref(), Some("Blog front matter"));
        assert_eq!(title_from_answer("```js\nconst x = { title: 'Hi' }\n```"), None);
        assert_eq!(title_from_answer("Title: First draft\nmore\nTitle: Final name").as_deref(), Some("Final name"));
        assert_eq!(without_title_line("Title: Hero\nDone."), "Done.");
        assert_eq!(without_title_line("Done.\n\n**Title:** Hero fix\n"), "Done.");
        assert_eq!(without_title_line("Only text"), "Only text");
    }

    #[test]
    fn task_size_from_prompt() {
        assert_eq!(TaskSize::from_prompt("Fix the typo in the footer"), TaskSize::Small);
        assert_eq!(TaskSize::from_prompt("Change the button colour to green"), TaskSize::Small);
        assert_eq!(TaskSize::from_prompt("Build a habit tracker app with auth and a dashboard"), TaskSize::Large);
        assert_eq!(TaskSize::from_prompt("Implement a settings page"), TaskSize::Medium);
    }
}
