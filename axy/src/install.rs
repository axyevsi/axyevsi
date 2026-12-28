//! Install / remove engine.

use crate::archive;
use crate::config::Config;
use crate::db::Db;
use crate::fetch;
use crate::package::Manifest;
use crate::repo;
use anyhow::{Context, Result};
use std::path::Path;

/// Download (or reuse cache) + verify + unpack + copy payload into root for a
/// single package, then record it in the db. Assumes deps already installed.
pub fn install_one(cfg: &Config, db: &mut Db, m: &Manifest, repo_base: &str, world: bool) -> Result<()> {
    let cache_file = cfg
        .pkg_cache()
        .join(format!("{}-{}-{}.axy", m.name, m.version, m.release));

    if !cache_file.exists() {
        let url = format!(
            "{}/{}-{}-{}.axy",
            repo_base.trim_end_matches('/'),
            m.name,
            m.version,
            m.release
        );
        eprintln!("  -> downloading {}", url);
        fetch::download_to(&url, &cache_file)
            .with_context(|| format!("download {} {}", m.name, m.version))?;
    }

    let bytes = std::fs::read(&cache_file)?;
    crate::verify::verify_sha256(&bytes, &m.sha256)
        .with_context(|| format!("verifying checksum of {}", m.name))?;

    let stage = cfg.cache_dir().join("stage").join(&m.name);
    let _ = std::fs::remove_dir_all(&stage);
    let manifest = archive::unpack(&cache_file, &stage)?;
    if manifest.name != m.name {
        anyhow::bail!(
            "manifest name mismatch: archive has '{}', expected '{}'",
            manifest.name,
            m.name
        );
    }

    // Copy payload/* over the root.
    let payload = stage.join("payload");
    if payload.exists() {
        copy_tree(&payload, &cfg.root)
            .with_context(|| format!("installing files of {}", m.name))?;
    }

    let mut rec = manifest.clone();
    rec.sha256 = m.sha256.clone();
    rec.size = m.size;
    db.add(&rec);
    if world {
        db.add_world(&m.name);
    }
    let _ = std::fs::remove_dir_all(&stage);
    Ok(())
}

fn copy_tree(src: &Path, dst: &Path) -> Result<()> {
    for entry in std::fs::read_dir(src)? {
        let entry = entry?;
        let path = entry.path();
        let rel = path.strip_prefix(src)?;
        let target = dst.join(rel);
        let ft = entry.file_type()?;
        if ft.is_dir() {
            std::fs::create_dir_all(&target)?;
            copy_tree(&path, &target)?;
        } else if ft.is_symlink() {
            #[cfg(unix)]
            {
                use std::os::unix::fs::symlink;
                if let Some(parent) = target.parent() {
                    std::fs::create_dir_all(parent)?;
                }
                let link = std::fs::read_link(&path)?;
                if target.is_dir() {
                    // usrmerge: каталог (usr/sbin, usr/lib64), созданный предыдущими
                    // пакетами, заменяем симлинком, перенося содержимое в цель ссылки.
                    if let Some(parent) = target.parent() {
                        let resolved = parent.join(&link);
                        std::fs::create_dir_all(&resolved)?;
                        copy_tree(&target, &resolved)?;
                    }
                    std::fs::remove_dir_all(&target)?;
                } else {
                    let _ = std::fs::remove_file(&target);
                }
                symlink(link, &target)?;
            }
            #[cfg(not(unix))]
            {
                std::fs::copy(&path, &target)?;
            }
        } else {
            if let Some(parent) = target.parent() {
                std::fs::create_dir_all(parent)?;
            }
            std::fs::copy(&path, &target)?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let perm = std::fs::metadata(&path)?.permissions().mode();
                let _ = std::fs::set_permissions(&target, std::fs::Permissions::from_mode(perm));
            }
        }
    }
    Ok(())
}

/// Remove a single package: delete its recorded files (if empty after), then
/// drop it from the db. Directories are pruned when empty.
pub fn remove_one(cfg: &Config, db: &mut Db, name: &str) -> Result<()> {
    let m = db
        .get(name)
        .with_context(|| format!("package '{name}' is not installed"))?
        .clone();

    // Build a set of files owned by all other installed packages, so we never
    // delete a file another package also owns (file conflicts).
    let other_files: std::collections::HashSet<String> = db
        .installed
        .iter()
        .filter(|x| x.name != name)
        .flat_map(|x| x.files.iter().cloned())
        .collect();

    for f in &m.files {
        let rel = f.trim_start_matches('/');
        if other_files.contains(f) {
            continue;
        }
        let path = cfg.root.join(rel);
        if path.is_file() || path.is_symlink() {
            let _ = std::fs::remove_file(&path);
        } else if path.is_dir() {
            // Only remove if empty.
            let _ = std::fs::remove_dir(&path);
        }
    }

    // Prune now-empty parent directories, top-down.
    let mut dirs: Vec<String> = m
        .files
        .iter()
        .filter_map(|f| {
            let rel = f.trim_start_matches('/');
            std::path::Path::new(rel).parent().map(|p| p.to_string_lossy().replace('\\', "/"))
        })
        .collect();
    dirs.sort_by_key(|d| std::cmp::Reverse(d.matches('/').count()));
    dirs.dedup();
    for d in dirs {
        if d.is_empty() {
            continue;
        }
        let p = cfg.root.join(&d);
        if p.is_dir() {
            let _ = std::fs::remove_dir(&p); // fails silently if non-empty
        }
    }

    db.remove(name);
    Ok(())
}

/// Fetch an archive into the cache and return its manifest (used by repo-add
/// and by `axy install` when verifying on the fly).
pub fn fetch_archive(cfg: &Config, m: &Manifest, repo_base: &str) -> Result<std::path::PathBuf> {
    let cache_file = cfg
        .pkg_cache()
        .join(format!("{}-{}-{}.axy", m.name, m.version, m.release));
    if !cache_file.exists() {
        let url = format!(
            "{}/{}-{}-{}.axy",
            repo_base.trim_end_matches('/'),
            m.name,
            m.version,
            m.release
        );
        fetch::download_to(&url, &cache_file)?;
    }
    Ok(cache_file)
}

/// Convenience: current repo base used for archive downloads (first repo).
pub fn primary_repo(cfg: &Config) -> String {
    cfg.repos.first().cloned().unwrap_or_default()
}

// keep repo import used
#[allow(dead_code)]
fn _keep(_c: &Config) -> Option<repo::Index> {
    None
}
