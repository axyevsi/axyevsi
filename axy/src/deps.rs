//! Dependency resolution against a repository index + installed db.

use crate::db::Db;
use crate::package::{Dep, Manifest};
use crate::repo::Index;
use anyhow::{Context, Result};
use std::collections::{BTreeMap, HashSet};

/// A resolved install plan: packages in dependency-first order.
#[derive(Debug, Default)]
pub struct Plan {
    /// Ordered list of packages to install (deps before dependents).
    pub order: Vec<Manifest>,
    /// Names that were already installed (satisfied, not reinstalled).
    pub already: Vec<String>,
}

/// Build an install plan for the requested package specs against `index`,
/// considering what is already installed in `db`.
pub fn resolve(index: &Index, db: &Db, requested: &[String]) -> Result<Plan> {
    let mut plan = Plan::default();
    let mut visiting: HashSet<String> = HashSet::new();
    let mut done: HashSet<String> = HashSet::new();

    for want in requested {
        let m = index
            .find(want)
            .with_context(|| format!("package not found in repositories: {want}"))?
            .clone();
        visit(&m, index, db, &mut plan, &mut visiting, &mut done)?;
    }
    Ok(plan)
}

fn visit(
    m: &Manifest,
    index: &Index,
    db: &Db,
    plan: &mut Plan,
    visiting: &mut HashSet<String>,
    done: &mut HashSet<String>,
) -> Result<()> {
    if done.contains(&m.name) {
        return Ok(());
    }
    // Already installed and version satisfies → skip.
    if let Some(inst) = db.get(&m.name) {
        let cmp = crate::package::version_cmp(&inst.version, &m.version);
        if cmp != std::cmp::Ordering::Less {
            plan.already.push(m.name.clone());
            done.insert(m.name.clone());
            return Ok(());
        }
    }
    if visiting.contains(&m.name) {
        anyhow::bail!("dependency cycle detected at package '{}'", m.name);
    }
    visiting.insert(m.name.clone());

    for dstr in &m.depends {
        let dep = Dep::parse(dstr)?;
        // Satisfied by an installed package?
        if let Some(inst) = db.get(&dep.name) {
            if dep.satisfied_by(&inst.version) {
                continue;
            }
        }
        // Satisfied by a provide?
        if provided(db, &dep) {
            continue;
        }
        // Otherwise pull it from the index.
        let depm = index.find(&dep.name).with_context(|| {
            format!(
                "unresolved dependency '{}' required by '{}'",
                dep.name, m.name
            )
        })?;
        if dep.version.is_some() && !dep.satisfied_by(&depm.version) {
            anyhow::bail!(
                "dependency '{}' requires {}, but repo has {}",
                dep.name,
                dep.version.clone().unwrap_or_default(),
                depm.version
            );
        }
        visit(depm, index, db, plan, visiting, done)?;
    }

    visiting.remove(&m.name);
    if !done.contains(&m.name) {
        plan.order.push(m.clone());
        done.insert(m.name.clone());
    }
    Ok(())
}

fn provided(db: &Db, dep: &Dep) -> bool {
    db.installed.iter().any(|m| {
        m.provides.iter().any(|p| {
            let pname = p.split('=').next().unwrap_or(p);
            pname == dep.name
        })
    })
}

/// Reverse-dependency map: for each installed package name → packages that
/// depend on it. Used by `axy remove`.
pub fn reverse_deps(db: &Db) -> BTreeMap<String, Vec<String>> {
    let mut rev: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for m in &db.installed {
        for d in &m.depends {
            if let Ok(dep) = Dep::parse(d) {
                rev.entry(dep.name).or_default().push(m.name.clone());
            }
        }
    }
    rev
}
