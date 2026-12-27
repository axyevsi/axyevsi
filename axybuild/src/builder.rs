//! Recipe build engine: fetch sources, run build/install scripts, produce a
//! `.axy` package via `axy::repo_add`.

use crate::recipe::Recipe;
use anyhow::{Context, Result};
use std::path::{Path, PathBuf};

pub struct Builder {
    pub work: PathBuf,
}

impl Builder {
    pub fn new(work: PathBuf) -> Self {
        Builder { work }
    }

    /// Build a recipe into `repo_dir`. Returns the produced archive path.
    pub fn build(&self, recipe: &Recipe, recipe_dir: &Path, repo_dir: &Path) -> Result<PathBuf> {
        let srcdir = self.work.join("src").join(&recipe.name);
        let pkgdir = self.work.join("stage").join(&recipe.name);
        let _ = std::fs::remove_dir_all(&srcdir);
        let _ = std::fs::remove_dir_all(&pkgdir);
        std::fs::create_dir_all(&srcdir)?;
        std::fs::create_dir_all(pkgdir.join("payload"))?;

        // 1. Sources: fetch from URL or copy `local:` path.
        if recipe.sources.is_empty() {
            // No sources: run build/install directly in srcdir (e.g. local crate).
            self.run_if_nonempty(&recipe.build_script, &srcdir, recipe, recipe_dir, &pkgdir)?;
        } else {
            let mut first = true;
            for src in &recipe.sources {
                let fetched = self.fetch_source(src, &srcdir, recipe_dir)?;
                // Extract archives into srcdir (first one defines source tree).
                if let Some(path) = fetched {
                    if looks_like_archive(&path) {
                        extract_archive(&path, &srcdir)?;
                        let _ = std::fs::remove_file(&path);
                        first = false;
                    } else if first {
                        // Non-archive local file: just leave it; treat srcdir as tree.
                        first = false;
                    }
                }
            }
            // Most tarballs unpack into a single top-level directory
            // (e.g. hello-2.12.1/). Build/install from inside it, like `$srcdir`
            // in makepkg, instead of the wrapper directory.
            let build_dir = effective_source_dir(&srcdir);
            self.run_if_nonempty(&recipe.build_script, &build_dir, recipe, recipe_dir, &pkgdir)?;
        }

        // 2. Install script must produce $STAGE/payload.
        let build_dir = effective_source_dir(&srcdir);
        self.run_script("install", &recipe.install_script, &build_dir, recipe, recipe_dir, &pkgdir)?;

        // 3. Ensure payload exists.
        if !pkgdir.join("payload").exists() {
            anyhow::bail!("install script produced no $STAGE/payload directory");
        }

        // 4. Write manifest.json into the stage.
        let manifest = recipe.manifest();
        let mpath = pkgdir.join("manifest.json");
        std::fs::write(&mpath, serde_json::to_vec_pretty(&manifest)?)?;

        // 5. Build package + update repo index.
        std::fs::create_dir_all(repo_dir)?;
        axy::repo_add::repo_add(&pkgdir, repo_dir, None)?;

        let out = repo_dir.join(format!(
            "{}-{}-{}.axy",
            recipe.name, recipe.version, recipe.release
        ));
        Ok(out)
    }

    /// Fetch a source entry. Returns a local path if downloaded/extracted.
    fn fetch_source(&self, src: &str, srcdir: &Path, recipe_dir: &Path) -> Result<Option<PathBuf>> {
        // local:<path> — path relative to recipe dir.
        if let Some(rest) = src.strip_prefix("local:") {
            let p = resolve_local(rest, recipe_dir);
            if p.is_dir() {
                copy_dir_contents(&p, srcdir)?;
                return Ok(None);
            }
            let dest = srcdir.join(p.file_name().unwrap_or_default());
            std::fs::copy(&p, &dest).with_context(|| format!("copying local {}", p.display()))?;
            return Ok(Some(dest));
        }
        // Only take the URL part (drop any ":: sha256" suffix).
        let url = src.split("::").next().unwrap().trim();
        if !url.starts_with("http://") && !url.starts_with("https://") {
            anyhow::bail!("unsupported source: {url}");
        }
        let fname = url.rsplit('/').next().unwrap_or("source.bin").to_string();
        let dest = srcdir.join(&fname);
        eprintln!("  source: {url}");
        let bytes = axy::fetch::get(url).with_context(|| format!("downloading {url}"))?;
        std::fs::write(&dest, bytes)?;
        Ok(Some(dest))
    }

    fn run_if_nonempty(
        &self,
        script: &str,
        cwd: &Path,
        recipe: &Recipe,
        recipe_dir: &Path,
        pkgdir: &Path,
    ) -> Result<()> {
        self.run_script("build", script, cwd, recipe, recipe_dir, pkgdir)
    }

    fn run_script(
        &self,
        phase: &str,
        script: &str,
        cwd: &Path,
        recipe: &Recipe,
        recipe_dir: &Path,
        pkgdir: &Path,
    ) -> Result<()> {
        let trimmed = script.trim();
        if trimmed.is_empty() {
            return Ok(());
        }
        eprintln!("  {phase}: running script (cwd={})", cwd.display());

        // Write script to a temp file and invoke via `sh`.
        let script_path = self.work.join(format!("{}-{}.sh", recipe.name, phase));
        let mut full = String::from("set -e\n");
        full.push_str(script);
        full.push('\n');
        std::fs::write(&script_path, full)?;

        let mut cmd = std::process::Command::new(sh_program());
        cmd.arg(&script_path)
            .current_dir(cwd)
            .env("STAGE", pkgdir)
            .env("PKG", &recipe.name)
            .env("RECIPE_DIR", recipe_dir)
            .env("SRCDIR", cwd)
            .env("PKG_VERSION", &recipe.version)
            .env("PKG_RELEASE", recipe.release.to_string());

        let status = cmd
            .status()
            .with_context(|| format!("failed to launch shell for {phase}"))?;
        if !status.success() {
            anyhow::bail!("{phase} script failed for {} ({status})", recipe.name);
        }
        Ok(())
    }
}

/// Locate a POSIX shell: `sh` on Unix, Git bash on Windows dev boxes.
fn sh_program() -> String {
    if cfg!(windows) {
        // Try Git bash locations.
        for p in [
            r"C:\Program Files\Git\bin\sh.exe",
            r"C:\Program Files\Git\usr\bin\sh.exe",
        ] {
            if Path::new(p).exists() {
                return p.to_string();
            }
        }
        "sh".to_string()
    } else {
        "sh".to_string()
    }
}

fn resolve_local(rest: &str, recipe_dir: &Path) -> PathBuf {
    let p = Path::new(rest);
    if p.is_absolute() {
        p.to_path_buf()
    } else {
        recipe_dir.join(rest)
    }
}

/// If `srcdir` contains exactly one directory (the usual result of extracting a
/// release tarball) — ignoring leftover archive files — return that
/// subdirectory; otherwise return `srcdir` unchanged.
fn effective_source_dir(srcdir: &Path) -> PathBuf {
    if let Ok(entries) = std::fs::read_dir(srcdir) {
        let dirs: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_dir())
            .collect();
        if dirs.len() == 1 {
            return dirs[0].clone();
        }
    }
    srcdir.to_path_buf()
}

fn looks_like_archive(p: &Path) -> bool {
    let name = p.file_name().unwrap_or_default().to_string_lossy();
    name.ends_with(".tar.gz")
        || name.ends_with(".tgz")
        || name.ends_with(".tar.xz")
        || name.ends_with(".tar.zst")
        || name.ends_with(".tar.bz2")
        || name.ends_with(".zip")
        || name.ends_with(".tar")
}

fn extract_archive(path: &Path, dest: &Path) -> Result<()> {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let status = if name.ends_with(".zip") {
        std::process::Command::new("unzip")
            .arg("-q")
            .arg(path)
            .arg("-d")
            .arg(dest)
            .status()
    } else {
        // tar handles gz/xz/bz2/zst transparently on modern tar.
        std::process::Command::new("tar")
            .arg("-xf")
            .arg(path)
            .arg("-C")
            .arg(dest)
            .status()
    };
    match status {
        Ok(s) if s.success() => Ok(()),
        Ok(s) => anyhow::bail!("extraction failed for {} ({s})", path.display()),
        Err(e) => anyhow::bail!("failed to run extractor: {e}"),
    }
}

fn copy_dir_contents(src: &Path, dst: &Path) -> Result<()> {
    std::fs::create_dir_all(dst)?;
    for entry in std::fs::read_dir(src)? {
        let entry = entry?;
        let path = entry.path();
        let target = dst.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_dir_contents(&path, &target)?;
        } else {
            std::fs::copy(&path, &target)?;
        }
    }
    Ok(())
}
