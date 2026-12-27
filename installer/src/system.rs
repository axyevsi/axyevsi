//! Системные операции установки. Абстрагированы трейтом, чтобы установщик
//! можно было прогонять в dry-run/тестах без реальных изменений на диске.

use anyhow::{Context, Result};
use std::path::{Path, PathBuf};
use std::process::Command;

/// Параметры базовой конфигурации системы (шаг «Система» в мастере).
#[derive(Debug, Clone)]
pub struct SystemConfig {
    pub hostname: String,
    pub timezone: String,
    pub locale: String,
    pub keymap: String,
}

impl Default for SystemConfig {
    fn default() -> Self {
        SystemConfig {
            hostname: "axyevsi".into(),
            timezone: "UTC".into(),
            locale: "en_US.UTF-8".into(),
            keymap: "us".into(),
        }
    }
}

/// Что установщик умеет делать с системой.
pub trait Installer {
    fn partition_and_format(&mut self, disk: &str, root_fs: &str) -> Result<()>;
    fn mount_target(&mut self, disk: &str, root: &Path) -> Result<()>;
    fn bootstrap_packages(&mut self, root: &Path, packages: &[String]) -> Result<()>;
    fn write_os_release(&mut self, root: &Path) -> Result<()>;
    fn configure_system(&mut self, root: &Path, cfg: &SystemConfig) -> Result<()>;
    fn create_user(&mut self, root: &Path, username: &str, password: &str) -> Result<()>;
    fn install_bootloader(&mut self, disk: &str, root: &Path) -> Result<()>;
    fn finalize(&mut self, root: &Path) -> Result<()>;
}

/// Раздел-устройство для диска: `/dev/sda` -> `/dev/sda3`, `/dev/nvme0n1` -> `/dev/nvme0n1p3`.
fn part(disk: &str, n: u32) -> String {
    if disk.contains("nvme") || disk.contains("mmcblk") {
        format!("{disk}p{n}")
    } else {
        format!("{disk}{n}")
    }
}

/// Реальная установка (требует root на Linux-хосте/ISO).
pub struct RealSystem {
    pub repo: String,
    pub dry: bool,
}

impl RealSystem {
    pub fn new(repo: String, dry: bool) -> Self {
        RealSystem { repo, dry }
    }

    fn sh(&self, cmd: &str) -> Result<()> {
        if self.dry {
            eprintln!("  [dry-run] {cmd}");
            return Ok(());
        }
        eprintln!("  $ {cmd}");
        let status = Command::new("sh")
            .arg("-c")
            .arg(cmd)
            .status()
            .with_context(|| format!("running: {cmd}"))?;
        if !status.success() {
            anyhow::bail!("command failed ({status}): {cmd}");
        }
        Ok(())
    }

    fn write_file(&self, root: &Path, rel: &str, content: &str) -> Result<()> {
        let path = root.join(rel);
        if self.dry {
            eprintln!("  [dry-run] write {}", path.display());
            return Ok(());
        }
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(&path, content)
            .with_context(|| format!("writing {}", path.display()))?;
        Ok(())
    }
}

impl Installer for RealSystem {
    fn partition_and_format(&mut self, disk: &str, root_fs: &str) -> Result<()> {
        // GPT: 1=EFI(512M), 2=swap(4G), 3=root(остальное).
        self.sh(&format!(
            "parted -s {disk} mklabel gpt \
             mkpart ESP fat32 1MiB 513MiB set 1 esp on \
             mkpart swap linux-swap 513MiB 4609MiB \
             mkpart root {root_fs} 4609MiB 100%"
        ))?;
        self.sh(&format!("mkfs.fat -F32 {}", part(disk, 1)))?;
        self.sh(&format!("mkswap {} && swapon {}", part(disk, 2), part(disk, 2)))?;
        if root_fs == "xfs" {
            self.sh(&format!("mkfs.xfs -f {}", part(disk, 3)))?;
        } else if root_fs == "btrfs" {
            self.sh(&format!("mkfs.btrfs -f {}", part(disk, 3)))?;
        } else {
            self.sh(&format!("mkfs.ext4 -F {}", part(disk, 3)))?;
        }
        Ok(())
    }

    fn mount_target(&mut self, disk: &str, root: &Path) -> Result<()> {
        self.sh(&format!("mount {} {}", part(disk, 3), root.display()))?;
        self.sh(&format!("mkdir -p {}/boot/efi", root.display()))?;
        self.sh(&format!("mount {} {}/boot/efi", part(disk, 1), root.display()))?;
        Ok(())
    }

    fn bootstrap_packages(&mut self, root: &Path, packages: &[String]) -> Result<()> {
        // Установка через наш собственный пакетный менеджер axy в target.
        let list = packages.join(" ");
        self.sh(&format!(
            "AXY_ROOT='{}' AXY_REPOS='{}' axy sync",
            root.display(),
            self.repo
        ))?;
        self.sh(&format!(
            "AXY_ROOT='{}' AXY_REPOS='{}' axy install {}",
            root.display(),
            self.repo,
            list
        ))?;
        Ok(())
    }

    fn write_os_release(&mut self, root: &Path) -> Result<()> {
        let content = "NAME=\"axyevsi\"\nID=axyevsi\nPRETTY_NAME=\"axyevsi Linux\"\nVERSION=\"0.1 (wine)\"\nVERSION_ID=\"0.1\"\nHOME_URL=\"https://axyevsi.org\"\n";
        self.write_file(root, "etc/os-release", content)
    }

    fn configure_system(&mut self, root: &Path, cfg: &SystemConfig) -> Result<()> {
        self.write_file(root, "etc/hostname", &format!("{}\n", cfg.hostname))?;
        self.write_file(
            root,
            "etc/hosts",
            &format!(
                "127.0.0.1\tlocalhost\n127.0.1.1\t{}\n::1\t\tlocalhost\n",
                cfg.hostname
            ),
        )?;
        self.write_file(root, "etc/locale.conf", &format!("LANG={}\n", cfg.locale))?;
        self.write_file(root, "etc/locale.gen", &format!("{} UTF-8\n", cfg.locale))?;
        self.write_file(root, "etc/vconsole.conf", &format!("KEYMAP={}\n", cfg.keymap))?;
        // Часовой пояс — симлинк на zoneinfo.
        self.sh(&format!(
            "ln -sf /usr/share/zoneinfo/{} {}/etc/localtime",
            cfg.timezone,
            root.display()
        ))?;
        // Генерация локалей внутри целевой системы.
        self.sh(&format!("chroot '{}' locale-gen", root.display()))?;
        Ok(())
    }

    fn create_user(&mut self, root: &Path, username: &str, password: &str) -> Result<()> {
        self.sh(&format!(
            "chroot '{}' useradd -m -G wheel,video,audio -s /usr/bin/bash {}",
            root.display(),
            username
        ))?;
        // Пароль через chpasswd.
        self.sh(&format!(
            "echo '{}:{}' | chroot '{}' chpasswd",
            username,
            password,
            root.display()
        ))?;
        Ok(())
    }

    fn install_bootloader(&mut self, disk: &str, root: &Path) -> Result<()> {
        // EFI vs BIOS определяется наличием /sys/firmware/efi.
        let efi = Path::new("/sys/firmware/efi").exists();
        if efi {
            self.sh(&format!(
                "chroot '{}' grub-install --target=x86_64-efi --efi-directory=/boot/efi --bootloader-id=axyevsi --recheck",
                root.display()
            ))?;
        } else {
            self.sh(&format!(
                "chroot '{}' grub-install --target=i386-pc --recheck {}",
                root.display(),
                disk
            ))?;
        }
        self.sh(&format!(
            "chroot '{}' grub-mkconfig -o /boot/grub/grub.cfg",
            root.display()
        ))?;
        Ok(())
    }

    fn finalize(&mut self, root: &Path) -> Result<()> {
        // fstab по смонтированным FS.
        self.sh(&format!(
            "genfstab -U '{}' >> '{}'/etc/fstab",
            root.display(),
            root.display()
        ))?;
        Ok(())
    }
}

/// Заглушка, которая ничего не делает — для dry-run в TUI по умолчанию.
pub struct DryRun {
    pub log: Vec<String>,
}

impl DryRun {
    pub fn new() -> Self {
        DryRun { log: Vec::new() }
    }
    fn rec(&mut self, s: &str) {
        eprintln!("  [dry-run] {s}");
        self.log.push(s.to_string());
    }
}

impl Default for DryRun {
    fn default() -> Self {
        Self::new()
    }
}

impl Installer for DryRun {
    fn partition_and_format(&mut self, disk: &str, root_fs: &str) -> Result<()> {
        self.rec(&format!("partition+format {disk} ({root_fs})"));
        Ok(())
    }
    fn mount_target(&mut self, disk: &str, root: &Path) -> Result<()> {
        self.rec(&format!("mount {disk} -> {}", root.display()));
        Ok(())
    }
    fn bootstrap_packages(&mut self, root: &Path, packages: &[String]) -> Result<()> {
        self.rec(&format!(
            "axy install {} -> {}",
            packages.join(", "),
            root.display()
        ));
        Ok(())
    }
    fn write_os_release(&mut self, root: &Path) -> Result<()> {
        self.rec(&format!("write {}/etc/os-release", root.display()));
        Ok(())
    }
    fn configure_system(&mut self, root: &Path, cfg: &SystemConfig) -> Result<()> {
        self.rec(&format!(
            "configure {} (host={} tz={} locale={} keymap={})",
            root.display(),
            cfg.hostname,
            cfg.timezone,
            cfg.locale,
            cfg.keymap
        ));
        Ok(())
    }
    fn create_user(&mut self, _root: &Path, user: &str, _pw: &str) -> Result<()> {
        self.rec(&format!("create user {user}"));
        Ok(())
    }
    fn install_bootloader(&mut self, disk: &str, root: &Path) -> Result<()> {
        self.rec(&format!("bootloader on {disk} (root {})", root.display()));
        Ok(())
    }
    fn finalize(&mut self, root: &Path) -> Result<()> {
        self.rec(&format!("fstab + finalize {}", root.display()));
        Ok(())
    }
}

/// Список дисков (Linux): /sys/block, отфильтрованный до реальных устройств.
/// Возвращает (имя, размер_ГБ, модель).
pub fn detect_disks_detailed() -> Vec<(String, Option<u64>, String)> {
    let mut out = Vec::new();
    if let Ok(rd) = std::fs::read_dir("/sys/block") {
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if name.starts_with("loop") || name.starts_with("ram") || name.starts_with("dm-") {
                continue;
            }
            // Размер в 512-байтных секторах.
            let size_gb = std::fs::read_to_string(format!("/sys/block/{name}/size"))
                .ok()
                .and_then(|s| s.trim().parse::<u64>().ok())
                .map(|sectors| sectors * 512 / 1_000_000_000);
            let model = std::fs::read_to_string(format!("/sys/block/{name}/device/model"))
                .map(|s| s.trim().to_string())
                .unwrap_or_default();
            out.push((format!("/dev/{name}"), size_gb, model));
        }
    }
    out.sort();
    out
}

/// Упрощённый список дисков (только имена устройств) для TUI-списка.
pub fn detect_disks() -> Vec<String> {
    detect_disks_detailed()
        .into_iter()
        .map(|(dev, _, _)| dev)
        .collect()
}

/// Куда по умолчанию монтировать будущую систему.
pub fn default_root() -> PathBuf {
    PathBuf::from("/mnt/axyevsi")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn partitions_naming_for_sata_and_nvme() {
        assert_eq!(part("/dev/sda", 3), "/dev/sda3");
        assert_eq!(part("/dev/nvme0n1", 1), "/dev/nvme0n1p1");
        assert_eq!(part("/dev/mmcblk0", 2), "/dev/mmcblk0p2");
    }

    #[test]
    fn dry_run_records_all_steps() {
        let mut d = DryRun::new();
        let root = Path::new("/mnt/axyevsi");
        d.partition_and_format("/dev/sda", "ext4").unwrap();
        d.mount_target("/dev/sda", root).unwrap();
        d.bootstrap_packages(root, &["glibc".into(), "bash".into()]).unwrap();
        d.write_os_release(root).unwrap();
        d.configure_system(root, &SystemConfig::default()).unwrap();
        d.create_user(root, "user", "pw").unwrap();
        d.install_bootloader("/dev/sda", root).unwrap();
        d.finalize(root).unwrap();
        assert_eq!(d.log.len(), 8);
        assert!(d.log[2].contains("glibc"));
    }

    #[test]
    fn default_config_is_sane() {
        let c = SystemConfig::default();
        assert_eq!(c.hostname, "axyevsi");
        assert_eq!(c.locale, "en_US.UTF-8");
        assert!(!c.timezone.is_empty());
        assert!(!c.keymap.is_empty());
    }
}
