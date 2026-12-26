//! Системные операции установки. Абстрагированы трейтом, чтобы установщик
//! можно было прогонять в dry-run/тестах без реальных изменений на диске.

use anyhow::{Context, Result};
use std::path::{Path, PathBuf};
use std::process::Command;

/// Что установщик умеет делать с системой.
pub trait Installer {
    fn partition_and_format(&mut self, disk: &str, root_fs: &str) -> Result<()>;
    fn mount_target(&mut self, disk: &str, root: &Path) -> Result<()>;
    fn bootstrap_packages(&mut self, root: &Path, packages: &[String]) -> Result<()>;
    fn write_os_release(&mut self, root: &Path) -> Result<()>;
    fn create_user(&mut self, root: &Path, username: &str, password: &str) -> Result<()>;
    fn install_bootloader(&mut self, disk: &str, root: &Path) -> Result<()>;
    fn finalize(&mut self, root: &Path) -> Result<()>;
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
}

impl Installer for RealSystem {
    fn partition_and_format(&mut self, disk: &str, root_fs: &str) -> Result<()> {
        // GPT: 1=EFI(512M), 2=swap(4G), 3=root(остальное).
        let part = if disk.contains("nvme") {
            format!("{disk}p")
        } else {
            format!("{disk}")
        };
        self.sh(&format!(
            "parted -s {disk} mklabel gpt \
             mkpart ESP fat32 1MiB 513MiB set 1 esp on \
             mkpart swap linux-swap 513MiB 4609MiB \
             mkpart root {root_fs} 4609MiB 100%"
        ))?;
        self.sh(&format!("mkfs.fat -F32 {part}1"))?;
        self.sh(&format!("mkswap {part}2 && swapon {part}2"))?;
        if root_fs == "xfs" {
            self.sh(&format!("mkfs.xfs -f {part}3"))?;
        } else {
            self.sh(&format!("mkfs.ext4 -F {part}3"))?;
        }
        Ok(())
    }

    fn mount_target(&mut self, disk: &str, root: &Path) -> Result<()> {
        let part = if disk.contains("nvme") {
            format!("{disk}p")
        } else {
            format!("{disk}")
        };
        self.sh(&format!("mount {}3 {}", part, root.display()))?;
        self.sh(&format!("mkdir -p {}/boot/efi", root.display()))?;
        self.sh(&format!("mount {}1 {}/boot/efi", part, root.display()))?;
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
        let content = "NAME=\"axyevsi\"\nID=axyevsi\nPRETTY_NAME=\"axyevsi Linux\"\nVERSION=\"0.1 (wine)\"\nHOME_URL=\"https://axyevsi.org\"\n";
        std::fs::create_dir_all(root.join("etc"))?;
        if self.dry {
            eprintln!("  [dry-run] write {}/etc/os-release", root.display());
        } else {
            std::fs::write(root.join("etc/os-release"), content)?;
        }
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
        let part = if disk.contains("nvme") {
            format!("{disk}p")
        } else {
            format!("{disk}")
        };
        self.sh(&format!(
            "chroot '{}' grub-install --target=x86_64-efi --efi-directory=/boot/efi --bootloader-id=axyevsi",
            root.display()
        ))?;
        self.sh(&format!(
            "chroot '{}' grub-mkconfig -o /boot/grub/grub.cfg",
            root.display()
        ))?;
        let _ = part;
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
pub fn detect_disks() -> Vec<String> {
    let mut out = Vec::new();
    if let Ok(rd) = std::fs::read_dir("/sys/block") {
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if name.starts_with("loop") || name.starts_with("ram") || name.starts_with("dm-") {
                continue;
            }
            out.push(format!("/dev/{name}"));
        }
    }
    if out.is_empty() {
        out.push("/dev/sda".to_string()); // заглушка для не-Linux
    }
    out
}

/// Путь по умолчанию для целевой системы.
pub fn default_root() -> PathBuf {
    PathBuf::from("/mnt/axyevsi")
}
