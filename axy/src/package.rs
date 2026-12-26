//! Package manifest model, shared by `.axy` archives and the repo index.

use serde::{Deserialize, Serialize};

/// A single package manifest. Stored as `manifest.json` inside every `.axy`
/// archive and mirrored (without `files`) in the repository index.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Manifest {
    pub name: String,
    pub version: String,
    #[serde(default = "default_release")]
    pub release: u32,
    #[serde(default)]
    pub description: String,
    #[serde(default = "default_arch")]
    pub arch: String,
    #[serde(default)]
    pub license: String,
    #[serde(default)]
    pub url: String,
    /// Runtime dependencies, e.g. `glibc>=2.38`.
    #[serde(default)]
    pub depends: Vec<String>,
    /// Capabilities this package provides (used for virtual deps).
    #[serde(default)]
    pub provides: Vec<String>,
    /// Packages this one conflicts with.
    #[serde(default)]
    pub conflicts: Vec<String>,
    /// Files installed by the package (absolute paths within root).
    #[serde(default)]
    pub files: Vec<String>,
    /// Compressed archive size in bytes.
    #[serde(default)]
    pub size: u64,
    /// sha256 of the `.axy` archive.
    #[serde(default)]
    pub sha256: String,
}

fn default_release() -> u32 {
    1
}
fn default_arch() -> String {
    "x86_64".to_string()
}

impl Manifest {
    /// `name-version-release` identifier.
    pub fn full_id(&self) -> String {
        format!("{}-{}-{}", self.name, self.version, self.release)
    }

    /// `name=version` (with release only if >1).
    pub fn versioned(&self) -> String {
        if self.release > 1 {
            format!("{}={}-{}", self.name, self.version, self.release)
        } else {
            format!("{}={}", self.name, self.version)
        }
    }
}

/// A dependency constraint parsed from a string like `foo>=1.2`.
#[derive(Debug, Clone)]
pub struct Dep {
    pub name: String,
    pub op: DepOp,
    pub version: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DepOp {
    Any,
    Ge,
    Le,
    Eq,
    Gt,
    Lt,
}

impl Dep {
    pub fn parse(s: &str) -> anyhow::Result<Self> {
        let s = s.trim();
        let ops = [(">=", DepOp::Ge), ("<=", DepOp::Le), ("==", DepOp::Eq), ("=", DepOp::Eq), (">", DepOp::Gt), ("<", DepOp::Lt)];
        for (tok, op) in ops {
            if let Some(idx) = s.find(tok) {
                let name = s[..idx].trim().to_string();
                let version = s[idx + tok.len()..].trim().to_string();
                if name.is_empty() {
                    anyhow::bail!("invalid dependency: {s}");
                }
                return Ok(Dep {
                    name,
                    op,
                    version: Some(version),
                });
            }
        }
        Ok(Dep {
            name: s.to_string(),
            op: DepOp::Any,
            version: None,
        })
    }

    /// Does `version` (a concrete version string) satisfy this dependency?
    pub fn satisfied_by(&self, version: &str) -> bool {
        let want = match &self.version {
            None => return true,
            Some(v) => v,
        };
        let cmp = version_cmp(version, want);
        match self.op {
            DepOp::Any => true,
            DepOp::Eq => cmp == std::cmp::Ordering::Equal,
            DepOp::Ge => cmp != std::cmp::Ordering::Less,
            DepOp::Le => cmp != std::cmp::Ordering::Greater,
            DepOp::Gt => cmp == std::cmp::Ordering::Greater,
            DepOp::Lt => cmp == std::cmp::Ordering::Less,
        }
    }
}

/// Naive dotted version comparison (`1.2.10` > `1.2.9`). Good enough for axy.
pub fn version_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    let split = |s: &str| -> Vec<String> {
        s.split(|c: char| c == '.' || c == '-' || c == '_')
            .map(|x| x.to_string())
            .collect()
    };
    let av = split(a);
    let bv = split(b);
    for i in 0..av.len().max(bv.len()) {
        let x = av.get(i).map(String::as_str).unwrap_or("0");
        let y = bv.get(i).map(String::as_str).unwrap_or("0");
        let ord = match (x.parse::<u64>(), y.parse::<u64>()) {
            (Ok(nx), Ok(ny)) => nx.cmp(&ny),
            _ => x.cmp(y),
        };
        if ord != Ordering::Equal {
            return ord;
        }
    }
    Ordering::Equal
}
