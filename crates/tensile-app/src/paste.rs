//! Files and images on the macOS clipboard become attachments when pasted into a chat box (Cmd+V). Files copied in
//! Finder arrive as file URLs; a screenshot copied to the clipboard arrives as PNG or TIFF data and is saved to
//! `~/.tensile/cache/pasted/`. Plain text keeps pasting as text: an image only counts when the clipboard holds no
//! text (Word and browsers put a picture of the selection next to the text).
use std::path::PathBuf;

pub enum Clip { Files(Vec<PathBuf>), Image(PathBuf), Nothing }

/// `file:///Users/me/My%20File.pdf` → `/Users/me/My File.pdf`.
pub fn file_url_to_path(url: &str) -> Option<PathBuf> {
    let rest = url.strip_prefix("file://")?;
    let rest = rest.strip_prefix("localhost").unwrap_or(rest);
    let bytes = rest.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(b) = u8::from_str_radix(std::str::from_utf8(&bytes[i + 1..i + 3]).ok()?, 16) { out.push(b); i += 3; continue; }
        }
        out.push(bytes[i]);
        i += 1;
    }
    let s = String::from_utf8(out).ok()?;
    let p = PathBuf::from(s.trim_end_matches('/'));
    p.is_absolute().then_some(p)
}

#[cfg(target_os = "macos")]
pub fn read() -> Clip {
    use objc2_app_kit::{NSPasteboard, NSPasteboardTypeFileURL, NSPasteboardTypePNG, NSPasteboardTypeString, NSPasteboardTypeTIFF};
    let pb = NSPasteboard::generalPasteboard();
    // SAFETY: the pasteboard type constants are immutable NSString statics exported by AppKit.
    let (t_file, t_png, t_tiff, t_string) = unsafe { (NSPasteboardTypeFileURL, NSPasteboardTypePNG, NSPasteboardTypeTIFF, NSPasteboardTypeString) };
    let mut files = vec![];
    if let Some(items) = pb.pasteboardItems() {
        for item in items.iter() {
            if let Some(u) = item.stringForType(t_file) {
                if let Some(p) = file_url_to_path(&u.to_string()) { if p.exists() { files.push(p); } }
            }
        }
    }
    if !files.is_empty() { return Clip::Files(files); }
    if pb.stringForType(t_string).is_some_and(|s| !s.to_string().trim().is_empty()) { return Clip::Nothing; }
    let (data, ext) = match pb.dataForType(t_png) { Some(d) => (d, "png"), None => match pb.dataForType(t_tiff) { Some(d) => (d, "tiff"), None => return Clip::Nothing } };
    let bytes = data.to_vec();
    if bytes.is_empty() { return Clip::Nothing; }
    let dir = tensile_core::paths::cache_dir().join("pasted");
    if std::fs::create_dir_all(&dir).is_err() { return Clip::Nothing; }
    let stamp = chrono::Local::now().format("%Y-%m-%d at %H.%M.%S").to_string();
    let png = dir.join(format!("Pasted image {stamp}.png"));
    if ext == "png" {
        if std::fs::write(&png, &bytes).is_err() { return Clip::Nothing; }
    } else {
        let tiff = dir.join(format!("Pasted image {stamp}.tiff"));
        if std::fs::write(&tiff, &bytes).is_err() { return Clip::Nothing; }
        let ok = std::process::Command::new("/usr/bin/sips").args(["-s", "format", "png"]).arg(&tiff).arg("--out").arg(&png)
            .stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status().map(|s| s.success()).unwrap_or(false);
        let _ = std::fs::remove_file(&tiff);
        if !ok { return Clip::Nothing; }
    }
    Clip::Image(png)
}

#[cfg(not(target_os = "macos"))]
pub fn read() -> Clip { Clip::Nothing }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn file_urls() {
        assert_eq!(file_url_to_path("file:///Users/me/My%20File.pdf"), Some(PathBuf::from("/Users/me/My File.pdf")));
        assert_eq!(file_url_to_path("file://localhost/tmp/a.txt"), Some(PathBuf::from("/tmp/a.txt")));
        assert_eq!(file_url_to_path("file:///Users/me/Folder/"), Some(PathBuf::from("/Users/me/Folder")));
        assert_eq!(file_url_to_path("file:///tmp/%E2%9C%93.md"), Some(PathBuf::from("/tmp/✓.md")));
        assert_eq!(file_url_to_path("https://example.com/a"), None);
    }
}
