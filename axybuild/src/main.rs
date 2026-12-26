//! axybuild — recipe-driven package builder for axyevsi.

mod builder;
mod recipe;

use anyhow::Result;
use builder::Builder;
use clap::{Parser, Subcommand};
use recipe::Recipe;
use std::path::PathBuf;

#[derive(Parser)]
#[command(name = "axybuild", version, about = "axybuild — сборщик пакетов axyevsi из .axyscript")]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Показать распарсенные метаданные рецепта (без сборки).
    Show {
        recipe: PathBuf,
    },
    /// Собрать пакет из рецепта и добавить его в репозиторий.
    Build {
        recipe: PathBuf,
        /// Каталог репозитория (куда класть .axy и index.json).
        #[arg(long, default_value = "./repo")]
        repo: PathBuf,
        /// Рабочий каталог для src/stage.
        #[arg(long, default_value = "./work")]
        work: PathBuf,
    },
    /// Собрать все .axyscript в каталоге.
    BuildAll {
        #[arg(default_value = "./recipes")]
        dir: PathBuf,
        #[arg(long, default_value = "./repo")]
        repo: PathBuf,
        #[arg(long, default_value = "./work")]
        work: PathBuf,
    },
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    match cli.cmd {
        Cmd::Show { recipe } => {
            let r = Recipe::parse_file(&recipe)?;
            println!("name        : {}", r.name);
            println!("version     : {} (release {})", r.version, r.release);
            println!("description : {}", r.description);
            println!("arch        : {}", r.arch);
            println!("license     : {}", r.license);
            println!("url         : {}", r.url);
            println!("depends     : {}", r.depends.join(", "));
            println!("makedepends : {}", r.makedepends.join(", "));
            println!("provides    : {}", r.provides.join(", "));
            println!("sources     : {}", r.sources.join(", "));
            println!("--- build ---\n{}", r.build_script.trim_end());
            println!("--- install ---\n{}", r.install_script.trim_end());
        }
        Cmd::Build { recipe, repo, work } => {
            let r = Recipe::parse_file(&recipe)?;
            let recipe_dir = recipe.parent().unwrap_or_else(|| std::path::Path::new(".")).to_path_buf();
            let b = Builder::new(work);
            println!("Сборка {} {} ...", r.name, r.version);
            let out = b.build(&r, &recipe_dir, &repo)?;
            println!("Готово: {}", out.display());
        }
        Cmd::BuildAll { dir, repo, work } => {
            let mut recipes: Vec<PathBuf> = std::fs::read_dir(&dir)?
                .filter_map(|e| e.ok())
                .map(|e| e.path())
                .filter(|p| p.extension().map(|x| x == "axyscript").unwrap_or(false))
                .collect();
            recipes.sort();
            let mut built = 0;
            for path in recipes {
                let r = Recipe::parse_file(&path)?;
                println!("Сборка {} {} ...", r.name, r.version);
                let recipe_dir = path.parent().unwrap_or_else(|| std::path::Path::new(".")).to_path_buf();
                let b = Builder::new(work.clone());
                match b.build(&r, &recipe_dir, &repo) {
                    Ok(out) => {
                        println!("  -> {}", out.display());
                        built += 1;
                    }
                    Err(e) => eprintln!("  !! {}: {e:#}", r.name),
                }
            }
            println!("Собрано {built} пакет(ов).");
        }
    }
    Ok(())
}
