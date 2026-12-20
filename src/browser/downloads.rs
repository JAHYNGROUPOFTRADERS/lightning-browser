//! Safe download filename sanitization and path resolution.

use std::path::{Path, PathBuf};

/// Sanitizes an untrusted server-provided filename so it cannot escape
/// the user's download directory or create hidden/control-character names.
pub fn sanitize_filename(raw: &str) -> String {
    let base = raw.rsplit(['/', '\\']).next().unwrap_or(raw).trim();

    let mut cleaned: String = base
        .chars()
        .filter(|c| !c.is_control() && !matches!(c, '/' | '\\' | '\0'))
        .collect();

    // Prevent hidden dotfiles or relative traversal names.
    cleaned = cleaned.trim_start_matches('.').trim().to_string();

    if cleaned.is_empty() {
        return "download".to_string();
    }

    // Cap overly long names while keeping extension if possible.
    if cleaned.len() > 200 {
        cleaned.truncate(200);
    }
    cleaned
}

/// Computes a collision-free target path inside `download_dir`.
pub fn unique_download_path(download_dir: &Path, raw_name: &str) -> PathBuf {
    let safe = sanitize_filename(raw_name);
    let candidate = download_dir.join(&safe);
    if !candidate.exists() {
        return candidate;
    }

    let path = Path::new(&safe);
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("download");
    let ext = path.extension().and_then(|e| e.to_str());

    for n in 1..10_000 {
        let name = match ext {
            Some(e) if !e.is_empty() => format!("{stem} ({n}).{e}"),
            _ => format!("{stem} ({n})"),
        };
        let next = download_dir.join(name);
        if !next.exists() {
            return next;
        }
    }
    download_dir.join(format!("{stem}-overflow"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::tempdir;

    #[test]
    fn strips_path_traversal_and_dotfiles() {
        assert_eq!(sanitize_filename("../../etc/passwd"), "passwd");
        assert_eq!(sanitize_filename("..hidden"), "hidden");
        assert_eq!(sanitize_filename("   "), "download");
        assert_eq!(sanitize_filename("a/b\\c.pdf"), "c.pdf");
    }

    #[test]
    fn avoids_overwriting_existing_file() {
        let dir = tempdir().expect("tempdir");
        fs::write(dir.path().join("report.pdf"), b"x").expect("write");
        let next = unique_download_path(dir.path(), "report.pdf");
        assert_eq!(
            next.file_name().and_then(|s| s.to_str()),
            Some("report (1).pdf")
        );
    }
}
