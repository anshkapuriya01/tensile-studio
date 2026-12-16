//! Attachments: kind detection, staging into <ws>/.tensile/attachments, prompt section, text extraction
//! (textutil for docs, unzip+XML for xlsx/pptx, pdftotext / PDFKit via JXA / mdls for PDF, plain text),
//! image parts for chat models (sips → JPEG, ffmpeg video frames at 2 fps). Port of Attachments.swift.
use crate::model::{Attachment, AttachmentKind, ImagePart};
use once_cell::sync::Lazy;
use regex::Regex;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

impl AttachmentKind {
    pub const ALL: [AttachmentKind; 9] = [
        AttachmentKind::Image, AttachmentKind::Video, AttachmentKind::Audio, AttachmentKind::Pdf, AttachmentKind::Document,
        AttachmentKind::Spreadsheet, AttachmentKind::Presentation, AttachmentKind::Text, AttachmentKind::Other,
    ];
    pub fn title(self) -> &'static str {
        match self {
            AttachmentKind::Image => "image",
            AttachmentKind::Video => "video",
            AttachmentKind::Audio => "audio",
            AttachmentKind::Pdf => "PDF",
            AttachmentKind::Document => "document",
            AttachmentKind::Spreadsheet => "spreadsheet",
            AttachmentKind::Presentation => "presentation",
            AttachmentKind::Text => "text",
            AttachmentKind::Other => "file",
        }
    }
}

fn ext_of(p: &Path) -> String { p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default() }

/// Kind for a lowercase file extension.
pub fn kind_for_extension(ext: &str) -> AttachmentKind {
    use AttachmentKind::*;
    match ext {
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "heic" | "heif" | "tiff" | "tif" | "bmp" => Image,
        "mp4" | "mov" | "m4v" | "webm" | "mkv" | "avi" => Video,
        e if AUDIO_EXTENSIONS.contains(&e) => Audio,
        "pdf" => Pdf,
        "doc" | "docx" | "rtf" | "odt" | "pages" => Document,
        "xls" | "xlsx" | "csv" | "tsv" | "numbers" | "ods" => Spreadsheet,
        "ppt" | "pptx" | "key" | "odp" => Presentation,
        "epub" => Document,
        e if TEXT_EXTENSIONS.contains(&e) => Text,
        _ => Other,
    }
}

/// Text, markup, data and source-code files (read as text).
pub const TEXT_EXTENSIONS: &[&str] = &[
    "txt", "md", "markdown", "json", "jsonl", "ndjson", "yaml", "yml", "xml", "html", "htm", "log", "rst", "adoc", "tex", "bib", "org",
    "ipynb", "svg", "ics", "vtt", "srt", "diff", "patch", "toml", "ini", "cfg", "conf", "properties", "plist", "sql", "graphql", "gql",
    "proto", "prisma", "css", "scss", "sass", "less", "js", "jsx", "mjs", "cjs", "ts", "tsx", "mts", "cts", "vue", "svelte", "astro",
    "rs", "py", "pyi", "rb", "php", "go", "java", "kt", "kts", "scala", "swift", "m", "mm", "c", "h", "cc", "cpp", "cxx", "hpp", "cs",
    "dart", "lua", "r", "jl", "ex", "exs", "erl", "hs", "ml", "clj", "zig", "nim", "sh", "bash", "zsh", "fish", "ps1", "tf", "hcl",
    "gradle", "cmake", "mk", "dockerfile", "vim",
];

/// Audio formats (played in the app, transcribed for agents).
pub const AUDIO_EXTENSIONS: &[&str] = &["mp3", "wav", "m4a", "aac", "flac", "ogg", "oga", "opus", "aiff", "aif", "caf", "wma", "amr"];

/// Every extension Tensile accepts as an attachment (picker, drag and drop, paste).
pub const ALLOWED_EXTENSIONS: &[&str] = &[
    "png", "jpg", "jpeg", "gif", "webp", "heic", "heif", "tiff", "tif", "bmp", "mp4", "mov", "m4v", "webm", "mkv", "avi",
    "mp3", "wav", "m4a", "aac", "flac", "ogg", "oga", "opus", "aiff", "aif", "caf", "wma", "amr",
    "pdf", "doc", "docx", "rtf", "odt", "pages", "epub", "xls", "xlsx", "csv", "tsv", "numbers", "ods", "ppt", "pptx", "key", "odp",
    "txt", "md", "markdown", "json", "jsonl", "ndjson", "yaml", "yml", "xml", "html", "htm", "log", "rst", "adoc", "tex", "bib", "org",
    "ipynb", "svg", "ics", "vtt", "srt", "diff", "patch", "toml", "ini", "cfg", "conf", "properties", "plist", "sql", "graphql", "gql",
    "proto", "prisma", "css", "scss", "sass", "less", "js", "jsx", "mjs", "cjs", "ts", "tsx", "mts", "cts", "vue", "svelte", "astro",
    "rs", "py", "pyi", "rb", "php", "go", "java", "kt", "kts", "scala", "swift", "m", "mm", "c", "h", "cc", "cpp", "cxx", "hpp", "cs",
    "dart", "lua", "r", "jl", "ex", "exs", "erl", "hs", "ml", "clj", "zig", "nim", "sh", "bash", "zsh", "fish", "ps1", "tf", "hcl",
    "gradle", "cmake", "mk", "dockerfile", "vim",
];

/// Archive, compression, disk-image and package formats. They are never accepted: an agent would have to unpack
/// unknown contents, and packages can carry executables.
pub const BLOCKED_EXTENSIONS: &[&str] = &[
    "zip", "zipx", "tar", "gz", "tgz", "gzip", "bz2", "bz", "tbz", "tbz2", "xz", "txz", "lz", "lzma", "tlz", "lz4", "lzo", "zst", "tzst",
    "z", "7z", "s7z", "rar", "cab", "arj", "lzh", "lha", "ace", "cpio", "shar", "sit", "sitx", "pea", "zpaq", "br", "sz", "wim",
    "iso", "img", "dmg", "sparseimage", "sparsebundle", "vhd", "vhdx", "vmdk", "qcow2",
    "pkg", "mpkg", "deb", "rpm", "apk", "aab", "xapk", "ipa", "app", "exe", "msi", "msix", "appx", "appxbundle", "snap", "flatpak",
    "appimage", "jar", "war", "ear", "aar", "whl", "egg", "gem", "nupkg", "crx", "xpi", "vsix", "unitypackage", "asar", "pak", "obb",
];

/// Office and e-book formats that are ZIP containers inside but are documents, not archives.
const ZIP_DOCUMENTS: &[&str] = &["docx", "xlsx", "pptx", "odt", "ods", "odp", "pages", "numbers", "key", "epub"];

/// macOS document bundles (folders that open as one document).
const BUNDLE_DOCUMENTS: &[&str] = &["pages", "numbers", "key"];

/// True when the first bytes are a known archive or compression signature.
pub fn looks_like_archive(head: &[u8]) -> bool {
    let starts = |sig: &[u8]| head.len() >= sig.len() && &head[..sig.len()] == sig;
    let bzip2 = head.len() >= 10 && &head[..3] == b"BZh" && head[3].is_ascii_digit() && head[4..10] == [0x31, 0x41, 0x59, 0x26, 0x53, 0x59];
    starts(b"PK\x03\x04") || starts(b"PK\x05\x06") || starts(b"PK\x07\x08")          // zip (and jar, apk, whl…)
        || starts(&[0x1F, 0x8B, 0x08])                                                // gzip
        || bzip2                                                                      // bzip2
        || starts(&[0xFD, b'7', b'z', b'X', b'Z', 0x00])                              // xz
        || starts(&[b'7', b'z', 0xBC, 0xAF, 0x27, 0x1C])                              // 7z
        || starts(b"Rar!\x1A\x07")                                                    // rar
        || starts(&[0x28, 0xB5, 0x2F, 0xFD])                                          // zstd
        || starts(b"MSCF\0\0\0\0")                                                    // cab
        || starts(b"xar!")                                                            // xar (.pkg)
        || starts(b"!<arch>\n")                                                       // ar (.deb)
        || starts(&[0xED, 0xAB, 0xEE, 0xDB])                                          // rpm
        || starts(&[0xCF, 0xFA, 0xED, 0xFE]) || starts(&[0xCA, 0xFE, 0xBA, 0xBE])     // Mach-O
        || (head.len() >= 262 && &head[257..262] == b"ustar")                         // tar
}

/// Whether a file may be attached. Archives, packages, disk images, executables, folders and unknown binary
/// formats are refused with a sentence saying why (shown to the user as is).
pub fn check(p: &Path) -> Result<(), String> {
    let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| p.display().to_string());
    let ext = ext_of(p);
    // .tar.gz, .pkg.tar.zst and friends end in a blocked extension too.
    if BLOCKED_EXTENSIONS.contains(&ext.as_str()) {
        return Err(format!("{name}: archives, packages and disk images can't be attached. Unpack it and attach the files you need."));
    }
    let meta = std::fs::metadata(p).map_err(|_| format!("{name}: the file can't be read."))?;
    if meta.is_dir() {
        if BUNDLE_DOCUMENTS.contains(&ext.as_str()) { return Ok(()); }
        return Err(format!("{name}: folders can't be attached. Attach the files inside it."));
    }
    let mut head = vec![0u8; 8192];
    let n = std::fs::File::open(p).and_then(|mut f| { use std::io::Read; f.read(&mut head) }).unwrap_or(0);
    head.truncate(n);
    if ext.is_empty() {
        // Extension-less files (Makefile, Dockerfile, LICENSE) are fine when they are text.
        if looks_like_archive(&head) || head.contains(&0) { return Err(format!("{name}: only text files can be attached without an extension.")); }
        return Ok(());
    }
    if !ALLOWED_EXTENSIONS.contains(&ext.as_str()) {
        return Err(format!("{name}: .{ext} files aren't supported. Attach images, videos, audio, PDFs, documents, spreadsheets, presentations, text or code."));
    }
    if !ZIP_DOCUMENTS.contains(&ext.as_str()) && looks_like_archive(&head) {
        return Err(format!("{name}: this is a compressed archive with a .{ext} name, so it can't be attached."));
    }
    Ok(())
}

pub fn kind(p: &Path) -> AttachmentKind { kind_for_extension(&ext_of(p)) }

pub fn folder(ws: &Path) -> PathBuf { ws.join(".tensile").join("attachments") }

/// Copies files into `<workspace>/.tensile/attachments/<stamp>/` (git-ignored), keeping their names. Archives and
/// other refused types (see `check`) fail the whole call. A document MarkItDown already converted gets its Markdown
/// next to it as `<name>.md`.
pub fn stage(files: &[PathBuf], ws: &Path) -> anyhow::Result<Vec<Attachment>> {
    if files.is_empty() { return Ok(vec![]); }
    for f in files { check(f).map_err(|e| anyhow::anyhow!(e))?; }
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S").to_string();
    let short: String = uuid::Uuid::new_v4().simple().to_string().chars().take(4).collect();
    let dir = folder(ws).join(format!("{stamp}-{short}"));
    std::fs::create_dir_all(&dir)?;
    let mut used = std::collections::HashSet::new();
    let mut out = Vec::new();
    for src in files {
        let mut name = src.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "file".into());
        let stem = src.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let ext = src.extension().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let mut n = 2;
        while used.contains(&name.to_lowercase()) {
            name = format!("{stem}-{n}{}", if ext.is_empty() { String::new() } else { format!(".{ext}") });
            n += 1;
        }
        used.insert(name.to_lowercase());
        let dst = dir.join(&name);
        if dst.exists() { anyhow::bail!("{} already exists", dst.display()); }
        if src.is_dir() { copy_dir(src, &dst)?; } else { std::fs::copy(src, &dst)?; }
        if let Some(md) = crate::markdown::cached(src) { let _ = std::fs::copy(md, markdown_path(&dst.to_string_lossy())); }
        if let Some(t) = crate::transcribe::cached_file(src) { let _ = std::fs::copy(t, crate::transcribe::transcript_path(&dst)); }
        let size = std::fs::metadata(&dst).map(|m| m.len() as i64).unwrap_or(0);
        out.push(Attachment { name, path: dst.to_string_lossy().into_owned(), kind: kind(src), bytes: size });
    }
    Ok(out)
}

/// Where the Markdown version of a staged attachment lives (`report.pdf` → `report.pdf.md`).
pub fn markdown_path(attachment_path: &str) -> PathBuf { PathBuf::from(format!("{attachment_path}.md")) }

/// The Markdown MarkItDown made for a staged attachment, if any.
pub fn markdown_for(a: &Attachment) -> Option<PathBuf> { Some(markdown_path(&a.path)).filter(|p| p.is_file()) }

/// Bundles like .pages/.key/.numbers can be directories.
fn copy_dir(src: &Path, dst: &Path) -> anyhow::Result<()> {
    std::fs::create_dir_all(dst)?;
    for e in std::fs::read_dir(src)? {
        let e = e?;
        let to = dst.join(e.file_name());
        if e.file_type()?.is_dir() { copy_dir(&e.path(), &to)?; } else { std::fs::copy(e.path(), to)?; }
    }
    Ok(())
}

/// Shell commands an agent CLI may run without asking, so it can open the attached file types.
pub fn agent_tools(atts: &[Attachment]) -> Vec<String> {
    if atts.is_empty() { return vec![]; }
    let mut t: Vec<String> = vec!["Read".into(), "Bash(mkdir:*)".into(), "Bash(ls:*)".into()];
    let has = |k: AttachmentKind| atts.iter().any(|a| a.kind == k);
    if has(AttachmentKind::Video) || has(AttachmentKind::Audio) {
        t.push("Bash(ffmpeg:*)".into());
        t.push("Bash(ffprobe:*)".into());
        t.push(format!("Bash({}:*)", crate::shell::which("ffmpeg").unwrap_or_else(|| "ffmpeg".into())));
    }
    if has(AttachmentKind::Audio) {
        t.push("Bash(afinfo:*)".into());
        for w in crate::transcribe::LOCAL_TOOLS { t.push(format!("Bash({w}:*)")); }
    }
    if has(AttachmentKind::Document) { t.push("Bash(textutil:*)".into()); }
    if has(AttachmentKind::Pdf) { t.push("Bash(pdftotext:*)".into()); }
    if has(AttachmentKind::Presentation) || has(AttachmentKind::Spreadsheet) {
        t.push("Bash(unzip:*)".into());
        t.push("Bash(python3:*)".into());
    }
    t
}

/// Video or audio length in seconds: ffprobe, else macOS `afinfo` (audio files only).
pub fn duration(path: &str) -> Option<f64> {
    if let Some(probe) = crate::shell::which("ffprobe") {
        let out = Command::new(probe)
            .args(["-v", "error", "-show_entries", "format=duration", "-of", "default=nw=1:nk=1", path])
            .stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?;
        if let Ok(d) = String::from_utf8_lossy(&out.stdout).trim().parse::<f64>() { return Some(d); }
    }
    let info = run_stdout("/usr/bin/afinfo", &[path])?;
    info.lines().find_map(|l| l.trim().strip_prefix("estimated duration:").and_then(|v| v.trim().trim_end_matches("sec").trim().parse().ok()))
}

fn q(s: &str) -> String { format!("\"{}\"", s.replace('"', "\\\"")) }

fn strip_ext(path: &str) -> String {
    match Path::new(path).extension() {
        Some(e) => path[..path.len() - e.len() - 1].to_string(),
        None => path.to_string(),
    }
}

/// The prompt section describing attachments. Agents that run commands are told how to open each type, including
/// extracting 2 frames per second from videos with ffmpeg; chat models get the text Tensile extracted, and images inline.
pub fn prompt_section(atts: &[Attachment], can_run_commands: bool, ws: &Path) -> String {
    use AttachmentKind::*;
    if atts.is_empty() { return String::new(); }
    let ffmpeg = crate::shell::which("ffmpeg").unwrap_or_else(|| "ffmpeg".into());
    let root = ws.to_string_lossy().into_owned();
    let rel = |p: &str| crate::workspace::relative(p, &root);
    let mut s = format!(
        "# Attachments\nThe user attached {} file{}. Use them: they are part of the request.\n",
        atts.len(), if atts.len() == 1 { "" } else { "s" }
    );
    let md_script = crate::home::script_path(crate::markdown::SCRIPT).to_string_lossy().to_string();
    for a in atts {
        let path = if can_run_commands { rel(&a.path) } else { a.name.clone() };
        if can_run_commands {
            if let Some(md) = markdown_for(a) {
                s += &format!("- {path} ({}): Tensile converted it to Markdown with MarkItDown: read {} (tables and headings kept); open the original only for what the Markdown lacks (images, layout).\n",
                              a.kind.title(), rel(&md.to_string_lossy()));
                continue;
            }
            if crate::markdown::convertible(Path::new(&a.path)) && crate::markdown::installed() {
                s += &format!("- {path} ({}): convert it to Markdown first with `python3 {md_script} {} -o {}` and read that.\n",
                              a.kind.title(), q(&path), q(&format!("{path}.md")));
                continue;
            }
        }
        match (a.kind, can_run_commands) {
            (Image, true) => s += &format!("- {path} (image): open the file and look at it before you start.\n"),
            (Video, true) => {
                let dur = duration(&a.path).map(|d| format!(", {d:.1} s")).unwrap_or_default();
                let frames = rel(&strip_ext(&a.path)) + "-frames";
                s += &format!(
                    "- {path} (video{dur}): you can't watch video directly, so extract 2 frames per second with ffmpeg and look at every frame in order:\n  mkdir -p {} && {ffmpeg} -hide_banner -loglevel error -i {} -vf fps=2 -q:v 3 {}\n  Frame N is at (N-1)/2 seconds. Describe what happens over time before acting on it.\n",
                    q(&frames), q(&path), q(&format!("{frames}/frame_%04d.jpg"))
                );
                if crate::transcribe::cached(Path::new(&a.path)).is_some() {
                    s += &format!("  What is said in it is transcribed in {}.\n", rel(&crate::transcribe::transcript_path(Path::new(&a.path)).to_string_lossy()));
                }
            }
            (Audio, true) => {
                let dur = duration(&a.path).map(|d| format!(", {d:.1} s")).unwrap_or_default();
                match crate::transcribe::cached(Path::new(&a.path)) {
                    Some(_) => s += &format!("- {path} (audio{dur}): you can't listen to audio, so Tensile transcribed it: read {} (the transcript). Open the audio only for what the words don't tell you (use `ffprobe` for format details).\n",
                                             rel(&crate::transcribe::transcript_path(Path::new(&a.path)).to_string_lossy())),
                    None => s += &format!("- {path} (audio{dur}): you can't listen to audio directly. Transcribe it first with a speech-to-text tool you have ({}, or the OpenAI or Groq transcription API when OPENAI_API_KEY or GROQ_API_KEY is set), save the text next to it as {} and work from the transcript. `ffprobe` tells you the format and length.\n",
                                          crate::transcribe::LOCAL_TOOLS.join(", "), q(&format!("{path}.transcript.txt"))),
                }
            }
            (Pdf, true) => s += &format!("- {path} (PDF): read it (your file reader opens PDFs; otherwise `pdftotext` or Python).\n"),
            (Document, true) => s += &format!("- {path} (document): convert to text with `textutil -convert txt -stdout {}` and read it.\n", q(&path)),
            (Spreadsheet, true) => s += &format!("- {path} (spreadsheet): read every sheet, e.g. with Python (openpyxl or pandas); CSV can be read as text.\n"),
            (Presentation, true) => s += &format!("- {path} (presentation): extract the text of every slide, e.g. with python-pptx or `unzip -p {} 'ppt/slides/slide*.xml'`.\n", q(&path)),
            (_, true) => s += &format!("- {path} ({}): read it.\n", a.kind.title()),
            (Image, false) => s += &format!("- {} (image): included with this message.\n", a.name),
            (Audio, false) => match crate::transcribe::cached(Path::new(&a.path)) {
                Some(t) => s += &format!("- {} (audio), its transcript:\n<attachment name=\"{}\">\n{}\n</attachment>\n", a.name, a.name, cut_chars(&t, 30_000)),
                None => s += &format!("- {} (audio): Tensile could not transcribe it (no speech-to-text tool or key). Say so if the request depends on what it says.\n", a.name),
            },
            (Video, false) => {
                s += &format!("- {} (video): Tensile extracted frames at 2 per second with ffmpeg (videos over 30 s are sampled evenly down to 60 frames); they are included with this message in order. Describe what happens over time before acting on it.\n", a.name);
                if let Some(t) = crate::transcribe::cached(Path::new(&a.path)) { s += &format!("  What is said in it:\n<transcript name=\"{}\">\n{}\n</transcript>\n", a.name, cut_chars(&t, 20_000)); }
            }
            (_, false) => match extract_text(a, 30_000).filter(|t| !t.is_empty()) {
                Some(text) => s += &format!("- {} ({}), its text:\n<attachment name=\"{}\">\n{text}\n</attachment>\n", a.name, a.kind.title(), a.name),
                None => s += &format!("- {} ({}): Tensile could not read text from it.\n", a.name, a.kind.title()),
            },
        }
    }
    s
}

fn cut_chars(t: &str, limit: usize) -> String {
    if t.chars().count() <= limit { return t.to_string(); }
    format!("{}\n[… cut at {limit} characters]", t.chars().take(limit).collect::<String>())
}

// MARK: Text for chat models

fn run_stdout(exe: &str, args: &[&str]) -> Option<String> {
    let out = Command::new(exe).args(args).stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?;
    if !out.status.success() { return None; }
    Some(String::from_utf8_lossy(&out.stdout).into_owned())
}

fn pdf_text(path: &str) -> Option<String> {
    let nonempty = |s: Option<String>| s.filter(|t| !t.trim().is_empty());
    if let Some(p) = crate::shell::which("pdftotext") {
        if let Some(t) = nonempty(run_stdout(&p, &["-layout", "-enc", "UTF-8", path, "-"])) { return Some(t); }
    }
    // PDFKit through JavaScript for Automation: the same text PDFDocument.string gives the Swift app.
    let jxa = r#"ObjC.import("PDFKit"); function run(argv) { var d = $.PDFDocument.alloc.initWithURL($.NSURL.fileURLWithPath(argv[0])); if (!d || d.isNil()) return ""; var s = d.string; return (s && !s.isNil()) ? ObjC.unwrap(s) : ""; }"#;
    if let Some(t) = nonempty(run_stdout("/usr/bin/osascript", &["-l", "JavaScript", "-e", jxa, path])) { return Some(t); }
    let t = nonempty(run_stdout("/usr/bin/mdls", &["-raw", "-name", "kMDItemTextContent", path]))?;
    (t.trim() != "(null)").then_some(t)
}

/// Plain text from a document, PDF, spreadsheet, presentation or text file.
pub fn extract_text(a: &Attachment, limit: usize) -> Option<String> {
    let p = Path::new(&a.path);
    let ext = ext_of(p);
    let markdown = markdown_for(a).and_then(|m| std::fs::read_to_string(m).ok()).filter(|t| !t.trim().is_empty());
    let text = if let Some(md) = markdown { Some(md) } else { match a.kind {
        AttachmentKind::Pdf => pdf_text(&a.path),
        AttachmentKind::Document => run_stdout("/usr/bin/textutil", &["-convert", "txt", "-stdout", &a.path]),
        AttachmentKind::Spreadsheet => match ext.as_str() {
            "csv" | "tsv" => std::fs::read(p).ok().and_then(|d| String::from_utf8(d).ok()),
            "xlsx" => xlsx_text(p),
            _ => None,
        },
        AttachmentKind::Presentation => if ext == "pptx" { pptx_text(p) } else { None },
        AttachmentKind::Text => std::fs::read(p).ok().and_then(|d| String::from_utf8(d).ok()),
        _ => None,
    } }?;
    let t = text.trim();
    if t.is_empty() { return None; }
    if t.chars().count() > limit {
        let cut: String = t.chars().take(limit).collect();
        return Some(format!("{cut}\n[… cut at {limit} characters]"));
    }
    Some(t.to_string())
}

fn unzip(p: &Path, pattern: &str) -> Option<String> {
    let out = Command::new("/usr/bin/unzip").arg("-p").arg(p).arg(pattern).stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?;
    String::from_utf8(out.stdout).ok()
}

fn unzip_list(p: &Path) -> Vec<String> {
    let Ok(out) = Command::new("/usr/bin/unzip").arg("-Z1").arg(p).stdin(Stdio::null()).stderr(Stdio::null()).output() else { return vec![] };
    String::from_utf8_lossy(&out.stdout).lines().filter(|l| !l.is_empty()).map(str::to_string).collect()
}

fn xml_values(xml: &str, tag: &str) -> Vec<String> {
    let Ok(re) = Regex::new(&format!("<{0}(?: [^>]*)?>([^<]*)</{0}>", regex::escape(tag))) else { return vec![] };
    re.captures_iter(xml).map(|c| unescape(&c[1])).collect()
}

fn unescape(s: &str) -> String {
    s.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&amp;", "&")
}

fn numbered(entries: &[String], prefix: &str) -> Vec<String> {
    let mut v: Vec<String> = entries.iter().filter(|e| e.starts_with(prefix) && e.ends_with(".xml")).cloned().collect();
    v.sort_by_key(|s| s[prefix.len()..s.len() - 4].parse::<i64>().unwrap_or(0));
    v
}

static SI_RE: Lazy<Regex> = Lazy::new(|| Regex::new(r"(?s)<si>(.*?)</si>").unwrap());
static ROW_RE: Lazy<Regex> = Lazy::new(|| Regex::new(r"(?s)<row[^>]*>(.*?)</row>").unwrap());
static CELL_RE: Lazy<Regex> = Lazy::new(|| Regex::new(r"(?s)<c ([^>]*?)(?:/>|>(.*?)</c>)").unwrap());

/// Cell values of every sheet: shared strings resolved, one row per line, cells separated by tabs.
fn xlsx_text(p: &Path) -> Option<String> {
    let shared: Vec<String> = unzip(p, "xl/sharedStrings.xml")
        .map(|xml| SI_RE.captures_iter(&xml).map(|c| xml_values(&c[1], "t").join("")).collect())
        .unwrap_or_default();
    let mut out = Vec::new();
    for (i, sheet) in numbered(&unzip_list(p), "xl/worksheets/sheet").iter().enumerate() {
        let Some(xml) = unzip(p, sheet) else { continue };
        out.push(format!("## Sheet {}", i + 1));
        for row in ROW_RE.captures_iter(&xml) {
            let row_xml = &row[1];
            let cells: Vec<String> = CELL_RE.captures_iter(row_xml).map(|c| {
                let attrs = c.get(1).map(|m| m.as_str()).unwrap_or("");
                let body = c.get(2).map(|m| m.as_str()).unwrap_or("");
                let v = xml_values(body, "v").into_iter().next().unwrap_or_else(|| xml_values(body, "t").join(""));
                if attrs.contains("t=\"s\"") {
                    if let Some(s) = v.parse::<usize>().ok().and_then(|i| shared.get(i)) { return s.clone(); }
                }
                v
            }).collect();
            if cells.iter().any(|c| !c.is_empty()) { out.push(cells.join("\t")); }
        }
    }
    (!out.is_empty()).then(|| out.join("\n"))
}

/// Text of every slide, in order.
fn pptx_text(p: &Path) -> Option<String> {
    let mut out = Vec::new();
    for (i, slide) in numbered(&unzip_list(p), "ppt/slides/slide").iter().enumerate() {
        let Some(xml) = unzip(p, slide) else { continue };
        let lines: Vec<String> = xml_values(&xml, "a:t").into_iter().filter(|l| !l.trim().is_empty()).collect();
        out.push(format!("## Slide {}\n{}", i + 1, lines.join("\n")));
    }
    (!out.is_empty()).then(|| out.join("\n\n"))
}

// MARK: Images for chat models

fn pixel_size(p: &Path) -> Option<(u32, u32)> {
    let s = run_stdout("/usr/bin/sips", &["-g", "pixelWidth", "-g", "pixelHeight", &p.to_string_lossy()])?;
    let get = |k: &str| s.lines().find_map(|l| l.trim().strip_prefix(k).and_then(|v| v.trim().parse::<u32>().ok()));
    Some((get("pixelWidth:")?, get("pixelHeight:")?))
}

/// JPEG no larger than `max_pixel` on its long side (never upscaled), via `sips`.
pub fn jpeg(p: &Path, max_pixel: u32) -> Option<Vec<u8>> {
    let tmp = std::env::temp_dir().join(format!("tensile-att-{}.jpg", uuid::Uuid::new_v4().simple()));
    let mut cmd = Command::new("/usr/bin/sips");
    if pixel_size(p).map(|(w, h)| w.max(h) > max_pixel).unwrap_or(true) {
        cmd.arg("-Z").arg(max_pixel.to_string());
    }
    cmd.args(["-s", "format", "jpeg", "-s", "formatOptions", "82"]).arg(p).arg("--out").arg(&tmp);
    let ok = cmd.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().map(|s| s.success()).unwrap_or(false);
    let data = if ok { std::fs::read(&tmp).ok() } else { None };
    let _ = std::fs::remove_file(&tmp);
    data.filter(|d| !d.is_empty())
}

/// Extracts 2 frames per second with ffmpeg into `<video>-frames/`; long videos are sampled evenly down to `max_frames`.
pub fn video_frames(a: &Attachment, max_frames: usize) -> Vec<PathBuf> {
    let Some(ffmpeg) = crate::shell::which("ffmpeg") else { return vec![] };
    let frame_dir = PathBuf::from(strip_ext(&a.path) + "-frames");
    let _ = std::fs::create_dir_all(&frame_dir);
    let status = Command::new(ffmpeg)
        .args(["-hide_banner", "-loglevel", "error", "-y", "-i", &a.path, "-vf", "fps=2,scale='min(1280,iw)':-2", "-q:v", "4"])
        .arg(frame_dir.join("frame_%04d.jpg"))
        .stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status();
    if status.is_err() { return vec![]; }
    let mut all: Vec<PathBuf> = std::fs::read_dir(&frame_dir).map(|rd| {
        rd.filter_map(|e| e.ok().map(|e| e.path())).filter(|p| p.extension().map(|e| e == "jpg").unwrap_or(false)).collect()
    }).unwrap_or_default();
    all.sort_by(|a, b| a.file_name().cmp(&b.file_name()));
    if all.len() <= max_frames { return all; }
    (0..max_frames).map(|i| all[i * all.len() / max_frames].clone()).collect()
}

/// Images to send inline to a chat model: attached photos, and video frames (2 per second).
pub fn image_parts(atts: &[Attachment]) -> Vec<ImagePart> {
    let mut out = Vec::new();
    for a in atts {
        match a.kind {
            AttachmentKind::Image => {
                if let Some(d) = jpeg(Path::new(&a.path), 1568) {
                    out.push(ImagePart { data: d, mime: "image/jpeg".into(), label: a.name.clone() });
                }
            }
            AttachmentKind::Video => {
                for (i, f) in video_frames(a, 60).iter().enumerate() {
                    if let Some(d) = jpeg(f, 1024) {
                        out.push(ImagePart { data: d, mime: "image/jpeg".into(), label: format!("{} frame {}", a.name, i + 1) });
                    }
                }
            }
            _ => {}
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{AgentDescriptor, AgentKind, Backend};

    fn sh(exe: &str, args: &[&str], cwd: Option<&Path>) {
        let mut c = Command::new(exe);
        c.args(args).stdout(Stdio::null()).stderr(Stdio::null());
        if let Some(d) = cwd { c.current_dir(d); }
        assert!(c.status().unwrap().success(), "{exe} {args:?}");
    }

    fn zip(root: &Path, name: &str, files: &[(&str, &str)]) -> PathBuf {
        let dir = root.join(format!("z-{name}"));
        for (p, body) in files {
            let u = dir.join(p);
            std::fs::create_dir_all(u.parent().unwrap()).unwrap();
            std::fs::write(&u, body).unwrap();
        }
        let out = root.join("src").join(name);
        let mut names: Vec<&str> = files.iter().map(|f| f.0).collect();
        names.sort();
        let mut args = vec!["-qr", out.to_str().unwrap()];
        args.extend(names);
        sh("/usr/bin/zip", &args, Some(&dir));
        out
    }

    /// A real PDF with a text layer, printed by CUPS from a text file.
    fn pdf(root: &Path, text: &str) -> PathBuf {
        let txt = root.join("pdf-src.txt");
        std::fs::write(&txt, text).unwrap();
        let out = Command::new("/usr/sbin/cupsfilter").arg(&txt).stderr(Stdio::null()).output().unwrap();
        assert!(out.status.success() && out.stdout.starts_with(b"%PDF"));
        let p = root.join("src/spec.pdf");
        std::fs::write(&p, out.stdout).unwrap();
        p
    }

    #[test]
    fn kinds_by_extension_and_allow_list() {
        assert_eq!(kind(Path::new("/a/b.PNG")), AttachmentKind::Image);
        assert_eq!(kind(Path::new("x.mov")), AttachmentKind::Video);
        assert_eq!(kind(Path::new("x.key")), AttachmentKind::Presentation);
        assert_eq!(kind(Path::new("x.tsv")), AttachmentKind::Spreadsheet);
        assert_eq!(kind(Path::new("Makefile")), AttachmentKind::Other);
        for e in ALLOWED_EXTENSIONS { assert_ne!(kind_for_extension(e), AttachmentKind::Other, "{e}"); }
        assert!(agent_tools(&[]).is_empty());
        let a = |k| Attachment { name: "n".into(), path: "/p".into(), kind: k, bytes: 1 };
        let t = agent_tools(&[a(AttachmentKind::Video), a(AttachmentKind::Document), a(AttachmentKind::Pdf), a(AttachmentKind::Spreadsheet)]);
        for want in ["Read", "Bash(mkdir:*)", "Bash(ls:*)", "Bash(ffmpeg:*)", "Bash(ffprobe:*)", "Bash(textutil:*)", "Bash(pdftotext:*)",
                     "Bash(unzip:*)", "Bash(python3:*)"] {
            assert!(t.contains(&want.to_string()), "{want} in {t:?}");
        }
        assert_eq!(agent_tools(&[a(AttachmentKind::Image)]), vec!["Read", "Bash(mkdir:*)", "Bash(ls:*)"]);
    }

    #[test]
    fn stages_every_kind_and_extracts_text_for_chat_models() {
        let root = crate::paths::testenv::tmp("att");
        let src = root.join("src");
        std::fs::create_dir_all(&src).unwrap();
        let txt = src.join("notes.txt");
        std::fs::write(&txt, "Deadline is Friday").unwrap();
        sh("/usr/bin/textutil", &["-convert", "docx", txt.to_str().unwrap(), "-output", src.join("brief.docx").to_str().unwrap()], None);
        let xlsx = zip(&root, "prices.xlsx", &[
            ("xl/sharedStrings.xml", "<sst><si><t>Item</t></si><si><t>Shirt</t></si></sst>"),
            ("xl/worksheets/sheet1.xml", "<worksheet><sheetData><row r=\"1\"><c r=\"A1\" t=\"s\"><v>0</v></c><c r=\"B1\"><v>7</v></c></row><row r=\"2\"><c r=\"A2\" t=\"s\"><v>1</v></c><c r=\"B2\"><v>120</v></c></row></sheetData></worksheet>"),
        ]);
        let pptx = zip(&root, "deck.pptx", &[
            ("ppt/slides/slide1.xml", "<p:sld><a:t>Launch plan</a:t></p:sld>"),
            ("ppt/slides/slide2.xml", "<p:sld><a:t>Pricing &amp; dates</a:t></p:sld>"),
        ]);
        let files = vec![src.join("brief.docx"), xlsx, pptx, pdf(&root, "Max upload size is 20 MB"), txt.clone(), txt];
        let ws = root.join("ws");
        std::fs::create_dir_all(&ws).unwrap();
        let staged = stage(&files, &ws).unwrap();
        use AttachmentKind::*;
        assert_eq!(staged.iter().map(|a| a.kind).collect::<Vec<_>>(), vec![Document, Spreadsheet, Presentation, Pdf, Text, Text]);
        let prefix = format!("{}/.tensile/attachments/", ws.display());
        assert!(staged.iter().all(|a| a.path.starts_with(&prefix) && Path::new(&a.path).is_file() && a.bytes > 0));
        assert_eq!(staged[5].name, "notes-2.txt", "same name twice gets a unique name");

        assert!(extract_text(&staged[0], 1000).unwrap_or_default().contains("Deadline is Friday"));
        let sheet = extract_text(&staged[1], 1000).unwrap_or_default();
        assert!(sheet.contains("Item\t7") && sheet.contains("Shirt\t120"), "{sheet}");
        let deck = extract_text(&staged[2], 1000).unwrap_or_default();
        assert!(deck.contains("Slide 1\nLaunch plan") && deck.contains("Pricing & dates"), "{deck}");
        let pdf_text = extract_text(&staged[3], 1000).unwrap_or_default();
        assert!(pdf_text.contains("Max upload size is 20 MB"), "{pdf_text}");
        assert_eq!(extract_text(&staged[4], 8).as_deref(), Some("Deadline\n[… cut at 8 characters]"));

        let chat = prompt_section(&staged, false, &ws);
        assert!(chat.starts_with("# Attachments\nThe user attached 6 files. Use them: they are part of the request.\n"));
        assert!(chat.contains("<attachment name=\"prices.xlsx\">"));
        assert!(chat.contains("- notes.txt (text), its text:\n<attachment name=\"notes.txt\">\nDeadline is Friday\n</attachment>\n"));
        let cli = prompt_section(&staged, true, &ws);
        assert!(cli.contains("textutil -convert txt"));
        assert!(cli.contains("- .tensile/attachments/"), "CLI agents get workspace-relative paths: {cli}");
        assert!(cli.contains("(PDF): read it (your file reader opens PDFs; otherwise `pdftotext` or Python).\n"));
        assert!(prompt_section(&[], true, &ws).is_empty());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn video_gets_two_frames_per_second() {
        let Some(ffmpeg) = crate::shell::which("ffmpeg") else { eprintln!("ffmpeg not installed; skipped"); return };
        let root = crate::paths::testenv::tmp("att-video");
        std::fs::create_dir_all(root.join("src")).unwrap();
        let video = root.join("src/demo.mp4");
        sh(&ffmpeg, &["-hide_banner", "-loglevel", "error", "-f", "lavfi", "-i", "testsrc=duration=3:size=320x240:rate=10", "-pix_fmt", "yuv420p", video.to_str().unwrap()], None);
        let png = root.join("src/shot.png");
        sh(&ffmpeg, &["-hide_banner", "-loglevel", "error", "-f", "lavfi", "-i", "testsrc=size=2000x1000", "-frames:v", "1", png.to_str().unwrap()], None);
        let ws = root.join("ws");
        let staged = stage(&[video, png], &ws).unwrap();
        assert_eq!(staged.iter().map(|a| a.kind).collect::<Vec<_>>(), vec![AttachmentKind::Video, AttachmentKind::Image]);

        let cli = prompt_section(&staged, true, &ws);
        assert!(cli.contains("-vf fps=2"), "{cli}");
        assert!(cli.contains("3.0 s"), "duration from ffprobe: {cli}");
        assert!(cli.contains("demo-frames/frame_%04d.jpg"));

        let frames = video_frames(&staged[0], 60);
        assert_eq!(frames.len(), 6, "3 seconds at 2 frames per second");
        assert_eq!(video_frames(&staged[0], 4).len(), 4, "long videos are sampled down");
        let parts = image_parts(&staged);
        assert_eq!(parts.len(), 7, "6 frames + 1 photo");
        assert!(parts.iter().all(|p| p.mime == "image/jpeg" && p.data.len() > 500 && p.data.starts_with(&[0xFF, 0xD8])));
        assert_eq!(parts[0].label, "demo.mp4 frame 1");
        assert_eq!(parts[6].label, "shot.png");
        // The photo was scaled to 1568 px on its long side.
        let tmp = root.join("check.jpg");
        std::fs::write(&tmp, &parts[6].data).unwrap();
        assert_eq!(pixel_size(&tmp), Some((1568, 784)));
        assert!(prompt_section(&staged, false, &ws).contains("2 per second"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn audio_is_accepted_and_its_transcript_reaches_the_prompt() {
        assert_eq!(kind(Path::new("a/talk.MP3")), AttachmentKind::Audio);
        assert_eq!(kind_for_extension("m4a"), AttachmentKind::Audio);
        let root = crate::paths::testenv::tmp("att-audio");
        let ws = root.join("ws");
        std::fs::create_dir_all(&ws).unwrap();
        let mp3 = root.join("talk.mp3");
        std::fs::write(&mp3, b"ID3\x04\x00\x00\x00\x00\x00\x00not really audio").unwrap();
        assert!(check(&mp3).is_ok(), "mp3 is attachable");
        let staged = stage(&[mp3], &ws).unwrap();
        assert_eq!(staged[0].kind, AttachmentKind::Audio);
        let cli = prompt_section(&staged, true, &ws);
        assert!(cli.contains("(audio") && cli.contains("Transcribe it first"), "{cli}");
        std::fs::write(crate::transcribe::transcript_path(Path::new(&staged[0].path)), "hello from the recording").unwrap();
        let cli = prompt_section(&staged, true, &ws);
        assert!(cli.contains("Tensile transcribed it") && cli.contains("talk.mp3.transcript.txt"), "{cli}");
        let chat = prompt_section(&staged, false, &ws);
        assert!(chat.contains("hello from the recording"), "{chat}");
        assert!(agent_tools(&staged).iter().any(|t| t == "Bash(ffmpeg:*)"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn direct_prompt_lists_attachments() {
        let ws = crate::paths::testenv::tmp("att-ws");
        let a = Attachment { name: "clip.mov".into(), path: ws.join(".tensile/attachments/x/clip.mov").to_string_lossy().into(), kind: AttachmentKind::Video, bytes: 10 };
        let cli = AgentDescriptor::new("claude-code:default", "Claude", "Claude Code", AgentKind::CliAgent, Backend::ClaudeCode, "default", "claude-code");
        let mut c = crate::prompts::PromptContext::new(ws.clone(), cli, vec![]);
        c.attachments = vec![a];
        let p = crate::prompts::direct("What goes wrong in this clip?", &c);
        assert_eq!(p.prompt, "What goes wrong in this clip?");
        assert!(p.system.contains("# Attachments"));
        assert!(p.system.contains("ffmpeg") && p.system.contains("fps=2"));
        assert!(p.system.contains("mkdir -p \".tensile/attachments/x/clip-frames\""), "{}", p.system);
    }
}
