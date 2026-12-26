//! Command-line interface for axy.

use crate::config::Config;
use crate::db::Db;
use crate::deps;
use crate::install;
use crate::package::Manifest;
use crate::repo;
use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use std::path::PathBuf;

#[derive(Parser)]
#[command(name = "axy", version, about = "axy — package manager for axyevsi Linux")]
pub struct Cli {
    #[command(subcommand)]
    pub cmd: Cmd,
}

#[derive(Subcommand)]
pub enum Cmd {
    /// Install one or more packages (with dependencies).
    Install {
        packages: Vec<String>,
        /// Refresh the repo index first.
        #[arg(short = 'y', long)]
        refresh: bool,
        /// Mark installed packages as explicitly wanted (world file).
        #[arg(long, default_value_t = true)]
        explicit: bool,
    },
    /// Remove packages and their now-orphaned dependencies.
    Remove {
        packages: Vec<String>,
        /// Do not remove orphaned dependencies.
        #[arg(long)]
        keep_deps: bool,
    },
    /// Upgrade installed packages to the newest available versions.
    Upgrade {
        /// Also refresh the repo index first.
        #[arg(short = 'y', long)]
        refresh: bool,
    },
    /// Search available packages by name/description.
    Search { query: String },
    /// Show detailed information about a package.
    Info { package: String },
    /// List installed packages.
    List {
        /// Only show explicitly-installed (world) packages.
        #[arg(long)]
        world: bool,
    },
    /// Show which package owns a file path.
    Owns { path: String },
    /// Refresh repository indexes.
    Sync,
    /// Verify installed files against recorded manifests (basic integrity).
    Check {
        /// Package to check (all installed if omitted).
        package: Option<String>,
    },
    /// Low-level: build a `.axy` package + update a repo index from a stage dir.
    RepoAdd {
        /// Staging dir containing manifest.json and payload/.
        stage: PathBuf,
        /// Output repository directory.
        repo_dir: PathBuf,
        /// Sign the index with this minisign secret key file.
        #[arg(long)]
        sign_key: Option<PathBuf>,
    },
}

pub fn run(cli: Cli) -> Result<()> {
    let cfg = Config::load();
    match cli.cmd {
        Cmd::Install { packages, refresh, explicit } => cmd_install(&cfg, packages, refresh, explicit),
        Cmd::Remove { packages, keep_deps } => cmd_remove(&cfg, packages, keep_deps),
        Cmd::Upgrade { refresh } => cmd_upgrade(&cfg, refresh),
        Cmd::Search { query } => cmd_search(&cfg, &query),
        Cmd::Info { package } => cmd_info(&cfg, &package),
        Cmd::List { world } => cmd_list(&cfg, world),
        Cmd::Owns { path } => cmd_owns(&cfg, &path),
        Cmd::Sync => cmd_sync(&cfg),
        Cmd::Check { package } => cmd_check(&cfg, package.as_deref()),
        Cmd::RepoAdd { stage, repo_dir, sign_key } => crate::repo_add::repo_add(&stage, &repo_dir, sign_key.as_deref()),
    }
}

fn cmd_install(cfg: &Config, packages: Vec<String>, refresh: bool, explicit: bool) -> Result<()> {
    if packages.is_empty() {
        anyhow::bail!("no packages specified");
    }
    let index = repo::load_or_fetch(cfg, refresh)?;
    let mut db = Db::load(cfg)?;
    let plan = deps::resolve(&index, &db, &packages)?;

    if plan.order.is_empty() {
        println!("All requested packages are already installed.");
        for a in &plan.already {
            println!("  = {a} (up to date)");
        }
        return Ok(());
    }

    println!("Installing {} package(s):", plan.order.len());
    for m in &plan.order {
        println!("  + {} {} ({} bytes)", m.name, m.version, m.size);
    }

    let base = install::primary_repo(cfg);
    for m in &plan.order {
        eprintln!("Installing {} {} ...", m.name, m.version);
        // Only treat as explicit-world if requested directly.
        let is_world = explicit && packages.iter().any(|p| p.split('=').next() == Some(m.name.as_str()));
        install::install_one(cfg, &mut db, m, &base, is_world)?;
    }
    db.save(cfg)?;
    println!("Done. {} package(s) installed.", plan.order.len());
    Ok(())
}

fn cmd_remove(cfg: &Config, packages: Vec<String>, keep_deps: bool) -> Result<()> {
    let mut db = Db::load(cfg)?;
    if packages.is_empty() {
        anyhow::bail!("no packages specified");
    }
    for p in &packages {
        if !db.is_installed(p) {
            anyhow::bail!("package '{p}' is not installed");
        }
    }

    let mut to_remove: Vec<String> = packages.clone();

    if !keep_deps {
        // Collect orphans: deps that were only required by removed packages.
        loop {
            let mut trial = db.clone();
            for name in &to_remove {
                trial.remove(name);
            }
            let required = trial.required_set();
            let mut added = false;
            for m in &db.installed {
                if to_remove.contains(&m.name) {
                    continue;
                }
                if !db.world.contains(&m.name) && !required.contains(&m.name) {
                    to_remove.push(m.name.clone());
                    added = true;
                }
            }
            if !added {
                break;
            }
        }
    }

    for name in &to_remove {
        install::remove_one(cfg, &mut db, name)?;
        println!("  - {name}");
    }
    db.save(cfg)?;
    println!("Removed {} package(s).", to_remove.len());
    Ok(())
}

fn cmd_upgrade(cfg: &Config, refresh: bool) -> Result<()> {
    let index = repo::load_or_fetch(cfg, refresh)?;
    let mut db = Db::load(cfg)?;
    let mut targets: Vec<Manifest> = Vec::new();
    for inst in &db.installed {
        if let Some(newest) = index.find(&inst.name) {
            let cmp = crate::package::version_cmp(
                &format!("{}-{}", newest.version, newest.release),
                &format!("{}-{}", inst.version, inst.release),
            );
            if cmp == std::cmp::Ordering::Greater {
                targets.push(newest.clone());
            }
        }
    }
    if targets.is_empty() {
        println!("System is up to date.");
        return Ok(());
    }
    println!("Upgrading {} package(s):", targets.len());
    for m in &targets {
        println!("  ^ {} -> {}", m.name, m.version);
    }
    let base = install::primary_repo(cfg);
    for m in &targets {
        let is_world = db.world.contains(&m.name);
        install::install_one(cfg, &mut db, m, &base, is_world)?;
    }
    db.save(cfg)?;
    println!("Done. {} package(s) upgraded.", targets.len());
    Ok(())
}

fn cmd_search(cfg: &Config, query: &str) -> Result<()> {
    let index = repo::load_or_fetch(cfg, false)?;
    let q = query.to_lowercase();
    let mut hits = 0;
    for m in &index.packages {
        if m.name.to_lowercase().contains(&q) || m.description.to_lowercase().contains(&q) {
            println!("{:<24} {:<14} {}", m.name, m.version, m.description);
            hits += 1;
        }
    }
    if hits == 0 {
        println!("No packages match '{query}'.");
    }
    Ok(())
}

fn cmd_info(cfg: &Config, package: &str) -> Result<()> {
    let index = repo::load_or_fetch(cfg, false)?;
    let m = index
        .find(package)
        .with_context(|| format!("package '{package}' not found"))?;
    println!("Name        : {}", m.name);
    println!("Version     : {} (release {})", m.version, m.release);
    println!("Arch        : {}", m.arch);
    println!("Description : {}", m.description);
    println!("License     : {}", m.license);
    println!("URL         : {}", m.url);
    println!("Size        : {} bytes", m.size);
    if !m.depends.is_empty() {
        println!("Depends     : {}", m.depends.join(", "));
    }
    if !m.provides.is_empty() {
        println!("Provides    : {}", m.provides.join(", "));
    }
    if !m.conflicts.is_empty() {
        println!("Conflicts   : {}", m.conflicts.join(", "));
    }
    let db = Db::load(cfg)?;
    if let Some(inst) = db.get(&m.name) {
        println!("Installed   : yes (version {})", inst.version);
    } else {
        println!("Installed   : no");
    }
    Ok(())
}

fn cmd_list(cfg: &Config, world_only: bool) -> Result<()> {
    let db = Db::load(cfg)?;
    for m in &db.installed {
        if world_only && !db.world.contains(&m.name) {
            continue;
        }
        println!("{:<24} {}", m.name, m.version);
    }
    Ok(())
}

fn cmd_owns(cfg: &Config, path: &str) -> Result<()> {
    let db = Db::load(cfg)?;
    let needle = path.trim_start_matches('/');
    let mut found = false;
    for m in &db.installed {
        for f in &m.files {
            let rel = f.trim_start_matches('/');
            if rel == needle || needle.starts_with(&format!("{rel}/")) || f.ends_with(needle) {
                println!("{} is owned by {}", path, m.name);
                found = true;
            }
        }
    }
    if !found {
        println!("No package owns {path}");
    }
    Ok(())
}

fn cmd_sync(cfg: &Config) -> Result<()> {
    let index = repo::refresh(cfg)?;
    println!(
        "Synchronized repository index: {} package(s) available.",
        index.packages.len()
    );
    Ok(())
}

fn cmd_check(cfg: &Config, package: Option<&str>) -> Result<()> {
    let db = Db::load(cfg)?;
    let mut missing = 0;
    for m in &db.installed {
        if let Some(p) = package {
            if m.name != p {
                continue;
            }
        }
        for f in &m.files {
            let rel = f.trim_start_matches('/');
            let path = cfg.root.join(rel);
            if !path.exists() && !f.ends_with('/') {
                eprintln!("MISSING: {} (from {})", f, m.name);
                missing += 1;
            }
        }
    }
    if missing == 0 {
        println!("All recorded files present.");
    } else {
        anyhow::bail!("{missing} file(s) missing");
    }
    Ok(())
}
