//! Платформенные помощники: поиск/запуск внешних утилит, обход каталога staged-дерева,
//! сборка squashfs. Всё, что требует Linux (mksquashfs, xorriso, grub), изолировано здесь,
//! чтобы [`crate`] собирался и тестировался и на хосте-разработчике.

use std::path::{Path, PathBuf};
use std::process::Command;

/// Есть ли исполняемая программа в PATH.
pub fn have_cmd(name: &str) -> bool {
    let checker = if cfg!(windows) { "where" } else { "which" };
    Command::new(checker)
        .arg(name)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

/// Запустить команду, вернуть (успех, stdout). Ошибки — в stderr процесса.
pub fn run(cmd: &str, args: &[&str]) -> Result<(), String> {
    eprintln!("  $ {} {}", cmd, args.join(" "));
    let status = Command::new(cmd)
        .args(args)
        .status()
        .map_err(|e| format!("не удалось запустить {cmd}: {e}"))?;
    if !status.success() {
        return Err(format!("команда '{cmd}' завершилась с {status}"));
    }
    Ok(())
}

pub fn run_capture(cmd: &str, args: &[&str]) -> Result<Vec<u8>, String> {
    eprintln!("  $ {} {}", cmd, args.join(" "));
    let out = Command::new(cmd)
        .args(args)
        .output()
        .map_err(|e| format!("не удалось запустить {cmd}: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "команда '{cmd}' завершилась с {}: {}",
            out.status,
            String::from_utf8_lossy(&out.stderr)
        ));
    }
    Ok(out.stdout)
}

/// Собрать чтение всех файлов дерева в список Entry (пути относительно `dir`, `/`-разделители).
pub fn walk_entries(dir: &Path) -> Result<Vec<crate::iso9660::Entry>, String> {
    let mut out = Vec::new();
    walk_rec(dir, dir, &mut out)?;
    Ok(out)
}

fn walk_rec(base: &Path, cur: &Path, out: &mut Vec<crate::iso9660::Entry>) -> Result<(), String> {
    let rd = std::fs::read_dir(cur).map_err(|e| format!("read_dir {}: {e}", cur.display()))?;
    let mut items: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
    items.sort();
    for p in items {
        if p.is_dir() {
            walk_rec(base, &p, out)?;
        } else {
            let rel = p
                .strip_prefix(base)
                .map_err(|e| e.to_string())?
                .to_string_lossy()
                .replace('\\', "/");
            let data = std::fs::read(&p).map_err(|e| format!("read {}: {e}", p.display()))?;
            out.push(crate::iso9660::Entry { path: rel, data });
        }
    }
    Ok(())
}

/// Собрать squashfs из каталога rootfs (нужен mksquashfs на Linux-хосте).
pub fn make_squashfs(rootfs: &Path, out_img: &Path) -> Result<(), String> {
    if !have_cmd("mksquashfs") {
        return Err("mksquashfs не найден (пакет squashfs-tools)".into());
    }
    let out = out_img.to_string_lossy().to_string();
    let root = rootfs.to_string_lossy().to_string();
    run(
        "mksquashfs",
        &[&root, &out, "-noappend", "-comp", "zstd", "-no-progress"],
    )
}

/// Подготовить каталог (очистить и создать).
pub fn fresh_dir(dir: &Path) -> Result<(), String> {
    if dir.exists() {
        std::fs::remove_dir_all(dir).map_err(|e| format!("rm {}: {e}", dir.display()))?;
    }
    std::fs::create_dir_all(dir).map_err(|e| format!("mkdir {}: {e}", dir.display()))
}

/// Копировать файл, создавая родительские каталоги.
pub fn copy_into(dst_root: &Path, rel: &str, src: &Path) -> Result<(), String> {
    let dst = dst_root.join(rel);
    if let Some(p) = dst.parent() {
        std::fs::create_dir_all(p).map_err(|e| format!("mkdir {}: {e}", p.display()))?;
    }
    std::fs::copy(src, &dst).map_err(|e| format!("copy {} -> {}: {e}", src.display(), dst.display()))?;
    Ok(())
}
