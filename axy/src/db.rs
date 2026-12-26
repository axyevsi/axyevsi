//! Local installed-package database (the "world" state).

use crate::config::Config;
use crate::package::Manifest;
use anyhow::Result;

/// Persisted state of installed packages.
#[derive(Debug, Clone, Default)]
pub struct Db {
    /// Installed package manifests, keyed by name.
    pub installed: Vec<Manifest>,
    /// Explicitly-installed package names (never auto-removed as orphans).
    pub world: Vec<String>,
}

impl Db {
    pub fn path(cfg: &Config) -> std::path::PathBuf {
        cfg.db_dir().join("db.json")
    }

    pub fn world_path(cfg: &Config) -> std::path::PathBuf {
        cfg.db_dir().join("world")
    }

    pub fn load(cfg: &Config) -> Result<Self> {
        let p = Self::path(cfg);
        let mut db = if p.exists() {
            let bytes = std::fs::read(&p)?;
            let mut installed: Vec<Manifest> = serde_json::from_slice(&bytes)
                .unwrap_or_default();
            installed.retain(|m| !m.name.is_empty());
            Db {
                installed,
                world: Vec::new(),
            }
        } else {
            Db::default()
        };
        let wp = Self::world_path(cfg);
        if wp.exists() {
            let txt = std::fs::read_to_string(&wp).unwrap_or_default();
            db.world = txt
                .lines()
                .map(|l| l.trim().to_string())
                .filter(|l| !l.is_empty())
                .collect();
        }
        Ok(db)
    }

    pub fn save(&self, cfg: &Config) -> Result<()> {
        std::fs::create_dir_all(cfg.db_dir())?;
        let bytes = serde_json::to_vec_pretty(&self.installed)?;
        std::fs::write(Self::path(cfg), bytes)?;
        let mut txt = self.world.join("\n");
        txt.push('\n');
        std::fs::write(Self::world_path(cfg), txt)?;
        Ok(())
    }

    pub fn get(&self, name: &str) -> Option<&Manifest> {
        self.installed.iter().find(|m| m.name == name)
    }

    pub fn is_installed(&self, name: &str) -> bool {
        self.get(name).is_some()
    }

    /// Record a package as installed. Replaces any prior version.
    pub fn add(&mut self, m: &Manifest) {
        self.installed.retain(|x| x.name != m.name);
        self.installed.push(m.clone());
        self.installed.sort_by(|a, b| a.name.cmp(&b.name));
    }

    /// Remove a package from the db (does not touch files).
    pub fn remove(&mut self, name: &str) {
        self.installed.retain(|x| x.name != name);
        self.world.retain(|x| x != name);
    }

    pub fn add_world(&mut self, name: &str) {
        if !self.world.iter().any(|x| x == name) {
            self.world.push(name.to_string());
        }
    }

    /// Packages required by some other installed package (not orphans).
    pub fn required_set(&self) -> std::collections::HashSet<String> {
        use crate::package::Dep;
        let mut set: std::collections::HashSet<String> = self.world.iter().cloned().collect();
        // Collect all deps of everything currently installed.
        loop {
            let before = set.len();
            let deps: Vec<String> = self
                .installed
                .iter()
                .filter(|m| set.contains(&m.name))
                .flat_map(|m| m.depends.iter().cloned())
                .filter_map(|d| Dep::parse(&d).ok().map(|x| x.name))
                .collect();
            for d in deps {
                set.insert(d);
            }
            if set.len() == before {
                break;
            }
        }
        set
    }
}
