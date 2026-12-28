//! Каталог окружений рабочего стола / оконных менеджеров axyevsi.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DesktopEntry {
    pub id: String,
    pub name: String,
    pub kind: String, // "wm" | "compositor" | "de"
    pub summary: String,
    pub packages: Vec<String>,
    pub session: Option<String>,
}

pub fn desktops() -> Vec<DesktopEntry> {
    vec![
        DesktopEntry {
            id: "xyevi".into(),
            name: "xyevi".into(),
            kind: "wm".into(),
            summary: "Наш WM (X11, 3 режима: тайлинг/холст/прокрутка)".into(),
            packages: vec![
                "xyevi".into(),
                "xyevi-shell".into(),
                "xorg-server".into(),
                "xorg-server-common".into(),
                "xorg-xinit".into(),
                "xorg-xauth".into(),
                "xorg-setxkbmap".into(),
                "xorg-xkbcomp".into(),
                "xorg-xmodmap".into(),
                "xorg-xrdb".into(),
                "xf86-input-libinput".into(),
                "xkeyboard-config".into(),
                "xorg-fonts-encodings".into(),
                "xorgproto".into(),
                "libx11".into(),
                "libxext".into(),
                "libxrender".into(),
                "libxfixes".into(),
                "libxi".into(),
                "libxcursor".into(),
                "libxinerama".into(),
                "libxrandr".into(),
                "libxkbcommon".into(),
                "libxkbcommon-x11".into(),
                "libdrm".into(),
                "mesa".into(),
                "libglvnd".into(),
                "dbus".into(),
                "fontconfig".into(),
                "freetype2".into(),
                "ttf-dejavu".into(),
                "xterm".into(),
                "axyevsi-artwork".into(),
            ],
            session: Some("xyevi.desktop".into()),
        },
        DesktopEntry {
            id: "hyprland".into(),
            name: "Hyprland".into(),
            kind: "compositor".into(),
            summary: "Wayland, динамический тайлинг".into(),
            packages: vec![
                "hyprland".into(),
                "wayland".into(),
                "hyprpaper".into(),
                "quickshell".into(),
                "axyevsi-artwork".into(),
            ],
            session: Some("hyprland.desktop".into()),
        },
        DesktopEntry {
            id: "niri".into(),
            name: "Niri".into(),
            kind: "compositor".into(),
            summary: "Wayland, прокручиваемый тайлинг".into(),
            packages: vec![
                "niri".into(),
                "wayland".into(),
                "quickshell".into(),
                "axyevsi-artwork".into(),
            ],
            session: Some("niri.desktop".into()),
        },
        DesktopEntry {
            id: "xfce".into(),
            name: "XFCE".into(),
            kind: "de".into(),
            summary: "Классический DE (X11)".into(),
            packages: vec![
                "xfce4-session".into(),
                "xfwm4".into(),
                "xfce4-panel".into(),
                "xfce4-settings".into(),
                "xfce4-terminal".into(),
                "xfce4-appfinder".into(),
                "xfce4-power-manager".into(),
                "xfdesktop".into(),
                "xfconf".into(),
                "thunar".into(),
                "thunar-volman".into(),
                "tumbler".into(),
                "lightdm".into(),
                "lightdm-gtk-greeter".into(),
                "axyevsi-artwork".into(),
            ],
            session: Some("xfce.desktop".into()),
        },
    ]
}

/// Базовые пакеты, которые ставятся всегда.
pub fn base_packages() -> Vec<String> {
    vec![
        "glibc".into(),
        "systemd".into(),
        "linux".into(),
        "axy".into(),
        "bash".into(),
        "coreutils".into(),
        "util-linux".into(),
        "kmod".into(),
        "filesystem".into(),
        "shadow".into(),
        "sudo".into(),
        "grub".into(),
        "efibootmgr".into(),
        "dosfstools".into(),
        "e2fsprogs".into(),
        "xfsprogs".into(),
        "btrfs-progs".into(),
        "dracut".into(),
        "systemd-sysvcompat".into(),
        "axyevsi-session".into(),
    ]
}

/// Дополнительные наборы пакетов (multiselect в установщике).
#[derive(Debug, Clone)]
pub struct ExtraGroup {
    pub id: &'static str,
    pub name: &'static str,
    pub packages: Vec<String>,
}

pub fn extra_groups() -> Vec<ExtraGroup> {
    vec![
        ExtraGroup {
            id: "apps",
            name: "Базовые приложения (терминал, файлы, редактор)",
            packages: vec!["xfce4-terminal".into(), "thunar".into(), "nano".into(), "vim".into()],
        },
        ExtraGroup {
            id: "net",
            name: "Сеть",
            packages: vec!["networkmanager".into(), "curl".into(), "wget".into(), "openssh".into()],
        },
        ExtraGroup {
            id: "audio",
            name: "Звук",
            packages: vec!["pipewire".into(), "wireplumber".into(), "pavucontrol".into()],
        },
        ExtraGroup {
            id: "fonts",
            name: "Шрифты (включая моно для терминала)",
            packages: vec!["noto-fonts".into(), "ttf-jetbrains-mono".into(), "fontconfig".into()],
        },
        ExtraGroup {
            id: "dev",
            name: "Для разработки",
            packages: vec!["git".into(), "make".into()],
        },
    ]
}
