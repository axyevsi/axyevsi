//! Package archive format (.axy = tar.zst containing payload/ + manifest.json).

use crate::package::Manifest;
use anyhow::{Context, Result};
use std::io::Read;
use std::path::{Path, PathBuf};

/// Extract a `.axy` archive into a staging directory, returning its manifest.
pub fn unpack(archive: &Path, stage: &Path) -> Result<Manifest> {
    std::fs::create_dir_all(stage)?;
    let file = std::fs::File::open(archive)
        .with_context(|| format!("opening archive {}", archive.display()))?;
    let decoder = zstd::stream::read::Decoder::new(file)?;
    let mut ar = tar::Archive::new(decoder);
    ar.set_preserve_permissions(true);
    ar.unpack(stage)
        .with_context(|| format!("unpacking {}", archive.display()))?;

    let manifest_path = stage.join("manifest.json");
    let bytes = std::fs::read(&manifest_path)
        .with_context(|| format!("missing manifest.json in {}", archive.display()))?;
    let manifest: Manifest = serde_json::from_slice(&bytes)?;
    Ok(manifest)
}

/// List the payload files (relative paths) declared by an unpacked staging dir.
pub fn collect_payload(stage: &Path) -> Result<Vec<String>> {
    let payload = stage.join("payload");
    let mut out = Vec::new();
    if payload.exists() {
        walk(&payload, &payload, &mut out)?;
    }
    out.sort();
    Ok(out)
}

fn walk(base: &Path, dir: &Path, out: &mut Vec<String>) -> Result<()> {
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        let ft = entry.file_type()?;
        let rel = path.strip_prefix(base).unwrap().to_string_lossy().replace('\\', "/");
        if ft.is_dir() {
            out.push(format!("{rel}/"));
            walk(base, &path, out)?;
        } else {
            out.push(rel);
        }
    }
    Ok(())
}

/// Build a `.axy` archive from a staging directory that contains
/// `manifest.json` and `payload/`. Returns the sha256 and size of the output.
pub fn build(stage: &Path, out: &Path) -> Result<(String, u64)> {
    // Create the tarball in memory then zstd it to disk.
    let mut tar_buf = Vec::new();
    {
        let mut builder = tar::Builder::new(&mut tar_buf);
        builder.follow_symlinks(false);
        builder.append_dir_all(".", stage)?;
        builder.finish()?;
    }
    let compressed = zstd::stream::encode_all(&tar_buf[..], 19)?;
    if let Some(parent) = out.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(out, &compressed)?;
    let sha = crate::verify::sha256_hex(&compressed);
    Ok((sha, compressed.len() as u64))
}

/// Read just the manifest out of a built `.axy` file.
pub fn read_manifest(archive: &Path) -> Result<Manifest> {
    let file = std::fs::File::open(archive)?;
    let decoder = zstd::stream::read::Decoder::new(file)?;
    let mut ar = tar::Archive::new(decoder);
    for entry in ar.entries()? {
        let mut entry = entry?;
        let path = entry.path()?.to_path_buf();
        if path == PathBuf::from("manifest.json") {
            let mut s = String::new();
            entry.read_to_string(&mut s)?;
            return Ok(serde_json::from_str(&s)?);
        }
    }
    anyhow::bail!("no manifest.json found in {}", archive.display())
}
