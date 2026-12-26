//! Minimal HTTP + file fetcher built on ureq, with file:// support for tests.

use anyhow::{Context, Result};

/// GET the given URL, returning the raw bytes.
/// Supports `http(s)://` and `file://` (useful for local repos & tests).
pub fn get(url: &str) -> Result<Vec<u8>> {
    if let Some(path) = url.strip_prefix("file://") {
        return std::fs::read(path).with_context(|| format!("reading {path}"));
    }
    if !url.starts_with("http://") && !url.starts_with("https://") {
        // Treat bare paths as local files too.
        if std::path::Path::new(url).exists() {
            return std::fs::read(url).with_context(|| format!("reading {url}"));
        }
        anyhow::bail!("unsupported URL scheme: {url}");
    }
    let resp = ureq::get(url)
        .timeout(std::time::Duration::from_secs(60))
        .call()
        .with_context(|| format!("GET {url}"))?;
    let mut buf = Vec::new();
    resp.into_reader()
        .read_to_end(&mut buf)
        .with_context(|| format!("reading body of {url}"))?;
    Ok(buf)
}

/// Download `url` to `dest` atomically (temp file + rename).
pub fn download_to(url: &str, dest: &std::path::Path) -> Result<()> {
    let bytes = get(url)?;
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let tmp = dest.with_extension("part");
    std::fs::write(&tmp, &bytes)?;
    std::fs::rename(&tmp, dest)?;
    Ok(())
}
