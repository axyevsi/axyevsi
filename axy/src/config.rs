//! Global configuration & filesystem layout for axy.

use std::path::PathBuf;

/// Runtime configuration. Resolved from defaults + environment overrides.
#[derive(Debug, Clone)]
pub struct Config {
    /// Install root prefix. "/" on a real system, a chroot dir during bootstrap/tests.
    pub root: PathBuf,
    /// Repository index base URLs, in priority order.
    pub repos: Vec<String>,
    /// Base64 minisign public key used to verify the repo index.
    pub pubkey: Option<String>,
}

impl Config {
    pub fn load() -> Self {
        let root = std::env::var("AXY_ROOT")
            .map(PathBuf::from)
            .unwrap_or_else(|_| PathBuf::from("/"));

        let repos = match std::env::var("AXY_REPOS") {
            Ok(v) => v
                .split(&[',', ' '][..])
                .filter(|s| !s.is_empty())
                .map(|s| s.to_string())
                .collect(),
            Err(_) => default_repos(),
        };

        let pubkey = std::env::var("AXY_PUBKEY").ok().filter(|s| !s.is_empty());

        Config {
            root,
            repos,
            pubkey,
        }
    }

    /// `<root>/var/lib/axy`
    pub fn db_dir(&self) -> PathBuf {
        self.root.join("var/lib/axy")
    }

    /// `<root>/var/cache/axy`
    pub fn cache_dir(&self) -> PathBuf {
        self.root.join("var/cache/axy")
    }

    /// `<root>/var/cache/axy/pkgs`
    pub fn pkg_cache(&self) -> PathBuf {
        self.cache_dir().join("pkgs")
    }

    /// Path of the index file inside the DB dir.
    pub fn index_cache(&self) -> PathBuf {
        self.cache_dir().join("index.json")
    }
}

fn default_repos() -> Vec<String> {
    vec!["https://github.com/axyevsi/axyevsi-repo/releases/download/rolling".to_string()]
}
