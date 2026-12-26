//! `.axyscript` recipe parser.
//!
//! Формат — line-based:
//! ```text
//! name        hello
//! version     2.1.0
//! release     1
//! description "..."
//! depends     glibc>=2.38, libfoo
//! defines     some=val            # опционально
//! source      https://.../foo.tar.gz
//! build:
//!     ./configure --prefix=/usr
//!     make -j"$(nproc)"
//! install:
//!     make DESTDIR="$STAGE/payload" install
//! ```
//!
//! Метаданные — строки `key value` до первой секции (`build:` / `install:`).
//! Тело секции — строки с отступом (сохраняется как shell-скрипт).

use anyhow::{Context, Result};
use std::path::Path;

#[derive(Debug, Clone, Default)]
pub struct Recipe {
    pub name: String,
    pub version: String,
    pub release: u32,
    pub description: String,
    pub arch: String,
    pub license: String,
    pub url: String,
    pub depends: Vec<String>,
    pub makedepends: Vec<String>,
    pub provides: Vec<String>,
    pub conflicts: Vec<String>,
    pub sources: Vec<String>,
    pub build_script: String,
    pub install_script: String,
}

#[derive(PartialEq)]
enum Section {
    Meta,
    Build,
    Install,
}

impl Recipe {
    pub fn parse_file(path: &Path) -> Result<Self> {
        let text = std::fs::read_to_string(path)
            .with_context(|| format!("reading recipe {}", path.display()))?;
        Self::parse(&text).with_context(|| format!("parsing recipe {}", path.display()))
    }

    pub fn parse(text: &str) -> Result<Self> {
        let mut r = Recipe {
            release: 1,
            arch: "x86_64".to_string(),
            ..Default::default()
        };
        let mut section = Section::Meta;

        for raw in text.lines() {
            let line = raw;

            // Section headers (no indentation, exactly "build:"/"install:").
            let trimmed = line.trim_end();
            if trimmed == "build:" || trimmed == "install:" {
                section = if trimmed == "build:" {
                    Section::Build
                } else {
                    Section::Install
                };
                continue;
            }

            match section {
                Section::Build => {
                    r.build_script.push_str(line);
                    r.build_script.push('\n');
                }
                Section::Install => {
                    r.install_script.push_str(line);
                    r.install_script.push('\n');
                }
                Section::Meta => {
                    let t = line.trim();
                    if t.is_empty() || t.starts_with('#') {
                        continue;
                    }
                    let (key, val) = match t.split_once(|c: char| c.is_whitespace()) {
                        Some((k, v)) => (k, v.trim()),
                        None => (t, ""),
                    };
                    let val = strip_quotes(val);
                    match key {
                        "name" => r.name = val.to_string(),
                        "version" => r.version = val.to_string(),
                        "release" => r.release = val.parse().unwrap_or(1),
                        "description" => r.description = val.to_string(),
                        "arch" => r.arch = val.to_string(),
                        "license" => r.license = val.to_string(),
                        "url" => r.url = val.to_string(),
                        "depends" => r.depends = split_list(val),
                        "makedepends" => r.makedepends = split_list(val),
                        "provides" => r.provides = split_list(val),
                        "conflicts" => r.conflicts = split_list(val),
                        "source" => r.sources.push(val.to_string()),
                        // ignore unknown keys (e.g. defines)
                        _ => {}
                    }
                }
            }
        }

        if r.name.is_empty() {
            anyhow::bail!("recipe is missing a `name`");
        }
        if r.version.is_empty() {
            anyhow::bail!("recipe is missing a `version`");
        }
        Ok(r)
    }

    /// Build a manifest skeleton (files/size/sha256 filled later by repo-add).
    pub fn manifest(&self) -> axy::package::Manifest {
        axy::package::Manifest {
            name: self.name.clone(),
            version: self.version.clone(),
            release: self.release,
            description: self.description.clone(),
            arch: self.arch.clone(),
            license: self.license.clone(),
            url: self.url.clone(),
            depends: self.depends.clone(),
            provides: self.provides.clone(),
            conflicts: self.conflicts.clone(),
            files: Vec::new(),
            size: 0,
            sha256: String::new(),
        }
    }
}

fn strip_quotes(s: &str) -> &str {
    let s = s.trim();
    if (s.starts_with('"') && s.ends_with('"')) || (s.starts_with('\'') && s.ends_with('\'')) {
        &s[1..s.len().saturating_sub(1)]
    } else {
        s
    }
}

fn split_list(s: &str) -> Vec<String> {
    s.split(&[',', ' '][..])
        .map(|x| x.trim().to_string())
        .filter(|x| !x.is_empty())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_basic() {
        let text = r#"
name hello
version 2.1.0
release 2
description "GNU Hello"
depends glibc>=2.38, libfoo
provides hello-impl=2.1
source https://x/hello.tar.gz
build:
    ./configure
    make
install:
    make DESTDIR="$STAGE/payload" install
"#;
        let r = Recipe::parse(text).unwrap();
        assert_eq!(r.name, "hello");
        assert_eq!(r.version, "2.1.0");
        assert_eq!(r.release, 2);
        assert_eq!(r.description, "GNU Hello");
        assert_eq!(r.depends, vec!["glibc>=2.38", "libfoo"]);
        assert_eq!(r.provides, vec!["hello-impl=2.1"]);
        assert!(r.build_script.contains("./configure"));
        assert!(r.install_script.contains("DESTDIR"));
    }
}
