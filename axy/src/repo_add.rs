//! `axy repo-add`: build a `.axy` archive from a stage dir and update a repo
//! index (`index.json`) next to it.

use crate::archive;
use crate::package::Manifest;
use crate::repo::Index;
use anyhow::{Context, Result};
use std::path::Path;

pub fn repo_add(stage: &Path, repo_dir: &Path, sign_key: Option<&Path>) -> Result<()> {
    let manifest_path = stage.join("manifest.json");
    let mut m: Manifest = serde_json::from_slice(
        &std::fs::read(&manifest_path)
            .with_context(|| format!("reading {}", manifest_path.display()))?,
    )?;

    // Fill in the file list from payload/ if not already present.
    if m.files.is_empty() {
        m.files = archive::collect_payload(stage)?;
        // Persist the enriched manifest back to the stage dir: `archive::build`
        // packs the on-disk `manifest.json`, so without this the archive would
        // embed `files: []` and post-install `db.json` would lose file tracking
        // (breaking `axy owns`/`axy check`).
        std::fs::write(&manifest_path, serde_json::to_vec_pretty(&m)?)?;
    }

    std::fs::create_dir_all(repo_dir)?;
    let out = repo_dir.join(format!("{}-{}-{}.axy", m.name, m.version, m.release));
    let (sha, size) = archive::build(stage, &out)?;
    m.sha256 = sha.clone();
    m.size = size;
    println!("Built {} ({} bytes, sha256 {}…) ", out.display(), size, &sha[..12]);

    // Load or create the repo index.
    let index_path = repo_dir.join("index.json");
    let mut index = if index_path.exists() {
        Index::from_bytes(&std::fs::read(&index_path)?)?
    } else {
        Index {
            format: 1,
            name: repo_dir
                .file_name()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_else(|| "repo".to_string()),
            packages: Vec::new(),
        }
    };

    // Store manifest without volatile per-install fields.
    let mut entry = m.clone();
    index
        .packages
        .retain(|x| !(x.name == entry.name && x.version == entry.version && x.release == entry.release));
    // Keep `files` in the index too (needed for `owns`/`check` before install).
    entry.files = m.files.clone();
    index.packages.push(entry);
    index
        .packages
        .sort_by(|a, b| a.name.cmp(&b.name).then(a.version.cmp(&b.version)));

    let bytes = serde_json::to_vec_pretty(&index)?;
    std::fs::write(&index_path, &bytes)?;
    println!("Updated {} ({} package(s)).", index_path.display(), index.packages.len());

    if let Some(key) = sign_key {
        sign_index(&index_path, key)?;
    }
    Ok(())
}

/// Sign index.json with a minisign secret key using the `minisign` CLI if
/// available; otherwise warn (signing is optional for local/dev repos).
fn sign_index(index_path: &Path, key: &Path) -> Result<()> {
    let status = std::process::Command::new("minisign")
        .args(["-S", "-s"])
        .arg(key)
        .args(["-m"])
        .arg(index_path)
        .status();
    match status {
        Ok(s) if s.success() => {
            println!("Signed {}", index_path.display());
            Ok(())
        }
        Ok(_) => anyhow::bail!("minisign failed to sign the index"),
        Err(_) => {
            eprintln!("warning: `minisign` CLI not found; index left unsigned");
            Ok(())
        }
    }
}
