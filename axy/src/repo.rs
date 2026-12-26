//! Repository index model & loading.

use crate::config::Config;
use crate::fetch;
use crate::package::Manifest;
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

/// The signed repository index (`index.json` + `index.json.minisig`).
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Index {
    /// Format version of the index itself.
    #[serde(default = "index_format")]
    pub format: u32,
    /// Repository name (e.g. "axyevsi-core").
    #[serde(default)]
    pub name: String,
    /// Packages available in this repo.
    #[serde(default)]
    pub packages: Vec<Manifest>,
}

fn index_format() -> u32 {
    1
}

impl Index {
    pub fn from_bytes(bytes: &[u8]) -> Result<Self> {
        serde_json::from_slice(bytes).context("parsing repository index")
    }

    /// Find the newest manifest matching `name` (optionally a `=version`).
    pub fn find(&self, name: &str) -> Option<&Manifest> {
        let (pkg, want) = match name.split_once('=') {
            Some((n, v)) => (n, Some(v.trim().to_string())),
            None => (name, None),
        };
        let mut best: Option<&Manifest> = None;
        for m in &self.packages {
            if m.name != pkg {
                continue;
            }
            if let Some(w) = &want {
                let full = format!("{}-{}", m.version, m.release);
                let want_norm = w.replace('-', ".");
                let have_norm = format!("{}.{}", m.version, m.release);
                if m.version != *w && full != *w && have_norm != want_norm {
                    continue;
                }
            }
            match best {
                None => best = Some(m),
                Some(b) => {
                    let cmp = crate::package::version_cmp(
                        &format!("{}-{}", m.version, m.release),
                        &format!("{}-{}", b.version, b.release),
                    );
                    if cmp == std::cmp::Ordering::Greater {
                        best = Some(m);
                    }
                }
            }
        }
        best
    }
}

/// Ensure a fresh index is available locally, downloading it if needed.
pub fn load_or_fetch(cfg: &Config, force_refresh: bool) -> Result<Index> {
    let cache = cfg.index_cache();
    if !force_refresh && cache.exists() {
        let bytes = std::fs::read(&cache)?;
        if let Ok(idx) = Index::from_bytes(&bytes) {
            return Ok(idx);
        }
    }
    refresh(cfg)
}

/// Download the index (and its signature if configured) from each configured
/// repository and merge all packages into one combined index.
pub fn refresh(cfg: &Config) -> Result<Index> {
    let mut merged = Index {
        format: 1,
        name: "merged".to_string(),
        packages: Vec::new(),
    };
    let mut any_ok = false;
    let mut last_err: Option<anyhow::Error> = None;

    for repo in &cfg.repos {
        match fetch_index(cfg, repo) {
            Ok(idx) => {
                any_ok = true;
                for p in idx.packages {
                    merged
                        .packages
                        .retain(|x| !(x.name == p.name && x.version == p.version && x.release == p.release));
                    merged.packages.push(p);
                }
            }
            Err(e) => {
                last_err = Some(e.context(format!("repo {repo}")));
            }
        }
    }

    if !any_ok {
        anyhow::bail!(
            "could not load any repository index: {}",
            last_err.map(|e| format!("{e:#}")).unwrap_or_default()
        );
    }

    std::fs::create_dir_all(cfg.cache_dir())?;
    let bytes = serde_json::to_vec_pretty(&merged)?;
    std::fs::write(cfg.index_cache(), &bytes)?;
    Ok(merged)
}

fn fetch_index(cfg: &Config, repo: &str) -> Result<Index> {
    let base = repo.trim_end_matches('/');
    let url = format!("{base}/index.json");
    let bytes = fetch::get(&url)?;

    // Verify signature when a public key is configured.
    if let Some(pubkey) = &cfg.pubkey {
        let sig = fetch::get(&format!("{base}/index.json.minisig"))?;
        crate::verify::verify_index(&bytes, &sig, pubkey)
            .context("index signature verification failed")?;
    }
    Index::from_bytes(&bytes)
}

/// Investigate an existing local cache hit for a package archive.
pub fn cached_package(cfg: &Config, m: &Manifest) -> Option<std::path::PathBuf> {
    let p = cfg
        .pkg_cache()
        .join(format!("{}-{}-{}.axy", m.name, m.version, m.release));
    if p.exists() {
        if let Ok(meta) = std::fs::metadata(&p) {
            if meta.len() == m.size && !m.sha256.is_empty() {
                return Some(p);
            }
        }
    }
    None
}
